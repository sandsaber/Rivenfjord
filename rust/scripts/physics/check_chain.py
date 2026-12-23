"""Crash the harbour during a secondary impact and verify the first restored packet."""
import argparse
from contextlib import ExitStack
from pathlib import Path
import socket
import struct
import tempfile

from check_flood import Client
from check_live import crc
from check_world import crash, send, serve, wait_log


def lots(packet):
    tick, hot, active, broken = struct.unpack_from("<IBBB", packet)
    assert active <= min(hot, 8) and hot <= 24
    records = {}
    pos = 7
    for _ in range(broken):
        lot, count, hit, source, panel = struct.unpack_from("<BBIBB", packet, pos)
        pos += 8
        assert lot not in records and lot < 126 and 0 < hit <= tick and count in (10, 14)
        records[lot] = (hit, source, panel)
        pos += 28 * count
    assert pos == len(packet) and active == sum(tick < t[0]+210 for t in records.values())
    return records


def check(scene, root):
    log = root/"chain.log"
    world = root/"world"
    plan = Path(__file__).resolve().parents[2]/"voxel-jolt/src/town_sites.json"
    with serve(log, "serve-chain", scene/"ready.json", scene/"restart.visual.json", world) as (proc, port, epoch), ExitStack() as stack:
        old = stack.enter_context(socket.create_connection(("127.0.0.1",port),timeout=5))
        send(old, type="join", name="Old", codec="packed6")
        assert old.recv(1) == b""
        a, b = [Client(stack,port,name,chain=True) for name in ("One","Two")]
        assert a.welcome["town_crc"] == crc(plan.read_bytes().strip())
        send(b.socket, type="collapse", seq=1)
        for tick in range(0,451,3):
            frame = a.read()
            assert frame == b.read() and frame[0] == tick and a.town == b.town
            records = lots(a.town)
            if tick == 0:
                assert a.town == bytes(7)
            if tick == 252:
                send(a.socket,type="pierce",seq=1,target=0,epoch=epoch)
            if tick == 318:
                send(b.socket,type="pierce",seq=2,target=1,epoch=epoch)
            if tick == 420:
                assert records and a.town[5]
                with ExitStack() as late_stack:
                    late = Client(late_stack,port,"Late",chain=True)
                    assert late.read()[0] == late.welcome["tick"]
                    assert records.items() <= lots(late.town).items()
        wait_log(proc, log, "COMMIT tick=450 ")
        crash(proc)
        saved = a.town
        assert records[108] == (450,109,7) and records[109] == (395,255,255)
    with serve(root/"recover.log", "recover-world", world) as (proc, port, new_epoch), ExitStack() as stack:
        assert epoch != new_epoch
        a, b = [Client(stack,port,name,chain=True) for name in ("One","Two")]
        assert a.welcome["restored_at"] == b.welcome["restored_at"] == 450
        for tick in range(450,781,3):
            frame = a.read()
            assert frame == b.read() and frame[0] == tick and a.town == b.town
            assert records.items() <= lots(a.town).items()
            if tick == 450:
                assert a.town == saved
            if tick == 480:
                assert a.town[7:] != saved[7:]
        assert a.town[5] == 0
    print("CHAIN PASS  late join", late.welcome["tick"], " recovery 450..780  lots", lots(a.town))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixture", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as work:
        check(args.fixture.resolve(),Path(work))
