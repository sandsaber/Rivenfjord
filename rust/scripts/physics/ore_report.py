"""Check the nine timed runs and the independent film takes."""
import argparse
import csv
import json
from pathlib import Path
from statistics import median

from mine_report import DEVICES, stats
from ore_lab import TRIALS, validate
from rockfall_report import require


def summary(device, trial, data):
    validate(data)
    profile = "low" if device == "A16" else "high"
    require(data["trial"] == trial and data["platform"] == ("macOS" if device == "Mac" else "Android")
            and data["profile"] == profile and data["scale"] == (.75 if profile == "low" else 1),
            "wrong shot, platform or quality")
    row = data["checks"][-1]
    pick = data["pick_us"][:7]
    return dict(device=device, trial=trial, profile=profile, mined=data["events"][6][2],
                gold=data["events"][6][3], released=data["released"], fallen=row[1],
                drop_m=round(row[2], 3), blocked=int(row[5]), pick_ms=round(median(pick)/1000, 3),
                max_pick_ms=max(pick)/1000, **stats(data["times"]))


def read(root, folder, trial, film):
    data = json.loads((root/folder/trial/"trace.json").read_text())
    require(data["film"] is film, "timing and capture must be separate")
    return data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    rows = []
    for device in DEVICES:
        for trial in TRIALS:
            data = read(args.root, device+"Timing", trial, False)
            rows.append(summary(device, trial, data))
            print(rows[-1])
    args.save.parent.mkdir(exist_ok=True, parents=True)
    with args.save.open("w", newline="") as out:
        writer = csv.DictWriter(out, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
    if args.movie:
        from ore_movie import render
        for device in DEVICES:
            shot = read(args.root, device, "ore", True)
            summary(device, "ore", shot)
        summary("Mac", "held", read(args.root, "Control", "held", True))
        args.movie.parent.mkdir(exist_ok=True, parents=True)
        render(args.root, args.movie, {r["device"]: r for r in rows if r["trial"] == "ore"}, shot["events"])


if __name__ == "__main__":
    main()
