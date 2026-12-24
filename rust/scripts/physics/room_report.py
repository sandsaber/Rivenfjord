"""Pair solver timings and verify the two captured Jolt trajectories."""
import argparse
import csv
import json
from pathlib import Path
from statistics import median

from mine_report import DEVICES
from rockfall_report import require
from room_lab import MODES, SOLVERS, STEPS, validate

CASES = ("cold", "front", "east", "back", "west", "ground", "notch", "restore")
WINDOWS = {"cold": [0], "three": [1, 2, 3], "release": [4], "four": [1, 2, 3, 4],
           "ground": [5], "notch": [6], "restore": [7]}


def summarize(groups):
    require(len(groups) == 12, "need twelve groups")
    for case, steps in WINDOWS.items():
        for solver, name in enumerate(SOLVERS):
            times = [[sum(group[i][step][0] for step in steps) for i in (0, solver)] for group in groups]
            wall = [sum(group[solver][step][1] for step in steps) for group in groups]
            yield [case, name, median(t for _, t in times), median(wall),
                   round(median(100*(1-t/f) for f, t in times), 2), sum(t < f for f, t in times)]


def pixel_error(first, second):
    if first == second:
        return 0.
    from io import BytesIO
    from PIL import Image, ImageChops, ImageStat
    with Image.open(BytesIO(first)) as a, Image.open(BytesIO(second)) as b:
        require(a.size == b.size == (1280, 720), "wrong capture resolution")
        return round(sum(ImageStat.Stat(ImageChops.difference(a, b)).mean)/3, 6)


def collect(root):
    tables = {"timings": [["device", "launch", "group", "solver", "step", "support_ns",
                           "rebuild_us", "affected", "checks", "label_bytes", "kept", "released"]],
              "summary": [["device", "case", "solver", "support_ns", "rebuild_us",
                           "paired_saving_pct_vs_full", "wins_vs_full"]],
              "bake": [["device", "launch", "bake_us", "load_us", "template_bytes", "intact_delta_bytes"]],
              "motion": [["device", "tick", "full_drop_mm", "tree_drop_mm", "same_jpeg", "mean_abs_rgb"]]}
    films, stats = {}, {}
    for device in DEVICES:
        groups = []
        films[device] = {}
        for mode in MODES:
            for film in (False, True):
                folder = root/(device if film else device+"Timing")/mode
                data = json.loads((folder/"trace.json").read_text())
                validate(data)
                require(data["trial"] == mode and data["film"] == film
                        and data["platform"] == ("macOS" if device == "Mac" else "Android"), "wrong recording")
                if film:
                    films[device][mode] = data
                    continue
                tables["bake"].append([device, mode, data["bake_us"], data["load_us"],
                                       data["bytes"], data["instance_bytes"]])
                groups.extend(data["groups"])
                for index, group in enumerate(data["groups"]):
                    for solver, rows in zip(SOLVERS, group):
                        for case, row in zip(CASES, rows):
                            tables["timings"].append([device, mode, index, solver, case, *row])
        stats[device] = {}
        for row in summarize(groups):
            tables["summary"].append([device, *row])
            stats[device][tuple(row[:2])] = row[2:]
        same = 0
        for i in range(STEPS//3):
            a, b = [films[device][m]["drop"][i] for m in MODES]
            require(abs(a-b) <= 1, "room motion diverged")
            first, second = [(root/device/m/f"{i:04d}.jpg").read_bytes() for m in MODES]
            require(first and second, "empty recording")
            tables["motion"].append([device, 3*i, a, b, int(first == second), pixel_error(first, second)])
            same += first == second
        print(device, same, "identical JPEG pairs of", STEPS//3)
    return tables, films, stats


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", required=True, type=Path)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    tables, films, stats = collect(args.root)
    args.save.mkdir(parents=True, exist_ok=True)
    for name, rows in tables.items():
        with (args.save/(name+".csv")).open("w", newline="") as stream:
            csv.writer(stream, lineterminator="\n").writerows(rows)
    if args.movie:
        from room_movie import render
        render(args.root, args.movie, films, stats)
