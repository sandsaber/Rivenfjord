"""Paired timings and geometry audit for R&D 4.3a."""
import argparse
import csv
import json
from math import ceil, isclose
from pathlib import Path
from statistics import median

from hybrid_room_lab import MODES, TICKS, validate
from mine_report import DEVICES
from rockfall_report import require

METRICS = ("three_seams", "first_brush", "door_owner", "door_ready", "reopen_ready",
           "solve", "install", "ten_intervals")
BONDS = ("wall", "case", "mass_kg", "offset_x_m", "offset_z_m", "health", "shear_per_weight",
         "ground", "binary", "bonded", "iterative", "capacity_n", "iterative_n", "ratio",
         "iterative_ratio", "residual", "iterations")


def costs(events, mode):
    # Only the first three commands have identical input in all arms.
    seams = sum(e[2][1] for e in events[:3])
    if mode == "authored":
        return [seams]+[None]*(len(METRICS)-1)
    return [seams, events[3][2][1], events[4][2][1], events[4][0], events[6][0],
            sum(e[2][0] for e in events), sum(e[2][1] for e in events), sum(e[0] for e in events)]


def compare(series):
    a, b = series[1:]
    require(len(a) == len(b) == 18 and min(a+b) > 0, "missing matched observations")
    gains = [100*(1-y/x) for x, y in zip(a, b)]
    return [*[median(s) if None not in s else None for s in series],
            round(median(gains), 3), sum(v > 0 for v in gains)]


def collect(root):
    tables = {
        "summary": [["device", "metric", "authored_us", "voxel_us", "hybrid_us", "saving_pct", "wins"]],
        "groups": [["device", "launch", "order", "mode", "create_us", *[m+"_us" for m in METRICS]]],
        "events": [["device", "launch", "order", "mode", "event", "solve_us", "install_us",
                    "interval_us", "clear", "unsupported", "changed_mask", "cells", "held",
                    "moving_mask", "expanded_bytes", "nodes", "front", "east", "back", "west",
                    "walls_g", "upper_free"]],
        "tails": [["device", "mode", "p95_us", "worst_us", "door_p95_us", "reopen_p95_us"]],
        "setup": [["device", "launch", "mode", "bake_open_us", "source_bytes", "contacts_us",
                   "template_payload_bytes", "commands_bytes", "restore_us", "sweeps_256_us", "bonds_us"]],
        "bonds": [["device", *BONDS]],
        "motion": [["device", "mode", "tick", "drop_mm"]],
    }
    films, stats, canonical = {}, {}, {}
    for device in DEVICES:
        films[device], stats[device] = {}, {}
        intervals = {m: [] for m in MODES[1:]}
        paired = []
        for launch, name in enumerate(MODES):
            for film in (False, True):
                source = root/(device if film else device+"Timing")/name
                data = json.loads((source/"trace.json").read_text())
                require(data["trial"] == name and data["film"] == film and
                        data["platform"] == ("macOS" if device == "Mac" else "Android"), "wrong source")
                validate(data)
                values = data["bonds"]
                require(all(isclose(a, b, rel_tol=1e-8, abs_tol=1e-9) for a, b in
                            zip(canonical.setdefault("bonds", values), values)), "bond table changed")
                if film:
                    films[device][name] = data
                    signature = [row[1][2:] for row in data["frames"]]
                    require(signature == canonical.setdefault(name, signature), "different film state")
                    for i, y in enumerate(data["drop"]):
                        tables["motion"].append([device, name, 3*i, y])
                    continue
                if launch == 0:
                    for k in range(0, len(values), 17):
                        tables["bonds"].append([device, *values[k:k+17]])
                for mode, audit in zip(MODES, data["audit"]):
                    tables["setup"].append([device, launch, mode, data["source_us"], data["source_bytes"],
                                            data["prepare_us"], data["template_bytes"], *audit,
                                            data["sweeps_us"], data["bond_us"]])
                for order, runs in data["groups"]:
                    group = []
                    for mode, (create, events) in zip(MODES, runs):
                        group.append(costs(events, mode))
                        key = [device, launch, "-".join(map(str, order)), mode]
                        tables["groups"].append([*key, create, *group[-1]])
                        for i, (interval, clear, result) in enumerate(events):
                            solve, install, state, grams, free = result
                            tables["events"].append([*key, i, solve, install, interval, int(clear),
                                                     *state, grams, free])
                        if mode != "authored":
                            intervals[mode].append([e[0] for e in events])
                    paired.append(group)
        for i, metric in enumerate(METRICS):
            rows = compare([[g[mode][i] for g in paired] for mode in range(3)])
            stats[device][metric] = rows
            tables["summary"].append([device, metric, *rows])
        for mode, groups in intervals.items():
            def p95(values):
                return sorted(values)[ceil(.95*len(values))-1]
            all_ticks = [v for group in groups for v in group]
            tables["tails"].append([device, mode, p95(all_ticks), max(all_ticks),
                                     p95([g[4] for g in groups]), p95([g[6] for g in groups])])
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
        from hybrid_room_movie import render
        render(args.root, args.movie, films, stats)
