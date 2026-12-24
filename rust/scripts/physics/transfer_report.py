"""Audit equivalent water states and summarize requested GPU buffer updates."""
import argparse
import csv
import json
from pathlib import Path
from statistics import median

from mine_report import DEVICES, stats
from rockfall_report import require
from transfer_lab import MODES, PHASES, STEPS, validate


def pair(device, runs, film):
    low = device == "A16"
    for mode in MODES:
        trace = runs[mode]
        validate(trace)
        require(trace["trial"] == mode and trace["film"] is film
                and trace["platform"] == ("macOS" if device == "Mac" else "Android")
                and trace["scale"] == (.75 if low else 1)
                and trace["capacity"] == (1024 if low else 2048), "wrong device or mode")
        require(trace["rejected"] == 0, "source throttled by particle budget")
    for key in ("rows", "outlets"):
        require(runs["full"][key] == runs["active"][key], "simulation changed between modes")


def summary(device, trace, phase):
    a, b = (0, STEPS) if phase == "route" else PHASES[phase]
    live = [r[0] for r in trace["rows"][a:b]]
    capacity = trace["capacity"]
    records = capacity*(b-a) if trace["trial"] == "full" else sum(live)
    return dict(device=device, mode=trace["trial"], phase=phase, capacity=capacity,
                peak=max(live), mean_live=round(sum(live)/len(live), 2),
                update_bytes=records*64, skipped=sum(n == 0 for n in live) if trace["trial"] == "active" else 0,
                median_water_us=median(trace["water_us"][a:b]), **stats(trace["times"][a:b]))


def load(root, film):
    groups = {}
    for device in DEVICES:
        path = root/(device if film else device+"Timing")
        runs = {mode: json.loads((path/mode/"trace.json").read_text()) for mode in MODES}
        pair(device, runs, film)
        groups[device] = runs
    return groups


def check_images(root, device):
    from PIL import Image, ImageChops, ImageStat

    errors = []
    for frame in range(STEPS//3):
        path = root/device
        with Image.open(path/"full"/f"{frame:04d}.jpg") as a, Image.open(path/"active"/f"{frame:04d}.jpg") as b:
            require(a.size == b.size == (1280, 720), "capture size changed")
            delta = ImageStat.Stat(ImageChops.difference(a, b))
            errors.append(sum(delta.mean)/3)
    print(device, "RGB mean absolute error out of 255", round(sum(errors)/len(errors), 5),
          "worst frame", round(max(errors), 5), "at", errors.index(max(errors)))
    require(max(errors) < 1, "inspect divergent rendered frames")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    timings = load(args.root, False)
    rows = [summary(device, timings[device][mode], phase)
            for device in DEVICES for phase in ("route", *PHASES) for mode in MODES]
    args.save.parent.mkdir(exist_ok=True, parents=True)
    with args.save.open("w", newline="") as out:
        writer = csv.DictWriter(out, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
    if args.movie:
        from transfer_movie import render
        films = load(args.root, True)
        for device in DEVICES:
            require(films[device]["active"]["rows"] == timings[device]["active"]["rows"],
                    "recording differs from timing run")
            check_images(args.root, device)
        args.movie.parent.mkdir(exist_ok=True, parents=True)
        render(args.root, args.movie, films, timings)


if __name__ == "__main__":
    main()
