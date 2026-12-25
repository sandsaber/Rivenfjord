"""Compare decisions and sampled motion across D10 and E1 on the three hosts."""
import argparse
import csv
import json
from pathlib import Path

from portability_lab import TRIALS, validate
from roof_report import DEVICES, require

TITLES = {"mine": "Mine   /   Cut the two piers", "castle": "Raven tower   /   Remove the four posts",
          "town": "Harbour   /   Break the ground-floor walls"}
CUTS = (15, 33, 51, 69)
BUILDS = ("before", "after")


def collect(root):
    traces = {}
    summary = [["scene", "device", "samples", "first_motion", "before_mm", "after_mm", "max_delta_mm"]]
    heights = [["scene", "device", "frame", "before_mm", "after_mm"]]
    reference = {}
    for trial in TRIALS:
        for device in DEVICES:
            for build in BUILDS:
                folder = root/build/device/trial
                run = json.loads((folder/"trace.json").read_text())
                validate(run)
                require(run["film"] and run["trial"] == trial, "wrong or missing recording")
                require(run["platform"] == ("macOS" if device == "Mac" else "Android"), "wrong platform")
                require(len(list(folder.glob("*.jpg"))) == 120, "missing frames")
                if trial == "castle":
                    require((run["nodes"], run["links"]) == (189, 199), "unexpected castle graph")
                if trial == "mine":
                    require(len(run["snapshot"]) == 64, "invalid mine digest")
                state = (run["events"], run.get("snapshot"))
                require(reference.setdefault(trial, state) == state, "decision or mine state changed")
                traces[trial, device, build] = run["drop"]
            old, new = [traces[trial, device, b] for b in BUILDS]
            start = [next(i for i, mm in enumerate(trace) if mm > 0) for trace in (old, new)]
            require(start == [70, 70], f"unexpected motion at {trial} {device}")
            delta = max(abs(a-b) for a, b in zip(old, new))
            summary.append([trial, device, len(old), start[0], old[-1], new[-1], delta])
            heights.extend([trial, device, i, a, b] for i, (a, b) in enumerate(zip(old, new)))
    return summary, heights, traces


def movie(root, traces):
    from PIL import Image, ImageDraw
    from mine_movie import NAMES
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    for chapter, trial in enumerate(TRIALS, 1):
        for frame in range(120):
            cuts = sum(frame >= t for t in CUTS)
            canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
            pen = ImageDraw.Draw(canvas)
            label(pen, (40, 35), f"RIVENFJORD    /    E1     +     SUPPORT PATHS       {chapter} / 3", 22, TEAL, True)
            label(pen, (38, 89), TITLES[trial], 41, WHITE, True)
            label(pen, (1880, 86), f"CUTS   {cuts} / 4", 26, GREY, True, "rm")
            pen.line((40, 130, 1880, 130), fill="#27424c", width=4)
            pen.line((40, 130, 40+1840*(frame+1)/120, 130), fill=TEAL, width=4)
            for cut in CUTS:
                x = 40+1840*(cut+1)/120
                pen.line((x, 121, x, 139), fill=GOLD, width=4)
            for col, dev in enumerate(DEVICES):
                x = 40+620*col
                label(pen, (x, 165), NAMES[dev], 29, WHITE, True)
                for y, build, title, ink in [(195, "before", "D10   /   BEFORE", GOLD),
                                              (550, "after", "E1   /   SHARED API", TEAL)]:
                    with Image.open(root/build/dev/trial/f"{frame:04d}.jpg") as image:
                        require(image.size == (1280, 720), "wrong viewport")
                        canvas.paste(image.resize((600, 338), Image.Resampling.LANCZOS), (x, y))
                    pen.rectangle((x, y, x+210, y+34), fill=BACKGROUND)
                    label(pen, (x+10, y+17), title, 18, ink, True)
                a, b = [traces[trial, dev, build][frame] for build in BUILDS]
                label(pen, (x, 942), "DROP   /   BEFORE", 19, GOLD, True)
                label(pen, (x+282, 942), "DROP   /   SHARED API", 19, TEAL, True)
                label(pen, (x, 1000), f"{a/1000:.3f} m", 36, WHITE, True)
                label(pen, (x+282, 1000), f"{b/1000:.3f} m", 36, WHITE, True)
            label(pen, (1880, 35), "SUPPORTED" if cuts < 4 else "LAST SUPPORT LOST", 22,
                  TEAL if cuts < 4 else GOLD, True, "rm")
            yield canvas, 18 if frame in (0, 119) else 12 if frame == 69 else 2 if 65 <= frame < 98 else 1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    summary, heights, traces = collect(args.root)
    args.save.mkdir(parents=True, exist_ok=True)
    for name, rows in (("comparisons", summary), ("motion", heights)):
        with (args.save/(name+".csv")).open("w", newline="") as out:
            csv.writer(out, lineterminator="\n").writerows(rows)
    if args.movie:
        from nav_movie import encode
        args.movie.parent.mkdir(parents=True, exist_ok=True)
        encode(args.movie, movie(args.root, traces), fps=20)


if __name__ == "__main__":
    main()
