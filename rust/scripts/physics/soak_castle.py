"""Run repeated live edits in one Jolt world at the eight-peer limit."""
import argparse
import asyncio
import json
from pathlib import Path
import re
import struct
import subprocess
import time

from check_edits import owner
from check_live import SERVER, crc, decode, send

ROUND = 780
HITS = {60: 128, 216: 92, 330: 102}
NAMES = ["Wall", "Gallery", "Spire", "Observer", "Gap", "Return", "Silent", "Stall"]


async def exercise(port, rounds, sources, pid, out):
    end = rounds * ROUND
    reference = {}
    counts = dict.fromkeys(NAMES, 0)
    gaps, rejoins = [], []
    done = asyncio.Event()
    started = False

    async def memory():
        with (out/"rss.csv").open("x") as log:
            while not done.is_set():
                process = await asyncio.create_subprocess_exec(
                    "ps", "-o", "rss=", "-p", str(pid), stdout=asyncio.subprocess.PIPE)
                data, _ = await process.communicate()
                if data.strip():
                    print(time.monotonic_ns(), int(data), sep=",", file=log, flush=True)
                await asyncio.sleep(2)

    async def client(name):
        nonlocal started
        seq = 0
        reconnect = False
        while True:
            reader, writer = await asyncio.open_connection("127.0.0.1", port, limit=32768)
            send(writer, type="join", name=name, codec="packed2")
            await writer.drain()
            welcome = json.loads(await asyncio.wait_for(reader.readline(), 10))
            assert welcome["codec"] == "packed2" and welcome["running"] == reconnect
            if reconnect:
                rejoins.append(welcome["tick"])
            if name == "Stall":
                # Keep the socket open without draining the stream. This peer
                # is intentionally excluded from frame and receipt agreement.
                await done.wait()
                writer.transport.abort()
                return
            previous = None
            skipped = None
            async for line in reader:
                msg = json.loads(line)
                if msg["type"] == "lobby":
                    if name == "Wall" and msg["peers"] == 8 and not started:
                        started = True
                        seq += 1
                        send(writer, type="collapse", seq=seq)
                    continue
                tick = msg["tick"]
                phase = tick % ROUND
                assert msg["epoch"] == welcome["epoch"]
                if name == "Gap" and phase == 153:
                    skipped = tick
                if skipped is not None:
                    if msg["base"] != -1:
                        continue
                    gaps.append(tick-skipped)
                    skipped = None
                if previous is None:
                    assert tick == welcome["tick"] and msg["base"] == -1
                elif msg["base"] != -1 or name != "Gap":
                    assert tick == (previous[0]//3+1)*3
                if msg["base"] == -1:
                    revision = msg["revision"]
                    owners = msg["owners"]
                    assert sorted(m["id"] for o in owners for m in o["members"]) == sources
                    assert len(owners) == len({o["key"]["id"] for o in owners})
                    table = line[line.index(b'"owners":')+9:line.rindex(b"]")+1]
                    prefix = struct.pack("<II", revision, crc(table))
                assert revision == msg["revision"]
                previous = tick, decode(line, msg, previous, len(owners), prefix)
                if tick % 3 == 0:
                    sample = (msg["hash"], msg["damage"])
                    assert reference.setdefault(tick, sample) == sample
                counts[name] += 1
                if name != "Silent":
                    send(writer, type="ack", tick=tick, hash=msg["hash"])
                if phase in HITS and name == NAMES[list(HITS).index(phase)]:
                    member = HITS[phase]
                    seq += 1
                    send(writer, type="split", seq=seq, member=member, **owner(owners, member)["key"])
                await writer.drain()
                if name == "Return" and phase == 495:
                    reconnect = True
                    break
                if tick == end:
                    if name == "Wall":
                        done.set()
                    break
            else:
                raise RuntimeError(f"{name} disconnected at {previous and previous[0]}")
            writer.close()
            await writer.wait_closed()
            if tick == end:
                return
            await asyncio.sleep(.70)

    await asyncio.wait_for(asyncio.gather(memory(), *(client(n) for n in NAMES)), 13*rounds+35)
    assert len(reference) == rounds*260+1
    assert len(rejoins) == len(gaps) == rounds and max(gaps) <= 60
    return dict(frames=counts, common_reference=len(reference), rejoins=rejoins, gap_ticks=gaps)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scene", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--rounds", default=47, type=int, choices=range(1, 301), metavar="N")
    args = parser.parse_args()
    args.out.mkdir()
    art = args.scene/"restart.visual.json"
    sources = sorted(map(int, json.loads(art.read_bytes())["sources"]))
    cmd = [SERVER, "serve-soak", args.scene/"ready.json", art, "0", str(args.rounds)]
    path = args.out/"server.log"
    with path.open("x") as log, subprocess.Popen(cmd, stdout=log, stderr=subprocess.STDOUT) as proc:
        try:
            for _ in range(300):
                match = re.search(r"LISTENING port=(\d+)", path.read_text())
                if match:
                    break
                if proc.poll() is not None:
                    raise RuntimeError(path.read_text())
                time.sleep(.1)
            else:
                raise TimeoutError("listen")
            print(f"Running {args.rounds} rounds with {len(NAMES)} clients", flush=True)
            data = asyncio.run(exercise(int(match[1]), args.rounds, sources, proc.pid, args.out))
            (args.out/"clients.json").write_text(json.dumps(data, indent=2)+"\n")
            assert proc.wait(timeout=10) == 0
            lines = path.read_text()
            assert lines.count("SPLIT peer=") == 3*args.rounds and "REJECT peer=" not in lines
            print(lines.splitlines()[-1])
        finally:
            if proc.poll() is None:
                proc.terminate()


if __name__ == "__main__":
    main()
