"""Report time and volume of local spray separately for each device and source."""
import argparse
import csv
import json
from pathlib import Path
from statistics import median

from hybrid_lab import MODES, validate
from mine_report import DEVICES, stats
from rockfall_report import require


def summary(device, mode, trace):
    validate(trace)
    low = device == "A16"
    require(trace["trial"] == mode and trace["platform"] == ("macOS" if device == "Mac" else "Android")
            and trace["profile"] == ("low" if low else "high") and trace["scale"] == (.75 if low else 1)
            and trace["budget"] == (1024 if low else 2048), "wrong device or quality")
    rows = trace["rows"]
    end = rows[-1]
    wet = trace["water_us"][66:]
    return dict(device=device, mode=mode, peak=trace["peak"], budget=trace["budget"],
                capped=trace["rejected"], max_sample_ml=max(sum(r[4]) for r in rows),
                lake_debit_ml=2110000000-end[2], spillway_ml=end[3], breach_flight_ml=end[5][0],
                falls_flight_ml=end[5][1], debris_flight_ml=end[5][2], landed_ml=sum(end[6]),
                airborne_ml=sum(end[4]), error_ml=trace["peak_error"],
                fall_ms=round((trace["first_drop"]-720)/60*1000, 1) if mode == "hybrid" else "",
                jam_break_s=round(trace["failure"]/60, 3), median_water_us=median(wet),
                p95_water_us=round(stats(wet)["p95_ms"]*1000), **stats(trace["times"]))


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
        writer = csv.DictWriter(out, fieldnames=rows["Mac", "grid"], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows.values())
    if args.movie:
        from hybrid_movie import render
        _, films = load(args.root, True)
        args.movie.parent.mkdir(exist_ok=True, parents=True)
        render(args.root, args.movie, rows, films)


if __name__ == "__main__":
    main()
