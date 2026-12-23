"""Exercise unscheduled, concurrent and replayed quay cuts across recovery."""
import argparse
from contextlib import ExitStack
from pathlib import Path
import struct
import tempfile

from check_flood import Client
from check_world import crash, send, serve, wait_log


def masks(data):
    _, hot, active, count = struct.unpack_from("<IBBB", data)
    assert active <= min(8, hot) and hot <= 24
    pos = 7
    result = {}
    for _ in range(count):
        lot, size, _, _, _, flags = struct.unpack_from("<BBIBBB", data, pos)
        pos += 9+28*size
        assert not flags & 64
        if flags & 48:
            assert 107 <= lot <= 117
            result[lot] = flags >> 4 & 3
    assert pos == len(data)
    return result


def cut(client, seq, lot, side, **kwargs):
    kwargs.setdefault("epoch",client.welcome["epoch"])
    send(client.socket,type="deck",seq=seq,lot=lot,side=side,**kwargs)


def check(scene, root):
    world = root/"world"
    log = root/"live.log"
    with serve(log, "serve-repeat", scene/"ready.json", scene/"restart.visual.json",
               world) as (proc, port, epoch), ExitStack() as stack:
        a, b = [Client(stack,port,name,repeat=True) for name in ("One","Two")]
        send(b.socket,type="collapse",seq=1)
        for t in range(0,649,3):
            frame = a.read()
            assert frame == b.read() and frame[0] == t and a.town == b.town
            assert masks(a.town) == ({} if t < 648 else {113:1})
            if t == 54:
                cut(a,1,113,0)
            if t == 480:
                cut(a,2,113,2)
                cut(a,3,200,0)
                cut(a,4,113,0,at=375)
                cut(a,5,113,0,at=648)
                cut(a,6,113,1,at=714)
            if t == 510:
                cut(b,2,113,0)
                cut(b,3,110,1,at=714)
        wait_log(proc,log,"COMMIT tick=648 ")
        saved = a.town
        crash(proc)
        assert log.read_text().count("invalid or duplicate deck cut") == 5
    new_log = root/"resume.log"
    with serve(new_log,"recover-world",world) as (_,port,new_epoch), ExitStack() as stack:
        assert epoch != new_epoch
        a, b = [Client(stack,port,name,repeat=True) for name in ("One","Two")]
        for t in range(648,781,3):
            frame = a.read()
            assert frame == b.read() and frame[0] == t and a.town == b.town
            current = masks(a.town)
            if t == 648:
                assert a.town == saved
                cut(a,1,113,0)
                cut(b,9,110,0,epoch=epoch)
            if t < 714:
                assert current == {113:1}
            elif t <= 726:
                assert current == {113:3,110:2}
            if t == 726:
                cut(b,1,110,0)
                cut(b,1,109,0)
            if t == 750:
                assert current == {113:3,110:3}
                with ExitStack() as joining:
                    late = Client(joining,port,"Late",repeat=True)
                    assert late.read()[0] == late.welcome["tick"] and masks(late.town) == current
        assert current == {113:3,110:3} and a.deltas and b.deltas
        log = new_log.read_text()
        assert log.count("DECK tick=") == 3 and "deck cut from another session" in log
        assert "unjoined or stale sequence" in log and "invalid or duplicate deck cut" in log
    print("REPEAT PASS  restore 648  concurrent 714  immediate cut  late join 750  masks",current)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixture",type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as work:
        check(args.fixture.resolve(),Path(work))
