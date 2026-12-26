"""Kill a late-session castle authority while two Godot clients stay connected."""
import argparse
from contextlib import ExitStack
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import time

from check_world import crash, mismatch, serve, wait_log
from measure_castle_recovery import fields, slots


ROOT = Path(__file__).resolve().parents[2]
START, END = 23250, 23400
PEERS = ("First", "Second")


def stop(process):
    if process.poll() is None:
        process.terminate()
        process.wait(timeout=10)


def receipts(log, name, start):
    return [(int(tick), checksum) for tick, checksum in re.findall(
        rf'ACK peer=\d+ name="{name}" tick=(\d+) hash=(\w+)', log.read_text())
        if int(tick) >= start]


def check(scene, snapshots, root, fault="healthy"):
    root.mkdir()
    world = root / "world"
    shutil.copytree(snapshots / str(START), world)
    first, second = root / "before.log", root / "after.log"
    (older, _), (newer, latest) = slots(world)
    assert newer["tick"] == START and older["tick"] < START
    damaged = fault != "healthy"
    start = older["tick"] if damaged else START
    reference = receipts(snapshots / "capture.log", "One", start)
    assert [t for t, _ in reference] == list(range(start + (-start % 3), END + 1, 3))
    with ExitStack() as stack:
        clients = {}
        with serve(first, "recover-world", world) as (proc, port, epoch):
            for name in PEERS:
                log = stack.enter_context((root / f"{name}.log").open("x"))
                clients[name] = subprocess.Popen([
                    "godot", "--headless", "--path", "demo", "--max-fps", "60",
                    "res://tools/castle_client.tscn", "--", "--town=rooms",
                    f"--visual={scene / 'restart.visual.json'}", f"--port={port}", f"--peer={name}"
                ], cwd=ROOT, stdout=log, stderr=subprocess.STDOUT)
                stack.callback(stop, clients[name])
            for name in PEERS:
                wait_log(proc, first, rf'ACK peer=\d+ name="{name}" tick=23265 ', seconds=100)
            crash(proc)
            killed = time.monotonic()
        if damaged:
            # Damage only the disposable copy after the original server exits.
            data = latest.read_bytes()
            latest.write_bytes(mismatch(data) if fault == "revision" else data[:64])
        time.sleep(.85)
        with serve(second, "recover-world", world, port=port) as (replacement, _, fresh):
            listening = time.monotonic() - killed
            assert fresh != epoch
            for name in PEERS:
                wait_log(replacement, second, rf'ACK peer=\d+ name="{name}" tick={start} ', seconds=5)
            resumed = time.monotonic() - killed
            assert resumed < 4, resumed
            for name, client in clients.items():
                assert client.wait(timeout=15) == 0
                log = (root / f"{name}.log").read_text()
                assert "CASTLE LOST" in log and log.count(f"CASTLE RESUMED tick={start}") == 1
                assert "CASTLE REJECT" not in log and "CASTLE FAIL" not in log
                # A fallback between broadcast ticks adds one keyframe.
                received = receipts(second, name, start)
                assert [pair for pair in received if pair[0] % 3 == 0] == reference
            assert receipts(second, PEERS[0], start) == receipts(second, PEERS[1], start)
            assert replacement.wait(timeout=10) == 0
    verified = fields(second.read_text(), "VERIFIED")
    expected = [(0, older["tick"])]
    if not damaged:
        expected.append((older["tick"], START))
    assert [(int(v["from"]), int(v["tick"])) for v in verified] == expected
    assert ("INVALID slot=" in second.read_text()) == damaged
    if fault == "revision":
        assert "inconsistent castle ownership revision" in second.read_text()
    print(f"REJOIN PASS  {fault}  tick={start}  delay=850ms  listen={listening*1000:.0f}ms  "
          f"both_acks={resumed*1000:.0f}ms  frames={len(reference)} per client")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixture", type=Path)
    parser.add_argument("snapshots", type=Path, help="F3 capture directory")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as work:
        for fault in ("healthy", "truncated", "revision"):
            check(args.fixture.resolve(), args.snapshots.resolve(), Path(work) / fault, fault)
