"""Verify the last bearing, a mid-air restart and a late join in the room trial."""
import argparse
from contextlib import ExitStack
from pathlib import Path
import struct
import tempfile

from check_flood import Client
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


def check(scene, root):
    world = root/"world"
    saved = None
    for start,stop in [(0,564),(564,600),(600,780)]:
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
                if tick == start and start:
                    assert a.town == saved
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
                saved = a.town
                crash(proc)
            else:
                assert fixed[1]-pose[1] > 1.8
            print("ROOM",start,stop,mask,pose)
    assert (root/"0.log").read_text().count("invalid or duplicate wall cut") == 2
    assert sum(p.read_text().count("WALL tick=") for p in root.glob("*.log")) == 4
    print("ROOM PASS  recover 564 and 600  late joins 573 and 630  drop",round(fixed[1]-pose[1],3))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixture",type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as work:
        check(args.fixture.resolve(),Path(work))
