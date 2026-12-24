"""Verify the frozen R&D 4.2 gates and keep each paired observation."""
import argparse
import csv
import json
from pathlib import Path
from statistics import median

from journal_lab import MODES
from journal_report import rows_for, summarize
from mine_report import DEVICES
from patch_lab import validate
from rockfall_report import require


def read(root, device, film):
    runs = {}
    for mode in MODES:
        folder = root/(device if film else device+"Timing")/mode
        data = json.loads((folder/"trace.json").read_text())
        require(data["film"] is film and data["trial"] == mode and
                data["platform"] == ("macOS" if device == "Mac" else "Android"), "wrong run")
        validate(data)
        runs[mode] = data
    return runs


def paired(rows, device):
    groups = {}
    for r in rows:
        if r["device"] == device:
            key = int(r["launch"]), r["order"]
            arms = groups.setdefault(key, {})
            require(r["arm"] not in arms, "duplicate arm")
            arms[r["arm"]] = r
    require(len(groups) == 12, "need twelve groups")
    for (launch, order), arms in groups.items():
        require(set(arms) == set("ABC"), "incomplete group")
        a, b, c = (arms[k] for k in "ABC")
        ta, tb, tc = (int(r["total_us"]) for r in (a, b, c))

        # With five intervals the nearest-rank p95 is the slowest interval.
        def p95(r):
            return max(int(r[f"tick{i}_us"]) for i in range(1, 6))

        yield dict(device=device, launch=launch, order=order, collect_us=tb-ta,
                   avoided_us=tb-tc, net_us=ta-tc, gain_pct=100*(ta-tc)/ta,
                   p95_regression_pct=100*(p95(c)-p95(a))/p95(a),
                   cart_regression_pct=100*(int(c["cart_us"])-int(a["cart_us"]))/int(a["cart_us"]))


def gate(pairs):
    gain = median(p["gain_pct"] for p in pairs)
    wins = sum(p["net_us"] > 0 for p in pairs)
    p95 = median(p["p95_regression_pct"] for p in pairs)
    cart = median(p["cart_regression_pct"] for p in pairs)
    return dict(paired_p95_pct=round(p95, 3), paired_cart_pct=round(cart, 3),
                min_gain_pct=round(min(p["gain_pct"] for p in pairs), 3),
                max_gain_pct=round(max(p["gain_pct"] for p in pairs), 3),
                promote=len(pairs) == 12 and gain >= 5 and wins >= 10 and p95 <= 5 and cart <= 5)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path, required=True, help="directory for three CSV files")
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    rows = [r for device in DEVICES for r in rows_for(device, read(args.root, device, False))]
    pairs = []
    stats = {}
    for device in DEVICES:
        group = list(paired(rows, device))
        stats[device] = dict(summarize(rows, device), **gate(group))
        pairs.extend(group)
    args.save.mkdir(exist_ok=True, parents=True)
    for name, values in (("measurements", rows), ("pairs", pairs), ("summary", list(stats.values()))):
        with (args.save/(name+".csv")).open("w", newline="") as stream:
            writer = csv.DictWriter(stream, fieldnames=values[0], lineterminator="\n")
            writer.writeheader()
            for row in values:
                writer.writerow({k: round(v, 5) if isinstance(v, float) else v for k, v in row.items()})
    if args.movie:
        from patch_movie import render
        films = {device: read(args.root, device, True) for device in DEVICES}
        args.movie.parent.mkdir(exist_ok=True, parents=True)
        render(args.root, args.movie, films, stats)


if __name__ == "__main__":
    main()
