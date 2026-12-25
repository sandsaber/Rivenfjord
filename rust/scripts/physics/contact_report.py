"""Check all active castle links and paired roof heights before composing E3."""
import argparse
import csv
import json
from pathlib import Path

from contact_lab import TRIALS, validate
from roof_report import DEVICES, require

CUTS = (15, 33, 51, 69)


def collect(root):
    summary = [["device", "samples", "full_edges", "staged_edges", "first_motion", "final_mm", "max_delta_mm"]]
    heights = [["device", "frame", "full_mm", "restore_mm"]]
    edits = [["frame", "post", "active_links", "remaining_samples", "first_wave", "second_wave"]]
    traces = {}
    reference = None
    for device in DEVICES:
        for trial in TRIALS:
            folder = root/device/trial
            data = json.loads((folder/"trace.json").read_text())
            validate(data)
            require(data["film"] and data["trial"] == trial, "wrong or missing recording")
            require(data["platform"] == ("macOS" if device == "Mac" else "Android"), "wrong platform")
            require(len(list(folder.glob("*.jpg"))) == 120, "missing frames")
            state = (data["contacts"], [e[:2]+e[3:] for e in data["events"]])
            if reference is None:
                reference = state
                for frame, (post, links, solid, waves) in zip(CUTS, state[1]):
                    edits.append([frame, post, links, solid, *(w[0] for w in waves)] + [""]*(2-len(waves)))
            require(state == reference, f"contact IDs or waves changed on {device}/{trial}")
            traces[device, trial] = data
        control, restored = (traces[device, t] for t in TRIALS)
        a, b = control["drop"], restored["drop"]
        delta = max(abs(x-y) for x, y in zip(a, b))
        require(delta <= 1, f"motion differs on {device}")
        counts = [sum(e[2] for e in run["events"]) for run in (control, restored)]
        summary.append([device, len(a), *counts, next(i for i, mm in enumerate(b) if mm), b[-1], delta])
        heights.extend([device, i, x, y] for i, (x, y) in enumerate(zip(a, b)))
    return summary, heights, edits, traces


def movie(root, traces):
    from PIL import Image, ImageDraw
    from mine_movie import NAMES
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    chapters = {0: "Four posts carry the roof of Raven tower",
                15: "Cut through the top of the first post",
                33: "Two bearings still carry the roof",
                42: "Reload the two edited posts from disk",
                51: "One contact still holds the roof",
                69: "The last contact breaks",
                73: "The eaves lose support, then the spire",
                100: "The roof settles on the four shortened posts"}
    for i in range(120):
        hits = sum(i >= t for t in CUTS)
        canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
        pen = ImageDraw.Draw(canvas)
        label(pen, (40, 35), "RIVENFJORD    /    E3     +     CASTLE CONTACTS", 22, TEAL, True)
        label(pen, (40, 88), chapters[max(t for t in chapters if t <= i)], 40, WHITE, True)
        label(pen, (1880, 35), "189 MEMBERS", 22, GREY, True, "rm")
        label(pen, (1880, 88), f"{199-hits} ACTIVE LINKS", 28, GOLD, True, "rm")
        pen.line((40, 130, 1880, 130), fill="#27424c", width=4)
        pen.line((40, 130, 40+1840*(i+1)/120, 130), fill=TEAL, width=4)
        for t in (*CUTS, 42):
            x = 40+1840*(t+1)/120
            pen.line((x, 121, x, 139), fill=TEAL if t == 42 else GOLD, width=4)
        for col, dev in enumerate(DEVICES):
            x = 40+620*col
            label(pen, (x, 165), NAMES[dev], 29, WHITE, True)
            for y, trial, title, ink in [(195, "full", "ALL LINKS", GOLD),
                                          (550, "restore", "LOCAL + RELOAD", TEAL)]:
                with Image.open(root/dev/trial/f"{i:04d}.jpg") as frame:
                    require(frame.size == (1280, 720), "wrong viewport")
                    canvas.paste(frame.resize((600, 338), Image.Resampling.LANCZOS), (x, y))
                pen.rectangle((x, y, x+179, y+34), fill=BACKGROUND)
                label(pen, (x+10, y+17), title, 18, ink, True)
            a, b = [traces[dev, t]["drop"][i] for t in TRIALS]
            label(pen, (x, 940), "LINKS PER CUT", 20, GREY, True)
            label(pen, (x+265, 940), "ROOF DROP", 20, GREY, True)
            for offset, text, ink in [(0, "209", GOLD), (110, "2", TEAL),
                                      (265, f"{a/1000:.3f} m", GOLD), (432, f"{b/1000:.3f} m", TEAL)]:
                label(pen, (x+offset, 1000), text, 34, ink, True)
        yield canvas, {0: 24, 15: 16, 33: 18, 42: 32, 51: 20, 69: 28, 119: 32}.get(i, 3 if 70 <= i < 100 else 2)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    summary, heights, edits, traces = collect(args.root)
    args.save.mkdir(parents=True, exist_ok=True)
    for name, rows in (("comparisons", summary), ("motion", heights), ("contacts", edits)):
        with (args.save/(name+".csv")).open("w", newline="") as out:
            csv.writer(out, lineterminator="\n").writerows(rows)
    if args.movie:
        from nav_movie import encode
        args.movie.parent.mkdir(parents=True, exist_ok=True)
        encode(args.movie, movie(args.root, traces), fps=20)


if __name__ == "__main__":
    main()
