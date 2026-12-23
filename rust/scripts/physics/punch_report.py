"""Check geometry, contact observations and CPU costs for the punch study."""
import argparse
import csv
import json
from pathlib import Path
from statistics import median

from punch_lab import CUTS, TRIALS, validate
from rockfall_report import require
from slice_report import ORDERS
from support_report import DEVICES

METRICS = "us upload pump peak worker bytes swaps raw saved interim".split()
FIELDS = ["device", "order", "trial", "repeat", "cut", *METRICS]
PHYSICS = "device trial cut pieces boxes hits contacts escaped clear_count".split()


def compare(r, ref):
    for key in ("case", "stroke", "pieces", "sizes", "before", "wall", "parent", "fragments", "hashes"):
        require(r[key] == ref[key], "different final output: " + key)
    require(r["final"] - r["interim"] == ref["final"] - ref["interim"], "final geometry mismatch")
    expected = len(r["sizes"]) + int(not r["interim"])
    require(len(r["hashes"]) == expected, "missing mesh hash")


def collect(root):
    reference, rows, films = {}, [], []
    for device in DEVICES:
        for trial in TRIALS:
            for order in (*ORDERS, "film"):
                folder = root/device/order/trial
                data = json.loads((folder/"trace.json").read_text())
                validate(data)
                require(data["trial"] == trial and data["film"] == (order == "film")
                        and data["platform"] == ("macOS" if device == "Mac" else "Android"), "wrong run")
                for i, run in enumerate(data["runs"]):
                    for cut, r in enumerate(run):
                        compare(r, reference.setdefault(cut, r))
                        if data["film"]:
                            films.append([device, trial, cut, *(r[k] for k in PHYSICS[3:])])
                        else:
                            rows.append([device, order, trial, i, cut, *(r[k] for k in METRICS)])
    return rows, films


def contacts(rows, trials=TRIALS):
    results = {}
    for device, trial, cut, *values in rows:
        key = device, trial, int(cut)
        pieces, boxes, hits, events, centres, clear = map(int, values)
        require(key not in results and pieces == (8 if key[2] == 0 else 6)
                and boxes > 0 and 0 < hits <= events and 0 <= centres <= pieces
                and 0 <= clear <= pieces, "invalid contact observation")
        results[key] = clear
    require(results.keys() == {(d, t, c) for d in DEVICES for t in trials for c in range(len(CUTS))},
            "incomplete film matrix")
    return results


def summarize(rows, films):
    cleared = contacts(films)
    runs, geometry, final, stats = {}, {}, {}, {}
    for device, order, trial, repeat, cut, *values in rows:
        c = int(cut)
        key = device, trial, order, int(repeat), c
        require(len(values) == len(METRICS), 'missing metric')
        m = dict(zip(METRICS, map(int, values)))
        require(key not in runs and min(m.values()) >= 0 and min(m["us"], m["upload"]) > 0
                and m["peak"] <= m["pump"], "invalid timing")
        require((m["bytes"] > 0) == (trial == "deferred") and
                (m["swaps"] > 0) == (m["saved"] > 0) and
                (m["interim"] > 0) == (c == 1), "invalid reduction")
        signature = tuple(m[k] for k in ("raw", "saved", "interim", "swaps", "bytes"))
        require(geometry.setdefault((trial, c), signature) == signature, "inconsistent work")
        count = m["raw"]-m["saved"]-m["interim"]
        require(count > 0 and final.setdefault(c, count) == count, "different final triangle count")
        runs[key] = m
    expected = {(d, t, o, i, c) for d in DEVICES for t in TRIALS for o in ORDERS
                for i in range(6) for c in range(len(CUTS))}
    require(runs.keys() == expected, "incomplete timing matrix")
    print("Device   Trial         Cut ms   +Upload   +Pump   Worker   Peak pump   Fully clear")
    for d in DEVICES:
        for t in TRIALS:
            batches = [[runs[d, t, o, i, c] for c in range(len(CUTS))] for o in ORDERS for i in range(6)]
            stats[d, t] = [median(m["us"] for m in group)/1000 for group in zip(*batches)]
            times = [median(sum(m[k] for m in group for k in metrics)/1000 for group in batches)
                     for metrics in (["us"], ["us", "upload"], ["us", "upload", "pump"], ["worker"])]
            peak = max(m["peak"] for group in batches for m in group)/1000
            pieces = [cleared[d, t, c] for c in range(len(CUTS))]
            print(f"{d:8} {t:10}", *(f"{v:8.3f}" for v in times), f"{peak:9.3f}", pieces, sum(pieces))
    return stats, cleared


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("--save", type=Path)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    files = [("measurements.csv", FIELDS), ("contacts.csv", PHYSICS)]
    if (args.source/"Mac").is_dir():
        rows = collect(args.source)
    else:
        if args.save or args.movie:
            parser.error("Export requires raw captures")
        rows = []
        for name, header in files:
            with (args.source/name).open() as stream:
                reader = csv.reader(stream)
                require(next(reader) == header, "wrong CSV header")
                rows.append(list(reader))
    stats, cleared = summarize(*rows)
    if args.save:
        args.save.mkdir(exist_ok=True, parents=True)
        for (name, header), table in zip(files, rows):
            with (args.save/name).open("w", newline="") as stream:
                writer = csv.writer(stream, lineterminator="\n")
                writer.writerow(header)
                writer.writerows(table)
    if args.movie:
        from punch_movie import render
        render(args.source, args.movie, stats, cleared)


if __name__ == "__main__":
    main()
