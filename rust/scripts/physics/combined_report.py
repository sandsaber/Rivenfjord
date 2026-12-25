"""Audit recovery and compare end-to-end time within balanced blocks."""
import argparse
import base64
import csv
from pathlib import Path
from statistics import median

from combined_lab import SCENES, load, require
from grouping_report import p95
from mine_report import DEVICES
from policy_lab import POLICIES
from policy_report import switches

PAIRS = ((0, 1), (1, 2), (1, 3), (2, 3))


def metrics(run, audit):
    setup, total, steps = run
    opened = next(i for i in range(1, len(audit)) if not audit[i-1][5] and audit[i][5])
    intervals = [r[4] for r in steps]
    return [total, p95(intervals), steps[opened][5], setup, median(intervals), max(intervals),
            sum(r[1] for r in steps), sum(r[2] for r in steps), sum(r[3] for r in steps),
            sum(r[6] for r in steps), max(r[7] for r in steps), switches([r[0] for r in steps])]


def decision(pairs, base, candidate):
    require(len(pairs) == 12, "incomplete comparison")
    changes = [[100*(pair[candidate][i]/pair[base][i]-1) for pair in pairs] for i in range(3)]
    gain = -median(changes[0])
    wins = sum(d < 0 for d in changes[0])
    tail, opening = map(median, changes[1:])
    passed = gain >= 5 and wins >= 10 and max(tail, opening) <= 5
    return [POLICIES[base], POLICIES[candidate], round(gain, 3), wins, round(tail, 3),
            round(opening, 3), round(-max(changes[0]), 3), round(-min(changes[0]), 3), int(passed)]


def collect(root):
    tables = {
        "runs": [["device", "scene", "launch", "group", "order", "policy", "elapsed_us", "p95_us",
                  "opening_us", "setup_us", "median_us", "max_us", "solve_us", "reload_us",
                  "owner_us", "submitted_bytes", "peak_world_bytes", "switches"]],
        "comparison": [["device", "scene", "base", "candidate", "median_saving_pct", "wins",
                        "p95_change_pct", "opening_change_pct", "min_saving_pct", "max_saving_pct", "pass"]],
        "state": [["scene", "tick", "edits", "moved", "free", "contacts", "clear", "aperture", "flux_ml", "lower_ml"]],
        "model": [["device", "launch", "fit_us", "switch_us", "scene", "schedule", "checkpoint_bytes"]],
    }
    reference = None
    for device in DEVICES:
        runs, film = load(root, device, False), load(root, device, True)
        if reference is None:
            reference = runs[0]
            for i, scene in enumerate(SCENES):
                tables["state"].extend([scene, *r] for r in reference["audit"][i])
        for data in runs+film:
            require(data["audit"] == reference["audit"] and data["saved"] == reference["saved"],
                    "different simulation or checkpoint")
        for k, scene in enumerate(SCENES):
            pairs = []
            for launch, data in enumerate(runs):
                schedule = "".join(str(r[0]) for r in data["groups"][k][0][1][3][2])
                size = len(base64.b64decode(data["saved"][k]))
                tables["model"].append([device, launch, data["fit_us"], data["penalty"], scene, schedule, size])
                for group, (order, arms) in enumerate(data["groups"][k]):
                    pair = [metrics(arm, data["audit"][k]) for arm in arms]
                    pairs.append(pair)
                    for name, result in zip(POLICIES, pair):
                        tables["runs"].append([device, scene, launch, group, "".join(map(str, order)), name, *result])
            for base, candidate in PAIRS:
                tables["comparison"].append([device, scene, *decision(pairs, base, candidate)])
    return tables


def movie(root, tables):
    from PIL import Image, ImageDraw
    from mine_movie import NAMES
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    for k, scene in enumerate(SCENES):
        for i in range(120):
            t = i//3+1
            r = tables["state"][40*k+t]
            card = Image.new("RGB", (1920, 1080), BACKGROUND)
            pen = ImageDraw.Draw(card)
            label(pen, (40, 35), "RIVENFJORD    /    C5     +     "+scene.upper(), 23, TEAL, True)
            title = ("Release the tower" if k == 0 else "Block the drain and drop the span")
            if t >= 7:
                title = "Reload while the structure falls"
            if t >= 10:
                title = "Open the cellar" if k == 0 else "Water enters the bypass"
            if t >= 15:
                title = "The falling cells make contact"
            if t >= 19:
                title = "Strike the tower again" if k == 0 else "Clear the central passage"
            if t >= 22:
                title = "Block and reopen the passage"
            if t >= 33:
                title = "Eight quiet steps after the last edit"
            label(pen, (38, 89), title, 42, WHITE, True)
            label(pen, (1880, 84), f"STEP   {t:02} / 40", 24, GREY, True, "rm")
            pen.line((40, 130, 1880, 130), fill="#27424c", width=4)
            pen.line((40, 130, 40+1840*t/40, 130), fill=TEAL, width=4)
            for col, device in enumerate(DEVICES):
                x = 40+620*col
                label(pen, (x, 165), NAMES[device], 30, WHITE, True)
                for y, folder, name, tint in [(195, "run0", "FULL", GOLD), (550, "run2", "ADAPTIVE", TEAL)]:
                    with Image.open(root/device/folder/f"{120*k+i:04d}.jpg") as frame:
                        require(frame.size == (1280, 720), "wrong viewport")
                        card.paste(frame.resize((600, 338), Image.Resampling.LANCZOS), (x, y))
                    pen.rectangle((x, y, x+122, y+33), fill=BACKGROUND)
                    label(pen, (x+10, y+16), name, 19, tint, True)
            for j, (name, value) in enumerate([("Free cells", f"{r[4]:,}"), ("Contact cells", f"{r[5]:,}"),
                                               ("Jolt passage", "Open" if r[6] else "Blocked"),
                                               ("Lower basin", f"{r[9]/1000:,.1f} L")]):
                x = 40+j*465
                label(pen, (x, 939), name.upper(), 21, GREY, True)
                label(pen, (x, 1002), value, 40, WHITE, True)
            yield card, 3 if t in (7, 15, 19) else 1
    card = Image.new("RGB", (1920, 1080), BACKGROUND)
    pen = ImageDraw.Draw(card)
    label(pen, (65, 72), "RIVENFJORD    /    C5     +     RESULTS", 27, TEAL, True)
    label(pen, (63, 155), "Same state and passage checks on all three devices", 49, WHITE, True)
    label(pen, (65, 225), "Median elapsed milliseconds for 40 updates through the final draw", 30, GREY)
    columns = [65, 690, 955, 1300, 1595]
    for x, name in zip(columns, ["Device and scene", "Full", "Independent", "Shared", "Adaptive"]):
        label(pen, (x, 330), name, 30, TEAL, True)
    for i, device in enumerate(DEVICES):
        for j, scene in enumerate(SCENES):
            y = 410+82*(2*i+j)
            label(pen, (65, y), NAMES[device]+"    /    "+scene, 33, WHITE, True)
            for x, name in zip(columns[1:], POLICIES):
                values = [r[6] for r in tables["runs"][1:] if r[:2] == [device, scene] and r[5] == name]
                label(pen, (x, y), f"{median(values)/1000:.2f}", 32, WHITE, True)
    label(pen, (65, 960), "12 paired runs per scene. Capture, process startup and calibration excluded.", 29, GREY)
    yield card, 72


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    tables = collect(args.root)
    args.save.mkdir(exist_ok=True, parents=True)
    for name, records in tables.items():
        with (args.save/(name+".csv")).open("w", newline="") as stream:
            csv.writer(stream, lineterminator="\n").writerows(records)
    if args.movie:
        from nav_movie import encode
        args.movie.parent.mkdir(exist_ok=True, parents=True)
        encode(args.movie, movie(args.root, tables), fps=12)


if __name__ == "__main__":
    main()
