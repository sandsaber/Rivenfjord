"""Audit device dumps and report paired times for identical visible faces."""
import argparse
import csv
from itertools import permutations
import json
from pathlib import Path
from statistics import median

from face_lab import ARMS, MODES, check_policies, require, validate
from grouping_report import decision, p95
from mine_report import DEVICES

ORDERS = ["".join(order) for order in permutations(ARMS)]
SCENES = ("castle", "mine")


def load(path, device, mode, film):
    data = json.loads((path/mode/"trace.json").read_text())
    validate(data)
    require(data["trial"] == mode and data["film"] == film and
            data["platform"] == ("macOS" if device == "Mac" else "Android"), "wrong source")
    return data


def images(root, device, scene):
    from PIL import Image, ImageChops

    first = SCENES.index(scene)*72
    for arm, mode in zip(ARMS[1:], MODES[1:]):
        changed, pixels, peak = [], 0, 0
        for i in range(first, first+72):
            a = root/device/MODES[0]/f"{i:04d}.jpg"
            b = root/device/mode/a.name
            if a.read_bytes() != b.read_bytes():
                with Image.open(a) as ref, Image.open(b) as actual:
                    delta = ImageChops.difference(ref, actual)
                    changed.append(i)
                    pixels += sum(any(p) for p in delta.getdata())
                    peak = max(peak, max(v for _, v in delta.getextrema()))
        yield [device, scene, arm, 72-len(changed), len(changed), pixels, peak,
               " ".join(map(str, changed))]


def replay_stats(run, scene):
    total, frames, setup, initial, size, writes, upload = run
    intervals = [r[3] for r in frames]
    metrics = [r[1] for r in frames if r[1]]
    sums = list(map(sum, zip(*metrics)))
    opening = frames[(9, 10)[scene]][2]
    return [total, median(intervals), p95(intervals), max(intervals), opening,
            size, writes, setup, initial[7], max(m[1] for m in metrics), max(m[1]-m[0] for m in metrics),
            max(m[11] for m in metrics), sums[2], sums[3], sums[4], sums[5], sums[8], sums[9], sums[10],
            sums[12], sums[13], sums[14], upload, sum(f[4] for f in frames)]


def collect(root):
    tables = {
        "summary": [["device", "scene", "arm", "full_us", "candidate_us", "gain_pct", "min_pct", "max_pct",
                     "wins", "p95_regression_pct", "opening_regression_pct", "timing_pass", "image_pass", "passed"]],
        "paired": [["device", "scene", "process", "sequence", "order", "full_us", "partial_us", "adaptive_us",
                    "partial_gain_pct", "adaptive_gain_pct"]],
        "runs": [["device", "scene", "process", "sequence", "order", "arm", "total_us", "p50_us", "p95_us",
                  "max_us", "opening_us", "bytes", "writes", "setup_us", "initial_bytes", "peak_capacity",
                  "peak_spare", "peak_cache_bytes", "generated", "relocated", "dirty_slots", "merged_runs",
                  "growths", "rebuilds", "fallbacks", "build_bridge_us", "pack_allocate_us", "enqueue_us",
                  "rd_update_us", "core_ns"]],
        "steps": [["scene", "arm", "step", "active", "capacity", "generated", "relocated", "dirty_slots",
                   "merged_runs", "writes", "bytes", "grew", "rebuilt", "fallback"]],
        "images": [["device", "scene", "arm", "identical", "different", "changed_pixels", "max_delta", "indices"]],
    }
    work, events = {}, {}
    for device in DEVICES:
        pairs = [[], []]
        for process, mode in enumerate(MODES[:2]):
            data = load(root/(device+"Timing"), device, mode, False)
            for seq, (idx, scenes) in enumerate(data["groups"]):
                for i, arms in enumerate(scenes):
                    scene = SCENES[i]
                    key = [device, scene, process, seq, ORDERS[idx]]
                    stats = []
                    for arm, run in zip(ARMS, arms):
                        r = replay_stats(run, i)
                        stats.append(r)
                        tables["runs"].append([*key, arm, *r])
                        for tick, (event, m, *_) in enumerate(run[1], 1):
                            require(events.setdefault((i, tick), event) == event, "event mismatch")
                            if m:
                                k = scene, arm, tick
                                require(work.setdefault(k, m[:11]) == m[:11], "range or capacity drift")
                    pairs[i].append((ORDERS[idx], stats))
                    f, p, h = (r[0] for r in stats)
                    tables["paired"].append([*key, f, p, h, round(100*(f-p)/f, 4), round(100*(f-h)/f, 4)])
        films = [load(root/device, device, mode, True) for mode in MODES]
        for i, scene in enumerate(SCENES):
            draws = [film["frames"][i] for film in films]
            check_policies(draws)
            for arm, run in zip(ARMS, draws):
                for tick, (event, m, *_) in enumerate(run[1], 1):
                    require(events[i, tick] == event and work.get((scene, arm, tick), []) == m[:11],
                            "capture drift")
            for j, image_row in enumerate(images(root, device, scene), 1):
                tables["images"].append(image_row)
                group = [[order, r[0][0], r[3-j][0], r[j][0], r[0][2], r[j][2], r[0][4], r[j][4]]
                         for order, r in pairs[i]]
                f, _, candidate, *scores = decision(group, ORDERS)
                exact = image_row[4] == 0
                tables["summary"].append([device, scene, ARMS[j], f, candidate, *scores, exact,
                                          scores[-1] and exact])
    for key, row in work.items():
        tables["steps"].append([*key, *row])
    return tables


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", required=True, type=Path)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    tables = collect(args.root)
    args.save.mkdir(parents=True, exist_ok=True)
    for name, rows in tables.items():
        with (args.save/(name+".csv")).open("w", newline="") as out:
            csv.writer(out, lineterminator="\n").writerows(rows)
    if args.movie:
        from face_movie import render
        render(args.root, args.movie, tables)
