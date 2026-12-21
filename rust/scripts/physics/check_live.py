"""Loopback test for the live Jolt fixture, including an in-flight join."""
import argparse
import asyncio
import base64
import json
from pathlib import Path
import re
import struct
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


RECORD = struct.Struct("<B13fB")


def decode(line, msg, previous, count=25, prefix=b""):
    """Check each wire checksum and return the same float32 bytes for either codec."""
    if msg["type"] == "frame":
        raw = line[line.index(b"["):line.rindex(b"]")+1]
        assert msg["hash"] == format(crc(raw), "08x")
        assert len(msg["states"]) == count
        return b"".join(RECORD.pack(i, *s["position"], *s["rotation"], *s["linear"],
                                    *s["angular"], s["sleeping"])
                        for i, s in enumerate(msg["states"]))
    assert msg["type"] == "packed"
    payload = base64.b64decode(msg["data"], validate=True)
    if msg["base"] == -1:
        assert len(payload) == count * RECORD.size
        state = bytearray(len(payload))
    else:
        assert previous and msg["base"] == previous[0]
        state = bytearray(previous[1])
    last = -1
    for start in range(0, len(payload), RECORD.size):
        record = payload[start:start+RECORD.size]
        slot = record[0]
        assert len(record) == RECORD.size and last < slot < count
        last = slot
        dest = slot * RECORD.size
        state[dest:dest+RECORD.size] = record
    assert msg["hash"] == format(crc(prefix + state), "08x")
    return bytes(state)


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
        packed = name != "First"
        send(writer, type="join", name=name, **({"codec": "packed1"} if packed else {}))
        previous = None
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
                assert msg["running"] == (name in ("Slow", "Late"))
                assert (msg.get("codec") == "packed1") == packed
            elif msg["type"] == "lobby":
                if name == "First" and msg["peers"] == 1 and not lobby.is_set():
                    send(writer, type="collapse", seq=1)
                    lobby.set()
                if name == "Second" and msg["peers"] == 2:
                    send(writer, type="collapse", seq=1)
                    send(writer, type="collapse", seq=1)
            elif msg["type"] in ("frame", "packed"):
                assert (msg["type"] == "packed") == packed
                assert msg["epoch"] == owners[name][0]
                tick = msg["tick"]
                if not packed:
                    assert [s["key"] for s in msg["states"]] == [o["key"] for o in owners[name][1]]
                    assert all(s["tick"] == tick for s in msg["states"])
                elif not previous or tick % 60 == 0:
                    assert msg["base"] == -1
                elif name == "Late" and (tick == 153 or msg["base"] != previous[0]):
                    # Simulate a lost application update. Wait for a full snapshot.
                    continue
                state = decode(line, msg, previous)
                previous = tick, state
                assert tick not in samples
                samples[tick] = state, msg["damage"]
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
    reader, slow = await asyncio.open_connection("127.0.0.1", port)
    send(slow, type="join", name="Slow", codec="packed1")
    await slow.drain()
    welcome = json.loads(await asyncio.wait_for(reader.readline(), 3))
    assert welcome["codec"] == "packed1"
    # Stop consuming updates, then reconnect without the old baseline.
    await asyncio.sleep(1.2)
    slow.close()
    await slow.wait_closed()
    await asyncio.gather(first, second, late, client("Slow"))
    assert starts["Slow"] > welcome["tick"]
    assert all(value == owners["First"] for value in owners.values())
    assert starts["First"] == starts["Second"] == 0 and starts["Late"] >= 120
    assert list(ticks["First"]) == list(range(0, 781, 3))
    assert ticks["First"] == ticks["Second"]
    assert 150 in ticks["Late"] and 180 in ticks["Late"]
    assert not any(153 <= t < 180 for t in ticks["Late"])
    for name in ("Slow", "Late"):
        samples = ticks[name]
        assert next(iter(samples)) == starts[name] and 780 in samples
        assert all(ticks["First"][t] == state for t, state in samples.items() if t % 3 == 0)
    print("Verified", {k: (len(v), min(v), max(v)) for k, v in ticks.items()})


def run_session(scene, mode, check, expected):
    district = scene/"restart.visual.json"
    args = [SERVER, mode, scene/"ready.json", district, "0"]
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
                asyncio.run(check(int(match[1]), expected))
                assert proc.wait(timeout=10) == 0
                logs = path.read_text()
                assert "LIVE ticks=780 " in logs
                print(logs.splitlines()[-1])
                return logs
            finally:
                if proc.poll() is None:
                    proc.terminate()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixture", type=Path)
    scene = parser.parse_args().fixture
    district = scene/"restart.visual.json"
    logs = run_session(scene, "serve", exercise, crc(district.read_bytes()))
    assert logs.count("COLLAPSE peer=") == logs.count("PUSH peer=") == 1
    assert logs.count("REJECT peer=") >= 7 and "pushed=true" in logs


if __name__ == "__main__":
    main()
