"""Six local peers plus two Godot clients on clean or interrupted TCP links."""
import argparse
import asyncio
import json
from pathlib import Path
import struct

from check_edits import owner
from check_live import crc, decode, send
from condition_link import bridge, FAULTS
from soak_castle import HITS, ROUND


async def load(index, rounds):
    reader, writer = await asyncio.open_connection("127.0.0.1", 42824)
    send(writer, type="join", name=f"Load{index}", codec="packed2")
    started = False
    previous = None
    async for line in reader:
        msg = json.loads(line)
        if msg["type"] == "welcome":
            assert msg["codec"] == "packed2" and not msg["running"]
            continue
        if msg["type"] == "lobby":
            if index == 0 and msg["peers"] == 8 and not started:
                started = True
                await asyncio.sleep(1)
                send(writer, type="collapse", seq=1)
            continue
        tick = msg["tick"]
        assert tick == (previous[0]+3 if previous else 0)
        if msg["base"] == -1:
            owners = msg["owners"]
            table = line[line.index(b'"owners":')+9:line.rindex(b"]")+1]
            prefix = struct.pack("<II", msg["revision"], crc(table))
        # Verify the full state independently before sending receipts.
        previous = tick, decode(line, msg, previous, len(owners), prefix)
        send(writer, type="ack", tick=tick, hash=msg["hash"])
        phase = tick % ROUND
        if phase in HITS and index == list(HITS).index(phase):
            member = HITS[phase]
            send(writer, type="split", seq=2 + tick//ROUND, member=member, **owner(owners, member)["key"])
        await writer.drain()
    writer.close()
    await writer.wait_closed()
    assert previous and previous[0] == ROUND * rounds


async def relay(reader, client, folder, profile, index):
    hello = await asyncio.wait_for(reader.readline(), 10)
    name = json.loads(hello)["name"]
    assert name in FAULTS
    upstream, server = await asyncio.open_connection("127.0.0.1", 42824)
    server.write(hello)
    with (folder/f"{name}-{index}.wire").open("xb") as trace:
        jobs = [asyncio.create_task(bridge(reader, server, profile, 1, trace, name)),
                asyncio.create_task(bridge(upstream, client, profile, 0, trace, name))]
        try:
            done, _ = await asyncio.wait(jobs, return_when=asyncio.FIRST_COMPLETED)
            for job in done:
                job.result()
        finally:
            for job in jobs:
                job.cancel()
            await asyncio.gather(*jobs, return_exceptions=True)
            server.close()
            client.close()


async def run(folder, profile, rounds):
    jobs = []

    def connect(reader, writer):
        if len(jobs) >= 2*rounds+4:
            writer.close()
            return
        jobs.append(asyncio.create_task(relay(reader, writer, folder, profile, len(jobs))))

    async with await asyncio.start_server(connect, "127.0.0.1", 42821):
        print(f"Link {profile} ready", flush=True)
        await asyncio.wait_for(asyncio.gather(*(load(i, rounds) for i in range(6))), 170 + rounds*13)
        await asyncio.wait_for(asyncio.gather(*jobs), 5)
    assert len(jobs) == (2 + 2*rounds if profile == "storm" else 2)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--profile", choices=["clean", "storm"], required=True)
    parser.add_argument("--rounds", default=1, type=int, choices=range(1, 301), metavar="N")
    args = parser.parse_args()
    asyncio.run(run(args.folder, args.profile, args.rounds))
