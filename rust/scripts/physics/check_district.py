"""Crash the harbour during both stages of a partial collapse and verify the first restored packet."""
import argparse
from contextlib import ExitStack
import json
from pathlib import Path
import struct
import subprocess
import tempfile

from check_flood import Client
from check_world import SERVER, crash, send, serve, wait_log


def section(packet):
    tick, hot, active, broken = struct.unpack_from("<IBBB", packet)
    assert active <= min(hot, 8) and hot <= 24
    pos = 7
    result = None
    for _ in range(broken):
        lot, count, hit, source, panel, bearing = struct.unpack_from("<BBIBBB", packet, pos)
        bearing &= 127
        pos += 9
        if lot == 108:
            assert (hit,source,panel) == (450,109,7) and count in (14,20)
            assert bearing in ((1,2) if tick < 555 else (0,))
            mid = pos+14*count
            result = bearing, (packet[pos:mid], packet[mid:mid+14*count])
        else:
            assert (source,panel,bearing) == (255,255,0)
        pos += 28*count
    assert pos == len(packet)
    return result


def check(scene, root):
    world = root/"world"
    saved = None
    for start, stop in [(0,450),(450,555),(555,780)]:
        args = ("recover-world",world) if start else (
            "serve-district", scene/"ready.json", scene/"restart.visual.json", world)
        log = root/f"{start}.log"
        with serve(log,*args) as (proc, port, epoch), ExitStack() as stack:
            a, b = [Client(stack,port,name,district=True) for name in ("One","Two")]
            if not start:
                send(b.socket,type="collapse",seq=1)
            else:
                assert a.welcome["restored_at"] == b.welcome["restored_at"] == start
            for tick in range(start,stop+1,3):
                frame = a.read()
                assert frame == b.read() and frame[0] == tick and a.town == b.town
                if start and tick == start:
                    assert saved == a.town
                record = section(a.town)
                if tick == 252:
                    send(a.socket,type="pierce",seq=1,target=0,epoch=epoch)
                if tick == 318:
                    send(b.socket,type="pierce",seq=2,target=1,epoch=epoch)
                if tick == 450:
                    pier = record[0]-1
                    intact = record[1][pier]
                if 450 < tick < 555:
                    assert record[1][pier] == intact
                if tick == 600:
                    assert record[1][pier] != intact
                if tick in (501, 771):
                    with ExitStack() as late_stack:
                        late = Client(late_stack,port,"Late",district=True)
                        assert late.read()[0] == late.welcome["tick"] and section(late.town)
            if stop < 780:
                wait_log(proc,log,f"COMMIT tick={stop} ")
                saved = a.town
                crash(proc)
            else:
                assert a.deltas == b.deltas > 0
    slots = sorted((json.loads(p.read_bytes()[12:])["tick"], p) for p in world.glob("?.rvj"))
    assert [tick for tick,_ in slots] == [750,780]
    latest = slots[-1][1]
    latest.write_bytes(latest.read_bytes()[:64])
    fallback = subprocess.run([SERVER,"inspect-world",world],capture_output=True,check=True,text=True)
    assert "RESTORE tick=750 " in fallback.stdout and "INVALID slot=" in fallback.stderr
    print("DISTRICT PASS  recovery 450, 555  supported room unchanged until cut  late joins 501, 771  fallback 750")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixture", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as work:
        check(args.fixture.resolve(),Path(work))
