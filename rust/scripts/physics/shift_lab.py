"""Interrupt the mine on both sides of publication in a disposable profile."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

import gallery
from rockfall import configure_scene, export
from rockfall_report import require

PACKAGE = "org.rivenfjord.deepshift"
OPTIONS = ["--deep-shift"]
MODES = ("resident", "stream", "torn", "rollback", "committed", "resume")
FILM = ("resident", "stream", "committed", "resume")
START = {"rollback": 369, "resume": 378}
CRASH = ("torn", "committed")
STEPS = 1800
# Last column counts admitted shapes. Each opening admits the capsule first.
ROUTES = (
    (9, 23, 0), (12, 23, 1), (21, 23, 2), (27, 32, 0), (30, 32, 1), (42, 32, 2),
    (117, 48, 2), (120, 48, 2), (150, 48, 2), (180, 48, 0), (216, 40, 0), (240, 40, 2),
    (330, 80, 2), (360, 80, 2), (369, 72, 0), (375, 72, 2), (378, 80, 0), (390, 80, 0),
    (396, 72, 2), (1080, 48, 0), (1170, 32, 2),
)


def check_routes(data, first, end):
    expected = [[t, z, n >= 1, n == 2] for t, z, n in ROUTES if first < t <= end]
    require([r[:4] for r in data["probes"]] == expected and all(r[4] > 0 for r in data["probes"]),
            "wrong pedestrian or cart clearance")
    marks = {str(t) for t in (369, 378, STEPS) if first < t <= end}
    require(set(data["markers"]) == marks and all(len(v) == 64 for v in data["markers"].values()),
            "missing world snapshot")


def install(demo):
    configure_scene(demo, "res://tools/shift_lab.tscn")


def validate(data):
    mode = data["trial"]
    first = START.get(mode, 0)
    end = 378 if mode in CRASH else STEPS
    require(not data["failed"] and data["start"] == first and
            data["solver"] == "JoltPhysicsDirectSpaceState3D", "invalid mine run")
    check_routes(data, first, end)
    rows = data["live"]
    require([r[0] for r in rows] == list(range(first+1, end+1)), "simulation tick gap")
    for r in rows:
        t = r[0]
        require(len(r) == 14 and sum(r[10:]) == 53_760_000 and min(r[10:]) >= 0, "water ledger")
        require(r[2] == (150 if t >= 150 else 0) and r[4] == (360 if t >= 360 else 0),
                "roof released without losing both posts")
        for tick, height in ((150, r[3]), (360, r[5])):
            require(height == max(0, 3200-9810*max(t-tick, 0)**2//1800), "wrong roof position")
        require(t >= 240 or (r[7] == 0 and sum(r[11:]) == 0), "early bypass")
    ticks = [*range(first+3, min(end, 450)+1, 3), *range(459, end+1, 9)]
    require([r[0] for r in data["frames"]] == ticks, "frame gap")
    for t, mask, n, loaded, evicted, rebuilt, work, dt in data["frames"]:
        require(bin(mask).count("1") == n and (n == 16 if mode == "resident" else n in (4, 6))
                and rebuilt >= loaded and evicted >= 0 and dt >= work > 0, "working set drift")
    if mode in CRASH:
        require(data["staged"] and data["stop"] == ("SIGKILL" if data["platform"] == "macOS" else "force-stop")
                and data["offscreen"] == 0xf000 and [r[0] for r in data["saves"]] == [369, 378], "crash boundary")
        previous, current = data["saves"]
        require(all(r[1] > 0 and r[2] > 0 for r in data["saves"]), "empty checkpoint")
        if mode == "torn":
            require(current[1] < previous[1], "expected an incomplete generation")
    if mode in START:
        require(data["recover_us"] > 0, "missing load timer")
    return [mode, first, end, data["loaded"], data["evicted"]]


def load(root, film):
    runs = {}
    for mode in FILM if film else MODES:
        r = json.loads((root/mode/"trace.json").read_text())
        require(r["trial"] == mode and r["film"] == film, "wrong trace")
        validate(r)
        runs[mode] = r
    return runs


def compare(runs):
    ref = runs["resident"]
    for mode, data in runs.items():
        first = START.get(mode, 0)
        end = 378 if mode in CRASH else STEPS
        require(data["live"] == ref["live"][first:end], "state drift in "+mode)
        for t, digest in data["markers"].items():
            require(digest == ref["markers"][t], "checkpoint changed")
        if first:
            require(data["loaded_digest"] == ref["markers"][str(first)], "mixed commit")
    stream = runs["stream"]
    require((stream["loaded"], stream["evicted"], ref["loaded"], ref["evicted"]) == (44, 38, 16, 0),
            "unexpected paging trace")
    require(any((r[1] & (1 << 6)) == 0 for r in stream["frames"] if 180 < r[0] < 1080),
            "first roof never unloaded")
    require(ref["live"][-1][12] > 0 and ref["live"][377][7] > 0 and ref["live"][-1][1] == 520,
            "no downstream flow or missing damage")


def walk(godot, output):
    output.mkdir(parents=True)
    script = Path(__file__).resolve().with_name("shift_walk.gd")
    with tempfile.TemporaryDirectory() as work:
        profile = str(Path(work).resolve())
        demo = Path(profile)/"gallery"
        shutil.copytree(script.parents[2]/"demo", demo, ignore=shutil.ignore_patterns(".godot", "*.uid", "*.import"))
        for phase in ("dig", "restore"):
            log = output/(phase+".log")
            env = dict(os.environ, HOME=profile, XDG_DATA_HOME=profile, RV_SHIFT_PROFILE=profile,
                       RV_SHIFT_PHASE=phase, GODOT=godot)
            with log.open("w") as stream:
                subprocess.run(["bash", "start.sh", "--headless", "--fixed-fps", "60", "--script", str(script)],
                               cwd=demo, stdout=stream, stderr=subprocess.STDOUT,
                               env=env, timeout=120, check=True)
            result = log.read_text()
            require(not any(tag in result for tag in ("ERROR:", "panicked at", "leaked at exit")), "walk failed")
            print(result.splitlines()[-1])


def series(args):
    """Two counterbalanced pairs, then both recovery boundaries with prefetch."""
    root = args.output
    control = 1 if args.activation else 0
    candidate = control+1
    with tempfile.TemporaryDirectory() as profile:
        def run(folder, mode, policy):
            args.output = root/folder
            choices = ("",)*(len(MODES)*policy)+MODES
            n = 126 if mode in CRASH else 300-START.get(mode, 0)//3
            gallery.run(args, mode, choices, n*2, install, PACKAGE, OPTIONS, validate, profile=profile,
                        interrupt=mode in CRASH, quit_after=9000, timeout=360, rendered=True)
            data = json.loads((args.output/mode/"trace.json").read_text())
            require(data["prefetch"] == (policy >= 1) and data["early"] == (policy in (2, 4))
                    and data["split"] == (policy >= 3), "wrong streaming policy")
            return data

        reference = run("sync", "stream", control)
        for folder in (["ahead"] if args.film else ["ahead", "ahead2", "sync2"]):
            trial = run(folder, "stream", candidate if folder.startswith("ahead") else control)
            require(trial["live"] == reference["live"] and trial["markers"] == reference["markers"],
                    "streaming state drift")
        if not args.film:
            if args.activation:
                for name, policy in (("probe_before", 3), ("probe_after", 4)):
                    probe = run(name, "stream", policy)
                    require(probe["live"] == reference["live"], "diagnostic drift")
            recovery = {mode: run("recovery", mode, 0 if mode == "resident" else candidate)
                        for mode in MODES if mode != "stream"}
            compare(dict(recovery, stream=reference))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--godot", default=os.environ.get("GODOT", "godot"))
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--device")
    group.add_argument("--walk", action="store_true")
    group.add_argument("--export", action="store_true")
    parser.add_argument("--listen-port", type=int, default=42910)
    parser.add_argument("--film", action="store_true")
    experiment = parser.add_mutually_exclusive_group()
    experiment.add_argument("--prefetch", action="store_true")
    experiment.add_argument("--activation", action="store_true")
    args = parser.parse_args()
    if args.walk:
        walk(args.godot, args.output)
        return
    if args.export:
        if args.output.exists():
            parser.error("Choose a fresh APK path")
        export(args.godot, args.output, install, PACKAGE, "Deep Shift", OPTIONS)
        return
    if args.prefetch or args.activation:
        series(args)
        return
    with tempfile.TemporaryDirectory() as profile:
        for mode in FILM if args.film else MODES:
            frames = 126 if mode in CRASH else 300-START.get(mode, 0)//3
            gallery.run(args, mode, MODES, frames*2, install, PACKAGE, OPTIONS, validate, profile=profile,
                        interrupt=mode in CRASH, quit_after=9000, timeout=360, rendered=True)
    compare(load(args.output, args.film))


if __name__ == "__main__":
    main()
