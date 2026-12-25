"""Check support cuts, free rotation, contact duration and recovery on three hosts."""
import argparse
import csv
from pathlib import Path
from statistics import median

from roof_report import DEVICES, require

LENGTH = 274
TOTAL = 53_760_000
CUTS = {12: [4, 2, 23, 6], 24: [11, 2, 23, 6], 50: [5, 2, 16, 18],
        60: [8, 2, 16, 18], 193: [4, 2, 32, 18], 201: [11, 2, 32, 18]}


def tick_at(i):
    return int(i >= 12) if i < 24 else i-22-int(i >= 173)


def validate(rows, full, wide):
    require(len(rows) == LENGTH, "incomplete route")
    for i, r in enumerate(rows):
        pieces = 2 if i >= 24 else 0
        require(len(r) == 27+15*pieces and r[:2] == [i, tick_at(i)], f"wrong step at {i}")
        hit = None if wide and i >= 193 else CUTS.get(i)
        require(r[14:18] == (hit or [0]*4), f"wrong cut at {i}")
        require(r[2] == 65535 if full else bin(r[2]).count("1") == 6, "wrong working set")
        require(r[22] == pieces and r[24] == TOTAL and 0 <= r[25] <= TOTAL, "lost wood or water")
        if wide or i >= 193:
            require(r[23] == 0, "unexpected bridge")
        elif 151 <= i <= 192:
            require(r[23] >= 15 and (i == 173 or r[23] == rows[i-1][23]+1), "lost contact")
    require(rows[172][22:] == rows[173][22:] and rows[174][26] != rows[173][26],
            "changed or stalled checkpoint")
    require(rows[173][20] == 150 and abs(rows[117][32]) > 2000, "missing reload or rotation")
    require(all((rows[172][k] > 132000) == wide and rows[-1][k] > 132000 for k in (29, 44)),
            "wrong side of the opening")


def collect(root):
    timings = [["device", "mode", "update_median_ns", "update_p95_ns", "reload_ns"]]
    trace = [["frame", "tick", "resident_mask", "pieces", "contact_ticks", "total_ml",
              "downstream_ml", "surface_crc32", "wide_downstream_ml", "wide_surface_crc32",
              "z1_mm", "z2_mm", "axis1_y_1e4", "axis1_z_1e4", "wide_axis1_z_1e4"]]
    captures = {}
    common = {}
    for device in DEVICES:
        path = root/device
        backend = (path/"drift/done").read_text()
        require(backend in (("Metal", "Metal-offscreen") if device == "Mac" else ("Vulkan",)),
                "wrong renderer")
        require((path/"drift/saved").read_text() == backend, "missing process boundary")
        for mode in ("drift-full", "drift-wide", "drift", "drift-time", "drift-wide-time"):
            full, wide, timed = mode == "drift-full", mode.startswith("drift-wide"), mode.endswith("time")
            folder = path/mode
            require((folder/"done").read_text() == backend, "inconsistent run")
            rows = []
            for name in (["pages.csv", "resume.csv"] if mode == "drift" else ["pages.csv"]):
                with (folder/name).open() as source:
                    part = [list(map(int, row)) for row in csv.reader(source)]
                if mode == "drift":
                    require(len(part) == (173 if not rows else LENGTH-173), "wrong restart boundary")
                rows.extend(part)
            validate(rows, full, wide)
            for i, r in enumerate(rows):
                key = (wide, i)
                require(common.setdefault(key, r[22:]) == r[22:], f"state divergence at {device} {mode} {i}")
            if timed:
                steps = sorted(r[7] for r in rows[24:] if r[0] != 173)
                timings.append([device, mode, median(steps), steps[236], rows[173][7]])
                continue
            require(rows[172][20] == 150 and (folder/"0172.jpg").read_bytes() == (folder/"0173.jpg").read_bytes(),
                    "checkpoint unconfirmed or camera changed")
            # Vertex bytes include locally generated scenery. Compare within a backend.
            wide_mesh = {}
            reference = root/"Mac"/("drift-wide" if wide else "drift-full")
            for i, r in enumerate(rows):
                name = f"{i}.world"
                data = (folder/name).read_bytes()
                require(data and data == (reference/name).read_bytes(), f"world mismatch at {device} {mode} {i}")
                for j, mask in enumerate([80, 1280]):
                    if r[2] & mask == mask:
                        name = f"{i}.{j}.crc"
                        geometry = (folder/name).read_bytes()
                        expected = (wide_mesh.setdefault(j, geometry) if wide
                                    else (path/"drift-full"/name).read_bytes())
                        require(len(geometry) == 4 and geometry == expected, f"changed rock at {device} {i}")
            if wide:
                open_rows = rows
            if mode == "drift":
                require(rows[172][25] < open_rows[172][25], "missing flow difference")
                captures[device] = (backend, rows, open_rows)
                if device == "Mac":
                    for r, w in zip(rows, open_rows):
                        pose = [round(r[29]/10), round(r[44]/10), r[31], r[32], w[32]] if r[22] else [""]*5
                        trace.append([*r[:3], *r[22:27], *w[25:27], *pose])
    return timings, trace, captures


def movie(root, captures):
    from PIL import Image, ImageDraw
    from mine_movie import NAMES
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    chapters = {0: "Cut the left post", 12: "One post still carries the frame",
                24: "The second cut releases both beams", 50: "Breach the lake wall",
                60: "Widen the breach", 83: "Uneven drag turns the timber",
                126: "The same beams reach two different openings",
                151: "A contact chain spans the narrow opening",
                172: "Save the jam and close the host", 173: "Restore the jam in a new process",
                181: "The beams keep moving against the walls",
                193: "Cut away the left shoulder", 201: "Open the other side",
                221: "The current carries both beams through"}
    rows = captures["Mac"][1]
    for i, row in enumerate(rows):
        canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
        pen = ImageDraw.Draw(canvas)
        label(pen, (40, 35), "RIVENFJORD    /    D9     +     BROKEN SUPPORTS", 22, TEAL, True)
        label(pen, (38, 89), chapters[max(n for n in chapters if n <= i)], 40, WHITE, True)
        label(pen, (1880, 86), f"TICK  {row[1]}     /     53.76 m³", 25, GREY, True, "rm")
        pen.line((40, 130, 1880, 130), fill="#27424c", width=4)
        pen.line((40, 130, 40+1840*(i+1)/LENGTH, 130), fill=TEAL, width=4)
        for col, dev in enumerate(DEVICES):
            x = 40+620*col
            label(pen, (x, 165), NAMES[dev], 29, WHITE, True)
            label(pen, (x+598, 165), captures[dev][0].upper().replace("-", " "), 19, GREY, True, "rm")
            for y, folder, title, ink in [(195, "drift-wide", "4.0 m   /   OPEN", GOLD),
                                          (550, "drift", "1.6 m   /   RESTART" if i < 193 else "WIDENED", TEAL)]:
                with Image.open(root/dev/folder/f"{i:04d}.jpg") as frame:
                    require(frame.size == (1280, 720), "wrong viewport")
                    canvas.paste(frame.resize((600, 338), Image.Resampling.LANCZOS), (x, y))
                pen.rectangle((x, y, x+220, y+34), fill=BACKGROUND)
                label(pen, (x+10, y+17), title, 18, ink, True)
        wide = captures["Mac"][2][i]
        metrics = [("OPEN   /   DOWNSTREAM", f"{wide[25]/1e6:.3f} m³", GOLD),
                   ("EDITED   /   DOWNSTREAM", f"{row[25]/1e6:.3f} m³", TEAL),
                   ("BEAMS RELEASED", str(row[22]), WHITE),
                   ("CONTACT ACROSS GAP", f"{row[23]/30:.2f} s", WHITE)]
        for k, (title, value, ink) in enumerate(metrics):
            x = 40+465*k
            label(pen, (x, 943), title, 21, ink, True)
            label(pen, (x, 1002), value, 39, WHITE, True)
        copies = 3 if 20 <= i < 47 else 2 if i < 24 or 115 <= i < 222 else 1
        yield canvas, {172: 27, 173: 30}.get(i, copies)
    label(pen, (1880, 35), "274 MATCHING WORLD STATES PER DEVICE", 21, TEAL, True, "rm")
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
