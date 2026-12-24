"""Compare mesh readback, shared triangles and underground effect preparation."""
import argparse
import csv
from pathlib import Path
from statistics import median

from mine_report import DEVICES
from ore_lab import MODES
from ore_report import read, summary
from rockfall_report import require


def measure(device, mode, trace):
    row = summary(device, mode, trace)
    require(trace["primed"] is (mode not in ("legacy", "paired"))
            and trace["readback"] is (mode == "legacy"), "wrong render path")
    updates = trace["rebuild_us"]
    require(len(updates) == 7 and all(0 < t <= trace["pick_us"][i] for i, t in enumerate(updates)),
            "inconsistent geometry timings")
    times = trace["times"]
    # Account for work observed after the strike, including the first particle draw.
    windows = [max(times[t:t+4]) for t, *_ in trace["events"][:7]]
    return dict(**row, setup_ms=trace["setup_us"]/1000, mesh_shape_ms=median(updates)/1000,
                first_window_ms=windows[0]/1000, worst_window_ms=max(windows)/1000,
                over_33ms=sum(t > 1e6/30 for t in times),
                late_strikes=sum(t > 1e6/30 for t in windows))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    rows = {}
    for device in DEVICES:
        for mode in MODES:
            data = read(args.root, device+"Timing", mode, False)
            rows[device, mode] = measure(device, mode, data)
            if args.movie and mode in ("legacy", "ore"):
                take = read(args.root, device, mode, True)
                measure(device, mode, take)
                require(data["events"] == take["events"], "capture changed the strikes")
    args.save.parent.mkdir(exist_ok=True, parents=True)
    with args.save.open("w", newline="") as out:
        writer = csv.DictWriter(out, fieldnames=rows["Mac", "legacy"], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows.values())
    if args.movie:
        from ore_performance_movie import render
        args.movie.parent.mkdir(exist_ok=True, parents=True)
        render(args.root, args.movie, rows)


if __name__ == "__main__":
    main()
