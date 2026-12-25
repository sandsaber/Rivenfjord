"""Audit matched runs and compose the two comparisons from separate captures."""
import argparse
import csv
import json
from pathlib import Path
from statistics import median

from consolidation_lab import GATE_FRAMES, MODES, require, validate
from grouping_report import p95
from mine_report import DEVICES

METRICS = ("tile_build", "tile_intervals", "water_steps")


def measures(pair):
    results = {}
    for reference, frames, (water, _) in pair:
        build, interval = zip(*frames)
        results[reference] = (sum(build), sum(interval), water)
    return list(zip(results[1], results[0]))


def summarize(pairs):
    require(len(pairs) == 12 and all(a > 0 and b > 0 for a, b in pairs), "missing timing pair")
    before, after = zip(*pairs)
    saving = median(100*(a-b)/a for a, b in pairs)
    return [median(before), median(after), round(saving, 2), sum(a > b for a, b in pairs)]


def collect(root):
    tables = {
        "pairs": [["device", "launch", "group", "first", "metric", "reference_us", "default_us"]],
        "summary": [["device", "metric", "reference_median_us", "default_median_us",
                     "paired_saving_pct", "wins"]],
        "frames": [["device", "mode", "gate_p95_us", "cascade_batch_p95_us", "water_sha256"]],
        "faces": [["state", "sha256"]],
    }
    reference = None
    with (Path(__file__).resolve().parents[3]/"research/mine-levels/probes.csv").open() as f:
        baseline = {r["tick"]: r["sha256"] for r in csv.DictReader(f) if r["mode"] == "cascade"}
    for device in DEVICES:
        metrics = {m: [] for m in METRICS}
        intervals = {m: [] for m in MODES}
        cascades = {}
        for film in (False, True):
            for mode in MODES:
                path = root/(device if film else device+"Timing")/mode
                data = json.loads((path/"trace.json").read_text())
                require(data["film"] == film and data["trial"] == mode, "wrong run")
                require(data["platform"] == ("macOS" if device == "Mac" else "Android"), "wrong platform")
                validate(data)
                water = data["cascade"]
                evidence = data["faces"], water["rows"], water["markers"], water["rays"]
                if reference is None:
                    reference = evidence
                    tables["faces"].extend(enumerate(data["faces"]))
                require(evidence == reference and water["markers"] == baseline, "state drift in "+str(path))
                if film:
                    continue
                cascades[mode] = p95([s[3] for s in water["samples"]])
                for i, pair in enumerate(data["groups"]):
                    first = "reference" if pair[0][0] else "default"
                    for key, values in zip(METRICS, measures(pair)):
                        metrics[key].append(values)
                        tables["pairs"].append([device, mode, i, first, key, *values])
                    for old, frames, _ in pair:
                        intervals["reference" if old else "default"].extend(f[1] for f in frames)
        for key in METRICS:
            tables["summary"].append([device, key, *summarize(metrics[key])])
        for mode in MODES:
            tables["frames"].append([device, mode, p95(intervals[mode]), cascades[mode], baseline["600"]])
    return tables


def movie(root, summary):
    from PIL import Image, ImageDraw
    from mine_movie import NAMES
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    values = {(device, metric): row for device, metric, *row in summary[1:]}
    for index in range(GATE_FRAMES+200):
        gate = index < GATE_FRAMES
        tick = 3*index if gate else 3*(index-GATE_FRAMES+1)
        title = "Sea gate    /    Scaled collision tiles" if gate else "Underflow    /    Three independent pools"
        metric = "tile_build" if gate else "water_steps"
        canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
        pen = ImageDraw.Draw(canvas)
        label(pen, (40, 35), "RIVENFJORD    /    STAGE A", 22, TEAL, True)
        label(pen, (38, 87), title, 42, WHITE, True)
        label(pen, (1880, 36), "MATCHED CAPTURES     /     20 FPS PLAYBACK", 21, GREY, True, "rm")
        label(pen, (1880, 87), "12 gate builds" if gate else "600 water steps", 31, WHITE, True, "rm")
        pen.line((40, 127, 1880, 127), fill="#27424c", width=4)
        pen.line((40, 127, 40+1840*tick/(396 if gate else 600), 127), fill=TEAL, width=4)
        for col, device in enumerate(DEVICES):
            x = 40+620*col
            before, after, saving, wins = values[device, metric]
            label(pen, (x, 165), NAMES[device], 30, WHITE, True)
            for y, mode, cost, tint in [(198, "reference", before, GOLD), (552, "default", after, TEAL)]:
                with Image.open(root/device/mode/f"{index:04d}.jpg") as frame:
                    require(frame.size == (1280, 720), "wrong capture dimensions")
                    canvas.paste(frame.resize((600, 338), Image.Resampling.LANCZOS), (x, y))
                pen.rectangle((x, y, x+599, y+34), fill="#112830")
                label(pen, (x+12, y+17), "BEFORE" if mode == "reference" else "STAGE A", 19, tint, True)
                label(pen, (x+588, y+17), f"{cost/1000:.2f} ms", 21, tint, True, "rm")
            label(pen, (x, 934), f"{saving:.1f}% less time" if saving >= 0 else f"{-saving:.1f}% more time",
                  30, TEAL if saving >= 0 else GOLD, True)
            label(pen, (x+596, 934), f"{wins} / 12 wins", 23, GREY, True, "rm")
        note = ("Same triangles at every cut and repair    /    20 cm voxels" if gate else
                "100,800 L including falling water    /    Matching ledgers on all 600 ticks")
        label(pen, (40, 991), note, 28, WHITE, True)
        label(pen, (40, 1037), "Medians from separate runs without capture. Savings use paired times. Playback is synchronized by simulation step.", 23, GREY)
        yield canvas, 1 if gate else 2
        if index in (GATE_FRAMES-1, GATE_FRAMES+199):
            yield canvas, 35


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    tables = collect(args.root)
    args.save.mkdir(exist_ok=True, parents=True)
    for name, records in tables.items():
        with (args.save/(name+".csv")).open("w", newline="") as stream:
            csv.writer(stream, lineterminator="\n").writerows(records)
    if args.movie:
        from nav_movie import encode
        args.movie.parent.mkdir(exist_ok=True, parents=True)
        encode(args.movie, movie(args.root, tables["summary"]))


if __name__ == "__main__":
    main()
