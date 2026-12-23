"""Audit indirect draw counts, film agreement and timing coverage."""
import argparse
import csv
import json
from math import isfinite
from pathlib import Path
from statistics import median

from rockfall_report import require
from support_report import DEVICES
from surface_lab import ORDERS, SIDES, validate

MODES = ("cpu", "upload", "resident")
TIMERS = ("host_us", "frame_us", "draw_ms", "gpu_ns", "viewport_ns")
FIELDS = ["device", "order", "side", "mode", "block", "sample", *TIMERS]
AUDIT = ["device", "side", "intact", "breach", "section", "capacity", "overflow",
         "pairs", "max_rgb_mae", "breach_mae", "section_mae"]


def still(root, device, k, gpu, frame):
    return root/device/"film"/"cpu_first"/f"{96*k+48*gpu+frame:04d}.jpg"


def film_check(root, device, k):
    from PIL import Image, ImageChops, ImageStat

    errors = []
    # The first camera sample after switching views can still interpolate
    # from the previous pose. Compare the remaining 47 pairs, including edits.
    for frame in range(1, 48):
        crops = []
        for gpu in (False, True):
            with Image.open(still(root, device, k, gpu, frame)) as image:
                require(image.size == (1280, 720), "wrong capture resolution")
                crops.append(image.crop((430, 180, 850, 560)).convert("RGB"))
        diff = ImageChops.difference(*crops)
        errors.append(round(sum(ImageStat.Stat(diff).mean)/3, 5))
    return len(errors), max(errors), errors[15], errors[30]


def collect(root):
    rows, audit = [], []
    for device in DEVICES:
        def load(run, order):
            data = json.loads((root/device/run/order/"trace.json").read_text())
            validate(data)
            require(data["trial"] == order and data["film"] == (run == "film")
                    and data["platform"] == ("macOS" if device == "Mac" else "Android"), "wrong capture")
            return data["runs"]

        film = load("film", "cpu_first")
        for order in ORDERS:
            for k, case in enumerate(load(order, order)):
                n = case["side"]
                require(case["faces"] == film[k]["faces"], "different film geometry")
                if order == ORDERS[0]:
                    audit.append([device, n, *case["faces"], case["capacity"], case["overflow"],
                                  *film_check(root, device, k)])
                for s in case["samples"]:
                    rows.append([device, order, n, s["mode"], s["block"], s["sample"],
                                 *(s.get(key, 0) for key in TIMERS)])
    return rows, audit


def check_geometry(audit):
    seen, counts = set(), {}
    for d, side, intact, breach, section, capacity, overflow, pairs, *diff in audit:
        n = int(side)
        faces = tuple(map(int, (intact, breach, section)))
        require((d, n) not in seen and counts.setdefault(n, faces) == faces and
                min(faces) > 0 and max(faces) <= int(capacity) == 24*n*n and
                int(overflow) == n**3+2*n*n > int(capacity), "inconsistent geometry")
        require(int(pairs) == 47 and len(diff) == 3 and all(0 <= float(x) <= float(diff[0]) <= 3
                                                           for x in diff), "image mismatch")
        seen.add((d, n))
    require(seen == {(d, n) for d in DEVICES for n in SIDES}, "missing audit")
    return counts


def summarize(rows, audit):
    counts = check_geometry(audit)
    samples = {}
    for d, order, side, mode, block, index, *values in rows:
        key = (d, int(side), mode, order, int(block), int(index))
        require(key not in samples and len(values) == len(TIMERS), "duplicate or invalid sample")
        times = tuple(map(float, values))
        require(all(isfinite(t) and t > 0 for t in times[:3]), "invalid host or viewport time")
        require(all(isfinite(t) and (t == 0 if mode == "cpu" else t > 0) for t in times[3:]),
                "missing device timestamps")
        samples[key] = times
    expected = {(d, n, m, o, b, i) for d in DEVICES for n in SIDES for m in MODES
                for o in ORDERS for b in range(2) for i in range(12)}
    require(samples.keys() == expected, "incomplete measurement matrix")
    stats = {}
    print("Device   Side  Mode       Host ms   Frame ms   Viewport ms   Marker ms")
    for d in DEVICES:
        for n in SIDES:
            for mode in MODES:
                group = [samples[d, n, mode, o, b, i] for o in ORDERS for b in range(2) for i in range(12)]
                host, frame, draw, marker, viewport = map(median, zip(*group))
                if mode != "cpu":
                    require(0.7 < (viewport/1e6)/draw < 1.3, "timestamp scale mismatch")
                stats[d, n, mode] = host/1000, frame/1000, draw, marker/1e6
                print(f"{d:8} {n:4}  {mode:9} {host/1000:8.4f} {frame/1000:10.4f} "
                      f"{draw:13.4f} {marker/1e6:11.4f}")
    return stats, counts


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("--save", type=Path)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    files = [("measurements.csv", FIELDS), ("geometry.csv", AUDIT)]
    if (args.source/"Mac").is_dir():
        tables = collect(args.source)
    else:
        if args.save or args.movie:
            parser.error("Export requires raw captures")
        tables = []
        for name, header in files:
            with (args.source/name).open() as stream:
                reader = csv.reader(stream)
                require(next(reader) == header, "wrong CSV header")
                tables.append(list(reader))
    stats, counts = summarize(*tables)
    if args.save:
        args.save.mkdir(exist_ok=True, parents=True)
        for (name, header), table in zip(files, tables):
            with (args.save/name).open("w", newline="") as stream:
                writer = csv.writer(stream, lineterminator="\n")
                writer.writerow(header)
                writer.writerows(table)
    if args.movie:
        from surface_movie import render
        render(args.source, args.movie, stats, counts)


if __name__ == "__main__":
    main()
