"""Audit CPU/GPU equivalence and publish only geometry counts and timings."""
import argparse
import csv
import json
from pathlib import Path
import re
from statistics import median

from compute_lab import PASSES, SAMPLES, SIDES, validate
from rockfall_report import require
from support_report import DEVICES

RUNS = ("t1", "t2", "t3")
STAGES = "pack update submit wait read unpack".split()
TIMES = ["cpu", *STAGES, "total", "resident_submit", "resident_wait", "copy_submit", "copy_wait",
         "batch_submit", "batch_wait"]
HEADER = ["device", "run", "side", "sample", "solid", "visible", *TIMES]
START = ["device", "run", "device_us", "pipeline_us", *[f"alloc_{n}_us" for n in SIDES]]


def collect(root):
    rows, starts, reference = [], [], {}
    for device in DEVICES:
        for run in (*RUNS, "film"):
            data = json.loads((root/device/run/"compute"/"trace.json").read_text())
            validate(data)
            require(data["platform"] == ("macOS" if device == "Mac" else "Android")
                    and data["film"] == (run == "film"), "wrong device or capture mode")
            if run != "film":
                starts.append([device, run, data["device_us"], data["pipeline_us"],
                               *(case["alloc"] for case in data["runs"])])
            for case in data["runs"]:
                n = case["side"]
                counts = case["solid"], case["visible"]
                signature = counts, case["hash"]
                require(re.fullmatch("[a-f0-9]{64}", case["hash"]) and
                        reference.setdefault(n, signature) == signature, "different field or masks")
                if run == "film":
                    continue
                for i, sample in enumerate([case["warmup"], *case["samples"]]):
                    rows.append([device, run, n, i, *counts, *(sample[k] for k in TIMES)])
    return rows, starts


def metrics(n, sample):
    require(len(sample) == len(TIMES), "missing timing")
    m = dict(zip(TIMES, map(int, sample)))
    require(min(m.values()) >= 0 and m["cpu"] > 0 and m["total"] > 0
            and m["total"] >= sum(m[k] for k in STAGES), "inconsistent round trip")
    for mode in ("resident", "copy", "batch"):
        m[mode] = m[mode+"_submit"] + m[mode+"_wait"]
        require(m[mode] > 0, "missing dispatch")
    m["per_pass"] = m["batch"]/PASSES
    # Logical bytes read plus bytes written per microsecond, in decimal GB/s.
    m["gb_s"] = 2*4*n**3*PASSES/(1000*m["copy"])
    m["host"] = m["pack"] + m["update"] + m["read"] + m["unpack"]
    m["dispatch"] = m["submit"] + m["wait"]
    return m


def summarize(rows, starts):
    setup = {}
    for d, run, *values in starts:
        require((d, run) not in setup and len(values) == 2+len(SIDES)
                and min(map(int, values)) >= 0, "invalid setup")
        setup[d, run] = list(map(int, values))
    require(setup.keys() == {(d, r) for d in DEVICES for r in RUNS}, "missing setup")
    results, geometry = {}, {}
    for d, r, side, index, solid, visible, *values in rows:
        n, i, solid, visible = map(int, (side, index, solid, visible))
        key = d, n, r, i
        require(n in SIDES and key not in results and 0 < visible <= solid < n**3
                and geometry.setdefault(n, (solid, visible)) == (solid, visible), "invalid case")
        results[key] = metrics(n, values)
    expected = {(d, n, r, i) for d in DEVICES for n in SIDES for r in RUNS for i in range(SAMPLES+1)}
    require(results.keys() == expected, "incomplete measurement matrix")
    stats = {}
    print("Device   Side    CPU   Full  Ready  Batch   Host   Read   Wait   GB/s  GPU wins")
    for d in DEVICES:
        for n in SIDES:
            samples = [results[d, n, r, i] for r in RUNS for i in range(1, SAMPLES+1)]
            m = {k: median(s[k] for s in samples) for k in samples[0]}
            m["wins"] = sum(s["total"] < s["cpu"] for s in samples)
            stats[d, n] = m
            keys = ("cpu", "total", "resident", "per_pass", "host", "read", "wait")
            print(f"{d:8} {n:4}", *(f"{m[k]/1000:6.3f}" for k in keys),
                  f"{m['gb_s']:6.2f}", m["wins"])
    return stats, geometry


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("--save", type=Path)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    files = [("measurements.csv", HEADER), ("startup.csv", START)]
    if (args.source/"Mac").is_dir():
        tables = collect(args.source)
    else:
        if args.save or args.movie:
            parser.error("Export requires raw captures")
        tables = []
        for name, header in files:
            with (args.source/name).open() as stream:
                reader = csv.reader(stream)
                require(next(reader) == header, "wrong CSV header")
                tables.append(list(reader))
    stats, geometry = summarize(*tables)
    if args.save:
        args.save.mkdir(exist_ok=True, parents=True)
        for (name, header), table in zip(files, tables):
            with (args.save/name).open("w", newline="") as stream:
                writer = csv.writer(stream, lineterminator="\n")
                writer.writerow(header)
                writer.writerows(table)
    if args.movie:
        from compute_movie import render
        render(args.source, args.movie, stats, geometry)


if __name__ == "__main__":
    main()
