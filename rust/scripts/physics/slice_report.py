"""Compare cut ownership, triangle counts and cost across the three policies."""
import argparse
import csv
import json
from pathlib import Path
from statistics import median

from rockfall_report import require
from slice_lab import CUTS, TRIALS, validate
from support_report import DEVICES

ORDERS = ("ABC", "CBA")
FIELDS = ("device", "order", "trial", "repeat", "cut", "us", "triangles", "interior",
          "cut_pieces", "other_pieces", "removed")


def compare(row, ref, trial):
    for key in ("case", "stroke", "before", "wall", "parent", "pieces"):
        require(row[key] == ref[key], "different cut " + key)
    n = ref["pieces"]
    require(row["fragments"][n:] == ref["fragments"][n:], "different support release")
    if trial == "voronoi":
        require(row["fragments"][:n] != ref["fragments"][:n], "no change in partition")
    else:
        for key in ("fragments", "sizes", "exterior"):
            require(row[key] == ref[key], "simplification changed " + key)
        saved = ref["triangles"] - row["triangles"]
        require(saved == ref["interior"] - row["interior"] >= 0, "unexpected reduction")


def collect(root):
    reference, results, rows = {}, {}, []
    for device in DEVICES:
        for trial in TRIALS:
            for order in (*ORDERS, "film"):
                folder = root/device/order/trial
                data = json.loads((folder/"trace.json").read_text())
                validate(data)
                require(data["trial"] == trial and data["film"] == (order == "film")
                        and data["platform"] == ("macOS" if device == "Mac" else "Android"), "wrong run")
                for i, run in enumerate(data["runs"]):
                    require(run[2]["before"] == run[1]["wall"], "second cut lost the first")
                    for cut, row in enumerate(run):
                        compare(row, reference.setdefault(cut, row), trial)
                        output = {k: v for k, v in row.items() if k != "us"}
                        require(results.setdefault((trial, cut), output) == output,
                                f"non-repeatable output at {folder}, cut {cut}")
                        if not data["film"]:
                            rows.append((device, order, trial, i, cut, row["us"], row["triangles"],
                                         row["interior"], row["pieces"], len(row["sizes"])-row["pieces"],
                                         sum(row["sizes"])))
    return rows


def summarize(rows):
    runs, geometry, removed = {}, {}, {}
    for device, order, trial, repeat, cut, us, *metrics in rows:
        key = device, trial, order, int(repeat), int(cut)
        require(key not in runs and int(us) > 0 and len(metrics) == 5, "invalid repeat")
        counts = tuple(map(int, metrics))
        require(geometry.setdefault((trial, int(cut)), counts) == counts, "geometry changed")
        require(removed.setdefault(int(cut), counts[-1]) == counts[-1], "material changed")
        runs[key] = int(us)
    expected = {(d, t, o, i, c) for d in DEVICES for t in TRIALS for o in ORDERS
                for i in range(6) for c in range(len(CUTS))}
    require(runs.keys() == expected, "incomplete measurement matrix")
    stats = {}
    print("Device   Trial         Four cuts (ms)   Triangles    Interior")
    for device in DEVICES:
        for trial in TRIALS:
            times = [[runs[device, trial, o, i, c] for c in range(len(CUTS))]
                     for o in ORDERS for i in range(6)]
            stats[device, trial] = [median(series)/1000 for series in zip(*times)]
            total = median(map(sum, times))/1000
            counts = [geometry[trial, c] for c in range(len(CUTS))]
            print(f"{device:8} {trial:10} {total:16.3f} {sum(v[0] for v in counts):11} {sum(v[1] for v in counts):11}")
    return stats, geometry


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("--csv", type=Path)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    if args.source.is_file():
        if args.csv or args.movie:
            parser.error("Export requires raw captures")
        with args.source.open() as stream:
            reader = csv.reader(stream)
            require(next(reader) == list(FIELDS), "wrong CSV header")
            summarize(reader)
        return
    rows = collect(args.source)
    stats, geometry = summarize(rows)
    if args.csv:
        with args.csv.open("w", newline="") as stream:
            writer = csv.writer(stream, lineterminator="\n")
            writer.writerow(FIELDS)
            writer.writerows(rows)
    if args.movie:
        from slice_movie import render
        render(args.source, args.movie, stats, geometry)


if __name__ == "__main__":
    main()
