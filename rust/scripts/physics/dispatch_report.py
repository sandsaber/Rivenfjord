"""Audit wet deck runs and separate end-to-end times from GPU subintervals."""
import argparse
import csv
from itertools import permutations
import json
from math import ceil
from pathlib import Path
from statistics import median

from dispatch_lab import ARMS, KERNELS, MODES, signature, validate
from mine_report import DEVICES
from rockfall_report import require

STAGES = ["calls", "encode_us", "upload_us", "submit_us", "sync_us", "read_us", "unpack_us", "total_us"]


def p95(values):
    return sorted(values)[ceil(len(values)*.95)-1]


def paired(groups, index):
    require(len(groups) == 12, "need twelve groups")
    times = [runs[index][1] for runs in groups]
    gain = [100*(1-t/runs[0][1]) for t, runs in zip(times, groups)]
    return [median(times), *[round(f(gain), 3) for f in (median, min, max)], sum(g > 0 for g in gain)]


def orders_ok(orders):
    expected = sorted(list(permutations(range(3)))*2)
    return (sorted(tuple(i for i in order if i != 3) for order in orders) == expected
            and sorted(order.index(3) for order in orders) == sorted(list(range(4))*3))


def collect(root):
    tables = {
        "summary": [["device", "mode", "replay_us", "saving_pct", "min_pct", "max_pct", "wins",
                     "frame_p95_change_pct", "passed"]],
        "groups": [["device", "launch", "order", "mode", "setup_us", "total_us", "tick_p95_us",
                    "worst_us", "fracture_ns", "bed_ns", "water_ns", "in_bytes", "out_bytes",
                    "net_ml", "remaining_ml", "erosion_tick", "moves", "sand_out", "gravel_out"]],
        "gpu": [["device", "launch", "order", "kernel", *STAGES]],
        "batch": [["device", "launch", "kernel", "snapshots", *STAGES, "per_snapshot_us"]],
        "scene": [["device", "mode", "gpu_setup_us", "frame_median_us", "frame_p95_us", "frame_max_us",
                   "host_p95_us", "visual_p95_us", "solver_ns", "render_submit_us", "checked_ticks",
                   "release_tick", "net_ml", "remaining_ml"]],
        "ticks": [["device", "mode", "tick", "beam_tick", "erosion_tick", "sand", "gravel",
                   "up_mm", "down_mm", "water_ml", "flux_ml", "wood_x_mm", "wood_y_mm", "force_x_n",
                   "force_y_n", "host_us", "frame_us", "visual_us", "solver_ns", "fracture_ns", "bed_ns",
                   "water_ns", "in_bytes", "out_bytes"]],
    }
    films, stats = {}, {}
    for device in DEVICES:
        films[device], stats[device] = {}, {}
        groups, orders, reference, tails = [], [], None, []
        for launch, name in enumerate(MODES):
            for film in (False, True):
                folder = root/(device if film else device+"Timing")/name
                data = json.loads((folder/"trace.json").read_text())
                validate(data)
                require(data["trial"] == name and data["film"] == film and
                        data["platform"] == ("macOS" if device == "Mac" else "Android"), "wrong source")
                trace = signature(data)
                if reference is None:
                    reference = trace
                require(trace == reference, "different live result on "+device+" / "+name)
                if film:
                    films[device][name] = data
                    continue
                live, visual = data["live"], data["visual"]
                frames = [r[6] for r in live]
                tails.append(p95(frames))
                tables["scene"].append([device, name, data["setup_us"], median(frames), tails[-1], max(frames),
                                        p95([r[5] for r in live]), p95([r[0] for r in visual]),
                                        sum(r[0][24] for r in live), sum(r[0] for r in visual),
                                        data["checked"], live[-1][0][2], sum(r[0][21] for r in live),
                                        live[-1][0][18]])
                for (r, *body), (submit, counters) in zip(live, visual):
                    tables["ticks"].append([device, name, *r[:3], *r[6:8], *r[16:19], r[21], *body,
                                            submit, r[24], *counters[4:]])
                for kernel, count, timing in data["batch"]:
                    tables["batch"].append([device, launch, KERNELS[kernel], count, *timing,
                                            round(timing[7]/(count*timing[0]), 3)])
                for order, runs in data["groups"]:
                    groups.append(runs)
                    orders.append(order)
                    key = [device, launch, "-".join(map(str, order))]
                    for arm, (setup, total, tail, worst, counts, metrics, outcome) in zip(ARMS, runs):
                        tables["groups"].append([*key, arm, setup, total, tail, worst, *counts[4:], *outcome])
                        if arm == "gpu":
                            for kernel, stage in zip(KERNELS, metrics):
                                tables["gpu"].append([*key, kernel, *stage])
        require(orders_ok(orders), "unbalanced orders")
        for i, arm in enumerate(ARMS):
            summary = paired(groups, i)
            change = round(100*(tails[i]/tails[0]-1), 3) if i < 3 else None
            passed = i in (1, 2) and summary[1] >= 5 and summary[4] >= 10 and change <= 5
            tables["summary"].append([device, arm, *summary, change, passed])
            stats[device][arm] = [summary[0], tails[i] if i < 3 else None]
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
        from dispatch_movie import render
        render(args.root, args.movie, films, stats)
