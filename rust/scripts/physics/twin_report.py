"""Check repeated bridging, process recovery and paired reload timings."""
import argparse
import csv
from pathlib import Path
from statistics import median

from roof_report import DEVICES, require

LENGTH = 424
TOTAL = 53_760_000
CUTS = {12: [4, 2, 23, 6], 24: [11, 2, 23, 6], 50: [5, 2, 16, 18],
        60: [8, 2, 16, 18], 192: [5, 2, 32, 18], 200: [11, 2, 32, 12]}


def tick_at(i):
    return int(i >= 12) if i < 24 else i-22-int(i >= 363)


def validate(rows, full, offset):
    require(len(rows) == LENGTH, "incomplete route")
    for i, r in enumerate(rows):
        tick = tick_at(i)
        pieces = 2 if tick >= 2 else 0
        require(len(r) == 31+15*pieces and r[:2] == [i, tick], f"wrong step at {i}")
        hit = [4, 2, 32, 18] if offset and i == 192 else CUTS.get(i, [0]*4)
        require(r[14:18] == hit and r[22] == pieces, f"wrong cut at {i}")
        require(r[2] == 65535 if full else bin(r[2]).count("1") == 6, "wrong working set")
        require(r[24] == TOTAL and 0 <= r[30] <= r[25] <= TOTAL, f"water balance at {i}")
        first = tick-110 if 111 <= tick < (178 if offset else 170) else 0
        second = max(0, tick-318) if not offset else 0
        require((r[23], r[27]) == (first, second), f"broken contact history at {i}")
        require(bool(r[28]) == bool(first) and bool(r[29]) == bool(second), "wrong contact mask")
        if tick == 250:
            require(all(132000 < r[k] < 188000 for k in (33, 48)), "beams did not clear the first gap")
    require(rows[162][28] == 3 and rows[363][29] == (0 if offset else 3), "different beams")
    require(rows[362][22:] == rows[363][22:] and rows[364][26] != rows[363][26]
            and rows[363][20] == 340, "changed or stalled checkpoint")


def paired(folder):
    with (folder/"reload.csv").open() as source:
        rows = list(csv.DictReader(source))
    require(len(rows) == 24, "missing reload pair")
    totals = {"rebuild": [], "reuse": []}
    samples = []
    for index, row in enumerate(rows):
        pair = index//2
        mode = ("rebuild", "reuse")[(index+pair) % 2]
        require(int(row["pair"]) == pair and row["mode"] == mode, "wrong reload order")
        restore, submit, built = (int(row[k]) for k in ("restore_ns", "submit_ns", "rebuilt"))
        require(min(restore, submit) > 0 and built == (10 if mode == "rebuild" else 0), "invalid sample")
        totals[mode].append(restore+submit)
        samples.append([pair, mode, restore, submit, built])
    return samples, median(totals["rebuild"]), median(totals["reuse"])


def collect(root):
    timings = [["device", "update_median_ns", "update_p95_ns", "flush_and_reload_ns",
                "rebuild_median_ns", "reuse_median_ns"]]
    samples = [["device", "pair", "mode", "restore_ns", "submit_ns", "rebuilt"]]
    trace = [["frame", "tick", "resident_mask", "pieces", "contact1_ticks", "total_ml",
              "past1_ml", "surface_crc32", "contact2_ticks", "mask1", "mask2", "past2_ml",
              "offset_contact1_ticks", "offset_contact2_ticks", "offset_past2_ml", "z1_mm", "z2_mm"]]
    common = {}
    captures = {}
    for device in DEVICES:
        path = root/device
        backend = (path/"twin/done").read_text()
        require(backend in (("Metal", "Metal-offscreen") if device == "Mac" else ("Vulkan",)),
                "wrong renderer")
        require((path/"twin/saved").read_text() == backend, "missing process boundary")
        for mode in ("twin-full", "twin-offset", "twin", "twin-time"):
            folder = path/mode
            offset = mode == "twin-offset"
            require((folder/"done").read_text() == backend, "inconsistent run")
            rows = []
            for name in (["pages.csv", "resume.csv"] if mode == "twin" else ["pages.csv"]):
                with (folder/name).open() as source:
                    part = [list(map(int, row)) for row in csv.reader(source)]
                if mode == "twin":
                    require(len(part) == (363 if not rows else LENGTH-363), "wrong restart boundary")
                rows.extend(part)
            validate(rows, mode == "twin-full", offset)
            for i, r in enumerate(rows):
                key = (offset and i >= 192, i)
                require(common.setdefault(key, r[22:]) == r[22:], f"state divergence at {device} {mode} {i}")
            if mode == "twin-time":
                pairs, old, new = paired(folder)
                samples.extend([device, *p] for p in pairs)
                steps = sorted(r[7] for r in rows[24:] if r[0] != 363)
                timings.append([device, median(steps), steps[379], rows[363][7], old, new])
                continue
            require(rows[362][20] == 340 and (folder/"0362.jpg").read_bytes() == (folder/"0363.jpg").read_bytes(),
                    "checkpoint unconfirmed or camera changed")
            reference = root/"Mac"/("twin-offset" if offset else "twin-full")
            for i, r in enumerate(rows):
                name = f"{i}.world"
                data = (folder/name).read_bytes()
                require(data and data == (reference/name).read_bytes(), f"world mismatch at {device} {mode} {i}")
                if mode == "twin" and r[2] & 80 == 80:
                    mesh = f"{i}.0.crc"
                    require((folder/mesh).read_bytes() == (path/"twin-full"/mesh).read_bytes(),
                            f"stale page at {device} {i}")
            if offset:
                other = rows
            if mode == "twin":
                captures[device] = (backend, rows, other)
                if device == "Mac":
                    for r, alt in zip(rows, other):
                        z = [round(r[k]/10) for k in (33, 48)] if r[22] else ["", ""]
                        trace.append([*r[:3], *r[22:31], alt[23], alt[27], alt[30], *z])
    return timings, samples, trace, captures


def movie(root, captures, timings):
    from PIL import Image, ImageDraw
    from mine_movie import NAMES
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    chapters = {0: "Two openings, one timber frame", 12: "Cut both posts",
                24: "The lintels fall onto the track", 50: "Open the reservoir",
                88: "Water lifts the same two beams", 133: "Both beams span the first gap",
                175: "Move one cut by 40 cm", 192: "The lower route clears first",
                200: "Cut the other side in both runs", 221: "Follow the released beams",
                279: "The roof bearings form the second gap",
                341: "Both beams lodge again in the lower route",
                362: "Save the second jam and close the host",
                363: "Restore the jam in a new process",
                375: "The contact chain survives the restart"}
    rows = captures["Mac"][1]
    for i, row in enumerate(rows):
        canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
        pen = ImageDraw.Draw(canvas)
        label(pen, (40, 35), "RIVENFJORD    /    D10     +     TWO CONSTRICTIONS", 22, TEAL, True)
        label(pen, (38, 89), chapters[max(n for n in chapters if n <= i)], 40, WHITE, True)
        label(pen, (1880, 86), f"TICK  {row[1]}     /     53.76 m³", 25, GREY, True, "rm")
        pen.line((40, 130, 1880, 130), fill="#27424c", width=4)
        pen.line((40, 130, 40+1840*(i+1)/LENGTH, 130), fill=TEAL, width=4)
        for col, dev in enumerate(DEVICES):
            x = 40+620*col
            label(pen, (x, 165), NAMES[dev], 29, WHITE, True)
            label(pen, (x+598, 165), captures[dev][0].upper().replace("-", " "), 19, GREY, True, "rm")
            for y, folder, title, ink in [(195, "twin-offset", "CUT AT X = 4", GOLD),
                                          (550, "twin", "CUT AT X = 5", TEAL)]:
                with Image.open(root/dev/folder/f"{i:04d}.jpg") as frame:
                    require(frame.size == (1280, 720), "wrong viewport")
                    canvas.paste(frame.resize((600, 338), Image.Resampling.LANCZOS), (x, y))
                pen.rectangle((x, y, x+220, y+34), fill=BACKGROUND)
                label(pen, (x+10, y+17), title, 18, ink, True)
        alt = captures["Mac"][2][i]
        metrics = [("UPPER   /   FIRST GAP", alt[23], GOLD), ("UPPER   /   SECOND GAP", alt[27], GOLD),
                   ("LOWER   /   FIRST GAP", row[23], TEAL), ("LOWER   /   SECOND GAP", row[27], TEAL)]
        for k, (title, ticks, ink) in enumerate(metrics):
            x = 40+465*k
            label(pen, (x, 943), title, 21, ink, True)
            label(pen, (x, 1002), f"{ticks/30:.2f} s" if ticks else "NO BRIDGE", 36, WHITE, True)
        copies = 2 if 12 <= i < 45 or 171 <= i < 211 or 312 <= i <= 376 else 1
        yield canvas, {192: 24, 362: 31, 363: 32}.get(i, copies)

    canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
    pen = ImageDraw.Draw(canvas)
    label(pen, (95, 92), "RIVENFJORD    /    D10     +     WORLD RECOVERY", 26, TEAL, True)
    label(pen, (95, 188), "Reload the same saved jam at tick 340", 58, WHITE, True)
    label(pen, (95, 272), "12 alternating pairs per device     /     median CPU time     /     save already on disk", 29, GREY)
    for x, name, colour in [(96, "DEVICE", GREY), (750, "REBUILD", GOLD), (1110, "REUSE", TEAL), (1480, "TIME SAVED", WHITE)]:
        label(pen, (x, 418), name, 25, colour, True)
    for n, (device, *_, old, new) in enumerate(timings[1:]):
        y = 520 + n*127
        pen.line((95, y-65, 1820, y-65), fill="#27424c", width=3)
        label(pen, (96, y), NAMES[device], 39, WHITE, True)
        label(pen, (750, y), f"{old/1e6:.2f} ms", 39, GOLD, True)
        label(pen, (1110, y), f"{new/1e6:.2f} ms", 39, TEAL, True)
        label(pen, (1480, y), f"{100*(1-new/old):.1f}%", 39, WHITE, True)
    label(pen, (95, 930), "424 matching world states per device across the restart", 32, TEAL, True)
    label(pen, (95, 997), "Excludes application startup, pending writes and GPU completion.", 25, GREY)
    yield canvas, 110


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    timings, samples, trace, captures = collect(args.root)
    args.save.mkdir(parents=True, exist_ok=True)
    for name, rows in (("runs", timings), ("reload", samples), ("trace", trace)):
        with (args.save/(name+".csv")).open("w", newline="") as out:
            csv.writer(out, lineterminator="\n").writerows(rows)
    if args.movie:
        from nav_movie import encode
        args.movie.parent.mkdir(parents=True, exist_ok=True)
        encode(args.movie, movie(args.root, captures, timings), fps=24)


if __name__ == "__main__":
    main()
