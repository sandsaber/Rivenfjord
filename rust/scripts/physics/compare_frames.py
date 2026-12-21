"""Verify matching workloads, summarize save pauses, and stack two real captures."""
import argparse
import csv
import json
from pathlib import Path
import re
import subprocess
import tempfile
from statistics import median

from compare_link import movie
from record_live import PORTS, receipts


def trial(path):
    result = json.loads((path/"frames.json").read_text())
    assert result.pop("receipts") == receipts(path)
    variant = result["Mac"]["variant"]
    assert variant == result["A16"]["variant"]
    log = (path/"server.log").read_text()
    assert "REJECT peer=" not in log and "SAVE_SKIP" not in log and "acks=522 " in log
    hits = re.findall(r"SPLIT peer=\d+ tick=(\d+) revision=\d+ host=\d+ generation=\d+ member=(\d+)", log)
    assert [int(m) for _, m in hits] == [128, 92, 102]
    times = re.findall(r"COMMIT tick=(\d+) slot=\d+ write_ms=([\d.]+)", log)
    assert len(times) == 10 and sorted(int(t) for t,_ in times) == [int(t) for t,_ in times]
    wall, pause = re.search(r"TIMING wall_ms=([\d.]+) save_ms=([\d.]+)", log).groups()
    stats = dict(wall_ms=float(wall), total_owner_ms=float(pause), hit_ticks=[int(t) for t,_ in hits],
                 writes_ms=[float(ms) for _, ms in times], slot_bytes=(path/"world/b.rvj").stat().st_size)
    saves = re.findall(r"SAVE tick=(\d+) main_ms=([\d.]+) wait_ms=([\d.]+) required=(\d)", log)
    if variant == "after":
        assert [t for t,*_ in saves] == [t for t,_ in times]
        stats["periodic_ms"] = [float(ms) for _,ms,_,required in saves if required == "0"]
        stats["barrier_ms"] = [float(ms) for _,ms,_,required in saves if required == "1"]
        stats["static_bytes"] = (path/"world/b.static.rvj").stat().st_size
    else:
        assert not saves
    result.update(server=stats, final=receipts(path)["final_crc32c"])
    return result


def recording(folder):
    assert trial(folder)["record"]
    rows = {}
    for name in PORTS:
        with (folder/name/"times.csv").open() as f:
            frames = [tuple(map(int, row)) for row in csv.reader(f)]
        assert frames[0][1] <= 9 and frames[-1][1] == 780
        assert all(t1 < t2 and a <= b for (t1, a, _), (t2, b, _) in zip(frames, frames[1:]))
        rows[name] = frames
    start = rows["Mac"][0][0]
    return folder, {name: [(t-start, tick, i) for t,tick,i in frames] for name,frames in rows.items()}


def summarize(trials):
    for variant in ("before", "after"):
        runs = [r for r in trials if r["Mac"]["variant"] == variant]
        if not runs:
            raise ValueError(f"No {variant} trials")
        for name in PORTS:
            rows = [r[name] for r in runs]
            print(variant, name, "fps", median(r["fps"] for r in rows),
                  "frame_ms", [median(v) for v in zip(*(r["frame_ms"] for r in rows))],
                  "worst", max(r["frame_ms"][-1] for r in rows),
                  "over25_pct", round(median(100*r["over"][0]/r["frames"] for r in rows), 1),
                  "max_gap_ms", median(r["gap_ms"][-1] for r in rows))
        print(variant, "total_owner_ms", median(r["server"]["total_owner_ms"] for r in runs))


def label_metrics(runs):
    def group(variant):
        trials = [r for r in runs if r["Mac"]["variant"] == variant]
        if len(trials) != 3:
            raise ValueError("The comparison card needs three runs per build")
        devices = [r["A16"] for r in trials]
        return [f'{median(r["Mac"]["fps"] for r in trials):.1f}',
                f'{median(r["fps"] for r in devices):.1f}',
                f'{median(100*r["over"][0]/r["frames"] for r in devices):.1f}%',
                f'{median(r["server"]["total_owner_ms"] for r in trials):.0f} ms']
    return [value for pair in zip(group("before"), group("after")) for value in pair]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folders", nargs="+", type=Path)
    parser.add_argument("--report", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    parser.add_argument("--films", nargs=2, type=Path)
    args = parser.parse_args()
    runs = [trial(folder) for folder in args.folders]
    assert not any(row["record"] for row in runs)
    summarize(runs)
    report = dict(percentiles=[50,95,99,100], over_ms=[25,33.34,50], runs=runs)
    if args.films:
        report["recordings"] = [trial(folder) for folder in args.films]
        assert [row["Mac"]["variant"] for row in report["recordings"]] == ["before", "after"]
    args.report.write_text(json.dumps(report, indent=2)+"\n")
    if args.movie:
        if not args.films:
            parser.error("--movie needs --films BEFORE AFTER")
        with tempfile.TemporaryDirectory() as tmp:
            card = Path(tmp)/"summary.png"
            script = Path(__file__).resolve().with_name("frames_card.gd")
            subprocess.run(["godot", "--path", script.parents[2]/"demo", "--resolution", "1920x144",
                            "--script", script, "--", card, *label_metrics(runs)], check=True)
            movie([recording(folder) for folder in args.films], args.movie, card)
