"""Validate all three policies and summarize per-sequence costs."""
import argparse
import csv
import json
from collections import defaultdict
from pathlib import Path
from statistics import median

from adaptive_lab import CASES, TICKS, TRIALS, validate
from rockfall_report import require
from support_report import DEVICES

ORDERS = ("ABC", "CBA")
FIELDS = ("device", "fixture", "trial", "order", "repeat", "support_ns", "edit_us", "cut14_ns")


def path(row, trial):
    if trial == "full":
        require(not row["cold"] and not row["fallback"], "indexed control")
        return "full"
    if row["fallback"]:
        require(trial == "adaptive" and not row["cold"]
                and row["fallback"] in ("dense", "budget", "cooldown"), "invalid fallback")
        return row["fallback"]
    return "build" if row["cold"] else "repair"


def check(run, baseline, film, trial, decisions):
    pieces = []
    for row, expected in zip(run, baseline):
        pieces.extend(expected["fragments"])
        tick = row["tick"]
        require(row["wall"] == expected["wall"] and row["digest"] == expected["digest"]
                and row["fragments"] == (pieces if film else expected["fragments"]),
                f"geometry mismatch at {tick}")
        if not film:
            require(row["changed"] == expected["changed"] > 0 and row["rebuild_us"] > 0,
                    f"invalid edit at {tick}")
        work = (path(row, trial), row["affected"], row["checks"])
        require(decisions.setdefault(tick, work) == work, f"policy mismatch at {tick}")


def collect(root):
    reference, decisions, times, rows = {}, defaultdict(dict), defaultdict(list), []
    for device in DEVICES:
        for trial in TRIALS:
            for order in (*ORDERS, "film"):
                film = order == "film"
                folder = root/device/order/trial
                data = json.loads((folder/"trace.json").read_text())
                validate(data)
                require(data["platform"] == ("macOS" if device == "Mac" else "Android")
                        and data["trial"] == trial and data["film"] == film, f"wrong trace in {folder}")
                for case in data["cases"]:
                    kind = case["fixture"]
                    runs = [case["stages"]] if film else case["runs"]
                    size = case["samples"], case["initial"]
                    initial, baseline = reference.setdefault(kind, (size, runs[0]))
                    require(size == initial and len(baseline[-1]["fragments"]) == 1, f"bad {kind} release")
                    if kind != "tower":
                        require(not any(r["fragments"] for r in baseline[:-1]), "early separation")
                    for i, run in enumerate(runs):
                        try:
                            check(run, baseline, film, trial, decisions[kind, trial])
                        except ValueError as exc:
                            raise ValueError(f"{folder} {kind} run {i}: {exc}") from exc
                        if not film:
                            times[device, kind, trial].append([r["ns"] for r in run])
                            rows.append((device, kind, trial, order, i, sum(r["ns"] for r in run),
                                         sum(r["rebuild_us"] for r in run), run[13]["ns"]))
    for kind in CASES:
        choices = [choice[0] for choice in decisions[kind, "adaptive"].values()]
        print(kind, reference[kind][0], " ".join(choices))
        if kind == "tower":
            require(choices == ["build"] + ["repair"]*16, "unexpected tower policy")
        elif kind == "solid":
            require(choices == ["dense"]*17, "unexpected solid policy")
        else:
            require("budget" in choices and "repair" in choices, "missing switch")
    return rows, decisions, times


def summarize(rows):
    runs = {}
    for device, kind, trial, order, i, ns, us, cut in rows:
        key = device, kind, trial, order, int(i)
        values = int(ns), int(us), int(cut)
        require(key not in runs and min(values) > 0 and values[2] <= values[0], "bad run")
        runs[key] = values
    expected = {(d, k, t, o, i) for d in DEVICES for k in CASES for t in TRIALS
                for o in ORDERS for i in range(6)}
    require(runs.keys() == expected, "incomplete run matrix")
    stats = {}
    for device in DEVICES:
        for kind in (*CASES, "all"):
            group = CASES if kind == "all" else (kind,)
            for trial in TRIALS:
                sums = [tuple(map(sum, zip(*(runs[device, k, trial, o, i] for k in group))))
                        for o in ORDERS for i in range(6)]
                ns, us, cut = map(median, zip(*sums))
                stats[device, kind, trial] = ns/1e6, us/1000, cut/1000
            totals = [stats[device, kind, t][0] for t in TRIALS]
            print(f"{device:4} {kind:7}", *(f"{v:7.3f}" for v in totals),
                  f"  full/adaptive {totals[0]/totals[2]:.2f}x")
    return stats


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
            require(next(reader) == list(FIELDS), "wrong header")
            summarize(reader)
        return
    rows, decisions, times = collect(args.source)
    stats = summarize(rows)
    if args.csv:
        with args.csv.open("w", newline="") as stream:
            writer = csv.writer(stream, lineterminator="\n")
            writer.writerow(FIELDS)
            writer.writerows(rows)
    if args.movie:
        from adaptive_movie import render
        render(args.source, args.movie, stats, decisions, times)


if __name__ == "__main__":
    main()
