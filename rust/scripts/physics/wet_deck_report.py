"""Aggregate independent timing and film passes for the mine deck."""
import argparse
import csv
from itertools import permutations
import json
from math import ceil
from pathlib import Path
from statistics import median

from mine_report import DEVICES
from rockfall_report import require
from wet_deck_lab import MODES, validate

WINDOWS = ((61, 120), (195, 214), (390, 419), (481, 540))
ARMS = ("pinned", "dense", "active")


def discharge(live, start, end):
    return sum(row[0][21] for row in live[start-1:end])*60/1e6/(end-start+1)


def load_kg(sand, gravel):
    return 3.125*sand+3.75*gravel


def summarize(live):
    last = live[-1][0]
    times = sorted(r[-1] for r in live)
    tail = times[ceil(.95*len(times))-1]
    flows = [round(discharge(live, *w), 5) for w in WINDOWS]
    require(flows[1] < flows[0] and flows[3] > flows[2], "expected blockage and bypass missing")
    before = live[418][0]
    return [*last[1:4], *flows, max(r[0][16]-r[0][17] for r in live),
            max(load_kg(*r[0][10:12]) for r in live), load_kg(*before[25:27]),
            load_kg(*last[25:27]), load_kg(*last[8:10]), load_kg(*last[6:8]),
            median(times), tail, times[-1], sum(r[0][23] for r in live), sum(r[0][24] for r in live)]


def schedule(groups):
    require(sorted(tuple(g[0]) for g in groups) == sorted(list(permutations(range(3)))*2),
            "unbalanced orders")
    pairs = [(r[1], r[2]) for _, r in groups]
    gain = [100*(1-b[1]/a[1]) for a, b in pairs]
    return [*[median(pair[j][i] for pair in pairs) for i in (1, 2) for j in (0, 1)],
            *[round(f(gain), 3) for f in (median, min, max)], sum(g > 0 for g in gain)]


def collect(root):
    tables = {
        "summary": [["device", "mode", "failure_tick", "erosion_tick", "beam_n", "before_m3s",
                     "jam_m3s", "pre_dig_m3s", "post_dig_m3s", "max_head_mm", "max_deposit_kg",
                     "pre_dig_sump_kg", "sump_kg", "excavated_kg", "retained_kg", "frame_median_us",
                     "frame_p95_us", "frame_max_us", "regroup_ns", "solver_ns"]],
        "live": [["device", "mode", "tick", "failure", "erosion", "load_n", "limit_n", "beam_g",
                  "sand", "gravel", "dug_sand", "dug_gravel", "bed_sand", "bed_gravel",
                  "falls", "visited", "shifts", "total_shifts", "up_mm", "down_mm", "water_ml",
                  "in_delta_ml", "out_delta_ml", "flux_ml", "pore_ml", "regroup_ns", "solver_ns",
                  "sump_sand", "sump_gravel", "wood_x_mm", "wood_y_mm", "force_x_n", "force_y_n",
                  "host_us", "frame_us"]],
        "controls": [["device", "launch", "oak", "wet", "support", "failure_tick", "load_n", "limit_n",
                      "beam_g", "deposited_cells_at_200"]],
        "pairs": [["device", "launch", "order", "arm", "setup_us", "elapsed_us", "visited",
                   "regroup_ns", "net_ml", "erosion_tick", "shifts", "water_ml", "sump_sand", "sump_gravel"]],
        "schedule": [["device", "dense_us", "active_us", "dense_visits", "active_visits",
                      "saving_pct", "min_pct", "max_pct", "wins"]],
    }
    films, stats = {}, {}
    for device in DEVICES:
        films[device], stats[device] = {}, {}
        groups = []
        for launch, name in enumerate(MODES):
            for film in (False, True):
                source = root/(device if film else device+"Timing")/name
                data = json.loads((source/"trace.json").read_text())
                require(data["trial"] == name and data["film"] == film and
                        data["platform"] == ("macOS" if device == "Mac" else "Android"), "wrong source")
                validate(data)
                if film:
                    # Check measured values, excluding wall clocks and profiling counters.
                    for a, b in zip(timed, data["live"]):
                        require(a[0][:23] == b[0][:23] and a[0][25:] == b[0][25:] and a[1:5] == b[1:5],
                                "filmed replay diverged from the uncaptured take")
                    films[device][name] = data["live"]
                    continue
                timed = data["live"]
                groups.extend(data["groups"])
                for order, runs in data["groups"]:
                    for arm, row in zip(ARMS, runs):
                        tables["pairs"].append([device, launch, "-".join(map(str, order)), arm, *row])
                for row in data["controls"]:
                    tables["controls"].append([device, launch, *map(int, row)])
                for row, *rest in data["live"]:
                    tables["live"].append([device, name, *row, *rest])
                stats[device][name] = summarize(data["live"])
                tables["summary"].append([device, name, *stats[device][name]])
        tables["schedule"].append([device, *schedule(groups)])
        require(stats[device]["pine"][5] > stats[device]["pinned"][5], "no pre-excavation recovery")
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
        from wet_deck_movie import render
        render(args.root, args.movie, films, stats)
