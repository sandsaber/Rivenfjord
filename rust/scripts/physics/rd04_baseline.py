"""Validate three fresh ore routes or recompute the published pilot totals."""
import argparse
import csv
import json
from pathlib import Path
from statistics import median

from ore_performance import measure
from rockfall_report import require

FIELDS = ("run", "tick", "removed", "gold", "pick_us", "rebuild_us", "window_us")


def extract(root):
    for i in range(1, 4):
        path = root/f"run{i}"/"ore"/"trace.json"
        trace = json.loads(path.read_text())
        require(trace["film"] is False, "recording enabled")
        measure("Mac", "ore", trace)
        previous = 0
        for event, pick, rebuild in zip(trace["events"][:7], trace["pick_us"], trace["rebuild_us"]):
            tick, _, mined, gold, _ = event
            yield (i, tick, mined-previous, gold, pick, rebuild, max(trace["times"][tick:tick+4]))
            previous = mined


def summarize(rows):
    expected = [(i, 126+36*j, removed, gold) for i in range(1, 4)
                for j, (removed, gold) in enumerate(((39, 26), (37, 59), (63, 116), (42, 155),
                                                     (5, 159), (33, 182), (58, 206)))]
    require([row[:4] for row in rows] == expected, "incomplete or different strike sequence")
    require(all(0 < rebuild <= pick and window > 0 for *_, pick, rebuild, window in rows),
            "invalid nested timers")
    result = []
    for i in range(1, 4):
        batch = [r for r in rows if r[0] == i]
        picks = sum(r[4] for r in batch)
        rebuilds = sum(r[5] for r in batch)
        result.append((i, picks, rebuilds, picks-rebuilds, 100*rebuilds/picks,
                       max(r[6] for r in batch)))
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--traces", type=Path)
    source.add_argument("--csv", type=Path)
    parser.add_argument("--save", type=Path)
    args = parser.parse_args()
    if args.traces:
        rows = list(extract(args.traces))
    else:
        with args.csv.open(newline="") as stream:
            reader = csv.reader(stream)
            require(tuple(next(reader)) == FIELDS, "unknown columns")
            rows = [tuple(map(int, row)) for row in reader]
    stats = summarize(rows)
    print("run  pick_us  mesh_and_shape_us  other_us  share  worst_window_us")
    for run, picks, rebuilds, rest, share, window in stats:
        print(f"{run:3} {picks:8} {rebuilds:18} {rest:9} {share:5.2f}% {window:15}")
    print(f"Median process share {median(r[4] for r in stats):.2f}%")
    if args.save:
        with args.save.open("w", newline="") as out:
            writer = csv.writer(out, lineterminator="\n")
            writer.writerow(FIELDS)
            writer.writerows(rows)


if __name__ == "__main__":
    main()
