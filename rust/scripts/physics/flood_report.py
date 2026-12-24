"""Validate and compare the two mine flooding runs on each device."""
import argparse
import csv
import json
from pathlib import Path
from statistics import median

from flood_lab import MODES, validate
from mine_report import DEVICES, stats
from rockfall_report import require


def summary(device, mode, trace):
    row = validate(trace)
    profile = "low" if device == "A16" else "high"
    require(trace["trial"] == mode and trace["platform"] == ("macOS" if device == "Mac" else "Android")
            and trace["profile"] == profile and trace["scale"] == (.75 if profile == "low" else 1),
            "wrong profile or device")
    _, lost, pores, over, free, bypass, behind, blocked, near, far = row
    active = trace["water_us"][373:]
    return dict(device=device, trial=mode, profile=profile, lake_loss_ml=lost, pore_ml=pores,
                overflow_ml=over, clear_ml=free, bypass_ml=bypass, downstream_ml=behind,
                obstructed=blocked, upstream_m=round(near, 4), gauge_m=round(far, 4),
                arrival_s=round((trace["arrival"]-373)/60, 3), balance_error_ml=trace["peak_error"],
                median_update_us=median(active), p95_update_us=round(stats(active)["p95_ms"]*1000),
                **stats(trace["times"]))


def compare(clear, rubble):
    require(clear["device"] == rubble["device"] and clear["trial"] == "clear"
            and rubble["trial"] == "rubble", "unmatched routes")
    require(rubble["arrival_s"] > clear["arrival_s"] and rubble["upstream_m"] > clear["upstream_m"]
            and rubble["downstream_ml"] < clear["downstream_ml"]
            and rubble["bypass_ml"] > clear["bypass_ml"], "no delay or diversion")


def load(root, film):
    runs = {}
    rows = {}
    for device in DEVICES:
        folder = device if film else device+"Timing"
        for mode in MODES:
            data = json.loads((root/folder/mode/"trace.json").read_text())
            require(data["film"] is film, "mixed timing and capture")
            rows[device, mode] = summary(device, mode, data)
            runs[device, mode] = data
        compare(rows[device, "clear"], rows[device, "rubble"])
        require(runs[device, "clear"]["rows"] == runs["Mac", "clear"]["rows"], "clear-water drift")
    return rows, runs


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    rows, _ = load(args.root, False)
    args.save.parent.mkdir(exist_ok=True, parents=True)
    with args.save.open("w", newline="") as out:
        writer = csv.DictWriter(out, fieldnames=rows["Mac", "clear"], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows.values())
    if args.movie:
        from mine_flood_movie import render
        _, films = load(args.root, True)
        args.movie.parent.mkdir(exist_ok=True, parents=True)
        render(args.root, args.movie, rows, films)


if __name__ == "__main__":
    main()
