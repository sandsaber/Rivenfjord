"""Kill the server at the deck cut, then rejoin while its panels fall."""
import argparse
from contextlib import ExitStack
from pathlib import Path
import struct
import tempfile

from check_flood import Client
from check_world import crash, send, serve, wait_log


def panels(data):
    tick, hot, active, count = struct.unpack_from("<IBBB", data)
    assert active <= min(8, hot) and hot <= 24
    pos = 7
    poses = {}
    for _ in range(count):
        lot, size, hit, _, _, flags = struct.unpack_from("<BBIBBB", data, pos)
        pos += 9
        assert hit <= tick and bool(flags & 64) == (tick >= 720 and lot == 113)
        for index in range(size):
            poses[lot,index] = struct.unpack_from("<7f",data,pos)
            pos += 28
    assert pos == len(data)
    return poses


def check(scene, root):
    world = root/"world"
    log = root/"live.log"
    with serve(log, "serve-wake", scene/"ready.json", scene/"restart.visual.json",
               world) as (proc, port, epoch), ExitStack() as stack:
        a, b = [Client(stack,port,name,wake=True) for name in ("One","Two")]
        send(b.socket,type="collapse",seq=1)
        for tick in range(0,721,3):
            frame = a.read()
            assert frame == b.read() and frame[0] == tick and a.town == b.town
            poses = panels(a.town)
            if tick == 252:
                send(a.socket,type="pierce",seq=1,target=0,epoch=epoch)
            if tick == 318:
                send(b.socket,type="pierce",seq=2,target=1,epoch=epoch)
        wait_log(proc,log,"COMMIT tick=720 ")
        crash(proc)
        assert "SUPPORT tick=720 lot=113 wake=true woken=3 " in log.read_text()
        saved = a.town
    recovered = root/"restored.log"
    with serve(recovered,"recover-world",world) as (proc,port,new_epoch), ExitStack() as stack:
        assert epoch != new_epoch
        a, b = [Client(stack,port,name,wake=True) for name in ("One","Two")]
        for tick in range(720,781,3):
            frame = a.read()
            assert frame[0] == tick and frame == b.read() and a.town == b.town
            current = panels(a.town)
            if tick == 720:
                assert a.town == saved
            if tick == 735:
                with ExitStack() as joining:
                    late = Client(joining,port,"Late",wake=True)
                    assert late.read()[0] == late.welcome["tick"]
                    assert panels(late.town)[113,0][1] < poses[113,0][1]
            for index in (0,4,8):
                assert current[110,index] == poses[110,index]
        assert a.deltas and "SUPPORT tick=" not in recovered.read_text()
        drops = [round(poses[113,i][1]-current[113,i][1],3) for i in (0,2,3)]
        assert min(drops) > 4
    print("WAKE PASS  restored 720  late join 735  unchanged control lot 110  drops (m)",drops)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixture",type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as work:
        check(args.fixture.resolve(),Path(work))
