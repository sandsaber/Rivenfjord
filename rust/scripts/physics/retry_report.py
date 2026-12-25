"""Check repeated cuts across a process restart against a continuous mine."""
import argparse
import csv
from pathlib import Path

from roof_report import DEVICES, require

LENGTH = 216
CUTS = {12: [4, 3, 23, 1], 24: [11, 3, 23, 1], 48: [11, 3, 22, 1],
        62: [4, 3, 22, 1], 84: [5, 2, 16, 18], 98: [8, 2, 16, 18]}
PROBES = {34: 1, 38: 2, 74: 2}


def tick_at(i):
    return int(i >= 12) if i < 24 else i-22-int(i >= 30)


def validate(rows, full):
    require(len(rows) == LENGTH, "incomplete route")
    for i, row in enumerate(rows):
        pieces = int(i >= 24) + int(i >= 62)
        require(len(row) == 29 + 15*pieces and row[:2] == [i, tick_at(i)], f"wrong step at {i}")
        require(row[14:18] == CUTS.get(i, [0]*4), f"wrong hit at {i}")
        require(row[2] == 65535 if full else row[2] in (63, 252), "wrong working set")
        require(row[22] == pieces and row[24] == 53_760_000, "lost wood or water")
        require(row[27] == (0 if full else PROBES.get(i, 0)), "wrong retry response")
        if i:
            before, after = rows[i-1][28], row[28]
            require(after & ~before == 0, "resurrected support")
            lost = bin(before ^ after).count("1")
            require(lost == {12: 1, 24: 9, 48: 1, 62: 9}.get(i, 0), "unexpected support change")
    require(rows[29][22:] == rows[30][22:] and rows[30][39] < 0 and rows[31][30] < rows[30][30],
            "fall lost or stalled at reload")
    require(rows[29][20] == rows[30][20] == 7, "unconfirmed checkpoint")
    require(rows[-1][25] > 0 and rows[-1][31] > rows[62][31], "no downstream motion")


def collect(root):
    trace = [["frame", "tick", "pieces", "attached_mask", "reply", "height1_1e4_m",
              "vy1_1e4_m_s", "height2_1e4_m", "total_ml", "past_gap_ml", "surface_crc32"]]
    summary = [["device", "backend", "states", "stale", "duplicates", "checkpoint_tick",
                "checkpoint_image_equal", "final_pieces"]]
    reference = root/"Mac/retry-full"
    common = {}
    backends = {}
    for device in DEVICES:
        path = root/device
        backend = (path/"retry/done").read_text()
        require(backend in (("Metal", "Metal-offscreen") if device == "Mac" else ("Vulkan",)),
                "wrong renderer")
        backends[device] = backend
        require((path/"retry/saved").read_text() == backend, "missing process boundary")
        for full in (True, False):
            folder = path/("retry-full" if full else "retry")
            require((folder/"done").read_text() == backend, "inconsistent run")
            rows = []
            for name in (["pages.csv"] if full else ["pages.csv", "resume.csv"]):
                with (folder/name).open() as source:
                    part = [list(map(int, row)) for row in csv.reader(source)]
                if not full:
                    require(len(part) == (30 if not rows else LENGTH-30), "wrong restart boundary")
                rows.extend(part)
            validate(rows, full)
            require((folder/"0029.jpg").read_bytes() == (folder/"0030.jpg").read_bytes(),
                    "checkpoint image changed")
            for i, r in enumerate(rows):
                state = r[22:27]+r[28:]
                require(common.setdefault(i, state) == state, f"physical divergence at {device} {i}")
                data = (folder/f"{i}.world").read_bytes()
                require(data and data == (reference/f"{i}.world").read_bytes(), f"world mismatch at {device} {i}")
                if not full and r[2] & 80 == 80:
                    mesh = f"{i}.0.crc"
                    require((folder/mesh).read_bytes() == (path/"retry-full"/mesh).read_bytes(),
                            f"stale page at {device} {i}")
            if not full:
                replies = [r[27] for r in rows]
                summary.append([device, backend, len(rows), replies.count(1), replies.count(2),
                                rows[30][1], 1, rows[-1][22]])
                if device == "Mac":
                    for r in rows:
                        trace.append([*r[:2], r[22], f"{r[28]:016x}", r[27],
                                      r[30] if r[22] else "", r[39] if r[22] else "",
                                      r[45] if r[22] == 2 else "", *r[24:27]])
    return summary, trace, backends


def movie(root, trace, backends):
    from PIL import Image, ImageDraw
    from mine_movie import NAMES
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    chapters = {0: "Two rows of timber, four bearings", 12: "Cut one bearing on the front row",
                24: "The front beam drops", 29: "Save during the fall and close the host",
                30: "A new process restores the falling beam", 34: "Reject an old command aimed at the rear row",
                38: "Repeat a spent cut on the front row", 48: "Cut the rear row at its current revision",
                62: "Only the second beam drops", 74: "Retry the last cut without spawning another beam",
                84: "Breach the reservoir", 98: "Widen the breach", 136: "The water lifts both original beams",
                180: "The current carries both beams to the gap"}
    for i, row in enumerate(trace[1:]):
        canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
        pen = ImageDraw.Draw(canvas)
        label(pen, (40, 35), "RIVENFJORD    /    E2     +     SUPPORT CHANGES", 22, TEAL, True)
        label(pen, (38, 89), chapters[max(n for n in chapters if n <= i)], 40, WHITE, True)
        label(pen, (1880, 86), f"TICK   {row[1]}     /     53.76 m³", 25, GREY, True, "rm")
        pen.line((40, 130, 1880, 130), fill="#27424c", width=4)
        pen.line((40, 130, 40+1840*(i+1)/LENGTH, 130), fill=TEAL, width=4)
        for col, dev in enumerate(DEVICES):
            x = 40+620*col
            label(pen, (x, 165), NAMES[dev], 29, WHITE, True)
            label(pen, (x+598, 165), backends[dev].upper().replace("-", " "), 19, GREY, True, "rm")
            for y, folder, title, ink in [(195, "retry-full", "CONTINUOUS", GOLD),
                                          (550, "retry", "RESTART + RETRIES", TEAL)]:
                with Image.open(root/dev/folder/f"{i:04d}.jpg") as frame:
                    require(frame.size == (1280, 720), "wrong viewport")
                    canvas.paste(frame.resize((600, 338), Image.Resampling.LANCZOS), (x, y))
                pen.rectangle((x, y, x+228, y+34), fill=BACKGROUND)
                label(pen, (x+10, y+17), title, 18, ink, True)
        height = lambda x: f"{x/10000:.3f} m" if x != "" else "Attached"
        metrics = [("DETACHED BEAMS", str(row[2])), ("FRONT HEIGHT", height(row[5])),
                   ("REAR HEIGHT", height(row[7])), ("MATCHED STATES", f"{i+1} / {LENGTH}")]
        for k, (title, value) in enumerate(metrics):
            x = 40+465*k
            label(pen, (x, 943), title, 21, TEAL, True)
            label(pen, (x, 1002), value, 39, WHITE, True)
        copies = 3 if 20 <= i < 80 else 2 if i < 20 or i >= 170 else 1
        yield canvas, {29: 28, 30: 30, 34: 31, 38: 18, 74: 25, 215: 37}.get(i, copies)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    summary, trace, backends = collect(args.root)
    args.save.mkdir(parents=True, exist_ok=True)
    for name, rows in (("runs", summary), ("trace", trace)):
        with (args.save/(name+".csv")).open("w", newline="") as out:
            csv.writer(out, lineterminator="\n").writerows(rows)
    if args.movie:
        from nav_movie import encode
        args.movie.parent.mkdir(parents=True, exist_ok=True)
        encode(args.movie, movie(args.root, trace, backends), fps=20)


if __name__ == "__main__":
    main()
