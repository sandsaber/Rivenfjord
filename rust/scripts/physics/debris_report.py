"""Audit device runs and replay a spawn budget using completed measurements."""
import argparse
import csv
import json
from math import ceil, radians, tan
from pathlib import Path
from statistics import median

from debris_lab import CASES, validate
from rockfall_report import require
from support_report import DEVICES

FIELDS = ("device trial pitch_mm sites collide fragments buffer_bytes frames fps median_us p95_us "
          "p99_us worst_us peak_pairs impulse_pairs floor_hits speed_clamps clipped invalid "
          "peak_moving end_moving peak_airborne min_triangles coverage").split()
PRESETS = {
    # distance (m), lateral speed (m/s), available MiB for this effect, hot
    "near": (6, 0, 160, False),
    "far": (40, 0, 160, False),
    "moving": (6, 6, 160, False),
    "tight": (6, 0, 8, False),
    "hot": (6, 0, 160, True),
}


def buffer_bytes(count):
    grid = 512 if count > 262144 else (256 if count > 32768 else 128)
    return (32*2+4+64)*count + 4*16*grid**2 + 180*32


def choose(candidates, distance, speed, mib, hot):
    """Select one uniform pitch before launch. Never change a live fragment."""
    pixel = 2000*distance*tan(radians(43/2))/720
    min_mm = max(pixel, 1000*speed/120, 64 if hot else 0)
    eligible = [r for r in candidates if r["sites"] == 16 and r["collide"]
                and r["pitch_mm"] >= min(64, min_mm) and r["buffer_bytes"] <= mib*2**20
                and r["p95_us"] <= 1e6/30]
    return min(eligible, key=lambda r: r["pitch_mm"], default=None)


def summary(device, trial, run):
    mm, _, sites, collide = run["spec"]
    n = run["count"]
    frames = sorted(run["frames_us"])
    moving, pairs, hit, floor, clipped, invalid, limited, air = (run["ticks"][i::8] for i in range(8))
    values = [device, trial, mm, sites, int(collide), n, buffer_bytes(n), len(frames),
              round(1e6*len(frames)/sum(frames), 2), median(frames),
              frames[ceil(.95*len(frames))-1], frames[ceil(.99*len(frames))-1], max(frames),
              max(pairs), sum(hit), sum(floor), sum(limited), sum(clipped), sum(invalid),
              max(moving), moving[-1], max(air), min(run["triangles"]), run["changed_pixels"]]
    return dict(zip(FIELDS, values))


def collect(root, failed):
    rows = []
    shots = {}
    for device in DEVICES:
        for trial in CASES:
            if device in failed and trial == "surge":
                require(not (root/device/"timed"/trial/"trace.json").exists(), "unexpected surge data")
                continue
            for film in [False, True] if trial != "detail" else [False]:
                folder = root/device/("film" if film else "timed")/trial
                report = json.loads((folder/"trace.json").read_text())
                validate(report)
                require(report["trial"] == trial and report["film"] == film and
                        report["platform"] == ("macOS" if device == "Mac" else "Android"), "wrong capture")
                if film:
                    require(len(list(folder.glob("*.jpg"))) == 90*len(CASES[trial]), "missing images")
                for i, run in enumerate(report["runs"]):
                    if film:
                        shots[device, run["count"]] = (folder, i*90, run["ticks"])
                    else:
                        rows.append(summary(device, trial, run))
    return rows, shots


def replay(rows, failed):
    expected = {(d, trial, mm, sites, int(collide), 2*width**3*sites) for d in DEVICES
                for trial, cases in CASES.items() for mm, width, sites, collide in cases
                if trial != "surge" or d not in failed}
    for r in rows:
        key = tuple(r[k] for k in ("device","trial","pitch_mm","sites","collide","fragments"))
        require(key in expected, "wrong or duplicate workload")
        expected.remove(key)
        n = r["fragments"]
        require(r["frames"] == 180 and r["buffer_bytes"] == buffer_bytes(n) and
                0 < r["median_us"] <= r["p95_us"] <= r["p99_us"] <= r["worst_us"] and
                0 < r["fps"] and r["min_triangles"] >= 8*n and 0 < r["coverage"] <= 8192 and
                (r["pitch_mm"] < 16 or r["coverage"] >= 100),
                "invalid frame evidence")
        require(r["clipped"] == r["invalid"] == 0 and n == r["peak_moving"] and
                0 <= r["end_moving"] <= n and n//2 < r["peak_airborne"] <= n and
                0 <= r["peak_pairs"] and 0 <= r["impulse_pairs"] and
                bool(r["peak_pairs"]) == bool(r["impulse_pairs"]) == bool(r["collide"]),
                "invalid contact evidence")
    require(not expected, "incomplete comparison")
    decisions = []
    for device in DEVICES:
        samples = [r for r in rows if r["device"] == device]
        for scenario, inputs in PRESETS.items():
            choice = choose(samples, *inputs)
            decisions.append([device, scenario, choice["pitch_mm"] if choice else 0,
                              choice["fragments"] if choice else 0])
    return decisions


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("--failed-surge", action="append", choices=DEVICES, default=[])
    parser.add_argument("--save", type=Path)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    if args.source.is_file():
        if args.movie or args.save:
            parser.error("Export requires raw device runs")
        with args.source.open() as stream:
            reader = csv.DictReader(stream)
            require(reader.fieldnames == FIELDS, "wrong table")
            rows = [{k: v if k in ("device","trial") else float(v) for k,v in r.items()} for r in reader]
    else:
        rows, shots = collect(args.source, args.failed_surge)
    decisions = replay(rows, args.failed_surge)
    for r in rows:
        print(r["device"],r["trial"],int(r["fragments"]),r["fps"],r["p95_us"]/1000,int(r["peak_pairs"]))
    for d, scenario, mm, n in decisions:
        print(d, scenario, int(mm), int(n))
    if args.save:
        args.save.mkdir(exist_ok=True, parents=True)
        with (args.save/"results.csv").open("w", newline="") as stream:
            writer = csv.DictWriter(stream, FIELDS, lineterminator="\n")
            writer.writeheader()
            writer.writerows(rows)
    if args.movie:
        from debris_movie import render
        render(args.movie, rows, shots, decisions)


if __name__ == "__main__":
    main()
