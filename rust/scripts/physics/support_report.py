"""Verify the six captures and timed sequences, or summarize the published samples."""
import argparse
import csv
import json
from pathlib import Path
from statistics import median

from rockfall_report import require
from support_lab import TICKS, TRIALS, validate

DEVICES = {"Mac": "Mac", "A16": "Galaxy A16", "S26": "Galaxy S26 Ultra"}
ORDERS = ("AB", "BA")
WORK = ("affected", "flips", "checks", "detached")
METRICS = ("tick", "changed", "ns", "rebuild_us", *WORK)
FIELDS = ("device", "order", "trial", "repeat", *METRICS)


def read_trace(folder, device, trial, film):
    data = json.loads((folder/"trace.json").read_text())
    validate(data)
    require(data["platform"] == ("macOS" if device == "Mac" else "Android")
            and data["trial"] == trial and data["film"] == film, f"wrong trace in {folder}")
    require((data["samples"], data["initial"]) == (239580, 37442), "wrong tower")
    return data


def compare(run, reference, trial, film, work):
    pieces = []
    for i, (row, expected) in enumerate(zip(run, reference)):
        pieces.extend(expected["fragments"])
        require(row["digest"] == expected["digest"] and row["wall"] == expected["wall"]
                and row["fragments"] == (pieces if film else expected["fragments"]),
                f"geometry mismatch at tick {row['tick']}")
        require(row["cold"] == (trial == "incremental" and i == 0), "unexpected cold build")
        if not film:
            require(row["changed"] == expected["changed"] and row["rebuild_us"] > 0, "edit mismatch")
        if trial == "incremental":
            counts = tuple(row[key] for key in WORK)
            require(counts == work.setdefault(i, counts), "inconsistent repair work")


def collect(root):
    reference, work, samples = None, {}, []
    for device in DEVICES:
        for trial in TRIALS:
            for order in ORDERS:
                data = read_trace(root/device/order/trial, device, trial, False)
                for repeat, run in enumerate(data["runs"]):
                    if reference is None:
                        reference = run
                        require(run[-1]["wall"] == 32607 and len(run[-1]["fragments"]) == 1,
                                "missing final wall separation")
                    compare(run, reference, trial, False, work)
                    for row in run:
                        values = [row[key] if trial == "incremental" or key not in WORK[1:] else None
                                  for key in METRICS]
                        samples.append([device, order, trial, repeat, *values])
            film = read_trace(root/device/"film"/trial, device, trial, True)
            compare(film["stages"], reference, trial, True, work)
    return samples


def summarize(rows):
    runs = {(device, trial, order, i): [] for device in DEVICES for trial in TRIALS
            for order in ORDERS for i in range(6)}
    for device, order, trial, repeat, *values in rows:
        require(len(values) == len(METRICS), "wrong number of measurements")
        row = dict(zip(METRICS, [int(v) if v not in (None, "") else None for v in values]))
        require(row["ns"] > 0 and row["rebuild_us"] > 0, "missing timer")
        runs[device, trial, order, int(repeat)].append(row)
    require(all([r["tick"] for r in run] == TICKS for run in runs.values()), "incomplete sequence")
    stats = {}
    print("Device / trial       cold us   warm us   support ms   edit + rebuild ms")
    for device in DEVICES:
        for trial in TRIALS:
            group = [run for key, run in runs.items() if key[:2] == (device, trial)]
            cold = median(run[0]["ns"] for run in group)/1000
            warm = median(r["ns"] for run in group for r in run[1:])/1000
            total = median(sum(r["ns"] for r in run) for run in group)/1e6
            rebuild = median(sum(r["rebuild_us"] for r in run) for run in group)/1000
            print(f"{device:4} {trial:12} {cold:10.2f} {warm:9.2f} {total:12.3f} {rebuild:19.3f}")
            times = [median(r["ns"] for r in step)/1000 for step in zip(*group)]
            stats[device, trial] = total, times, group[0]
    return stats


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="capture directory or measurements.csv")
    parser.add_argument("--csv", type=Path)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    if args.source.is_file():
        if args.movie or args.csv:
            parser.error("Export requires raw traces")
        with args.source.open() as stream:
            reader = csv.reader(stream)
            require(next(reader) == list(FIELDS), "wrong CSV header")
            summarize(reader)
        return
    rows = collect(args.source)
    stats = summarize(rows)
    if args.csv:
        with args.csv.open("w", newline="") as stream:
            writer = csv.writer(stream, lineterminator="\n")
            writer.writerow(FIELDS)
            writer.writerows(rows)
    if args.movie:
        from support_movie import render
        render(args.source, args.movie, stats, DEVICES, TRIALS, TICKS)


if __name__ == "__main__":
    main()
