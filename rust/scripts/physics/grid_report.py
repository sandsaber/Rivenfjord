"""Compare water depth, control volumes and CPU costs at matched simulation ticks."""
import argparse
import base64
import csv
import json
from pathlib import Path
from statistics import median

from grid_lab import MODES, PHASES, STEPS, decode, validate
from mine_report import DEVICES, stats
from rockfall_report import require


def pair(device, runs, film):
    low = device == "A16"
    for mode in MODES:
        trace = runs[mode]
        validate(trace)
        require(trace["trial"] == mode and trace["film"] is film
                and trace["platform"] == ("macOS" if device == "Mac" else "Android")
                and trace["scale"] == (.75 if low else 1)
                and trace["profile"] == ("low" if low else "high"), "wrong device or mode")
        require(trace["rejected"] == 0, "source throttled by particle budget")
    for key in ("events", "walls", "blocked", "spill"):
        require(runs["uniform"][key] == runs["adaptive"][key], "different geometry or schedule")


def summary(device, runs, mode, phase):
    trace = runs[mode]
    start, stop = (0, STEPS) if phase == "route" else PHASES[phase]
    open_cells = base64.b64decode(trace["walls"]).count(0)
    blocks, errors, section = [], [], []
    for row, control in zip(trace["rows"], runs["uniform"]["rows"]):
        if not start <= row[0] < stop:
            continue
        water, layout = decode(row)
        reference, _ = decode(control)
        blocks.append(layout.count(2)//4)
        section.append(abs(control[2] - row[2]))
        # 0.25 square metres per fine column, 250 ml per mm.
        errors.extend(abs(a-b)/250 for a, b in zip(water, reference) if a or b)
    return dict(device=device, mode=mode, phase=phase, open_cells=open_cells,
                peak_blocks=max(blocks), min_volumes=open_cells-3*max(blocks),
                mean_volumes=round(open_cells-3*sum(blocks)/len(blocks), 2),
                mean_depth_error_mm=round(sum(errors)/max(1, len(errors)), 4),
                max_depth_error_mm=round(max(errors, default=0), 4),
                max_section_difference_ml=max(section), arrival_tick=trace["arrival"],
                balance_error_ml=trace["peak_error"],
                median_grid_us=median(trace["grid_us"][start:stop]),
                median_water_us=median(trace["water_us"][start:stop]),
                **stats(trace["times"][start:stop]))


def load(root, film):
    groups = {}
    for device in DEVICES:
        path = root/(device if film else device+"Timing")
        runs = {mode: json.loads((path/mode/"trace.json").read_text()) for mode in MODES}
        pair(device, runs, film)
        groups[device] = runs
    return groups


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    timings = load(args.root, False)
    rows = [summary(device, timings[device], mode, phase)
            for device in DEVICES for phase in ("route", *PHASES) for mode in MODES]
    args.save.parent.mkdir(exist_ok=True, parents=True)
    with args.save.open("w", newline="") as out:
        writer = csv.DictWriter(out, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
    if args.movie:
        from grid_movie import render
        films = load(args.root, True)
        for device in DEVICES:
            for mode in MODES:
                require(films[device][mode]["rows"] == timings[device][mode]["rows"],
                        "depth or grid changed during recording")
        args.movie.parent.mkdir(exist_ok=True, parents=True)
        render(args.root, args.movie, films, timings)


if __name__ == "__main__":
    main()
