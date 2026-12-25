"""Validate both roof falls against the resident run and an integer gravity trace."""
import argparse
import csv
from pathlib import Path
from statistics import median

from rockfall_report import require
from stream_report import DEVICES

CUTS = {18: (4, 4, 48), 58: (11, 4, 48), 128: (4, 4, 79), 149: (11, 4, 79)}
STEPS = (*range(59, 74), *range(75, 85), *range(150, 175))
LENGTH = 204


def pose(tick, release, loaded):
    dt = max(0, tick-release)
    height = max(0, 3200-9810*dt*dt//1800)
    # Both shapes reach 1.92 m before the 5 mm query margin.
    clear = int(height > 1925) if loaded else -1
    return [release if tick >= release else 0, height, clear, clear]


def validate(rows, full):
    require(len(rows) == LENGTH, "incomplete fall")
    tick = 27
    for i, row in enumerate(rows):
        tick += int(i in CUTS or i in STEPS)
        require(len(row) == 30 and row[:2] == [i, tick], f"wrong step at {i}")
        require(row[14:18] == [*CUTS.get(i, (0, 0, 0)), 12 if i in CUTS else 0],
                f"incorrect camera hit at {i}")
        require((row[2] == 65535) if full else (bin(row[2]).count("1") in (4, 6)),
                f"unexpected working set at {i}")
        for span, (release, mask) in enumerate([(29, 80), (56, 1280)]):
            start = 22+4*span
            require(row[start:start+4] == pose(tick, release, row[2] & mask == mask),
                    f"incorrect span {span} at {i}")
    if not full:
        require(all(rows[i][2] & 1280 == 0 for i in range(165, 175))
                and rows[-1][28:] == [0, 0], "missing remote landing or reentry")
        require(rows[74][20] == 44, "wrong restored generation")


def collect(root):
    timings = [["device", "mode", "step_median_ns", "step_p95_ns", "reload_ns"]]
    trace = [["frame", "tick", "resident_mask", "first_mm", "second_mm", "first_clear", "second_clear"]]
    captures = {}
    reference = root/"Mac/roof-full"
    for device in DEVICES:
        path = root/device
        backend = (path/"roof/done").read_text()
        require(backend in (("Metal", "Metal-offscreen") if device == "Mac" else ("Vulkan",)),
                "wrong renderer")
        require((path/"roof/saved").read_text() == backend, "missing process boundary")
        for full in (True, False):
            for timed in (True, False):
                mode = "roof-full" if full else "roof"
                folder = path/(mode+"-time" if timed else mode)
                require((folder/"done").read_text() == backend, "inconsistent run")
                rows = []
                for file in (["pages.csv"] if full or timed else ["pages.csv", "resume.csv"]):
                    with (folder/file).open() as source:
                        rows.extend(list(map(int, row)) for row in csv.reader(source))
                validate(rows, full)
                if timed:
                    steps = sorted(rows[i][7] for i in STEPS)
                    timings.append([device, mode, median(steps), steps[47], "" if full else rows[74][7]])
                    continue
                require(rows[73][20] == 44, "unconfirmed checkpoint")
                require((folder/"0073.jpg").read_bytes() == (folder/"0074.jpg").read_bytes(),
                        "camera or roof changed at checkpoint")
                for i, row in enumerate(rows):
                    data = (folder/f"{i}.world").read_bytes()
                    require(data and data == (reference/f"{i}.world").read_bytes(),
                            f"state divergence at {device} {i}")
                    for j, mask in enumerate([80, 1280]):
                        name = f"{i}.{j}.crc"
                        if row[2] & mask == mask:
                            require((folder/name).read_bytes() == (path/"roof-full"/name).read_bytes(),
                                    f"changed chunk geometry at {device} {i}")
                        else:
                            require(not (folder/name).exists(), "unexpected resident geometry")
                if not full:
                    captures[device] = (backend, rows)
                    if device == "Mac":
                        trace.extend([r[0], r[1], r[2], r[23], r[27], r[24], r[28]] for r in rows)
    return timings, trace, captures


def movie(root, captures):
    from PIL import Image, ImageDraw
    from mine_movie import NAMES
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    chapters = {0: "Two timber posts support the roof", 18: "One post still carries the span",
                58: "Cut the last support", 66: "The roof falls under gravity",
                73: "Save at 1.974 m and close the streaming host",
                74: "A new process restores the same pose",
                75: "One tick later the passage closes", 84: "The first span lands",
                96: "Turn toward the second span", 128: "Break the first post",
                149: "Release the second span and move away",
                164: "Both support chunks leave memory", 174: "The roof lands out of view",
                188: "Return to the blocked track"}
    rows = captures["Mac"][1]
    for i, row in enumerate(rows):
        canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
        pen = ImageDraw.Draw(canvas)
        label(pen, (40, 35), "RIVENFJORD    /    D6     +     FALLING ROOFS", 22, TEAL, True)
        label(pen, (38, 89), chapters[max(n for n in chapters if n <= i)], 40, WHITE, True)
        label(pen, (1880, 86), "30 Hz PHYSICS    /    SLOW REPLAY", 22, GREY, True, "rm")
        pen.line((40, 130, 1880, 130), fill="#27424c", width=4)
        pen.line((40, 130, 40+1840*(i+1)/LENGTH, 130), fill=TEAL, width=4)
        for col, dev in enumerate(DEVICES):
            x = 40+620*col
            label(pen, (x, 165), NAMES[dev], 29, WHITE, True)
            label(pen, (x+598, 165), captures[dev][0].upper().replace("-", " "), 19, GREY, True, "rm")
            for y, folder, title, ink in [(195, "roof-full", "CONTINUOUS", GOLD),
                                          (550, "roof", "STREAM + RESTART", TEAL)]:
                with Image.open(root/dev/folder/f"{i:04d}.jpg") as frame:
                    require(frame.size == (1280, 720), "wrong viewport")
                    canvas.paste(frame.resize((600, 338), Image.Resampling.LANCZOS), (x, y))
                pen.rectangle((x, y, x+220, y+34), fill=BACKGROUND)
                label(pen, (x+10, y+17), title, 18, ink, True)
        height, passage = (row[23], row[24]) if i < 104 else (row[27], row[28])
        for k, (title, value) in enumerate([("SIMULATION TICK", str(row[1])),
                                           ("SPAN 01" if i < 104 else "SPAN 02", f"{height/1000:.3f} m"),
                                           ("MINER + CART", {-1:"Out of range", 0:"Blocked", 1:"Clear"}[passage]),
                                           ("CHECKPOINT" if i in (73, 74) else "LOADED CHUNKS",
                                            {73:"Saved", 74:"Restored"}.get(i, f"{bin(row[2]).count('1')} / 16"))]):
            x = 40+465*k
            label(pen, (x, 927), title, 20, GREY, True)
            label(pen, (x, 990), value, 37, GOLD if k == 2 and not passage else WHITE, True)
        pen.line((505, 1031, 866, 1031), fill="#35525a", width=8)
        pen.line((505, 1031, 505+361*height/3200, 1031), fill=TEAL, width=8)
        copies = 3 if i in STEPS else 1
        yield canvas, {73: 27, 74: 27, 75: 17, 84: 14, 174: 12}.get(i, copies)
    pen.rectangle((0, 900, 1920, 1080), fill=BACKGROUND)
    label(pen, (40, 952), "All 204 world snapshots matched on each device", 36, TEAL, True)
    label(pen, (40, 1019), "The first frame after restart matched the last saved view byte for byte.", 26, WHITE)
    yield canvas, 48


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    timings, trace, captures = collect(args.root)
    args.save.mkdir(parents=True, exist_ok=True)
    for name, rows in (("runs", timings), ("trace", trace)):
        with (args.save/(name+".csv")).open("w", newline="") as out:
            csv.writer(out, lineterminator="\n").writerows(rows)
    if args.movie:
        from nav_movie import encode
        args.movie.parent.mkdir(parents=True, exist_ok=True)
        encode(args.movie, movie(args.root, captures), fps=15)


if __name__ == "__main__":
    main()
