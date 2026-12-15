#!/usr/bin/env python3
"""Compare two trusted Linux demo ZIPs without a display or graphics device."""
import argparse
from collections import defaultdict
import csv
import hashlib
import json
import math
import os
from pathlib import Path
import re
import statistics
import subprocess
import sys
import tempfile
import zipfile

from coast_process import (BatchStopped, check_godot, extract, install_handlers, process_options,
                           run_process)


PROBE = Path(__file__).with_name("bench-volume-edits.gd").resolve()
SCENARIOS = {
    "local": (8, ("cut", "build", "restore"), {"fork_edit_us", "rebuild_drain_us", "delta_us", "fork_delta_us"}),
    "split": (5, ("split",), {"cut_us", "split_us", "mass_us", "encoded_us", "loaded_us", "whole_us"}),
    "remesh": (5, (0, 1), {"rebuild_us", "drain_us"}),
}
VERSIONS = ("before", "after")


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def measure(demo, scenario, exclusive, extra):
    with tempfile.TemporaryDirectory(prefix="riven-data-") as home:
        cmd = ["bash", str(demo / "start.sh"), "--headless", "--script", str(PROBE)]
        if scenario != "local":
            cmd.extend(["--", f"--{scenario}"])
        code, log = run_process(cmd, dict(os.environ, XDG_DATA_HOME=home),
                                Path(home) / "probe.log", 60, None, exclusive=exclusive, extra=extra)
        if (code or "VOLUME EDITS PASS " not in log
                or any(error in log for error in ("ERROR:", "panicked at", "leaked at exit"))):
            raise RuntimeError(f"Probe failed (exit {code})\n{log}")
        path = Path(home) / "godot/app_userdata/Rivenfjord/volume-edits.json"
        return json.loads(path.read_text(encoding="utf-8"))


def observations(report, scenario):
    """Keep the geometry, material, collision and replay checks separate from wall time."""
    if report["scenario"] != scenario or report["headless"] is not True or len(report["cases"]) != 2:
        raise ValueError(f"Wrong workload for {scenario}")
    cycles, steps, metrics = SCENARIOS[scenario]
    if report["cycles"] != cycles:
        raise ValueError(f"Unexpected cycle count for {scenario}")
    check = {k: v for k, v in report.items() if k not in ("cases", "run")}
    check["cases"] = []
    timings = defaultdict(list)
    for case in report["cases"]:
        n = case["samples"]
        if math.prod(case["grid"]) != n or len(case["rows"]) != cycles * len(steps):
            raise ValueError(f"Unexpected size or row count for {scenario}")
        saved = {k: v for k, v in case.items() if k not in ("totals", "rows")}
        saved["rows"] = []
        check["cases"].append(saved)
        for index, row in enumerate(case["rows"]):
            operation = row.get("operation", row.get("mode", "split"))
            if row["cycle"] != index // len(steps) or operation != steps[index % len(steps)]:
                raise ValueError(f"Unexpected operation in {scenario} row {index}")
            if {k for k in row if k.endswith("_us")} != metrics:
                raise ValueError(f"Unexpected timers for {scenario}")
            hashes = [v for k, v in row.items() if k.endswith("_sha256")]
            if len(hashes) != {"local": 2, "remesh": 1, "split": 4}[scenario] or not all(
                    re.fullmatch("[0-9a-f]{64}", digest) for digest in hashes):
                raise ValueError(f"Missing or malformed checksum for {scenario}")
            saved["rows"].append({k: v for k, v in row.items() if not k.endswith("_us")})
            if scenario == "remesh" and row["mode"] not in (0, 1):
                raise ValueError(f"Unexpected mode in {scenario} row {index}")
            mode = ("smooth", "cubes")[row["mode"]] if scenario == "remesh" else "smooth"
            for metric, value in row.items():
                if metric.endswith("_us"):
                    if not math.isfinite(value) or value < 0:
                        raise ValueError(f"Invalid timer {metric}")
                    timings[(scenario, n, mode, metric)].append(value)
    return check, timings


def compare(archives, output, pairs, exclusive, extra=()):
    if exclusive:
        check_godot(extra=extra)
    output.mkdir(parents=True, exist_ok=False)
    groups = defaultdict(list)
    with tempfile.TemporaryDirectory(prefix="riven-builds-") as temp:
        demos = {}
        probe_hash = sha256(PROBE)
        for label, archive in zip(VERSIONS, archives):
            root = Path(temp) / label
            with zipfile.ZipFile(archive) as package:
                extract(package, root)
            demo = root / "Rivenfjord"
            demos[label] = (demo, {"archive_sha256": sha256(archive), "script_sha256": probe_hash,
                                    "library_sha256": sha256(demo / "bin/libvoxel_gdext.so")})
        for scenario in SCENARIOS:
            expected = None
            for pair in range(1, pairs + 1):
                for label in VERSIONS if pair % 2 else reversed(VERSIONS):
                    demo, metadata = demos[label]
                    name = f"{scenario}-{label}-{pair}"
                    print(name, flush=True)
                    data = measure(demo, scenario, exclusive, extra)
                    check, readings = observations(data, scenario)
                    run = dict(metadata, pair=pair, label=label, godot_process_check=exclusive,
                               extra_process_checks=len(extra))
                    with (output / f"{name}.json").open("x", encoding="utf-8") as stream:
                        json.dump(dict(data, run=run), stream, indent=2, allow_nan=False)
                        stream.write("\n")
                    if expected is None:
                        expected = check
                    if check != expected or sha256(PROBE) != probe_hash:
                        raise ValueError(f"Different probe, environment or workload result in {name}")
                    for key, values in readings.items():
                        groups[key, label].extend(values)
    write_summary(groups, output / "timings.csv")
    print(f"Matched {pairs} process pairs per scenario. See {output / 'timings.csv'}")


def write_summary(groups, path):
    with path.open("x", encoding="utf-8", newline="") as stream:
        writer = csv.writer(stream, lineterminator="\n")
        writer.writerow(["scenario", "samples", "mode", "metric", "n_per_build",
                         "before_p50_us", "before_p95_us", "after_p50_us", "after_p95_us"])
        for key in sorted({k for k, _ in groups}):
            values = [sorted(groups[key, label]) for label in VERSIONS]
            n = len(values[0])
            if not n or n != len(values[1]):
                raise ValueError(f"Unmatched timings for {key}")
            stats = [(statistics.median(v), v[math.ceil(0.95 * n) - 1]) for v in values]
            writer.writerow([*key, n, *stats[0], *stats[1]])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--before", type=Path, required=True)
    parser.add_argument("--after", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--pairs", type=int, default=6)
    process_options(parser)
    args = parser.parse_args()
    if args.pairs < 1:
        parser.error("--pairs must be positive")
    compare((args.before, args.after), args.output, args.pairs, not args.allow_shared_godot, args.exclude_process)


if __name__ == "__main__":
    install_handlers()
    try:
        main()
    except BatchStopped as exc:
        sys.exit(f"STOP {exc}")
    except (OSError, ValueError, RuntimeError, subprocess.SubprocessError) as exc:
        sys.exit(f"FAIL {exc}")
