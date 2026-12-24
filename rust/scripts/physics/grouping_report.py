"""Report within-order differences. The reference stays outside A/B/C."""
import argparse
import csv
from itertools import permutations
import json
from math import ceil
from pathlib import Path
from statistics import median

from grouping_lab import ARMS, MODES, SCENES, require, validate
from mine_report import DEVICES

ORDERS = ["".join(order) for order in permutations("ABC")]


def p95(values):
    return sorted(values)[ceil(len(values)*.95)-1]


def differences(arms):
    a, b, c = arms
    require(min(arms) > 0, "missing elapsed time")
    return [b-a, b-c, a-c, 100*(a-c)/a]


def decision(group, orders=ORDERS):
    require(len(group) == 12 and sorted(row[0] for row in group) == sorted(orders*2),
            "expected twelve balanced groups")
    gains = [differences(r[1:4])[-1] for r in group]
    wins = sum(v > 0 for v in gains)
    tails, latency = [median(100*(r[i+1]-r[i])/r[i] for r in group) for i in (4, 6)]
    passed = median(gains) >= 5 and wins >= 10 and tails <= 5 and latency <= 5
    return [*[median(r[i] for r in group) for i in (1, 2, 3)],
            *[round(f(gains), 3) for f in (median, min, max)], wins,
            round(tails, 3), round(latency, 3), passed]


def load(root, mode):
    data = json.loads((root/mode/"trace.json").read_text())
    validate(data)
    require(data["trial"] == mode, "mislabelled run")
    return data


def collect(root):
    tables = {
        "summary": [["device", "scene", "a_us", "b_us", "c_us", "gain_pct", "min_pct", "max_pct", "wins",
                     "p95_regression_pct", "opening_regression_pct", "passed"]],
        "paired": [["device", "scene", "process", "sequence", "order", "a_us", "b_us", "c_us",
                    "collect_us", "avoided_us", "net_us", "gain_pct", "a_p95", "c_p95", "a_open", "c_open"]],
        "frames": [["device", "scene", "process", "sequence", "order", "arm", "total_us", "p50_us",
                    "p95_us", "max_us", "opening_us", "face_bytes"]],
        "cpu": [["device", "scene", "process", "sequence", "order", "arm", "total_us", "masks_written",
                 "peak_payload_bytes", "snapshot_bytes", "journal_ns", "tracking_ns", "surface_collision_ns",
                 "support_ns", "water_ns", "reload_ns", "core_ns"]],
        "cold": [["device", "scene", "process", "arm", "setup_us"]],
        "events": [["scene", "step", "changes", "moved_cells", "free_cells", "contacts", "clear",
                    "open_cells", "transfer_ml", "downstream_ml"]],
    }
    reference = None
    for device in DEVICES:
        path = root/(device+"Timing")
        pairs = [[], []]
        for process, mode in enumerate(MODES):
            run = load(path, mode)
            require(not run["film"] and run["platform"] == ("macOS" if device == "Mac" else "Android"),
                    "wrong timing source")
            if reference is None:
                reference = run["audit"]
                for name, rows in zip(SCENES, reference):
                    tables["events"].extend([name, *r] for r in rows)
            require(reference == run["audit"], "cross-device drift")
            for name, costs in zip(SCENES, run["cold"]):
                for arm, cost in zip(ARMS, costs):
                    tables["cold"].append([device, name, process, arm, cost])
            for seq, (index, cpu, draw) in enumerate(run["groups"]):
                order = ORDERS[index]
                for name, arms in zip(SCENES, cpu):
                    for arm, (total, rows) in zip(ARMS, arms):
                        sums = list(map(sum, zip(*rows)))
                        tables["cpu"].append([device, name, process, seq, order, arm, total,
                                              sums[9], max(r[10] for r in rows), *sums[11:]])
                for i, arms in enumerate(draw):
                    prefix = [device, SCENES[i], process, seq]
                    totals, tails, openings = [], [], []
                    for arm, (total, rows) in zip("ABC", arms):
                        cadence = [r[3] for r in rows]
                        # First positive transfer after the closed or blocked gate.
                        opening = rows[(9, 10)[i]][2]
                        require(opening > 0 and rows[(9, 10)[i]][0][7] > 0, "invalid response time")
                        tables["frames"].append([*prefix, order, arm, total, median(cadence), p95(cadence),
                                                 max(cadence), opening, sum(r[1] for r in rows)])
                        totals.append(total)
                        tails.append(p95(cadence))
                        openings.append(opening)
                    pair = [order, *totals, tails[0], tails[2], openings[0], openings[2]]
                    pairs[i].append(pair)
                    collect_us, avoided, net, gain = differences(totals)
                    tables["paired"].append([*prefix, *pair[:4], collect_us, avoided, net,
                                             round(gain, 4), *pair[4:]])
        for i, group in enumerate(pairs):
            tables["summary"].append([device, SCENES[i], *decision(group)])
        films = [load(root/device, mode) for mode in MODES]
        for film in films:
            require(film["film"] and film["platform"] == run["platform"], "wrong capture source")
            for i, (_, rows) in enumerate(film["frames"]):
                require([r[0] for r in rows] == reference[i], "different filmed outcome")
        for a, c in zip(*(f["frames"] for f in films)):
            require([r[:2] for r in a[1]] == [r[:2] for r in c[1]], "different filmed payload")
    return tables


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", required=True, type=Path)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    tables = collect(args.root)
    args.save.mkdir(parents=True, exist_ok=True)
    for name, rows in tables.items():
        with (args.save/(name+".csv")).open("w", newline="") as out:
            csv.writer(out, lineterminator="\n").writerows(rows)
    if args.movie:
        from grouping_movie import render
        render(args.root, args.movie, tables)
