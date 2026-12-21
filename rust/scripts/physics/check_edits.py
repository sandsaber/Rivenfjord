"""Exercise splits, stale commands and a fresh join during a live castle fall."""
import argparse
import asyncio
import json
import math
from pathlib import Path
import struct

from check_live import RECORD, crc, decode, run_session, send


def parse(line):
    # The welcome goes through serde_json::Value, which widens f32 to f64.
    return json.loads(line, parse_float=lambda s: struct.unpack("<f", struct.pack("<f", float(s)))[0])


def owner(owners, member):
    return next(o for o in owners if any(m["id"] == member for m in o["members"]))


async def exercise(port, sources):
    started = asyncio.Event()
    split = asyncio.Event()
    frames = {}
    maps = {}

    async def connect(name, codec="packed2"):
        reader, writer = await asyncio.open_connection("127.0.0.1", port)
        send(writer, type="join", name=name, codec=codec)
        await writer.drain()
        return reader, writer

    async def play(name, rejoin=False):
        reader, writer = await connect(name)
        welcome = parse(await asyncio.wait_for(reader.readline(), 5))
        assert welcome["codec"] == "packed2" and welcome["running"] == rejoin
        assert welcome["revision"] == (3 if rejoin else 0)
        if rejoin:
            assert welcome["owners"] == maps[3]
        else:
            started.set()
        previous = None
        revision = -1
        samples = frames[name] = {}
        while line := await asyncio.wait_for(reader.readline(), 5):
            msg = parse(line)
            if msg["type"] == "lobby":
                if name == "Phone" and msg["peers"] == 2:
                    send(writer, type="collapse", seq=1)
                continue
            tick = msg["tick"]
            assert msg["epoch"] == welcome["epoch"]
            if msg["base"] == -1:
                owners = msg["owners"]
                revision = msg["revision"]
                assert len(owners) == 25 + revision
                assert len({o["key"]["id"] for o in owners}) == len(owners)
                assert sorted(m["id"] for o in owners for m in o["members"]) == sources
                assert maps.setdefault(revision, owners) == owners
                table = line[line.index(b'"owners":')+9:line.rindex(b"]")+1]
                prefix = struct.pack("<II", revision, crc(table))
            else:
                assert previous and revision == msg["revision"] and "owners" not in msg
            state = decode(line, msg, previous, len(owners), prefix)
            previous = tick, state
            samples[tick] = revision, state
            send(writer, type="ack", tick=tick, hash=msg["hash"])
            if name == "Mac" and tick == 60:
                request = dict(type="split", seq=1, **owner(owners, 128)["key"], member=128)
                send(writer, **request)
                send(writer, **request)
                send(writer, **dict(request, seq=2, member=92))
            if name == "Phone" and tick == 216:
                assert revision == 1
                send(writer, type="split", seq=2, **owner(owners, 92)["key"], member=92)
            if name == "Mac" and tick == 330:
                assert revision == 2
                assert owner(owners, 102)["key"]["id"] != 91
                send(writer, type="split", seq=3, id=91, generation=1, member=102)
                send(writer, type="split", seq=4, **owner(owners, 102)["key"], member=102)
            if name == "Mac" and tick == 360:
                assert revision == 3
                send(writer, type="split", seq=5, **owner(owners, 102)["key"], member=102)
                split.set()
            await writer.drain()
        writer.close()
        await writer.wait_closed()
        assert next(iter(samples)) == welcome["tick"]
        assert list(samples) == [welcome["tick"], *range((welcome["tick"]//3+1)*3, 781, 3)]

    reader, writer = await connect("Old", "packed1")
    assert await asyncio.wait_for(reader.read(), 2) == b""
    writer.close()
    await writer.wait_closed()
    mac = asyncio.create_task(play("Mac"))
    await asyncio.wait_for(started.wait(), 3)
    phone = asyncio.create_task(play("Phone"))
    await asyncio.wait_for(split.wait(), 12)
    await asyncio.gather(mac, phone, play("Late", True))
    assert frames["Mac"] == frames["Phone"]
    assert all(frames["Mac"][t] == f for t, f in frames["Late"].items() if t % 3 == 0)
    for i, member in enumerate((128, 92, 102), 1):
        parent = owner(maps[i-1], member)
        child = owner(maps[i], member)
        assert parent["key"]["id"] != child["key"]["id"]
        assert len(child["members"]) < len(parent["members"])
        siblings = [o["key"]["id"] for o in maps[i]]
        a, b = [siblings.index(o["key"]["id"]) for o in (parent, child)]

        def distance(state):
            left = RECORD.unpack_from(state, a * RECORD.size)[1:4]
            right = RECORD.unpack_from(state, b * RECORD.size)[1:4]
            return math.dist(left, right)

        gap = max(distance(data) for rev, data in frames["Mac"].values() if rev == i)
        print(f"Revision {i}, member {member}, maximum separation {gap:.3f} m")
        assert gap > .3
    print("EDIT PASS", {n: (min(s), max(s), len(s)) for n, s in frames.items()})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixture", type=Path)
    scene = parser.parse_args().fixture
    district = scene/"restart.visual.json"
    sources = sorted(map(int, json.loads(district.read_bytes())["sources"]))
    logs = run_session(scene, "serve-edit", exercise, sources)
    assert logs.count("SPLIT peer=") == 3 and logs.count("REJECT peer=") >= 5
    assert "pushed=false" in logs


if __name__ == "__main__":
    main()
