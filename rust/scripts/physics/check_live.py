"""Loopback test for the live Jolt fixture, including an in-flight join."""
import argparse
import asyncio
import json
from pathlib import Path
import re
import subprocess
import tempfile
import time

SERVER = Path(__file__).resolve().parents[2]/"voxel-jolt/target/release/castle_server"


def table_entry(n):
    for _ in range(8):
        n = (n >> 1) ^ (0x82f63b78 if n & 1 else 0)
    return n


TABLE = [table_entry(i) for i in range(256)]


def crc(data):
    value = 0xffffffff
    for byte in data:
        value = TABLE[(value ^ byte) & 255] ^ (value >> 8)
    return value ^ 0xffffffff


def send(writer, **obj):
    writer.write(json.dumps(obj).encode() + b"\n")


async def exercise(port, visual_crc):
    ticks = {}
    starts = {}
    lobby = asyncio.Event()
    running = asyncio.Event()
    owners = {}

    async def client(name):
        reader, writer = await asyncio.open_connection("127.0.0.1", port)
        send(writer, type="join", name=name)
        samples = ticks[name] = {}
        while line := await asyncio.wait_for(reader.readline(), timeout=20):
            msg = json.loads(line)
            if msg["type"] == "welcome":
                assert msg["visual_crc"] == visual_crc
                assert len(msg["owners"]) == 25
                parts = [m for o in msg["owners"] for m in o["members"]]
                assert len(parts) == len({m["id"] for m in parts}) == 60
                assert all(len(m["offset"]) == 3 and len(m["rotation"]) == 4 for m in parts)
                owners[name] = msg["epoch"], msg["owners"]
                starts[name] = msg["tick"]
                assert msg["running"] == (name == "Late")
            elif msg["type"] == "lobby":
                if name == "First" and msg["peers"] == 1 and not lobby.is_set():
                    send(writer, type="collapse", seq=1)
                    lobby.set()
                if name == "Second" and msg["peers"] == 2:
                    send(writer, type="collapse", seq=1)
                    send(writer, type="collapse", seq=1)
            elif msg["type"] == "frame":
                assert msg["epoch"] == owners[name][0]
                tick = msg["tick"]
                assert [s["key"] for s in msg["states"]] == [o["key"] for o in owners[name][1]]
                assert all(s["tick"] == tick for s in msg["states"])
                raw = line[line.index(b"["):line.rindex(b"]")+1]
                assert msg["hash"] == format(crc(raw), "08x")
                assert tick not in samples
                samples[tick] = msg["hash"]
                send(writer, type="ack", tick=tick, hash=msg["hash"])
                if name == "Second" and tick == 6:
                    send(writer, type="pose", position=[1, 2, 3])
                    send(writer, type="push", seq=2, id=91, generation=2)
                    send(writer, type="push", seq=3, id=91, generation=1, impulse=[1, 2, 3])
                    send(writer, type="push", seq=3, id=91, generation=1)
                    send(writer, type="push", seq=4, id=91, generation=1)
                    send(writer, type="ack", tick=tick, hash="00000000")
                if name == "First" and tick >= 120:
                    running.set()
                if tick == 780:
                    assert msg["damage"] > 0
            else:
                raise AssertionError(msg)
            await writer.drain()
        writer.close()
        await writer.wait_closed()

    first = asyncio.create_task(client("First"))
    await asyncio.wait_for(lobby.wait(), 10)
    await asyncio.sleep(.2)
    second = asyncio.create_task(client("Second"))
    await asyncio.wait_for(running.wait(), 15)
    late = asyncio.create_task(client("Late"))
    _, slow = await asyncio.open_connection("127.0.0.1", port)
    send(slow, type="join", name="Slow")
    await slow.drain()
    await asyncio.gather(first, second, late)
    slow.close()
    await slow.wait_closed()
    assert owners["First"] == owners["Second"] == owners["Late"]
    assert starts["First"] == starts["Second"] == 0 and starts["Late"] >= 120
    assert list(ticks["First"]) == list(range(0, 781, 3))
    assert ticks["First"] == ticks["Second"]
    assert next(iter(ticks["Late"])) == starts["Late"] and 780 in ticks["Late"]
    assert all(ticks["First"][t] == h for t, h in ticks["Late"].items() if t % 3 == 0)
    print("Verified", {k: (len(v), min(v), max(v), v[max(v)]) for k, v in ticks.items()})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixture", type=Path)
    scene = parser.parse_args().fixture
    district = scene/"restart.visual.json"
    args = [SERVER, "serve", scene/"ready.json", district, "0"]
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp)/"live.log"
        with path.open("w") as log, subprocess.Popen(args, stdout=log, stderr=subprocess.STDOUT) as proc:
            try:
                deadline = time.monotonic() + 60
                while time.monotonic() < deadline:
                    match = re.search(r"LISTENING port=(\d+)", path.read_text())
                    if match:
                        break
                    if proc.poll() is not None:
                        raise RuntimeError(path.read_text())
                    time.sleep(.1)
                else:
                    raise TimeoutError("listen")
                asyncio.run(exercise(int(match[1]), crc(district.read_bytes())))
                assert proc.wait(timeout=10) == 0
                logs = path.read_text()
                assert logs.count("COLLAPSE peer=") == logs.count("PUSH peer=") == 1
                assert logs.count("REJECT peer=") >= 7
                assert "LIVE ticks=780 " in logs and "pushed=true" in logs
                print(logs.splitlines()[-1])
            finally:
                if proc.poll() is None:
                    proc.terminate()


if __name__ == "__main__":
    main()
