"""Compare sealed slabs, two open shafts and a fresh process with water in flight."""
import argparse
import json
import os
from pathlib import Path
import tempfile

import gallery
from rockfall import configure_scene, export
from rockfall_report import require

PACKAGE = "org.rivenfjord.underflow"
OPTIONS = ["--underflow"]
MODES = ("sealed", "cascade", "interrupt", "resume")
PROBES = (3, 30, 72, 87, 90, 102, 243, 285, 300, 315, 600)
INITIAL = [84_000_000, 0, 16_800_000, 0, 0]


def install(demo):
    configure_scene(demo, "res://tools/levels_lab.tscn")


def ledger(before, row, history):
    t, upper, middle, lower, first, second, out1, out2, in1, in2, _, _ = row
    require(min(row) >= 0 and sum(row[1:6]) == sum(INITIAL), "invalid total")
    require([upper, middle, lower, first, second] == [
        before[0]-out1, before[1]+in1-out2, before[2]+in2,
        before[3]+out1-in1, before[4]+out2-in2], "water crossed a sealed boundary")
    require([in1, in2] == (history[t-31][6:8] if t > 30 else [0, 0]), "wrong landing time")


def validate(data):
    mode = data["trial"]
    sealed = mode == "sealed"
    start = 87 if mode == "resume" else 0
    end = 87 if mode == "interrupt" else 600
    require(not data["failed"] and data["solver"] == "JoltPhysicsDirectSpaceState3D", "invalid run")
    require([r[0] for r in data["rows"]] == list(range(start+1, end+1)), "missing tick")
    require([r[0] for r in data["samples"]] == list(range(start+3, end+1, 3)), "missing batch")
    for t, solver, work, interval, jets in data["samples"]:
        require(0 < solver <= work <= interval and jets >= 0, "bad timers")
        require(bool(jets) == (not sealed and t >= 72), "missing or premature waterfall")
    expected = []
    for t in PROBES:
        if start < t <= end:
            def depth(dent, breach):
                return 0 if t < dent else 500 if sealed or t < breach else -1
            expected.append([t, depth(30, 72), depth(243, 285)])
    require(data["rays"] == expected, "Jolt clearance drift")
    require(set(data["markers"]) == {str(r[0]) for r in expected}
            and all(len(v) == 64 for v in data["markers"].values()), "missing checkpoint")
    if mode == "interrupt":
        require(data["staged"] and data["stop"] == ("SIGKILL" if data["platform"] == "macOS" else "force-stop"),
                "no process stop")
    if not start:
        for i, row in enumerate(data["rows"]):
            t = row[0]
            ledger(data["rows"][i-1][1:6] if i else INITIAL, row, data["rows"])
            require(row[10:] == [6*int(not sealed and t >= at) for at in (72, 285)], "wrong aperture")
            if sealed or t < 72:
                require(row[1:6] == INITIAL, "leak through slab")
            if not sealed:
                require((row[2] > 0) == (t >= 102) and (row[3] > INITIAL[2]) == (t >= 315),
                        "early or missing arrival")
    return [mode, end, *data["rows"][-1][1:6]]


def load(root, film):
    runs = {}
    for mode in MODES[:2] if film else MODES:
        data = json.loads((root/mode/"trace.json").read_text())
        require(data["trial"] == mode and data["film"] == film, "wrong run")
        validate(data)
        runs[mode] = data
    ref = runs["cascade"]
    require(ref["rows"][86][4] > 0 and ref["rows"][299][5] > 0, "no water in flight")
    if not film:
        stop, resume = runs["interrupt"], runs["resume"]
        require(resume["loaded"] == ref["markers"]["87"], "mixed or stale save")
        require(stop["rows"]+resume["rows"] == ref["rows"], "resumed ledger drift")
        require({**stop["markers"], **resume["markers"]} == ref["markers"], "resumed state drift")
    return runs


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--godot", default=os.environ.get("GODOT", "godot"))
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--device")
    group.add_argument("--export", action="store_true")
    parser.add_argument("--listen-port", type=int, default=42910)
    parser.add_argument("--film", action="store_true")
    args = parser.parse_args()
    if args.export:
        require(not args.output.exists(), "choose a fresh APK path")
        export(args.godot, args.output, install, PACKAGE, "Underflow", OPTIONS)
        return
    with tempfile.TemporaryDirectory() as profile:
        for mode in MODES[:2] if args.film else MODES:
            gallery.run(args, mode, MODES, 400, install, PACKAGE, OPTIONS, validate, profile=profile,
                        interrupt=mode == "interrupt", rendered=True, timeout=300, quit_after=9000)
    load(args.output, args.film)


if __name__ == "__main__":
    main()
