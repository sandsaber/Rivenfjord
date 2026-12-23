"""Audit matched runs and count switches that reverse after just one build."""
import argparse
import csv
import json
from collections import defaultdict
from math import ceil
from pathlib import Path
from statistics import median

from endurance_lab import WINDOWS, validate
from endurance_report import audit_window
from rockfall_report import require
from support_report import DEVICES

MODES = {"a": "periodic", "b": "disabled", "c": "adaptive"}
SUMMARY = "device window mode frames edits probes switches returns host_us p50_us p95_us p99_us".split()
EVENT = "device window mode ms path baseline_us predicted_us observed_us frame probe immediate_return".split()


def check_event(mode, probe, elapsed, reversed_probe=False):
    require(probe in (0, 1) and (elapsed is None or elapsed >= 0), "invalid switch")
    if probe:
        require(mode != "b", "disabled probe")
        # Calibration ends before the window clock starts. Only compare
        # transitions with two timed endpoints, allowing for ms truncation.
        if mode == "c" and elapsed is not None:
            delay = 12000 if reversed_probe else 4000
            require(elapsed >= delay-2, "early adaptive probe")


def measure(device, index, w, sensors):
    phases, switches = audit_window(device, index, w, sensors, probes=True)
    mode = WINDOWS[index]
    frames = w["frames"]
    last = None
    consecutive = 0
    for *_, switched in w["calibration"]:
        consecutive = 1 if switched else consecutive+1
    events = []
    for i, frame in enumerate(frames):
        ms, _, _, switched, _, _, _, _, probe, *_ = frame
        require(not probe or switched, "probe without a switch")
        if probe:
            require(consecutive >= (120 if mode == "a" else 9), "insufficient builds before probe")
        consecutive = 1 if switched else consecutive+1
        if switched:
            check_event(mode, probe, None if last is None else ms-last)
            back = int(i+1 < len(frames) and frames[i+1][3])
            events.append([*switches[len(events)], i, probe, back])
            last = ms
    spans = sorted(f[6] for f in frames)
    row = [device, index, mode, len(frames), sum(p[7] for p in phases),
           sum(e[-2] for e in events), len(events), sum(e[-1] for e in events),
           sum(f[4] for f in frames), median(spans),
           spans[ceil(.95*len(spans))-1], spans[ceil(.99*len(spans))-1]]
    return row, events


def collect(root):
    windows, events = [], []
    for d in DEVICES:
        data = json.loads((root/d/"probes"/"trace.json").read_text())
        validate(data, "probes")
        require(data["film"] and data["platform"] == ("macOS" if d == "Mac" else "Android"), "wrong capture")
        for i, w in enumerate(data["runs"]):
            row, samples = measure(d, i, w, data["sensors"])
            windows.append(row)
            events.extend(samples)
    return windows, events


def summarize(windows, events):
    records = {}
    for d, index, mode, *values in windows:
        i = int(index)
        require(d in DEVICES and 0 <= i < len(WINDOWS) and WINDOWS[i] == mode and
                (d, i) not in records and len(values) == len(SUMMARY)-3, "bad window")
        row = dict(zip(SUMMARY[3:], map(float, values)))
        require(row["frames"] >= row["edits"] == 160 and row["host_us"] > 0 and
                0 < row["p50_us"] <= row["p95_us"] <= row["p99_us"], "incomplete window")
        records[d, i] = row
    require(len(records) == len(DEVICES)*len(WINDOWS), "missing window")
    by_window = defaultdict(list)
    reversed_probe = defaultdict(bool)
    for d, index, mode, ms, path, *values in events:
        i, when = int(index), int(ms)
        base, estimate, cost, frame, probe, back = map(int, values)
        entries = by_window[d, i]
        require((d, i) in records and WINDOWS[i] == mode and path in ("cpu", "upload", "resident") and
                0 <= when < 20000 and min(base, estimate, cost) >= 0 and back in (0, 1) and
                0 <= frame < records[d, i]["frames"], "invalid event")
        if entries:
            _, prev, cpu, _, returned = entries[-1]
            require(frame > prev and cpu != (path == "cpu") and returned == int(frame == prev+1),
                    "inconsistent switch order")
        elapsed = when-entries[-1][0] if entries else None
        check_event(mode, probe, elapsed, reversed_probe[d, i])
        if probe:
            reversed_probe[d, i] = bool(back)
        entries.append((when, frame, path == "cpu", probe, back))
    for key, row in records.items():
        group = by_window[key]
        require(row["switches"] == len(group) and (not group or not group[-1][-1]) and
                row["probes"] == sum(e[-2] for e in group) and row["returns"] == sum(e[-1] for e in group),
                "inconsistent switch totals")
    print("Device   Probe mode   Frames Edits Probes Switches Returns Host s    Median / P95 / P99 ms")
    totals = {}
    for d in DEVICES:
        for mode, name in MODES.items():
            runs = [records[d, i] for i, m in enumerate(WINDOWS) if mode == m]
            counts = {k: int(sum(r[k] for r in runs)) for k in SUMMARY[3:9]}
            times = {k: median(r[k] for r in runs) for k in SUMMARY[9:]}
            totals[d, mode] = {**counts, **times}
            print(f"{d:8} {name:10}", *(counts[k] for k in SUMMARY[3:8]),
                  f"{counts['host_us']/1e6:.3f}", *[round(v/1000, 3) for v in times.values()])
    return totals, records, by_window


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("--save", type=Path)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    files = [("windows.csv", SUMMARY), ("switches.csv", EVENT)]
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
    results = summarize(*tables)
    if args.save:
        args.save.mkdir(exist_ok=True, parents=True)
        for (name, header), table in zip(files, tables):
            with (args.save/name).open("w", newline="") as stream:
                writer = csv.writer(stream, lineterminator="\n")
                writer.writerow(header)
                writer.writerows(table)
    if args.movie:
        from probe_movie import render
        render(args.source, args.movie, *results)


if __name__ == "__main__":
    main()
