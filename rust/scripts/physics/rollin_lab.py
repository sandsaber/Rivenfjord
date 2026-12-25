"""Compare unmodified game defaults on two separately built revisions."""
import argparse
import os
from pathlib import Path
import shutil
import tempfile

import gallery
from mine_updates import BLOCKED, EDITS, MASKS, ROUTES
import rockfall
from rockfall_report import require

PACKAGE = "org.rivenfjord.rollin"
OPTIONS = ["--rollin"]
TRIALS = {"tower": 300, "mine": 480}
TOOLS = Path(__file__).resolve().parents[2]/"demo/tools"


def install(demo):
    for name in ("rollin_lab.gd", "rollin_lab.tscn", "support_lab.gd", "mine_updates.gd"):
        shutil.copyfile(TOOLS/name, demo/"tools"/name)
    rockfall.configure_scene(demo, "res://tools/rollin_lab.tscn")


def validate(data):
    require(not data["failed"], "replay failed")
    if data["trial"] == "tower":
        runs = [data["stages"]] if data["film"] else data["runs"]
        require(len(runs) == (1 if data["film"] else 6), "missing tower run")
        for run in runs:
            require(len(run) == 17 and any(r["fragments"] for r in run), "missing disconnection")
            require(all(r["ns"] > 0 and len(r["digest"]) == 64 for r in run), "missing support")
            if not data["film"]:
                require(all(len(r["mesh"]) == 64 for r in run), "missing surface")
        return data["samples"], data["initial"], sum(r["ns"] for r in runs[-1])
    require(data["trial"] == "mine" and len(data["live"]) == 480
            and len(data["frames"]) == 240, "missing mine replay")
    for t, row in enumerate(data["live"], 1):
        require(len(row) in (6, 14) and row[:2] == [t, sum(v for i, v in EDITS.items() if i <= t)],
                "invalid events")
        for index, release in ((2, 300), (4, 422)):
            height = max(0, 3200-9810*max(0, t-release)**2//1800)
            require(row[index:index+2] == [release if t >= release else 0, height], "roof trajectory")
    for t, row in enumerate(data["frames"], 1):
        mask = MASKS.get(2*t, 0)
        require(row[:4] == [2*t, EDITS.get(2*t, 0), mask, bin(mask).count("1")], "page mask")
    require([p[:4] for p in data["probes"]] ==
            [[t, z, t not in BLOCKED, t not in BLOCKED] for t, z in ROUTES.items()], "clearance")
    if data["film"]:
        require([a[0] for a in data["audit"]] == sorted(set(EDITS) | {312, 328, 434, 450, 480}),
                "missing audit")
    else:
        require(len(data["samples"]) == 7 and all(len(r) == 2 and min(r) > 0 for r in data["samples"]),
                "missing tick samples")
    return len(data["live"][0]), len(data["probes"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--godot", default=os.environ.get("GODOT", "godot"))
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--device")
    group.add_argument("--export", action="store_true")
    parser.add_argument("--baseline", type=Path, help="Archived demo with both binaries in bin/")
    parser.add_argument("--listen-port", type=int, default=42910)
    parser.add_argument("--trial", choices=TRIALS)
    parser.add_argument("--film", action="store_true")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as work:
        if args.baseline:
            require(not args.device, "choose the build at export time")
            require((args.baseline/"tools").is_dir() and (args.baseline/"project.godot").is_file(),
                    "baseline must point to an archived demo")
            library = "libvoxel_gdext.so" if args.export else "libvoxel_gdext.dylib"
            require((args.baseline/"bin"/library).is_file(), "missing baseline library")
            rockfall.ROOT = Path(work)
            shutil.copytree(args.baseline, Path(work)/"demo", ignore=shutil.ignore_patterns(
                ".godot", "*.uid", "*.import", "*.so"))
            if args.export:
                dest = Path(work)/"target/aarch64-linux-android/release"
                dest.mkdir(parents=True)
                shutil.copyfile(args.baseline/"bin/libvoxel_gdext.so", dest/"libvoxel_gdext.so")
        if args.export:
            require(not args.output.exists(), "choose a fresh APK path")
            rockfall.export(args.godot, args.output, install, PACKAGE, "Rivenfjord C6", OPTIONS)
            return
        for trial in [args.trial] if args.trial else TRIALS:
            gallery.run(args, trial, tuple(TRIALS), TRIALS[trial], install, PACKAGE, OPTIONS,
                        validate, rendered=True, timeout=360, quit_after=9000)


if __name__ == "__main__":
    main()
