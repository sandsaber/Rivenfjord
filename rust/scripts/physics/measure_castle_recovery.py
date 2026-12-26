"""Measure castle recovery with snapshots from one real-time interactive session."""
import argparse
import csv
import subprocess
import time
from contextlib import ExitStack
import json
from pathlib import Path
import shutil
import tempfile

from check_flood import Client
from check_live import SERVER
from check_rooms import wall
from check_world import crash, send, serve, wait_log


TICKS = (600, 750, 3600, 10800, 18000, 23250, 23400)


def capture(scene, root):
    root.mkdir()
    live = root / "live"
    log = root / "capture.log"
    with serve(log, "play-rooms", scene / "ready.json", scene / "restart.visual.json",
               live) as (proc, port, epoch), ExitStack() as stack:
        first, second = [Client(stack, port, name, rooms=True) for name in ("One", "Two")]
        assert first.welcome["end_tick"] == TICKS[-1]
        send(second.socket, type="collapse", seq=1)
        for tick in range(0, TICKS[-1] + 1, 3):
            frame = first.read()
            assert frame == second.read() and frame[0] == tick and first.town == second.town
            if tick == 102:
                first.split(1, 92)
            if tick == 252:
                send(second.socket, type="pierce", seq=2, target=0, epoch=epoch)
            if tick == 357:
                for seq, (index, due) in enumerate(((2, 450), (1, 504), (0, 564), (3, 582)), 2):
                    wall(first, seq, index, at=due)
            if tick == 438:
                first.split(6, 128)
            if tick == 23100:
                send(second.socket, type="pierce", seq=3, target=1, epoch=epoch)
            if tick in TICKS:
                wait_log(proc, log, f"COMMIT tick={tick} ")
                copy = root / str(tick)
                copy.mkdir()
                for name in ("a.rvj", "b.rvj", "a.static.rvj", "b.static.rvj"):
                    shutil.copyfile(live / name, copy / name)
                early, late = (record for record, _ in slots(copy))
                assert late["tick"] == tick
                assert len(late["district"]["commands"]) == (8 if tick > 23100 else 7)
                (copy / "frame.json").write_text(json.dumps([tick, frame[1]]))
                print("CAPTURE", early["tick"], tick, frame[1], flush=True)
        crash(proc)

def slots(world):
    return sorted(((json.loads(path.read_bytes()[12:]), path)
                   for path in world.glob("?.rvj")), key=lambda item: item[0]["tick"])


def fields(text, event):
    return [dict(pair.split("=", 1) for pair in line.split()[1:])
            for line in text.splitlines() if line.startswith(event + " ")]


def probe(world, mode, start, tick):
    result = subprocess.run([SERVER, "probe-replay", world, mode], text=True,
                            capture_output=True, timeout=90)
    rows = fields(result.stdout, "PROBE")
    if len(rows) != 1:
        raise RuntimeError(result.stderr)
    row = rows[0]
    assert (int(row["from"]), int(row["tick"])) == (start, tick)
    if result.returncode:
        # A failed load, invalid command or missing executable is not evidence
        # of a mismatch between the trial solver and the durable target.
        if (mode != "cold" or row["matched"] != "false"
                or "replayed Jolt checkpoint diverged" not in result.stderr):
            raise RuntimeError(result.stderr)
    else:
        assert row["matched"] == "true"
    return row


def recovery(world, log, start, tick):
    # A single returning peer gets a keyframe while the clock waits for its
    # partner. Stop the process before the one-second grace period expires.
    expected = json.loads((world / "frame.json").read_text())
    before = time.perf_counter_ns()
    with serve(log, "recover-world", world, ready_timeout=90) as (_, port, _), ExitStack() as stack:
        client = Client(stack, port, "Returning", rooms=True)
        frame = client.read()
        elapsed = (time.perf_counter_ns() - before) // 1000
        assert list(frame[:2]) == expected and frame[0] == client.welcome["restored_at"] == tick
    text = log.read_text()
    assert "INVALID slot" not in text and "COMMIT tick=" not in text
    verified = fields(text, "VERIFIED")
    replays = fields(text, "REPLAY")
    for group in (verified, replays):
        assert sorted(int(row["tick"]) for row in group) == [start, tick]
    assert [int(v["from"]) for v in verified] == [0, start]
    restore, = fields(text, "RESTORE")
    assert int(restore["tick"]) == tick
    return {
        "read_us": sum(int(row["read_us"]) for row in verified),
        "setup_us": sum(int(row["setup_us"]) for row in verified),
        "step_us": sum(int(row["step_us"]) for row in replays),
        "verify_us": sum(int(row["verify_us"]) for row in replays),
        "load_us": round(float(restore["load_ms"]) * 1000),
        "first_frame_us": elapsed,
    }


def sample(world, log, trial):
    (early, _), (late, _) = slots(world)
    start, tick = early["tick"], late["tick"]
    row = dict(tick=tick, trial=trial, previous=start,
               awake=sum(not b["sleeping"] for b in early["bodies"]),
               contacts=len(early["impacts"]["touching"]),
               commands=len(late["district"]["commands"]))
    # Never point the writable live server at the reference files.
    with tempfile.TemporaryDirectory() as copy:
        local = Path(copy) / "world"
        local.mkdir()
        for name in ("a.rvj", "b.rvj", "a.static.rvj", "b.static.rvj", "frame.json"):
            shutil.copyfile(world / name, local / name)
        row.update(recovery(local, log, start, tick))
    for mode in ("cold", "shared"):
        result = probe(world, mode, start, tick)
        row[mode + "_us"] = int(result["total_us"])
        row[mode + "_match"] = int(result["matched"] == "true")
    return row


def distant_pair(root, dest):
    # Cross a later pane strike from the three-minute save. Use the original
    # slot bytes, including both independent static files.
    dest.mkdir()
    for name, tick in zip(("a", "b"), (10800, TICKS[-1])):
        world = root / str(tick)
        data, path = slots(world)[-1]
        assert data["tick"] == tick
        for suffix in (".rvj", ".static.rvj"):
            shutil.copyfile(path.with_suffix(suffix), dest / (name + suffix))
    shutil.copyfile(root / str(TICKS[-1]) / "frame.json", dest / "frame.json")


def measure(root, output, repeats):
    with tempfile.TemporaryDirectory() as work, output.open("x", newline="") as out:
        work = Path(work)
        distant_pair(root, work / "gap")
        cases = [root / str(tick) for tick in TICKS] + [work / "gap"]
        writer = None
        for trial in range(1, repeats + 1):
            for world in cases:
                row = sample(world, work / f"{world.name}-{trial}.log", trial)
                if writer is None:
                    writer = csv.DictWriter(out, fieldnames=row, lineterminator="\n")
                    writer.writeheader()
                writer.writerow(row)
                out.flush()
                print(row["previous"], row["tick"], row["first_frame_us"], row["cold_match"],
                      row["shared_match"], flush=True)
            cases.reverse()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path, help="Local snapshots and logs")
    parser.add_argument("output", type=Path, help="New CSV file")
    parser.add_argument("--capture", type=Path, help="Extracted castle fixture for a new session")
    parser.add_argument("--repeats", type=int, default=3)
    args = parser.parse_args()
    if args.repeats < 1 or not __debug__:
        parser.error("Use positive repetitions and run with assertions enabled")
    root = args.directory.resolve()
    if args.capture:
        capture(args.capture.resolve(), root)
    measure(root, args.output, args.repeats)
