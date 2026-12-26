"""Kill a live castle server and verify replay, fallback and fresh edits."""
import argparse
from contextlib import contextmanager
import json
from pathlib import Path
import re
import signal
import socket
import struct
import subprocess
import tempfile
import time

from check_edits import owner
from check_live import RECORD, SERVER, crc, decode


def wait_log(process, path, pattern, seconds=15):
    until = time.monotonic() + seconds
    while time.monotonic() < until:
        match = re.search(pattern, path.read_text())
        if match:
            return match
        if process.poll() is not None:
            raise RuntimeError(path.read_text()[-800:])
        time.sleep(.005)
    raise TimeoutError(pattern)


@contextmanager
def serve(path, *args, port=0, executable=SERVER, ready_timeout=15):
    with path.open("x") as log, subprocess.Popen([executable, *args, str(port)], cwd=path.parent,
            stdout=log, stderr=subprocess.STDOUT) as proc:
        try:
            ready = wait_log(proc, path, r"LISTENING port=(\d+) epoch=(\d+)", ready_timeout)
            yield proc, int(ready[1]), int(ready[2])
        finally:
            if proc.poll() is None:
                proc.terminate()
                proc.wait(timeout=10)


def crash(proc):
    proc.kill()
    assert proc.wait(timeout=5) == -signal.SIGKILL


def boundary(before, after):
    def audit(log):
        row = next(s for s in log.splitlines() if s.startswith("WORLD ") and " tick=300 " in s)
        return dict(pair.split("=") for pair in row.split()[1:])
    a, b = audit(before), audit(after)
    assert a.pop("pid") != b.pop("pid")
    assert a == b, (a, b)
    assert a["revision"] == "2" and a["bodies"] == "27" and int(a["strikes"]) > 0
    return a


def send(client, **request):
    client.sendall(json.dumps(request).encode()+b"\n")


def snapshot(stream, epoch, last=None):
    line = stream.readline()
    while line:
        msg = json.loads(line)
        if msg["type"] == "packed":
            break
        assert msg["type"] == "lobby"
        line = stream.readline()
    assert line and msg["epoch"] == epoch
    if msg["base"] == -1:
        table = msg["owners"]
        raw = line[line.index(b'"owners":')+9:line.rindex(b"]")+1]
        prefix = struct.pack("<II", msg["revision"], crc(raw))
    else:
        table, prefix = last[2:]
    state = decode(line, msg, last, len(table), prefix)
    return msg, (msg["tick"], state, table, prefix)


def connect_pair(port, epoch, prior_epoch=None):
    with socket.create_connection(("127.0.0.1", port), timeout=5) as first, \
            socket.create_connection(("127.0.0.1", port), timeout=5) as second, \
            first.makefile("rb") as stream, second.makefile("rb") as other:
        for i, client in enumerate((first, second)):
            send(client, type="join", name=f"Test{i}", codec="packed2")
        a, b = json.loads(stream.readline()), json.loads(other.readline())
        assert a["world"] == b["world"] and a["epoch"] == b["epoch"] == epoch
        if prior_epoch is None:
            assert a["restored_at"] == 0
            send(second, type="collapse", seq=1)
        else:
            assert a["restored_at"] == a["tick"] == b["tick"] == 300
        last = mirror = None
        for tick in range(300 if prior_epoch else 0, 781, 3):
            msg, last = snapshot(stream, epoch, last)
            twin, mirror = snapshot(other, epoch, mirror)
            assert msg["damage"] == twin["damage"] and msg["hash"] == twin["hash"]
            assert last == mirror and msg["tick"] == tick
            for client in (first, second):
                send(client, type="ack", tick=tick, hash=msg["hash"])
            if tick in (60, 216, 330):
                member = {60: 128, 216: 92, 330: 102}[tick]
                send(first, type="split", epoch=epoch, seq=tick, **owner(last[2], member)["key"], member=member)
            if tick == 300:
                seam = last
                spire = owner(last[2], 102)
                spire_slot = last[2].index(spire)
                height = struct.unpack_from("<f", last[1], spire_slot * RECORD.size + 5)[0]
                if prior_epoch:
                    # An old process may have used exactly the same host key.
                    send(first, type="split", epoch=prior_epoch, seq=9999, **owner(last[2], 102)["key"], member=102)
                    send(first, type="split", epoch=epoch, seq=302, id=91, generation=1, member=92)
            if not prior_epoch and tick == 312:
                return seam
            if prior_epoch and tick == 327:
                assert msg["revision"] == 2
                assert struct.unpack_from("<f", last[1], spire_slot * RECORD.size + 5)[0] < height
            if tick == 780:
                assert msg["revision"] == 3 and len(last[2]) == 28 and last[1] != seam[1]
                return seam


def test(scene, out):
    world = out/"world"
    first, second = out/"first.log", out/"second.log"
    with serve(first, "serve-world", scene/"ready.json", scene/"restart.visual.json", world) as (proc, port, epoch):
        before = connect_pair(port, epoch)
        crash(proc)

    # Keep both published files. A stray staging file must never win.
    slots = [world/"a.rvj", world/"b.rvj"]
    generations = sorted((json.loads(p.read_bytes()[12:])["tick"], p) for p in slots)
    (previous, old), (tick, current) = generations
    assert 216 < previous < tick == 300
    (world/".unfinished").write_bytes(b"unfinished")
    saved = current.read_bytes()
    for bad in (saved[:100], mismatch(saved)):
        current.write_bytes(bad)
        inspected = subprocess.run([SERVER, "inspect-world", world], capture_output=True, check=True, text=True)
        assert f"RESTORE tick={previous} " in inspected.stdout and "INVALID slot=" in inspected.stderr
    older = old.read_bytes()
    old.write_bytes(b"damaged")
    assert subprocess.run([SERVER, "inspect-world", world], capture_output=True).returncode != 0
    current.write_bytes(saved)
    old.write_bytes(older)

    with serve(second, "recover-world", world, port=port) as (proc, _, new_epoch):
        assert new_epoch != epoch
        restored = connect_pair(port, new_epoch, epoch)
        assert proc.wait(timeout=8) == 0
    assert before == restored
    assert "tick=300 commands=2" in second.read_text()
    log = second.read_text()
    assert log.count("REJECT peer=") == 2 and log.count("SPLIT peer=") == 1
    print("WORLD REPLAY PASS", boundary(first.read_text(), log))
    final = subprocess.check_output([SERVER, "inspect-world", world], text=True)
    assert "tick=780 revision=3 bodies=28" in final
    print(final.strip())


def mismatch(saved):
    # Recompute the file checksum after crossing two ownership revisions.
    data = json.loads(saved[12:])
    data["district"]["revision"] -= 1
    body = json.dumps(data, separators=(",", ":")).encode()
    return saved[:8] + struct.pack("<I", crc(body)) + body


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scene", type=Path)
    scene = parser.parse_args().scene.resolve()
    with tempfile.TemporaryDirectory() as tmp:
        test(scene, Path(tmp))
