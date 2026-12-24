"""Validate panel replays and summarize time, payload, index and key costs."""
import argparse
import csv
import json
from pathlib import Path
from statistics import median

from mine_report import DEVICES
from purr_lab import CASES, METHODS, MODES, STEPS, validate
from rockfall_report import require

PHASES = ("cold", "edit", "idle")


def summarize(groups):
    require(len(groups) == 12, "need twelve paired groups")
    direct = METHODS.index("direct")
    xxh = METHODS.index("xxh3")
    for j, case in enumerate(CASES):
        for k, method in enumerate(METHODS):
            runs = [g[j][k] for g in groups]
            totals = [cold[0]+edit[0] for cold, edit, _ in runs]
            edit_us = [edit[1] for _, edit, _ in runs]
            for i in range(3):
                require(all(run[i][2:] == runs[0][i][2:] for run in runs), "inconsistent work")
            yield [case, method, median(totals), *[median(r[i][1] for r in runs) for i in range(3)],
                   *[sum(t < g[j][other][1][1] for t, g in zip(edit_us, groups)) for other in (direct, xxh)],
                   *runs[0][1][2:]]


def collect(root):
    work = ["pages", "edit_bytes", "hashed_bytes", "merged", "comparisons", "key_bytes",
            "scratch_bytes", "direct"]
    tables = {"timings": [["device", "launch", "group", "case", "method", "phase", "total_us", "query_us"]],
              "summary": [["device", "case", "method", "two_phases_us", "cold_us", "edit_us", "idle_us",
                           "edit_wins_vs_direct", "edit_wins_vs_xxh3", *work]],
              "work": [["case", "method", "phase", *work]],
              "panels": [["tick", "far_left", "left", "middle", "right", "far_right", "private_pages",
                          "shared_pages", "private_bytes", "shared_bytes", "key_bytes", "merged"]]}
    stats, reference, states = {}, None, None
    for device in DEVICES:
        groups = []
        films = []
        for mode in MODES:
            for film in (False, True):
                folder = root/(device if film else device+"Timing")/mode
                data = json.loads((folder/"trace.json").read_text())
                validate(data)
                require(data["trial"] == mode and data["film"] == film
                        and data["platform"] == ("macOS" if device == "Mac" else "Android"), "wrong run")
                if film:
                    films.append(data["states"])
                    continue
                groups.extend(data["groups"])
                for i, group in enumerate(data["groups"]):
                    for case, runs in zip(CASES, group):
                        for method, rows in zip(METHODS, runs):
                            for phase, row in zip(PHASES, rows):
                                tables["timings"].append([device, mode, i, case, method, phase, *row[:2]])
        for a, b in zip(*films):
            require(a[:3] == b[:3] and a[4] == b[4], "different source edits")
        if states is None:
            states = films[1]
            tables["panels"].extend([t, *counts, *rest] for t, counts, *rest in states)
        require(films[1] == states, "device disagrees on page ownership")
        counters = [[case, method, phase, *r[2:]] for case, runs in zip(CASES, groups[0])
                    for method, rows in zip(METHODS, runs) for phase, r in zip(PHASES, rows)]
        if reference is None:
            reference = counters
            tables["work"].extend(counters)
        require(counters == reference, "device disagrees on work")
        stats[device] = {}
        for case, method, *values in summarize(groups):
            tables["summary"].append([device, case, method, *values])
            stats[device][case, method] = values
        matched = 0
        for i in range(STEPS//3):
            a, b = [(root/device/m/f"{i:04d}.jpg").read_bytes() for m in MODES]
            require(a and b, "empty recording")
            matched += a == b
        print(device, matched, "identical frame files of", STEPS//3)
    return tables, states, stats


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", required=True, type=Path)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    tables, states, stats = collect(args.root)
    args.save.mkdir(parents=True, exist_ok=True)
    for name, rows in tables.items():
        with (args.save/(name+".csv")).open("w", newline="") as stream:
            csv.writer(stream, lineterminator="\n").writerows(rows)
    if args.movie:
        from purr_movie import render
        render(args.root, args.movie, states, stats)
