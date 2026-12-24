"""Validate R&D 4.2b recordings and paired timing groups before publishing."""
import argparse
import csv
import json
from math import isfinite
from pathlib import Path
from statistics import median

from mine_report import DEVICES
from packed_lab import MODES, STEPS, validate
from rockfall_report import require


def summary(pairs):
    a, b = zip(*pairs)
    gains = [100 * (1 - y/x) for x, y in pairs]
    return median(a), median(b), round(median(gains), 2), sum(g > 0 for g in gains)


def probes(path):
    sizes = {"faces": (1, 4, 36, 256, 1024, 4096), "lookup": (1, 8, 64)}
    with path.open() as stream:
        rows = list(csv.reader(stream))
    require(rows[0] == ["task", "items", "group", "sparse_or_direct_ns",
                        "packed_or_std_ns", "murmur_ns"], "wrong probe columns")
    expected = [(kind, str(n), str(i)) for kind, ns in sizes.items() for n in ns for i in range(12)]
    require([tuple(row[:3]) for row in rows[1:]] == expected, "incomplete probe")
    for kind, _, _, a, b, c in rows[1:]:
        require(bool(c) == (kind == "lookup") and all(isfinite(float(v)) and float(v) > 0
                for v in (a, b, c) if v) and a and b, "invalid probe time")
    return rows


def compare(root):
    tables = {"groups": [["device", "case", "metric", "launch", "group", "scalar_us", "packed_us"]],
              "summary": [["device", "case", "metric", "quads", "scalar_us", "packed_us",
                           "median_paired_saving_pct", "wins_of_12"]]}
    states = None
    stats = {}
    counts = {}
    for device in DEVICES:
        timings = []
        for film in (False, True):
            for mode in MODES:
                folder = root/(device if film else device+"Timing")/mode
                data = json.loads((folder/"trace.json").read_text())
                validate(data)
                require(data["trial"] == mode and data["film"] == film
                        and data["platform"] == ("macOS" if device == "Mac" else "Android"), "wrong run")
                if states is None:
                    states = data["states"]
                require(states == data["states"], "different wall geometry or clearance")
                if not film:
                    timings.append(data)
        matches = sum((root/device/"scalar"/f"{i:04d}.jpg").read_bytes()
                      == (root/device/"packed"/f"{i:04d}.jpg").read_bytes() for i in range(STEPS//3))
        print(device, matches, "identical frame files of", STEPS//3)
        stats[device] = {}
        for left, right in zip(*[d["cases"] + [["route", [], d["routes"]]] for d in timings]):
            name, quads, groups = left
            require(quads == right[1] == counts.setdefault(name, quads), "fixture mismatch")
            metrics = ("owner", "clear", "elapsed") if name == "route" else ("build", "collision_pair")
            for i, metric in enumerate(metrics):
                pairs = [(a[i], b[i]) for a, b in groups + right[2]]
                for j, pair in enumerate(pairs):
                    tables["groups"].append([device, name, metric, MODES[j//6], j % 6, *pair])
                values = summary(pairs)
                tables["summary"].append([device, name, metric, sum(quads) or "", *values])
                stats[device][name, metric] = values
        probe = probes(root/(device+"Keys.csv"))
        tables.setdefault("probes", [["device", *probe[0]]]).extend([device, *row] for row in probe[1:])
    tables["states"] = [["tick", "opaque_quads", "glass_quads", "clear"],
                        *[[t, *q, clear] for t, q, clear in states]]
    return tables, stats, states


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", required=True, type=Path)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    tables, stats, states = compare(args.root)
    args.save.mkdir(parents=True, exist_ok=True)
    for name, rows in tables.items():
        with (args.save/(name+".csv")).open("w", newline="") as stream:
            csv.writer(stream, lineterminator="\n").writerows(rows)
    if args.movie:
        from packed_movie import render
        render(args.root, args.movie, stats, states)
