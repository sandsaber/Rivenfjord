"""Report T against independent and retained readers in the same run groups."""
import argparse
import csv
from itertools import permutations
import json
from pathlib import Path
from statistics import median

from grouping_lab import SCENES, require
from grouping_report import decision, p95
from mine_report import DEVICES
from transient_lab import ARMS, MODES, validate

ORDERS = ["".join(order) for order in permutations(ARMS)]


def load(root, mode, device, film):
    data = json.loads((root/mode/"trace.json").read_text())
    validate(data)
    require(data["trial"] == mode and data["film"] == film and
            data["platform"] == ("macOS" if device == "Mac" else "Android"), "wrong source")
    return data


def saving(base, test):
    require(base > 0 and test > 0, "missing elapsed time")
    return 100*(base-test)/base


def compare(group, index):
    # Reuse the 4.7 gate. The first and last entries are baseline and
    # candidate. Preserve the actual order label for the balance check.
    pairs = []
    for order, totals, tails, openings in group:
        pairs.append([order, totals[index], totals[1-index], totals[2],
                      tails[index], tails[2], openings[index], openings[2]])
    base, _, transient, *stats = decision(pairs, ORDERS)
    return [base, transient, *stats]


def image_checks(root, summary, recheck=None, settled=None):
    """Keep the original captures even when publication fails the exact check."""
    from PIL import Image, ImageChops

    rows = [["run", "device", "scene", "left", "right", "identical", "total",
             "first_difference", "changed_pixels", "max_channel_delta"]]
    for session, devices, path in [("primary", DEVICES, root), ("repeat", ["A16"], recheck),
                                   ("settled", ["A16"], settled)]:
        if path is None:
            continue
        for device in devices:
            if session != "primary":
                for mode in MODES:
                    run = load(path/device, mode, device, True)
                    initial = load(root/device, mode, device, True)
                    for (_, a), (_, b) in zip(initial["frames"], run["frames"]):
                        require([r[:2] for r in a] == [r[:2] for r in b], "repeat state changed")
            for i, scene in enumerate(SCENES[:2]):
                tests = [(path, 0, 1), (path, 0, 2), (path, 1, 2)]
                if session == "repeat":
                    tests.extend((root, k, k) for k in range(3))
                for base, left, right in tests:
                    mismatches = []
                    pixels = peak = 0
                    for frame in range(i*72, i*72+72):
                        a = base/device/MODES[left]/f"{frame:04d}.jpg"
                        b = path/device/MODES[right]/a.name
                        if a.read_bytes() != b.read_bytes():
                            mismatches.append(frame)
                            with Image.open(a) as one, Image.open(b) as two:
                                delta = ImageChops.difference(one, two)
                                pixels += sum(any(p) for p in delta.getdata())
                                peak = max(peak, max(v for _, v in delta.getextrema()))
                    rows.append([session, device, scene, ARMS[left], ARMS[right], 72-len(mismatches),
                                 72, min(mismatches, default=""), pixels, peak])
                    if session == "primary" and mismatches:
                        for result in summary[1:]:
                            if result[:2] == [device, scene]:
                                result[-1] = False
    return rows


def collect(root, *, recheck=None, settled=None, timing_only=False):
    tables = {
        "summary": [["device", "scene", "baseline", "base_us", "t_us", "gain_pct", "min_pct", "max_pct",
                     "wins", "p95_regression_pct", "opening_regression_pct", "passed"]],
        "paired": [["device", "scene", "process", "sequence", "order", "a_us", "c_us", "t_us",
                    "a_minus_t_us", "c_minus_t_us", "gain_a_pct", "gain_c_pct"]],
        "frames": [["device", "scene", "process", "sequence", "order", "arm", "total_us", "p50_us",
                    "p95_us", "max_us", "opening_us", "face_bytes", "tracking_ns", "tracking_share_pct"]],
        "cpu": [["device", "scene", "process", "sequence", "order", "arm", "total_us", "masks_written",
                 "peak_payload_bytes", "snapshot_bytes", "journal_ns", "tracking_ns", "surface_collision_ns",
                 "support_ns", "water_ns", "reload_ns", "core_ns", "tracking_share_pct"]],
        "cold": [["device", "scene", "process", "arm", "setup_us"]],
        "models": [["device", "scene", "a_us", "c_us", "t_us", "gain_a_pct", "gain_c_pct",
                    "a_tracking_pct", "c_tracking_pct", "t_tracking_pct", "peak_retained_extra_bytes"]],
    }
    reference = None
    for device in (["Mac"] if timing_only else DEVICES):
        pairs = [[], []]
        samples = {name: [] for name in SCENES}
        for process, mode in enumerate(MODES[:2]):
            run = load(root/(device+"Timing"), mode, device, False)
            if reference is None:
                reference = run["audit"]
            require(reference == run["audit"], "audit drift")
            for name, costs in zip(SCENES, run["cold"]):
                for arm, cost in zip("R"+ARMS, costs):
                    tables["cold"].append([device, name, process, arm, cost])
            for seq, (index, cpu, draw) in enumerate(run["groups"]):
                order = ORDERS[index]
                for name, arms in zip(SCENES, cpu):
                    totals, shares, peaks = [], [], []
                    for arm, (total, rows) in zip(ARMS, arms):
                        sums = list(map(sum, zip(*rows)))
                        require(0 <= sums[13] <= total*1000, "invalid nested timer")
                        share = sums[13]/(total*10)
                        peak = max(r[10] for r in rows)
                        tables["cpu"].append([device, name, process, seq, order, arm, total,
                                              sums[9], peak, *sums[11:], round(share, 5)])
                        totals.append(total)
                        shares.append(share)
                        peaks.append(peak)
                    a, c, t = totals
                    samples[name].append([a, c, t, saving(a, t), saving(c, t), *shares, peaks[1]-peaks[2]])
                for i, arms in enumerate(draw):
                    prefix = [device, SCENES[i], process, seq, order]
                    totals, tails, openings = [], [], []
                    for arm, (total, rows) in zip(ARMS, arms):
                        cadence = [r[3] for r in rows]
                        opening = rows[(9, 10)[i]][2]
                        tracking = sum(r[4] for r in rows)
                        tables["frames"].append([*prefix, arm, total, median(cadence), p95(cadence),
                                                 max(cadence), opening, sum(r[1] for r in rows),
                                                 tracking, round(tracking/(total*10), 6)])
                        totals.append(total)
                        tails.append(p95(cadence))
                        openings.append(opening)
                    pairs[i].append((order, totals, tails, openings))
                    a, c, t = totals
                    tables["paired"].append([*prefix, a, c, t, a-t, c-t, round(saving(a, t), 4),
                                             round(saving(c, t), 4)])
        for name, values in samples.items():
            tables["models"].append([device, name, *[round(median(v), 4) for v in zip(*values)]])
        for i, group in enumerate(pairs):
            for baseline in (0, 1):
                tables["summary"].append([device, SCENES[i], ARMS[baseline], *compare(group, baseline)])
        if timing_only:
            continue
        films = [load(root/device, mode, device, True) for mode in MODES]
        for i, views in enumerate(zip(*(f["frames"] for f in films))):
            for _, rows in views:
                require([r[0] for r in rows] == reference[i] and
                        [r[1] for r in rows] == [r[1] for r in views[0][1]], "capture drift")
    if not timing_only:
        tables["images"] = image_checks(root, tables["summary"], recheck, settled)
    return tables


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", required=True, type=Path)
    parser.add_argument("--movie", type=Path)
    parser.add_argument("--recheck", type=Path, help="Separate A16 film repeat root")
    parser.add_argument("--repeat", type=Path, help="Separate Mac timing repeat root")
    parser.add_argument("--settled", type=Path, help="Separate A16 capture after eight initial draws")
    args = parser.parse_args()
    tables = collect(args.root, recheck=args.recheck, settled=args.settled)
    if args.repeat:
        extra = collect(args.repeat, timing_only=True)
        tables["repeat"] = extra["paired"]
        tables["repeat_frames"] = extra["frames"]
    args.save.mkdir(parents=True, exist_ok=True)
    for name, rows in tables.items():
        with (args.save/(name+".csv")).open("w", newline="") as out:
            csv.writer(out, lineterminator="\n").writerows(rows)
    if args.movie:
        from transient_movie import render
        render(args.root, args.movie, tables)
