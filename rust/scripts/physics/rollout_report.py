"""Report within-group costs. Keep film captures out of measurements."""
import argparse
import csv
import json
from math import ceil
from pathlib import Path
from statistics import median

from mine_report import DEVICES
from rockfall_report import require
from rollout_lab import MODES, validate

PATHS = (*MODES, "control")
METRICS = ("gate", "ore", "shards", "install", "frames", "sand", "gravel", "mass", "palette")


def measures(run):
    builds, draws, sand, gravel, mass, palette = run
    return [*[a[0]/n for a, n in zip(builds, (5, 16, 2))],
            sum(t[0] for t in draws), sum(t[1] for t in draws),
            sum(sand), sum(gravel), mass[0], sum(palette)/1000]


def describe(samples):
    ref = samples[0]
    return [[round(median(series), 3),
             round(median(100*(1-b/a) for a, b in zip(ref, series)), 3),
             sum(b < a for a, b in zip(ref, series))]
            for series in samples]


def collect(root):
    tables = {"groups": [["device", "launch", "order", "path", *[m+"_us" for m in METRICS],
                          "samples_read", "mass_bytes", "sand_idle_us", "gravel_idle_us"]],
              "frames": [["device", "launch", "order", "path", "step", "quads", "install_us", "frame_us"]],
              "summary": [["device", "metric", "path", "median_us", "paired_saving_pct", "wins"]],
              "intervals": [["device", "path", "median_us", "p95_us", "worst_us", "over_16667_us", "builds_per_cpu_s"]]}
    stats, counts = {}, None
    devices = list(DEVICES)
    if (root/"RepeatS26Timing").exists():
        devices.append("RepeatS26")
    for device in devices:
        groups = []
        for launch, name in enumerate(MODES):
            for film in ((False,) if device == "RepeatS26" else (False, True)):
                folder = root/(device if film else device+"Timing")/name
                data = json.loads((folder/"trace.json").read_text())
                require(data["film"] == film and data["trial"] == name and
                        data["platform"] == ("macOS" if device == "Mac" else "Android"), "wrong source")
                checked = validate(data)
                if counts is None:
                    counts = checked
                require(checked == (counts[:12] if film else counts), "scene mismatch")
                if film:
                    continue
                for order, runs in data["groups"]:
                    groups.append([measures(r) for r in runs])
                    for j, run in enumerate(runs):
                        key = [device, launch, "-".join(map(str, order)), PATHS[j]]
                        tables["groups"].append([*key, *groups[-1][j], *run[4][1:], run[2][1], run[3][1]])
                        for i, times in enumerate(run[1]):
                            tables["frames"].append([*key, i, counts[i], *times])
        require(len(groups) == 12, "missing matched groups")
        stats[device] = {}
        for k, metric in enumerate(METRICS):
            values = describe([[g[i][k] for g in groups] for i in range(3)])
            stats[device][metric] = values
            for path, row in zip(PATHS, values):
                tables["summary"].append([device, metric, path, *row])
        for path in PATHS:
            rows = [r for r in tables["frames"][1:] if r[0] == device and r[3] == path]
            intervals = sorted(r[-1] for r in rows)
            tables["intervals"].append([device, path, median(intervals), intervals[ceil(.95*len(rows))-1],
                                        max(intervals), sum(t > 16667 for t in intervals),
                                        round(len(rows)*1e6/sum(r[-2] for r in rows), 2)])
    return tables, stats, counts


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", required=True, type=Path)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    tables, stats, counts = collect(args.root)
    args.save.mkdir(parents=True, exist_ok=True)
    for name, rows in tables.items():
        with (args.save/(name+".csv")).open("w", newline="") as stream:
            csv.writer(stream, lineterminator="\n").writerows(rows)
    if args.movie:
        from rollout_movie import render
        render(args.root, args.movie, stats, counts)
