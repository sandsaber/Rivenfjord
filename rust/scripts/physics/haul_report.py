"""Compare the paths before reporting the cost of each scene change."""
import argparse
import csv
import json
from pathlib import Path
from statistics import median

from grouping_report import p95
from haul_lab import FILMS, MODES, require, validate
from mine_report import DEVICES


def load(folder, mode, film, device):
    data = json.loads((folder/mode/"trace.json").read_text())
    require(data["trial"] == mode and data["film"] == film, "wrong pass")
    require(data["platform"] == ("macOS" if device == "Mac" else "Android"), "wrong platform")
    validate(data)
    return data["rows"]


def path(rows):
    return [r[:8]+[r[14]] for r in rows]


def compare(runs):
    camera = [r[14] for r in runs["empty"]]
    require(all([r[14] for r in rows] == camera for rows in runs.values()), "different cameras")
    for a, b in [("pose", "walk"), ("cart", "ghost"), ("gate", "lamp"), ("lamp", "shadow")]:
        require(path(runs[a]) == path(runs[b]), f"{a} and {b} diverged")
    require(path(runs["lamp"][:443]) == path(runs["collapse"][:443]), "early stop")


def collect(root):
    tables = {
        "runs": [["device", "mode", "motion_p95_us", "stream_p95_us", "update_p95_us",
                  "interval_median_us", "interval_p95_us", "interval_max_us", "over_25ms",
                  "gate_ticks", "roof_ticks", "miner_end_mm", "cart_end_mm"]],
        "events": [["device", "mode", "tick", "event", "attach_us", "stream_us", "cut_us",
                    "motion_us", "update_us", "interval_us"]],
    }
    reference = {}
    for device in DEVICES:
        runs = {m: load(root/(device+"Timing"), m, False, device) for m in MODES}
        compare(runs)
        for mode, rows in runs.items():
            track = path(rows)
            require(reference.setdefault(mode, track) == track, f"{device} {mode} path mismatch")
            if mode in FILMS:
                require(path(load(root/device, mode, True, device)) == track, "capture drift")
            intervals = [r[13] for r in rows]
            tables["runs"].append([device, mode, *[p95([r[i] for r in rows]) for i in (10, 9, 12)],
                                   median(intervals), p95(intervals), max(intervals),
                                   sum(v > 25000 for v in intervals),
                                   *[sum(r[4] == c for r in rows) for c in (8, 4)], *rows[-1][1:3]])
            for prev, r in zip(rows, rows[1:]):
                event = ""
                if prev[5] != r[5]:
                    event = "page"
                elif r[11]:
                    event = "cut"
                elif prev[4] != r[4]:
                    event = {8: "gate", 4: "roof", 0: "release"}[r[4]]
                if event:
                    tables["events"].append([device, mode, r[0], event, r[8], r[9], r[11], r[10], r[12], r[13]])
    return tables


def movie(root, tables):
    from PIL import Image, ImageDraw
    from mine_movie import NAMES
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    scenes = [(1, "The loaded cart approaches the lift gate"),
              (159, "Jolt stops the cart at the closed gate"),
              (212, "The winch lifts the gate"),
              (251, "The cart clears the gate and rolls on"),
              (350, "The first support breaks below. The span holds."),
              (388, "The second support breaks. The roof drops."),
              (444, "The fallen span blocks the lower run")]
    for index in range(-60, 200):
        intro = index < 0
        number = index+60 if intro else index
        t = 3*number+1
        title = "Same path, with and without a walking cycle" if intro else max(s for s in scenes if s[0] <= t)[1]
        card = Image.new("RGB", (1920, 1080), BACKGROUND)
        pen = ImageDraw.Draw(card)
        label(pen, (40, 35), "RIVENFJORD    /    B3     +     HAUL ROAD", 22, TEAL, True)
        label(pen, (38, 88), title, 41, WHITE, True)
        slow = 350 <= t < 456
        speed = "0.5×      /      " if slow else ""
        label(pen, (1880, 84), f"{speed}TICK    {t:03}", 25, GREY, True, "rm")
        pen.line((40, 130, 1880, 130), fill="#27424c", width=4)
        pen.line((40, 130, 40+1840*t/(180 if intro else 600), 130), fill=TEAL, width=4)
        for col, device in enumerate(DEVICES):
            x = 40+620*col
            label(pen, (x, 165), NAMES[device], 30, WHITE, True)
            for y, folder, name, tint in [
                    (195, "pose" if intro else "lamp", "FIXED POSE" if intro else "INTACT", TEAL),
                    (550, "walk" if intro else "collapse", "WALK" if intro else "COLLAPSE", GOLD)]:
                with Image.open(root/device/folder/f"{number:04d}.jpg") as frame:
                    require(frame.size == (1280, 720), "wrong capture dimensions")
                    card.paste(frame.resize((600, 338), Image.Resampling.LANCZOS), (x, y))
                pen.rectangle((x, y, x+139, y+30), fill=BACKGROUND)
                label(pen, (x+9, y+15), name, 18, tint, True)
        caption = ("Stride follows distance. Both capsules stay on the walking boards." if intro else
                   "The same camera crosses three streaming boundaries. Each run keeps six pages loaded.")
        label(pen, (40, 950), caption, 30, WHITE, True)
        label(pen, (40, 1012), "Synchronized by simulation tick     /     60 Hz replay     /     Timing measured separately", 25, GREY)
        yield card, 2 if slow else 1
    card = Image.new("RGB", (1920, 1080), BACKGROUND)
    pen = ImageDraw.Draw(card)
    label(pen, (68, 72), "RIVENFJORD    /    B3     +     RESULTS", 27, TEAL, True)
    label(pen, (66, 154), "The collapse stopped the cart 3.90 m short", 53, WHITE, True)
    label(pen, (68, 228), "92 ticks at the gate    /    Roof contact on tick 444    /    No loss of footing", 31, GREY)
    columns = [70, 590, 995, 1400]
    for x, name in zip(columns, ["Frame interval p95", "Walk", "Intact", "Collapse"]):
        label(pen, (x, 365), name, 32, TEAL, True)
    for i, device in enumerate(DEVICES):
        values = {r[1]: r[6] for r in tables["runs"][1:] if r[0] == device}
        y = 470+115*i
        label(pen, (70, y), NAMES[device], 39, WHITE, True)
        for x, mode in zip(columns[1:], ("walk", "lamp", "collapse")):
            label(pen, (x, y), f"{values[mode]/1000:.3f} ms", 39, WHITE, True)
    label(pen, (70, 898), "Fixed-step frame intervals include render waits. Display pacing varies by device.", 30, GREY)
    label(pen, (70, 966), "One 600-tick timing pass per scene at 1280 × 720. Capture excluded.", 29, GREY)
    yield card, 95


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
        encode(args.movie, movie(args.root, tables))


if __name__ == "__main__":
    main()
