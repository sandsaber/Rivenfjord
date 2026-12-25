"""Compare Free Dig water mass, surface velocities and roof recovery on three devices."""
import argparse
import csv
from pathlib import Path
from statistics import median

from roof_report import DEVICES, pose, require

LENGTH = 312
TOTAL = 53_760_000
CUTS = {16: (7, 2, 16, 18), 25: (9, 2, 16, 12), 55: (7, 5, 31, 18),
        63: (9, 5, 31, 12), 71: (7, 2, 31, 18), 79: (9, 2, 31, 12),
        120: (4, 4, 47, 12), 144: (11, 4, 47, 12),
        194: (15, 2, 39, 18), 203: (15, 5, 39, 18)}


def tick_at(i):
    if i < 16:
        return 27
    if i <= 144:
        return 28+2*(i-16)
    if i <= 170:
        return 284+(i-144)-int(i >= 160)
    return 309+4*(i-170)


def validate(rows, full):
    require(len(rows) == LENGTH, "incomplete route")
    for i, r in enumerate(rows):
        tick = tick_at(i)
        require(len(r) == 35 and r[:2] == [i, tick], f"wrong step at {i}")
        require(tuple(r[14:18]) == CUTS.get(i, (0, 0, 0, 0)), f"wrong stroke at {i}")
        require(r[22:26] == pose(tick, 283, r[2] & 80 == 80), f"wrong roof at {i}")
        clear = 1 if r[2] & 1280 == 1280 else -1
        require(r[26:30] == [0, 3200, clear, clear], f"wrong second roof at {i}")
        require((r[2] == 65535) if full else (bin(r[2]).count("1") in (4, 6)),
                f"unexpected working set at {i}")
        pool, west, south, east = r[30:34]
        require(min(pool, west, south, east) >= 0 and pool+west+south+east == TOTAL,
                f"water balance at {i}")
        require((pool == TOTAL) == (i < 16) and (east > 0) == (i >= 194),
                f"water crossed an intact gate at {i}")
    require(rows[159][30:] == rows[160][30:] and rows[160][34] != rows[161][34],
            "surface lost, advanced or frozen at restart")
    if not full:
        require(rows[160][20] == 299 and all(r[2] & 80 == 0 for r in rows[252:262])
                and rows[252][31:34] != rows[261][31:34] and rows[-1][24:26] == [0, 0],
                "missing reload, offscreen flow or blocked reentry")


def collect(root):
    timings = [["device", "mode", "update_median_ns", "update_p95_ns", "reload_ns"]]
    trace = [["frame", "tick", "resident_mask", "height_mm", "lake_ml", "approach_ml",
              "downstream_ml", "side_ml", "surface_crc32"]]
    captures = {}
    reference = root/"Mac/flood-full"
    common = {}
    for device in DEVICES:
        path = root/device
        backend = (path/"flood/done").read_text()
        require(backend in (("Metal", "Metal-offscreen") if device == "Mac" else ("Vulkan",)),
                "wrong renderer")
        require((path/"flood/saved").read_text() == backend, "missing process boundary")
        for full in (True, False):
            for timed in (True, False):
                mode = "flood-full" if full else "flood"
                folder = path/(mode+"-time" if timed else mode)
                require((folder/"done").read_text() == backend, "inconsistent run")
                rows = []
                for file in (["pages.csv"] if full or timed else ["pages.csv", "resume.csv"]):
                    with (folder/file).open() as source:
                        rows.extend(list(map(int, row)) for row in csv.reader(source))
                validate(rows, full)
                for i, r in enumerate(rows):
                    require(common.setdefault(i, r[30:]) == r[30:], f"water divergence at {device} {i}")
                if timed:
                    steps = sorted(r[7] for r in rows[16:] if r[0] != 160)
                    timings.append([device, mode, median(steps), steps[280], "" if full else rows[160][7]])
                    continue
                require(rows[159][20] == 299, "unconfirmed checkpoint")
                require((folder/"0159.jpg").read_bytes() == (folder/"0160.jpg").read_bytes(),
                        "camera or surface changed at checkpoint")
                for i, r in enumerate(rows):
                    data = (folder/f"{i}.world").read_bytes()
                    require(data and data == (reference/f"{i}.world").read_bytes(),
                            f"state divergence at {device} {i}")
                    for j, mask in enumerate([80, 1280]):
                        if r[2] & mask == mask:
                            name = f"{i}.{j}.crc"
                            require((folder/name).read_bytes() == (path/"flood-full"/name).read_bytes(),
                                    f"changed geometry at {device} {i}")
                if not full:
                    captures[device] = (backend, rows)
                    if device == "Mac":
                        trace.extend([r[0], r[1], r[2], r[23], *r[30:]] for r in rows)
    return timings, trace, captures


def movie(root, captures):
    from PIL import Image, ImageDraw
    from mine_movie import NAMES
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    chapters = {0: "The lake behind the wall", 16: "Breach the reservoir",
                25: "Widen the breach", 43: "Water backs up against the rail wall",
                71: "Cut through at floor level", 93: "Follow the advancing water",
                120: "Remove one support", 144: "Cut the last post",
                159: "Save during the fall and close the host",
                160: "A new process restores the moving water",
                161: "Resume the fall", 169: "Water pools behind the fallen span",
                194: "Open the side gallery", 217: "Follow the diverted flow",
                249: "The flood continues beyond the loaded area",
                275: "Return to the junction", 297: "Check the flooded track"}
    rows = captures["Mac"][1]
    for i, row in enumerate(rows):
        canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
        pen = ImageDraw.Draw(canvas)
        label(pen, (40, 35), "RIVENFJORD    /    D7     +     FLOODED MINE", 22, TEAL, True)
        label(pen, (38, 89), chapters[max(n for n in chapters if n <= i)], 40, WHITE, True)
        label(pen, (1880, 86), f"TICK  {row[1]}     /     53.76 m³", 25, GREY, True, "rm")
        pen.line((40, 130, 1880, 130), fill="#27424c", width=4)
        pen.line((40, 130, 40+1840*(i+1)/LENGTH, 130), fill=TEAL, width=4)
        for col, dev in enumerate(DEVICES):
            x = 40+620*col
            label(pen, (x, 165), NAMES[dev], 29, WHITE, True)
            label(pen, (x+598, 165), captures[dev][0].upper().replace("-", " "), 19, GREY, True, "rm")
            for y, folder, title, ink in [(195, "flood-full", "CONTINUOUS", GOLD),
                                          (550, "flood", "STREAM + RESTART", TEAL)]:
                with Image.open(root/dev/folder/f"{i:04d}.jpg") as frame:
                    require(frame.size == (1280, 720), "wrong viewport")
                    canvas.paste(frame.resize((600, 338), Image.Resampling.LANCZOS), (x, y))
                pen.rectangle((x, y, x+220, y+34), fill=BACKGROUND)
                label(pen, (x+10, y+17), title, 18, ink, True)
        left = 40
        for k, (title, ink) in enumerate([("LAKE", "#699add"), ("BEFORE THE ROOF", TEAL),
                                          ("PAST THE ROOF", GOLD), ("SIDE GALLERY", "#c39fff")]):
            x = 40+465*k
            amount = row[30+k]
            label(pen, (x, 933), title, 20, ink, True)
            label(pen, (x, 988), f"{amount/1e6:.2f} m³", 37, WHITE, True)
            right = left+1840*amount/TOTAL
            if amount:
                pen.line((left, 1040, right, 1040), fill=ink, width=12)
            left = right
        copies = 3 if 144 <= i < 169 else 2 if 16 <= i <= 30 or 194 <= i <= 212 else 1
        yield canvas, {159: 31, 160: 33}.get(i, copies)
    label(pen, (1880, 35), "312 MATCHING WORLD STATES PER DEVICE", 21, TEAL, True, "rm")
    yield canvas, 53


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
