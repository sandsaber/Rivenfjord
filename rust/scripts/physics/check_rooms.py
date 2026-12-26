"""Compare an uninterrupted castle with two recoveries and a missing future cut."""
import argparse
import json
import subprocess
from contextlib import ExitStack
from pathlib import Path
import struct
import tempfile

from check_flood import Client
from check_live import SERVER, crc
from check_world import crash, send, serve, wait_log


def room(data, target=117):
    tick, hot, active, count = struct.unpack_from("<IBBB", data)
    assert active <= min(8,hot) and hot <= 24
    pos = 7
    result = None
    for _ in range(count):
        lot, size, hit, source, mode, flags = struct.unpack_from("<BBIBBB",data,pos)
        pos += 9
        if lot == target:
            assert source == 254 and mode == 1 and size == 5 and hit <= tick
            result = flags & 15, struct.unpack_from("<7f",data,pos+4*28)
        pos += size*28
    assert pos == len(data)
    return result


def wall(client, seq, wall, **kwargs):
    send(client.socket,type="wall",epoch=client.welcome["epoch"],seq=seq,
         lot=117,wall=wall,**kwargs)


def missing_wall(world):
    # Both files have a valid checksum and the original town and body poses.
    # Removing a request due after the checkpoint must still invalidate it.
    slots = sorted((json.loads(p.read_bytes()[12:])["tick"], p) for p in world.glob("?.rvj"))
    (previous, _), (tick, current) = slots
    assert (previous, tick) == (555, 564)
    saved = current.read_bytes()
    record = json.loads(saved[12:])
    commands = record["district"]["commands"]
    assert [c["action"]["type"] for c in commands] == ["split"] + ["wall"] * 4 + ["split"]
    assert [c["action"]["at"] for c in commands[1:5]] == [450, 504, 564, 582]
    assert all(357 <= c["tick"] < 438 for c in commands[1:5])
    def rewrite():
        body = json.dumps(record, separators=(",", ":")).encode()
        current.write_bytes(saved[:8] + struct.pack("<I", crc(body)) + body)

    try:
        # A later acceptance time for the same absolute cut still produces
        # the same state at 564. Both histories verify in isolation.
        commands[4]["tick"] += 1
        rewrite()
        conflict = subprocess.run([SERVER, "inspect-world", world], capture_output=True, text=True)
        assert conflict.returncode and "conflicting castle checkpoints" in conflict.stderr
        assert conflict.stdout.count("VERIFIED slot=") == 2 and "RESTORE tick=" not in conflict.stdout
        del commands[4]
        rewrite()
        fallback = subprocess.run([SERVER, "inspect-world", world], capture_output=True,
                                  text=True, check=True)
        assert "replayed Jolt checkpoint diverged" in fallback.stderr
        assert f"RESTORE tick={previous} " in fallback.stdout
        assert f"tick={previous} commands=6" in fallback.stdout
    finally:
        current.write_bytes(saved)


def run(scene, root, stops):
    root.mkdir()
    world = root/"world"
    frames = {}
    start = 0
    for stop in stops:
        args = ("recover-world",world) if start else (
            "serve-rooms",scene/"ready.json",scene/"restart.visual.json",world)
        log = root/f"{start}.log"
        with serve(log,*args) as (proc,port,epoch), ExitStack() as stack:
            a,b = [Client(stack,port,name,rooms=True) for name in ("One","Two")]
            if not start:
                send(b.socket,type="collapse",seq=1)
            for tick in range(start,stop+1,3):
                frame = a.read()
                assert frame == b.read() and frame[0] == tick and a.town == b.town
                # Compare decoded bytes, including the first keyframe in each new epoch.
                payload = frame, a.last[1], a.prefix, a.owners, a.town
                assert payload == (frame, b.last[1], b.prefix, b.owners, b.town)
                assert frames.setdefault(tick, payload) == payload
                if tick == 357:
                    wall(a,1,2,at=450)
                    wall(a,2,1,at=504)
                    wall(a,3,0,at=564)
                    wall(a,4,3,at=582)
                if tick == 375:
                    wall(b,2,2)
                    wall(b,3,4)
                row = room(a.town)
                if tick < 450:
                    assert row is None
                    continue
                mask,pose = row
                assert mask == (11 if tick < 504 else 9 if tick < 564 else 8 if tick < 582 else 0)
                if tick == 450:
                    fixed = pose
                if tick <= 582:
                    assert pose == fixed
                if tick == 600:
                    assert 0.1 < fixed[1]-pose[1] < 1.
                if tick in (573,630):
                    with ExitStack() as joining:
                        late = Client(joining,port,"Late",rooms=True)
                        assert late.read()[0] == late.welcome["tick"] and room(late.town)[0] == mask
            if stop < 780:
                wait_log(proc,log,f"COMMIT tick={stop} ")
                crash(proc)
                if stop == 564:
                    missing_wall(world)
            else:
                assert fixed[1]-pose[1] > 1.8
            if start:
                prior = {564: 555, 600: 582}[start]
                rows = [line for line in log.read_text().splitlines() if line.startswith("VERIFIED ")]
                assert len(rows) == 2 and rows[0].endswith(" from=0")
                assert f"tick={start} commands=6" in rows[1] and rows[1].endswith(f" from={prior}")
                assert "INVALID slot=" not in log.read_text()
            start = stop
    assert (root/"0.log").read_text().count("invalid or duplicate wall cut") == 2
    assert sum(p.read_text().count("WALL tick=") for p in root.glob("*.log")) == 4
    return frames


def check(scene, root):
    reference = run(scene, root/"control", [780])
    resumed = run(scene, root/"crash", [564, 600, 780])
    assert len(reference) == len(resumed) == 261
    for tick, payload in reference.items():
        assert resumed[tick] == payload, f"frame diverged at {tick}"
    print("ROOM PASS  261 matching frames  recovery 564 and 600  late joins 573 and 630  fallback 555")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixture",type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as work:
        check(args.fixture.resolve(),Path(work))
