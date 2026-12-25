"""Validate C6 across builds, devices and both measurement orders."""
import argparse
import csv
import json
from pathlib import Path
from statistics import median

from mine_report import DEVICES
from rockfall_report import require
from rollin_lab import validate

BUILDS = ("old", "new")
PASSES = ("Timing", "Repeat")


def trace(root, build, device, suffix, trial):
    data = json.loads((root/build/(device+suffix)/trial/"trace.json").read_text())
    require(data["trial"] == trial and data["film"] == (not suffix), "mixed passes")
    require(data["platform"] == ("macOS" if device == "Mac" else "Android"), "wrong platform")
    validate(data)
    return data


def tower_key(run):
    return [[row[k] for k in ("tick", "wall", "digest", "fragments", "changed", "vertices", "mesh")]
            for row in run]


def check_film(stages, run):
    fragments = []
    require(len(run) == len(stages), "missing live stroke")
    for row, live in zip(run, stages):
        fragments.extend(row["fragments"])
        require(all(row[k] == live[k] for k in ("tick", "wall", "digest"))
                and fragments == live["fragments"], "different actor or fragment ownership")


def collect(root):
    rows = []
    reference = {}
    for device in DEVICES:
        for build in BUILDS:
            for suffix in (*PASSES, ""):
                tower = trace(root, build, device, suffix, "tower")
                mine = trace(root, build, device, suffix, "mine")
                require(all(len(r) == (14 if build == "old" else 6) for r in mine["live"]),
                        "incorrect gameplay path")
                state = ([r[:6] for r in mine["live"]], mine["final_state"])
                require(reference.setdefault("state", state) == state, "mine events or save diverged")
                if not suffix:
                    audit = mine["audit"]
                    require(all(len(a) == len(b) == 64 for _, a, b in audit), "empty digest")
                    require(reference.setdefault("audit", audit) == audit, "mesh, collision or save diverged")
                    check_film(tower["stages"], reference["run"])
                    continue
                reference.setdefault("run", tower["runs"][0])
                for i, (run, times) in enumerate(zip(tower["runs"], mine["samples"][1:])):
                    require(tower_key(reference["run"]) == tower_key(run), "tower diverged")
                    cold = [j for j, r in enumerate(run) if r["cold"]]
                    require(cold == ([1] if build == "new" else []), "wrong index activation")
                    require(not any(r["fallback"] for r in run), "unexpected fallback on Raven")
                    rows.append([device, build, suffix, i+1, sum(r["ns"] for r in run),
                                 sum(r["rebuild_us"] for r in run), *times])
    return rows


def summary(rows, device, build):
    runs = [r for r in rows if r[:2] == [device, build]]
    require(len(runs) == 12, "incomplete comparison")
    return (median(r[4] for r in runs)/1e6, median(r[5] for r in runs)/1000,
            median(r[6]+r[7] for r in runs)/1000)


def compare_images(root):
    from PIL import Image, ImageChops, ImageStat

    for device in DEVICES:
        for scene, count in (("tower", 150), ("mine", 240)):
            errors = []
            for i in range(count):
                key = Path(device)/scene/f"{i:04d}.jpg"
                with Image.open(root/"old"/key) as left, Image.open(root/"new"/key) as right:
                    diff = ImageChops.difference(left, right)
                    errors.append(sum(ImageStat.Stat(diff).mean)/3)
            print(device, scene, "identical decoded frames", errors.count(0),
                  "mean absolute RGB error", sum(errors)/count, "worst frame mean", max(errors))


def movie(root, rows):
    from PIL import Image, ImageDraw
    from mine_movie import NAMES
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    for scene, length, metric, desc in [
        ("tower", 150, 0, "Anchor checks and fragment extraction  /  17 edits"),
        ("mine", 240, 2, "Mine simulation  /  480 ticks")]:
        values = {d: [summary(rows, d, b)[metric] for b in BUILDS] for d in DEVICES}
        for i in range(length):
            tick = i*2 + 2*int(scene == "mine")
            card = Image.new("RGB", (1920, 1080), BACKGROUND)
            pen = ImageDraw.Draw(card)
            label(pen, (40, 35), "RIVENFJORD    /    C6     +     ENGINE DEFAULTS", 22, TEAL, True)
            label(pen, (38, 89), desc, 40, WHITE, True)
            label(pen, (1880, 84), f"TICK   {tick:03} / {2*length}", 24, GREY, True, "rm")
            pen.line((40, 130, 1880, 130), fill="#27424c", width=4)
            pen.line((40, 130, 40+1840*(i+1)/length, 130), fill=TEAL, width=4)
            for col, device in enumerate(DEVICES):
                x = 40+620*col
                label(pen, (x, 165), NAMES[device], 30, WHITE, True)
                before, after = values[device]
                for build, y, name, tint in [("old", 195, "BEFORE", GOLD), ("new", 550, "AFTER", TEAL)]:
                    with Image.open(root/build/device/scene/f"{i:04d}.jpg") as frame:
                        require(frame.size == (1280, 720), "wrong viewport")
                        card.paste(frame.resize((600, 338), Image.Resampling.LANCZOS), (x, y))
                    pen.rectangle((x, y, x+108, y+34), fill=BACKGROUND)
                    label(pen, (x+10, y+17), name, 19, tint, True)
                label(pen, (x, 942), f"{before:.2f} ms", 32, GOLD, True)
                label(pen, (x+192, 942), f"{after:.2f} ms", 32, TEAL, True)
                label(pen, (x+590, 942), f"{before/after:.2f}×", 37, WHITE, True, "rm")
            label(pen, (40, 1026), "Median CPU time per sequence   /   12 runs per build   /   Separate recording pass", 25, GREY)
            yield card, 1
    card = Image.new("RGB", (1920, 1080), BACKGROUND)
    pen = ImageDraw.Draw(card)
    label(pen, (72, 90), "RIVENFJORD    /    C6     +     WIDER COST", 25, TEAL, True)
    label(pen, (70, 185), "How much time did the whole tower update take?", 54, WHITE, True)
    label(pen, (72, 270), "17 edits including support, fragment extraction and CPU mesh rebuilds", 31, GREY)
    for x, name in zip((72, 650, 1040, 1450), ("Device", "Before", "After", "Change")):
        label(pen, (x, 397), name, 32, TEAL, True)
    for i, device in enumerate(DEVICES):
        before, after = [summary(rows, device, build)[1] for build in BUILDS]
        y = 505+i*116
        label(pen, (72, y), NAMES[device], 38, WHITE, True)
        label(pen, (650, y), f"{before:.2f} ms", 38, GOLD, True)
        label(pen, (1040, y), f"{after:.2f} ms", 38, TEAL, True)
        label(pen, (1450, y), f"{100*(after/before-1):+.1f}%", 38, WHITE, True)
    label(pen, (72, 886), "Matched tower geometry, fragment ownership and mine checkpoints on all three devices.", 30, WHITE)
    label(pen, (72, 966), "Lower times are better. Timings exclude rendering and video capture.", 28, GREY)
    yield card, 75


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    rows = collect(args.root)
    args.save.mkdir(exist_ok=True, parents=True)
    with (args.save/"measurements.csv").open("w", newline="") as out:
        writer = csv.writer(out, lineterminator="\n")
        writer.writerow(["device", "build", "pass", "run", "support_ns", "edit_rebuild_us",
                         "ordinary_ticks_us", "brush_ticks_us"])
        writer.writerows(rows)
    for device in DEVICES:
        for build in BUILDS:
            print(device, build, summary(rows, device, build))
    if args.movie:
        from nav_movie import encode
        compare_images(args.root)
        args.movie.parent.mkdir(exist_ok=True, parents=True)
        encode(args.movie, movie(args.root, rows), fps=15)


if __name__ == "__main__":
    main()
