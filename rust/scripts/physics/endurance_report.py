"""Audit pre-switch forecasts and summarize equal-duration load windows."""
import argparse
import csv
import json
from collections import defaultdict, deque
from math import ceil
from pathlib import Path
from statistics import median

from endurance_lab import WINDOWS, validate
from rockfall_report import require
from support_report import DEVICES

PATHS = ("cpu", "upload", "resident", "keep")
METRICS = "device window mode eco begin_ms end_ms frames edits cpu upload resident keep probes switches host_us p50_us p95_us pressured".split()
SENSORS = "device ms status saver skin_deci_c battery_deci_c system_load thermal ratio_permille".split()
SWITCHES = "device window mode ms path baseline_us predicted_us observed_us".split()
FILES = [("windows.csv", METRICS), ("sensors.csv", SENSORS), ("switches.csv", SWITCHES)]


def upper(values):
    return sorted(values)[len(values)//2] if values else 0


class Forecast:
    """Replay the Rust predictor using only earlier completed calls."""
    def __init__(self):
        self.steady = defaultdict(lambda: deque(maxlen=9))
        self.extra = defaultdict(lambda: deque(maxlen=9))
        self.last = None

    def observe(self, path, host, switched, recorded=None):
        require(path in PATHS[:3] and host > 0, "invalid build")
        require(switched == int(self.last is not None and (path == "cpu") != (self.last == "cpu")),
                "switch mismatch")
        baseline = upper(self.steady[path])
        predicted = upper(self.extra[path]) if switched else 0
        if recorded is not None:
            require(recorded == (baseline, predicted), "forecast mismatch")
        observed = max(0, host-baseline)
        if switched and baseline:
            self.extra[path].append(observed)
        elif not switched:
            self.steady[path].append(host)
        self.last = path
        return baseline, predicted, observed


def audit_window(device, index, w, sensors, *, probes=False):
    mode = WINDOWS[index]
    require(w["mode"] == mode and len(w["calibration"]) == 30, "bad calibration")
    if probes:
        require(w.get("probe_mode") == "abc".index(mode), "wrong probe selection")
    model = Forecast()
    for path, host, _, switched in w["calibration"]:
        model.observe(path, host, switched)
    previous = resident = -1
    switches = []
    phases = [[], []]
    last_time = -1
    for frame in w["frames"]:
        ms, rev, code, switched, host, active, wall, level, probe, predicted, baseline, sensor = frame
        require(last_time <= ms < 20000 and 0 <= code <= 3 and rev == ms//125 and
                0 <= level <= 2 and 0 < active <= wall and host >= 0 and
                0 <= sensor < len(sensors), "invalid observation")
        require(rev <= previous + 1, "skipped revision")
        require(0 <= w["start_ms"]+ms-sensors[sensor][0]+2 <= 12002, "stale sensor")
        require((not probes and mode == "c") or level == 0, "unexpected pressure")
        if not probes and mode == "c" and ms >= 14000:
            require(level == 2, "saver request ignored")
        if level:
            require(wall >= (16667 if level == 1 else 33333)-100, "missing pacing")
        path = PATHS[code]
        if path == "keep":
            require(level and rev == previous and not (probe or switched), "stale surface")
        else:
            require(not (level and rev == previous), "redundant rebuild under pressure")
            if path == "resident":
                require(resident == rev, "stale input")
            if path == "upload":
                resident = rev
            logged = (baseline, predicted) if probes or mode != "a" else None
            base, estimate, actual = model.observe(path, host, switched, logged)
            if switched:
                # Only the original endurance control omits the switch forecast.
                switches.append([device, index, mode, ms, path, base, estimate if logged else -1, actual])
        phases[int(ms>=14000)].append(frame)
        previous, last_time = rev, ms
    require(previous == 19999//125, "missing final revision")
    rows = []
    for eco, group in enumerate(phases):
        spans = sorted(f[6] for f in group)
        require(len(spans) > 10, "missing phase")
        edits = len({f[1] for f in group})
        counts = [sum(f[2] == j for f in group) for j in range(4)]
        rows.append([device, index, mode, eco, w["start_ms"] + 14000*eco,
                     w["end_ms"] if eco else w["start_ms"]+14000, len(spans), edits, *counts,
                     sum(f[8] for f in group), sum(f[3] for f in group),
                     sum(f[4] for f in group), median(spans), spans[ceil(.95*len(spans))-1],
                     sum(f[7] > 0 for f in group)])
    return rows, switches


def collect(root):
    windows, sensors, switches = [], [], []
    for d in DEVICES:
        data = json.loads((root/d/"sustained"/"trace.json").read_text())
        validate(data)
        require(data["film"] and data["platform"] == ("macOS" if d == "Mac" else "Android"), "wrong capture")
        sensors.extend([[d, *s] for s in data["sensors"]])
        for i, w in enumerate(data["runs"]):
            records, events = audit_window(d, i, w, data["sensors"])
            windows.extend(records)
            switches.extend(events)
    return windows, sensors, switches


def summarize(windows, sensors, switches):
    runs = {}
    for entry in windows:
        require(len(entry) == len(METRICS), "bad window width")
        r = {k: v if k in ("device", "mode") else float(v) for k, v in zip(METRICS, entry)}
        d, w, eco = r["device"], int(r["window"]), int(r["eco"])
        require(0 <= w < len(WINDOWS) and WINDOWS[w] == r["mode"] and
                (d, w, eco) not in runs, "wrong window")
        require(r["frames"] == sum(r[k] for k in PATHS) and
                0 < r["edits"] <= r["frames"]-r["keep"] and
                0 < r["p50_us"] <= r["p95_us"] and
                r["end_ms"] > r["begin_ms"], "invalid frame totals")
        require(0 <= r["keep"] <= r["pressured"] <= r["frames"] and
                (r["mode"] == "c" or r["pressured"] == 0), "invalid pressure counts")
        runs[d, w, eco] = r
    require(runs.keys() == {(d, w, e) for d in DEVICES for w in range(9) for e in (0, 1)},
            "incomplete crossover")
    observations = defaultdict(list)
    for d, *values in sensors:
        sample = list(map(int, values))
        require(len(sample) == 8 and 0 <= sample[6] <= 2 and sample[1] >= 0 and
                (not observations[d] or 0 <= sample[0]-observations[d][-1][0] <= 12000),
                "invalid telemetry")
        observations[d].append(sample)
    errors = defaultdict(list)
    events = defaultdict(int)
    for d, index, mode, ms, path, base, predicted, actual in switches:
        i, when, ref, estimate, cost = map(int, (index, ms, base, predicted, actual))
        require(path in PATHS[:3] and 0 <= when < 20000 and 0 <= i < 9 and WINDOWS[i] == mode and
                min(ref, cost) >= 0 and (estimate == -1 if mode == "a" else estimate >= 0),
                "invalid switch sample")
        events[d, i, int(when >= 14000)] += 1
        if mode != "a" and ref:
            errors[d, mode].append((abs(cost-estimate), cost))
    require(all(events[key] == row["switches"] for key, row in runs.items()), "lost switch")
    print("Device   Policy  Frames Edits   Keep Probes Switches Host s   Median ms  P95 ms  Forecast MAE vs zero (us)")
    summary = {}
    for d in DEVICES:
        records = observations[d]
        require(len(records) > 60 and records[0][0] < runs[d, 0, 0]["begin_ms"] and
                records[-1][0] >= runs[d, 8, 1]["end_ms"]+10000, "missing recovery")
        for policy in "abc":
            group = [r for (device, _, _), r in runs.items() if device == d and r["mode"] == policy]
            totals = [int(sum(r[k] for r in group)) for k in ("frames", "edits", "keep", "probes", "switches")]
            host = sum(r["host_us"] for r in group)/1e6
            times = [median(r[k] for r in group if not r["eco"])/1000 for k in ("p50_us", "p95_us")]
            err = errors[d, policy]
            mae = [round(sum(v)/len(err), 1) for v in zip(*err)] if err else []
            print(f"{d:8} {policy:5}", *totals, f"{host:.3f}", *[round(v, 3) for v in times], len(err), mae)
            summary[d, policy] = (totals, host, times)
        for k, label in [(1,"status"), (3,"skin"), (4,"battery"), (5,"load"), (6,"thermal"), (7,"ratio")]:
            a = [r[k] for r in records]
            print(label, a[0], max(a), a[-1], end="  ")
        print()
    return summary, runs, observations


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("--save", type=Path)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    if (args.source/"Mac").is_dir():
        tables = collect(args.source)
    else:
        if args.save or args.movie:
            parser.error("Export requires raw captures")
        tables = []
        for name, header in FILES:
            with (args.source/name).open() as stream:
                reader = csv.reader(stream)
                require(next(reader) == header, "wrong CSV header")
                tables.append(list(reader))
    stats, runs, observations = summarize(*tables)
    if args.save:
        args.save.mkdir(exist_ok=True, parents=True)
        for (name, header), table in zip(FILES, tables):
            with (args.save/name).open("w", newline="") as stream:
                writer = csv.writer(stream, lineterminator="\n")
                writer.writerow(header)
                writer.writerows(table)
    if args.movie:
        from endurance_movie import render
        render(args.source, args.movie, stats, runs, observations)


if __name__ == "__main__":
    main()
