"""Publish numeric mass frames, paired timings and Jolt readback checks."""
import argparse
import csv
import json
from math import dist
from pathlib import Path
from statistics import median

from inertia_lab import CASES, MODES, validate
from mine_report import DEVICES
from rockfall_report import require

WINDOWS = {"cold": [0], "notch": [2], "splits": [4, 5, 7, 8], "queries": range(len(CASES)), "sequence": []}


def summarize(groups):
    require(len(groups) == 12, "need twelve groups")
    for name, steps in WINDOWS.items():
        pairs = [[sum(rows[i][0] for i in steps) if steps else elapsed for elapsed, rows in pair]
                 for pair in groups]
        direct, cached = zip(*pairs)
        require(min(direct) > 0, "timer below resolution")
        savings = [100*(1-b/a) for a, b in pairs]
        yield [name, median(direct), median(cached), round(median(savings), 2), sum(b < a for a, b in pairs)]


def collect(root):
    matrix = [a+b for a in "xyz" for b in "xyz"]
    tables = {"timings": [["device", "launch", "group", "method", "sequence_us", "step",
                           "query_us", "scanned", "cache_bytes"]],
              "summary": [["device", "case", "direct_us", "cached_us", "paired_saving_pct", "wins"]],
              "frames": [["device", "step", "samples", "mass_kg", "cx", "cy", "cz",
                          *["I"+s for s in matrix], "p1", "p2", "p3", *["axis_"+s for s in matrix]]],
              "splits": [["device", "mode", "split", "parent_kg", "child_a_kg", "child_b_kg",
                          "linear_rel", "angular_rel", "energy_rel", "pose_max"]],
              "readback": [["device", "mode", "tick", "piece", "relative_inverse_tensor_error"]]}
    films, stats = {}, {}
    for device in DEVICES:
        groups = []
        films[device] = {}
        reference = None
        for mode in MODES:
            for film in (False, True):
                folder = root/(device if film else device+"Timing")/mode
                data = json.loads((folder/"trace.json").read_text())
                validate(data)
                require(data["trial"] == mode and data["film"] == film
                        and data["platform"] == ("macOS" if device == "Mac" else "Android"), "wrong recording")
                if reference is None:
                    reference = data["audit"]
                    for case, row in zip(CASES, reference):
                        tables["frames"].append([device, case, *row])
                require(reference == data["audit"], "nonrepeatable mass frame")
                if film:
                    films[device][mode] = data
                    for i, row in enumerate(data["splits"]):
                        tables["splits"].append([device, mode, i+1, *row])
                    probes = [(60, "whole"), (138, "left"), (138, "right"),
                              (183, "left"), (183, "back"), (183, "front")]
                    for probe, error in zip(probes, data["errors"]):
                        tables["readback"].append([device, mode, *probe, error])
                    continue
                groups.extend(data["groups"])
                for i, pair in enumerate(data["groups"]):
                    for method, (elapsed, rows) in zip(("direct", "cached"), pair):
                        for case, row in zip(CASES, rows):
                            tables["timings"].append([device, mode, i, method, elapsed, case, *row])
        stats[device] = {}
        for case, *row in summarize(groups):
            tables["summary"].append([device, case, *row])
            stats[device][case] = row
        print(device, stats[device]["queries"], stats[device]["sequence"])
    motion = [["mode", "tick", "mac_a16_max_px", "a16_s26_max_px"]]
    for mode in MODES:
        flights = [films[d][mode]["frames"] for d in DEVICES]
        for tick, (mac, a16, s26) in enumerate(zip(*flights)):
            gaps = [max(dist(x[:2], y[:2]) for x, y in zip(pair, a16)) for pair in (mac, s26)]
            motion.append([mode, 3*tick, *[round(gap, 6) for gap in gaps]])
    tables["motion"] = motion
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
        from inertia_movie import render
        render(args.root, args.movie, films, stats)
