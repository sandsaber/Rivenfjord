"""Compare a pinned timber jam against a pressure release and a resident control."""
import argparse
import csv
from pathlib import Path
from statistics import median

from roof_report import DEVICES, require

LENGTH = 192
TOTAL = 53_760_000
CUTS = {14: [7, 2, 16, 18], 24: [9, 2, 16, 12]}


def validate(rows, full, fixed):
    require(len(rows) == LENGTH, "incomplete route")
    for i, r in enumerate(rows):
        tick = max(27, i+14-int(i >= 61))
        require(len(r) == 45 and r[:2] == [i, tick], f"wrong step at {i}")
        require(r[14:18] == CUTS.get(i, [0]*4), f"wrong cut at {i}")
        require(r[2] == 65535 if full else bin(r[2]).count("1") == 6, "wrong working set")
        require(r[26] == TOTAL and 0 <= r[27] <= TOTAL, f"water balance at {i}")
        require(r[25] == (0 if fixed or tick < 77 else 77), f"unexpected break at {i}")
        z = r[29::4]
        require(all(a-b >= 280 for a, b in zip(z, z[1:])), "overlapping ties")
        contacts = sum(pos == 8660-280*j for j, pos in enumerate(z))
        require(r[22] == (0 if r[25] else contacts), "wrong contact count")
    require(rows[60][22:] == rows[61][22:] and rows[62][28] != rows[61][28],
            "changed or stalled checkpoint")
    require(rows[60][22] == 4 and rows[60][23] > 5500 > rows[63][24]
            and min(rows[64][23:25]) > 5500, "missing load crossing")
    require(rows[-1][22] == (4 if fixed else 0) and (fixed or min(rows[-1][29::4]) > 8800),
            "timber did not reach expected side")
    if not full:
        require(rows[61][20] == 74 and not rows[140][2] & 4 and rows[-1][2] & 4
                and rows[150][27] > rows[140][27], "missing reload, offscreen flow or return")


def collect(root):
    timings = [["device", "mode", "update_median_ns", "update_p95_ns", "reload_ns"]]
    trace = [["frame", "tick", "resident_mask", "caught", "load_n", "filtered_n",
              "release_tick", "total_ml", "downstream_ml", "surface_crc32",
              "fixed_downstream_ml", "fixed_surface_crc32", "front_mm", "rear_mm"]]
    captures = {}
    common = {}
    for device in DEVICES:
        path = root/device
        backend = (path/"jam/done").read_text()
        require(backend in (("Metal", "Metal-offscreen") if device == "Mac" else ("Vulkan",)),
                "wrong renderer")
        require((path/"jam/saved").read_text() == backend, "missing process boundary")
        for mode in ("jam-full", "jam-fixed", "jam", "jam-time", "jam-fixed-time"):
            full, fixed, timed = mode == "jam-full", mode.startswith("jam-fixed"), mode.endswith("time")
            folder = path/mode
            require((folder/"done").read_text() == backend, "inconsistent run")
            rows = []
            for name in (["pages.csv", "resume.csv"] if mode == "jam" else ["pages.csv"]):
                with (folder/name).open() as source:
                    part = [list(map(int, row)) for row in csv.reader(source)]
                if mode == "jam":
                    require(len(part) == (61 if not rows else LENGTH-61), "wrong restart boundary")
                rows.extend(part)
            validate(rows, full, fixed)
            for i, r in enumerate(rows):
                key = (fixed and i >= 64, i)
                require(common.setdefault(key, r[22:]) == r[22:], f"state divergence at {device} {mode} {i}")
            if timed:
                steps = sorted(r[7] for r in rows[14:] if r[0] != 61)
                timings.append([device, mode, median(steps), steps[168], rows[61][7]])
                continue
            require(rows[60][20] == 74 and (folder/"0060.jpg").read_bytes() == (folder/"0061.jpg").read_bytes(),
                    "checkpoint unconfirmed or camera changed")
            reference = root/"Mac"/("jam-fixed" if fixed else "jam-full")
            for i, r in enumerate(rows):
                name = f"{i}.world"
                data = (folder/name).read_bytes()
                require(data and data == (reference/name).read_bytes(), f"world mismatch at {device} {mode} {i}")
                for j, mask in enumerate([80, 1280]):
                    if r[2] & mask == mask:
                        name = f"{i}.{j}.crc"
                        require((folder/name).read_bytes() == (path/"jam-full"/name).read_bytes(),
                                f"changed rock at {device} {i}")
            if fixed:
                pinned = rows
            if mode == "jam":
                require(rows[64][27] > pinned[64][27] and rows[-1][27] > pinned[-1][27],
                        "no downstream response")
                captures[device] = (backend, rows, pinned)
                if device == "Mac":
                    trace.extend([*r[:3], *r[22:29], *p[27:29], r[29], r[41]] for r, p in zip(rows, pinned))
    return timings, trace, captures


def movie(root, captures):
    from PIL import Image, ImageDraw
    from mine_movie import NAMES
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    chapters = {0: "Four loose beams at the rail crossing", 14: "Break the lake wall",
                24: "Widen the breach", 40: "The current pushes the beams together",
                53: "The grille catches the first pair", 57: "Four beams restrict the flow",
                60: "Save the jam and close the host", 61: "Restore the jam in a new process",
                62: "Pressure builds against the grille", 64: "Both loads exceed 5.5 kN",
                65: "The pins give way and the beams float downstream",
                104: "Follow the released timber", 133: "Water keeps moving outside the loaded chunks",
                166: "Return to the flooded track"}
    rows = captures["Mac"][1]
    for i, row in enumerate(rows):
        canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
        pen = ImageDraw.Draw(canvas)
        label(pen, (40, 35), "RIVENFJORD    /    D8     +     TIMBER JAM", 22, TEAL, True)
        label(pen, (38, 89), chapters[max(n for n in chapters if n <= i)], 40, WHITE, True)
        label(pen, (1880, 86), f"TICK  {row[1]}     /     53.76 m³", 25, GREY, True, "rm")
        pen.line((40, 130, 1880, 130), fill="#27424c", width=4)
        pen.line((40, 130, 40+1840*(i+1)/LENGTH, 130), fill=TEAL, width=4)
        for col, dev in enumerate(DEVICES):
            x = 40+620*col
            label(pen, (x, 165), NAMES[dev], 29, WHITE, True)
            label(pen, (x+598, 165), captures[dev][0].upper().replace("-", " "), 19, GREY, True, "rm")
            for y, folder, title, ink in [(195, "jam-fixed", "FIXED PINS", GOLD),
                                          (550, "jam", "BREAKABLE PINS", TEAL)]:
                with Image.open(root/dev/folder/f"{i:04d}.jpg") as frame:
                    require(frame.size == (1280, 720), "wrong viewport")
                    canvas.paste(frame.resize((600, 338), Image.Resampling.LANCZOS), (x, y))
                pen.rectangle((x, y, x+220, y+34), fill=BACKGROUND)
                label(pen, (x+10, y+17), title, 18, ink, True)
        fixed = captures["Mac"][2][i]
        metrics = [("FIXED   /   DOWNSTREAM", f"{fixed[27]/1e6:.3f} m³", GOLD),
                   ("BREAKABLE   /   DOWNSTREAM", f"{row[27]/1e6:.3f} m³", TEAL),
                   ("LOAD AT BREAK" if row[25] else "LOAD", f"{row[23]/1000:.2f} kN", WHITE),
                   ("FILTERED AT BREAK" if row[25] else "FILTERED", f"{row[24]/1000:.2f} kN", WHITE)]
        for k, (title, value, ink) in enumerate(metrics):
            x = 40+465*k
            label(pen, (x, 943), title, 21, ink, True)
            label(pen, (x, 1002), value, 39, WHITE, True)
        copies = 4 if 50 <= i <= 80 else 2 if i <= 100 else 1
        yield canvas, {60: 30, 61: 30, 64: 26}.get(i, copies)
    label(pen, (1880, 35), "192 MATCHING WORLD STATES PER DEVICE", 21, TEAL, True, "rm")
    yield canvas, 42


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
        encode(args.movie, movie(args.root, captures), fps=18)


if __name__ == "__main__":
    main()
