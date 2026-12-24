"""Report conserved water, transport, jam pressure and release in the mine."""
import argparse
import csv
import json
from pathlib import Path
from statistics import median

from jam_lab import MODES, validate
from mine_report import DEVICES, stats
from rockfall_report import require


def summary(device, mode, trace):
    validate(trace)
    require(trace["trial"] == mode and trace["platform"] == ("macOS" if device == "Mac" else "Android")
            and trace["profile"] == ("low" if device == "A16" else "high")
            and trace["scale"] == (.75 if device == "A16" else 1), "wrong device or profile")
    rows = trace["rows"]
    wet = trace["water_us"][66:]
    result = dict(device=device, mode=mode, jam_s="", failure_s="", release_kn="", head_m="",
                  transported=bin(trace["jam_ids"] & trace["ids"]).count("1"),
                  stone_m=round(trace["stone_travel"], 3), peak_kn=round(trace["peak_n"]/1000, 3),
                  net_m3=round(rows[-1][9]/1e6, 3), bypass_m3=round(rows[-1][11]/1e6, 3),
                  initial_m3=round(rows[85][9]/1e6, 3), before_m3_s="", after_m3_s="",
                  balance_ml=trace["peak_error"], median_water_us=median(wet),
                  p95_water_us=round(stats(wet)["p95_ms"]*1000), **stats(trace["times"]))
    if trace["jam"] >= 0:
        result["jam_s"] = round(trace["jam"]/60, 3)
    if trace["failure"] >= 0:
        # Use differences of signed volume counters, not a single peak frame.
        i = (trace["failure"]+66)//6
        require(10 <= i < len(rows)-30, "release outside measurement window")
        before = (rows[i][9]-rows[i-10][9])/1e6
        after = (rows[i+30][9]-rows[i+20][9])/1e6
        require(after > before and rows[i+30][4]-rows[i+30][5] < trace["head"],
                "water did not accelerate and relieve the head")
        result.update(failure_s=round(trace["failure"]/60, 3), release_kn=round(trace["failure_n"]/1000, 3),
                      head_m=round(trace["head"], 3), before_m3_s=round(before, 3),
                      after_m3_s=round(after, 3))
    return result


def compare(rows):
    for device in DEVICES:
        empty, held, released = (rows[device, m] for m in MODES)
        require(held["initial_m3"] < empty["initial_m3"] and released["initial_m3"] < empty["initial_m3"],
                "no early restriction")
        require(held["net_m3"] < released["net_m3"] and held["bypass_m3"] > released["bypass_m3"],
                "no post-release flow recovery")


def load(root, film):
    runs = {}
    rows = {}
    for device in DEVICES:
        folder = device if film else device+"Timing"
        for mode in MODES[1:] if film else MODES:
            data = json.loads((root/folder/mode/"trace.json").read_text())
            require(data["film"] is film, "mixed capture and timing")
            rows[device, mode] = summary(device, mode, data)
            runs[device, mode] = data
    if not film:
        compare(rows)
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
        writer = csv.DictWriter(out, fieldnames=rows["Mac", "empty"], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows.values())
    if args.movie:
        from jam_movie import render
        _, films = load(args.root, True)
        args.movie.parent.mkdir(exist_ok=True, parents=True)
        render(args.root, args.movie, rows, films)


if __name__ == "__main__":
    main()
