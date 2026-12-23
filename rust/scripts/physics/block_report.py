"""Verify block ownership and compare separate and shared collision preparation."""
import argparse
import csv
from collections import defaultdict
from pathlib import Path
from statistics import median

from adaptive_lab import CASES
from projection_lab import BUILDS
from projection_report import ORDERS, collect
from rockfall_report import require
from support_report import DEVICES

FIELDS = ("device", "fixture", "build", "order", "repeat", "support_ns", "collision_us",
          "rebuild_us", "static_fallbacks", "moving_boxes")


class Audit:
    def __init__(self):
        self.rows = []
        self.times = defaultdict(list)
        self.installed = {}
        self.partitions = {}
        self.boxes = {}

    def observe(self, device, kind, build, order, repeat, run, base):
        shared = build == "after"
        moving = []
        for r, ref in zip(run, base):
            key = kind, r["tick"]
            moving.extend(ref["counts"][1:])
            if order == "film":
                require(r["body_boxes"] == moving and len(moving) == len(r["fragments"]),
                        "installed box count differs from the timed release")
                expected = moving if shared else [-1]*len(moving)
                require(r["body_blocks"] == expected, "missing block transfer to a rigid body")
                signature = r["static_boxes"], r["installed"]
                require(self.installed.setdefault(key, signature) == signature, "installed shapes differ")
                if shared:
                    count = self.partitions[key][0]
                    require(r["static_boxes"] == (count if count <= 256 else -1), "wrong static fallback")
                continue
            require(r["collision"] == ref["collision"] and r["counts"] == ref["counts"],
                    "box coordinates, centre or inertia differ")
            require(len(r["blocks"]) == 1+len(r["fragments"]) == len(r["counts"]), "missing owner")
            if shared:
                cells = r["blocks"]
                require(self.partitions.setdefault(key, cells) == cells and min(cells) > 0,
                        "missing or inconsistent block graph")
                require(cells[1:] == r["counts"][1:] and
                        (cells[0] > 256 or cells[0] == r["counts"][0]), "partition not reused")
            else:
                require(set(r["blocks"]) == {-1}, "control used shared blocks")
        require(moving and self.boxes.setdefault(kind, sum(moving)) == sum(moving), "no final release")
        if order == "film":
            return
        self.times[device, kind, build].append([r["ns"]/1000 + r["collision_us"] for r in run])
        fallback = sum(r["blocks"][0] > 256 for r in run) if shared else None
        self.rows.append([device, kind, build, order, repeat, sum(r["ns"] for r in run),
                          sum(r["collision_us"] for r in run), sum(r["rebuild_us"] for r in run),
                          fallback, sum(moving)])


def summarize(rows):
    runs = {}
    counts = {}
    for d, k, b, order, repeat, ns, us, rebuild, fallback, boxes in rows:
        key = d, k, b, order, int(repeat)
        require(key not in runs and min(int(ns), int(us), int(rebuild), int(boxes)) > 0, "invalid repeat")
        require(counts.setdefault(k, int(boxes)) == int(boxes), "moving shape count changed")
        if b == "after":
            require(0 <= int(fallback) <= 17, "bad fallback count")
        runs[key] = int(ns)/1e6, int(us)/1000, int(rebuild)/1000
    expected = {(d, k, b, order, i) for d in DEVICES for k in CASES for b in BUILDS
                for order in ORDERS for i in range(6)}
    require(runs.keys() == expected, "incomplete matrix")
    stats = {}
    print("Device   Fixture     Support + boxes (ms)      Ratio      Edit + rebuild + boxes (ms)")
    for device in DEVICES:
        for kind in (*CASES, "all"):
            group = CASES if kind == "all" else (kind,)
            totals = []
            for build in BUILDS:
                sums = [tuple(map(sum, zip(*(runs[device, k, build, o, i] for k in group))))
                        for o in ORDERS for i in range(6)]
                stats[device, kind, build] = median(s+c for s, c, _ in sums)
                totals.append(median(e+c for _, c, e in sums))
            a, b = [stats[device, kind, t] for t in BUILDS]
            print(f"{device:8} {kind:8} {a:10.3f} {b:10.3f} {a/b:10.2f}x {totals[0]:14.3f} {totals[1]:12.3f}")
    return stats


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("--csv", type=Path)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    if args.source.is_file():
        if args.csv or args.movie:
            parser.error("Export requires raw captures")
        with args.source.open() as stream:
            reader = csv.reader(stream)
            require(next(reader) == list(FIELDS), "wrong header")
            summarize(reader)
        return
    audit = Audit()
    collect(args.source, blocks=audit)
    stats = summarize(audit.rows)
    if args.csv:
        with args.csv.open("w", newline="") as stream:
            writer = csv.writer(stream, lineterminator="\n")
            writer.writerow(FIELDS)
            writer.writerows(audit.rows)
    if args.movie:
        from projection_movie import render
        render(args.source, args.movie, stats, audit.times, "1.4", audit.boxes)


if __name__ == "__main__":
    main()
