"""Validate matched cut runs and balanced, capture-free GPU windows."""
import argparse
import csv
import json
from math import ceil, isfinite
from pathlib import Path
from statistics import median

from budget_lab import ORDER, TRIALS, validate
from punch_report import CUTS, DEVICES, METRICS, ORDERS, PHYSICS, compare, contacts as validate_contacts
from rockfall_report import require

WORK = [*METRICS, "polls", "overruns"]
FIELDS = ["device", "order", "trial", "repeat", "cut", *WORK]
GPU = ["device", "copies", "block", "slot", "trial", "primitives", *[f"ms{i}" for i in range(16)]]
FILM = [*PHYSICS, "peak", "polls", "overruns"]
FILES = [("costs.csv", FIELDS), ("contacts.csv", FILM), ("gpu.csv", GPU)]


def collect(root):
    reference, meshes = {}, {}
    samples, contacts, windows = [], [], []
    for device in DEVICES:
        platform = "macOS" if device == "Mac" else "Android"
        for trial in TRIALS:
            for order in (*ORDERS, "film"):
                data = json.loads((root/device/order/trial/"trace.json").read_text())
                validate(data)
                require(data["trial"] == trial and data["platform"] == platform
                        and data["film"] == (order == "film"), "wrong run")
                for i, run in enumerate(data["runs"]):
                    for cut, r in enumerate(run):
                        compare(r, meshes.setdefault((trial, cut), r))
                        ref = reference.setdefault(cut, r)
                        for key in ("parent", "fragments", "sizes", "raw", "interim", "pieces"):
                            require(r[key] == ref[key], "policy changed " + key)
                        if data["film"]:
                            contacts.append([device, trial, cut, *(r[k] for k in FILM[3:])])
                        else:
                            samples.append([device, order, trial, i, cut, *(r[k] for k in WORK)])
        data = json.loads((root/device/"gpu"/"gpu"/"trace.json").read_text())
        require(data["trial"] == "gpu" and data["platform"] == platform, "wrong GPU capture")
        validate(data)
        for i, run in enumerate(data["runs"]):
            compare(run[0], meshes[TRIALS[i % 3], 0])
        for w in data["windows"]:
            windows.append([device, w["copies"], w["block"], w["slot"], w["policy"], w["primitives"],
                            *(round(x, 6) for x in w["gpu"])])
    return samples, contacts, windows


def costs(rows):
    runs, geometry, raw = {}, {}, {}
    for device, order, trial, repeat, cut, *values in rows:
        c = int(cut)
        key = device, trial, order, int(repeat), c
        require(len(values) == len(WORK), "missing metric")
        m = dict(zip(WORK, map(int, values)))
        require(key not in runs and min(m.values()) >= 0 and min(m["us"], m["upload"]) > 0
                and m["peak"] <= m["pump"] and m["overruns"] <= m["polls"], "invalid timing")
        require((m["bytes"] > 0) == (trial == "deferred" or (trial == "adaptive" and c != 3))
                and (m["swaps"] > 0) == (m["saved"] > 0)
                and (m["interim"] > 0) == (c == 1) and m["raw"] > m["saved"] + m["interim"],
                "invalid reduction")
        if trial == "adaptive":
            require((m["peak"] > 1500) == bool(m["overruns"]) and m["saved"] >= 48*m["swaps"],
                    "adaptive budget mismatch")
        if trial == "raw":
            require(not (m["saved"] or m["pump"] or m["worker"]), "raw work")
        signature = tuple(m[k] for k in ("saved", "swaps", "bytes"))
        require(geometry.setdefault((trial, c), signature) == signature, "inconsistent geometry")
        require(raw.setdefault(c, m["raw"]) == m["raw"], "different initial mesh")
        runs[key] = m
    expected = {(d, t, o, i, c) for d in DEVICES for t in TRIALS for o in ORDERS
                for i in range(6) for c in range(len(CUTS))}
    require(runs.keys() == expected, "incomplete timing matrix")
    return runs, geometry


def gpu_windows(rows, geometry):
    windows, scene = {}, {}
    for d, copies, block, slot, t, primitives, *samples in rows:
        n, b, j = int(copies), int(block), int(slot)
        key = d, n, b, t
        require(key not in windows and 0 <= j < 3 and TRIALS[int(ORDER[b % len(ORDER)][j])] == t,
                "wrong GPU order")
        values = list(map(float, samples))
        require(len(values) == 16 and all(isfinite(x) and x > 0 for x in values), "bad GPU measurement")
        # A constant background plus the star copies must explain every draw.
        total = int(primitives) + n*geometry[t, 0][0]
        require(int(primitives) > 0 and scene.setdefault((d, n), total) == total, "wrong scene")
        windows[key] = median(values)
    require(windows.keys() == {(d, n, b, t) for d in DEVICES for n in (1, 16)
                               for b in range(12) for t in TRIALS}, "incomplete GPU matrix")
    return windows


def paired(raw, policy, poll_us):
    deltas = [a-b for a, b in zip(raw, policy)]
    gain = median(deltas)
    wins = sum(d > 0 for d in deltas)
    # Descriptive work equivalence only. CPU and GPU can overlap.
    frames = ceil(poll_us/(1000*gain)) if gain > 0 and wins >= 10 else None
    return gain, wins, frames


def summarize(samples, films, gpu):
    runs, geometry = costs(samples)
    cleared = validate_contacts([row[:len(PHYSICS)] for row in films], TRIALS)
    for row in films:
        peak, polls, overruns = map(int, row[len(PHYSICS):])
        require(0 <= overruns <= polls and peak >= 0 and
                bool(overruns) == (row[1] == "adaptive" and peak > 1500), "invalid film budget")
    windows = gpu_windows(gpu, geometry)
    summary = {}
    print("Device   Trial      Cut+upload   Poll   Worker   Peak   Polls >1.5ms   Clear")
    for d in DEVICES:
        for t in TRIALS:
            batches = [[runs[d, t, o, i, c] for c in range(len(CUTS))] for o in ORDERS for i in range(6)]
            flat = [m for group in batches for m in group]
            totals = [median(sum(m[k] for m in group for k in metrics)/1000 for group in batches)
                      for metrics in (["us", "upload"], ["pump"], ["worker"])]
            peak = max(m["peak"] for m in flat)/1000
            pieces = sum(cleared[d, t, c] for c in range(len(CUTS)))
            print(f"{d:8} {t:10}", *(f"{v:7.3f}" for v in totals), f"{peak:7.3f}",
                  sum(m["polls"] for m in flat), sum(m["overruns"] for m in flat) if t == "adaptive" else "-", pieces)
            summary[d, t] = dict(pump=totals[1], peak=peak, cleared=pieces)
            for n in (1, 16):
                raw = [windows[d, n, b, "raw"] for b in range(12)]
                measured = [windows[d, n, b, t] for b in range(12)]
                gain, wins, frames = paired(raw, measured, median(group[0]["pump"] for group in batches))
                summary[d, t][n] = median(measured)
                print(f"  {n:2}x {median(measured):.5f} ms  paired saving {gain:.5f} ms  "
                      f"wins {wins}/12  poll equivalent {frames or '-'} frames")
    return summary, geometry


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("--save", type=Path)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    if (args.source/"Mac").is_dir():
        rows = collect(args.source)
    else:
        if args.save or args.movie:
            parser.error("Export requires raw captures")
        rows = []
        for name, header in FILES:
            with (args.source/name).open() as stream:
                reader = csv.reader(stream)
                require(next(reader) == header, "wrong CSV header")
                rows.append(list(reader))
    stats, geometry = summarize(*rows)
    if args.save:
        args.save.mkdir(exist_ok=True, parents=True)
        for (name, header), table in zip(FILES, rows):
            with (args.save/name).open("w", newline="") as stream:
                writer = csv.writer(stream, lineterminator="\n")
                writer.writerow(header)
                writer.writerows(table)
    if args.movie:
        from budget_movie import render
        render(args.source, args.movie, stats, geometry)


if __name__ == "__main__":
    main()
