"""Validate the three mine tours and summarize uncaptured frame intervals."""
import argparse
import csv
import json
from math import ceil
from pathlib import Path
from statistics import median

from mine_lab import SHOTS, validate
from rockfall_report import require

DEVICES = ("Mac", "A16", "S26")


def stats(samples):
    ordered = sorted(samples)
    n = len(ordered)
    return dict(frames=n, elapsed_us=sum(samples), fps=round(n*1e6/sum(samples), 2),
                median_ms=round(median(samples)/1000, 3),
                p95_ms=round(ordered[ceil(n*.95)-1]/1000, 3),
                max_ms=round(ordered[-1]/1000, 3))


def summary(device, data):
    validate(data)
    profile = "low" if device == "A16" else "high"
    require(data["platform"] == ("macOS" if device == "Mac" else "Android")
            and data["profile"] == profile and data["scale"] == (.75 if profile == "low" else 1),
            "wrong platform or quality")
    common = dict(device=device, profile=profile, scale=data["scale"],
                  samples=sum(p["samples"] for p in data["walk"].values()),
                  entry_m=round(data["entry"], 3), lamp_delta=round(data["lamp_delta"], 5))
    pooled = []
    for name, run in zip(SHOTS, data["runs"]):
        pooled.extend(run["frames"])
        yield dict(**common, shot=name, **stats(run["frames"]))
    yield dict(**common, shot="All", **stats(pooled))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    tours = {}
    for device in DEVICES:
        data = json.loads((args.root/device/"mine"/"trace.json").read_text())
        require(not args.movie or data["film"], "missing capture")
        tours[device] = list(summary(device, data))
        print(tours[device][-1])
    args.save.parent.mkdir(exist_ok=True, parents=True)
    with args.save.open("w", newline="") as out:
        writer = csv.DictWriter(out, fieldnames=tours["Mac"][0], lineterminator="\n")
        writer.writeheader()
        for rows in tours.values():
            writer.writerows(rows)
    if args.movie:
        from mine_movie import render
        args.movie.parent.mkdir(exist_ok=True, parents=True)
        render(args.root, tours, args.movie)


if __name__ == "__main__":
    main()
