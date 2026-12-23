"""Compare material slots, vertex streams and captures before reporting timings."""
import argparse
import csv
import json
from pathlib import Path
import re
from statistics import median

from adaptive_lab import CASES, validate
from adaptive_report import check
from projection_lab import BUILDS
from rockfall_report import require
from support_report import DEVICES

ORDERS = ("AB", "BA")
FIELDS = ("device", "fixture", "build", "order", "repeat", "vertices", "edit_us")


def mesh_signature(run):
    result = []
    for row in run:
        require(row["vertices"] > 0 and re.fullmatch("[0-9a-f]{64}", row["mesh"]),
                "missing vertex data")
        result.append((row["vertices"], row["mesh"]))
    return result


def compare_mesh(run, baseline):
    require(len(run) == len(baseline), "missing edit")
    for row, expected in zip(run, baseline):
        require((row["vertices"], row["mesh"]) == expected,
                f"material or vertex mismatch at tick {row['tick']}")


def frames(before, after):
    """Count byte matches and bound differences in decoded 8-bit RGB."""
    from PIL import Image, ImageChops, ImageStat

    identical, peak, worst_mean = 0, 0, 0.0
    for i in range(300):
        a, b = [folder/f"{i:04d}.jpg" for folder in (before, after)]
        with Image.open(a) as x, Image.open(b) as y:
            require(x.size == y.size == (1280, 720) and x.mode == y.mode == "RGB", "unexpected frame")
            if a.read_bytes() == b.read_bytes():
                identical += 1
                continue
            delta = ImageChops.difference(x, y)
            peak = max(peak, max(pair[1] for pair in delta.getextrema()))
            worst_mean = max(worst_mean, sum(ImageStat.Stat(delta).mean)/3)
    print(after, f"{identical}/300 identical JPEGs, max channel {peak}, worst mean {worst_mean:.6f}")


def collect(root, blocks=None):
    rows, reference, decisions, signatures, times = [], {}, {}, {}, {}
    for device in DEVICES:
        builds = {}
        for build in BUILDS:
            for order in (*ORDERS, "film"):
                folder = root/device/order/build/"adaptive"
                data = json.loads((folder/"trace.json").read_text())
                validate(data)
                require(data.get("blocks", False) == (blocks is not None), "wrong support experiment")
                require(data["trial"] == "adaptive" and data["film"] == (order == "film")
                        and data["platform"] == ("macOS" if device == "Mac" else "Android"),
                        f"wrong trace in {folder}")
                tag, digest = data["projection"].split("-")
                require(tag == build and re.fullmatch("[0-9a-f]{64}", digest)
                        and builds.setdefault(tag, digest) == digest, f"wrong build in {folder}")
                for case in data["cases"]:
                    kind = case["fixture"]
                    runs = [case["stages"]] if data["film"] else case["runs"]
                    base = reference.setdefault(kind, runs[0])
                    for i, run in enumerate(runs):
                        try:
                            policy = (kind, build) if blocks is not None else kind
                            check(run, base, data["film"], "adaptive", decisions.setdefault(policy, {}))
                            if blocks is not None:
                                blocks.observe(device, kind, build, order, i, run, base)
                            if data["film"]:
                                continue
                            if kind not in signatures:
                                signatures[kind] = mesh_signature(run)
                            compare_mesh(run, signatures[kind])
                        except ValueError as exc:
                            raise ValueError(f"{folder} {kind} run {i}: {exc}") from exc
                        costs = [r["rebuild_us"] for r in run]
                        times.setdefault((device, kind, build), []).append(costs)
                        rows.append((device, kind, build, order, i, sum(r["vertices"] for r in run), sum(costs)))
        require(builds["before"] != builds["after"], "both runs used the same library")
        folders = [root/device/"film"/b/"adaptive" for b in BUILDS]
        frames(*folders)
        repeat = root/device/"repeat"/"before"/"adaptive"
        if repeat.is_dir():
            control = json.loads((repeat/"trace.json").read_text())
            validate(control)
            require(control["projection"] == "before-" + builds["before"] and control["film"]
                    and control["trial"] == "adaptive" and control["platform"] == data["platform"],
                    "wrong repeat control")
            for case in control["cases"]:
                kind = case["fixture"]
                check(case["stages"], reference[kind], True, "adaptive",
                      decisions[(kind, "before") if blocks is not None else kind])
            frames(folders[0], repeat)
    return rows, times


def summarize(rows):
    runs, counts = {}, {}
    for device, kind, build, order, i, vertices, us in rows:
        key = device, kind, build, order, int(i)
        require(key not in runs and int(us) > 0 and int(vertices) > 0, "invalid repeat")
        require(counts.setdefault(kind, int(vertices)) == int(vertices), "different vertex count")
        runs[key] = int(us)
    expected = {(d, k, b, o, i) for d in DEVICES for k in CASES for b in BUILDS
                for o in ORDERS for i in range(6)}
    require(runs.keys() == expected, "incomplete matrix")
    stats = {}
    print("Device   Fixture      Before ms     After ms     Speedup")
    for device in DEVICES:
        for kind in (*CASES, "all"):
            group = CASES if kind == "all" else (kind,)
            for build in BUILDS:
                totals = [sum(runs[device, k, build, order, i] for k in group)
                          for order in ORDERS for i in range(6)]
                stats[device, kind, build] = median(totals)/1000
            before, after = [stats[device, kind, b] for b in BUILDS]
            print(f"{device:8} {kind:8} {before:12.3f} {after:12.3f} {before/after:10.2f}x")
    return stats


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("--csv", type=Path)
    parser.add_argument("--movie", type=Path)
    parser.add_argument("--study", choices=("1.2", "1.3"), default="1.2", help="Comparison labels for the movie")
    args = parser.parse_args()
    if args.source.is_file():
        if args.csv or args.movie:
            parser.error("Export requires raw captures")
        with args.source.open() as stream:
            reader = csv.reader(stream)
            require(next(reader) == list(FIELDS), "wrong header")
            summarize(reader)
        return
    rows, times = collect(args.source)
    stats = summarize(rows)
    if args.csv:
        with args.csv.open("w", newline="") as stream:
            writer = csv.writer(stream, lineterminator="\n")
            writer.writerow(FIELDS)
            writer.writerows(rows)
    if args.movie:
        from projection_movie import render
        render(args.source, args.movie, stats, times, args.study)


if __name__ == "__main__":
    main()
