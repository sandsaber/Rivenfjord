"""Interrupt a moving impact checkpoint and resume in a fresh Godot process."""
import argparse
import json
import math
import os
from pathlib import Path
import tempfile

import gallery
import rockfall
from rockfall_report import require

PACKAGE = "org.rivenfjord.probe94"
OPTIONS = ["--deferred-audit"]
FRAMES = {"ordered": 204, "reverse": 204, "interrupt": 72, "resume": 144}
TRIALS = tuple(FRAMES)


def install(demo):
    rockfall.configure_scene(demo, "res://tools/deferred.tscn")


def ledger(row):
    require(row["counts"] == [3840, 3840] and all(abs(m-13125) < .02 for m in row["kg"])
            and len(row["kg"]) == 2, "material changed")
    parts = row["parts"]
    require(len(parts) == len({tuple(pair) for pair in parts}) and
            all(name in ("A", "B") and len(digest) == 64 for name, digest in parts), "duplicate fragment")
    return parts


def validate(data):
    mode = data["trial"]
    require(data["solver"] == "JoltPhysicsDirectSpaceState3D" and not data["errors"]
            and len(data["step_us"]) == FRAMES[mode], "invalid run")
    order = {"ordered": [1, 2], "resume": [2]}.get(mode, [2, 1])
    require([r[1] for r in data["ready"]] == order and
            all(a[0] < b[0] for a, b in zip(data["ready"], data["ready"][1:])), "wrong worker order")
    expected = {"interrupt": [[48, 1]], "resume": [[82, 2]]}.get(mode, [[48, 1], [82, 2]])
    require([r[:2] for r in data["receipts"]] == expected and
            [[s["tick"], s["cursor"]] for s in data["splits"]] == expected, "missing or repeated cut")
    for split, hit in zip(data["splits"], data["receipts"]):
        ledger(split["ledger"])
        require(split["pending"] == 2-hit[1] and hit[5] is True and abs(hit[6]) > .6, "wrong local cut")
    ledger(data["final"])
    require(data["splits"][-1]["ledger"] == data["final"], "late change")
    if mode == "interrupt":
        require(data["staged"] and data["stop"] == ("SIGKILL" if data["platform"] == "macOS" else "force-stop"),
                "no process stop")
    else:
        require(data["replay"] == data["final"], "completed command replayed")
    if mode == "resume":
        require(data["restore_us"] > 0, "missing recovery")
    else:
        require(data["saved"] == data["splits"][0]["ledger"] and data["save_us"] > 0, "invalid checkpoint")
    if mode == "reverse" and not data["film"]:
        require(len(data["costs"]) == 120 and all(0 < a+b <= c for a, b, c in data["costs"]), "bad timing")
    return expected


def compare(runs):
    for mode, data in runs.items():
        require(mode == data["trial"], "mislabelled run")
        validate(data)
    normal, reverse, killed, resume = (runs[name] for name in TRIALS)
    require(killed["saved"] == resume["reloaded"] == normal["saved"] == reverse["saved"], "wrong generation")
    require(normal["final"] == reverse["final"] == resume["final"], "different fragments")
    saved, final = normal["saved"]["parts"], normal["final"]["parts"]
    require([name for name, _ in saved].count("B") == 1 and len(saved) == 6 and len(final) == 9
            and [part for part in saved if part[0] == "A"] == [part for part in final if part[0] == "A"]
            and not any(part in final for part in saved if part[0] == "B"), "unexpected ownership transfer")
    for hit, other, recovered in zip(normal["receipts"], reverse["receipts"],
                                     killed["receipts"]+resume["receipts"]):
        require(math.dist(normal["points"][hit[1]-1], hit[2:5]) > .8, "stationary hit")
        require(math.dist(hit[2:5], other[2:5]) < .01 and math.dist(hit[2:5], recovered[2:5]) < .05,
                "position mismatch")
    return normal["final"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--godot", default=os.environ.get("GODOT", "godot"))
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--device")
    group.add_argument("--export", action="store_true")
    parser.add_argument("--film", action="store_true")
    args = parser.parse_args()
    if args.export:
        if args.output.exists():
            parser.error("Choose a fresh APK path")
        rockfall.export(args.godot, args.output, install, PACKAGE, "Rivenfjord 9.4", OPTIONS)
        return
    with tempfile.TemporaryDirectory() as profile:
        for mode, frames in FRAMES.items():
            gallery.run(args, mode, TRIALS, frames, install, PACKAGE, OPTIONS, validate,
                        profile=profile, interrupt=mode == "interrupt", quit_after=6000)
    compare({name: json.loads((args.output/name/"trace.json").read_text()) for name in TRIALS})


if __name__ == "__main__":
    main()
