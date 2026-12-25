"""Validate D4 camera hits, passage and persistence before rendering the comparison."""
import argparse
import csv
from pathlib import Path
from statistics import median

from rockfall_report import require
from stream_report import DEVICES

# Frame -> first solid cell and number removed. The empty shot goes through the hole.
SHOTS = {
    16: (7, 5, 31, 1), 27: (7, 5, 32, 17), 32: (0, 0, 0, 0),
    40: (9, 5, 31, 12), 51: (7, 2, 31, 18), 62: (9, 2, 31, 12),
    81: (13, 2, 27, 18), 90: (15, 1, 28, 14),
    121: (15, 5, 39, 18), 131: (15, 5, 41, 12),
    141: (15, 2, 39, 18), 151: (15, 2, 41, 12), 255: (8, 7, 31, 12),
}


def validate(rows):
    require(len(rows) == 270, "incomplete camera path")
    tick = 27
    for i, row in enumerate(rows):
        shot = SHOTS.get(i, (0, 0, 0, 0))
        tick += int(shot[3] > 0)
        require(len(row) == 20 and row[:2] == [i, tick] and tuple(row[14:18]) == shot,
                f"incorrect hit or tick at {i}")
        require(0 <= row[19] <= row[18] <= row[7] and (row[18] > 0) == (i in SHOTS)
                and (row[19] > 0) == (shot[3] > 0), f"invalid timing at {i}")
        if i in SHOTS:
            mask = 0 if i == 32 else 4 if i == 81 else 12 if i == 90 else 48 if 121 <= i <= 151 else 20
            require(row[3] == mask, f"wrong dirty neighbours at {i}")
    require(rows[189][2] & 60 == 0 and rows[225][2] == rows[240][2] == 63,
            "edited chunks did not leave and reenter")


def collect(root):
    samples = [["device", "frame", "tick", "x", "y", "z", "removed", "edit_ns", "save_ns"]]
    results = {}
    seen = {}
    for device in DEVICES:
        path = root/device
        record = path/"aim"
        for folder in (record, path/"aim-time"):
            backend = "Metal" if device == "Mac" else "Vulkan"
            require((folder/"done").read_text() == (record/"saved").read_text() == backend,
                    "incomplete run or wrong renderer")
            for name in ("shift.0", "shift.1"):
                data = (folder/name).read_bytes()
                require(data and seen.setdefault(name, data) == data, "different final slots")
            rows = []
            for name in (["pages.csv", "resume.csv"] if folder == record else ["pages.csv"]):
                with (folder/name).open() as source:
                    rows.extend(list(map(int, row)) for row in csv.reader(source))
            validate(rows)
        for i in [0, *SHOTS, 225, 240]:
            for ext in ("mesh", "world", "probe"):
                data = (record/f"{i}.{ext}").read_bytes()
                key = (27 if i == 32 else 151 if i in (225, 240) else i, ext)
                require(data and seen.setdefault(key, data) == data, f"mismatch at {device} {i}.{ext}")
            require(data == bytes(i >= f for f in (51, 62, 141, 151)), f"passage mismatch at {i}")
        require((record/"0225.jpg").read_bytes() == (record/"0240.jpg").read_bytes(),
                "changed view across restart")
        for i in SHOTS:
            r = rows[i]
            samples.append([device, i, r[1], *r[14:18], r[18]-r[19], r[19]])
        edits = [r for r in rows if r[17]]
        results[device] = [median(r[18]-r[19] for r in edits), median(r[19] for r in edits),
                           median(r[18] for r in edits)]
    return samples, results


def movie(root, costs):
    from PIL import Image, ImageDraw
    from mine_movie import NAMES
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    chapters = {0: "Aim at the rail wall", 16: "Remove a single voxel", 27: "Hit the layer behind it",
                32: "Fire through the opening", 40: "Widen the gap", 51: "A miner fits through",
                62: "The cart clears the wall", 72: "Turn toward the natural rock",
                90: "Dig deeper along the same ray", 97: "Follow the tracks to the junction",
                121: "Cut across the second seam", 151: "Both routes are open",
                166: "Leave the edited chunks behind", 190: "Return to the first cut",
                225: "Check the saved opening", 240: "Reopen the world in a new process",
                255: "Keep digging above the opening"}
    removed = 0
    for i in range(270):
        canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
        pen = ImageDraw.Draw(canvas)
        label(pen, (40, 37), "RIVENFJORD    /    D4     +     FREE DIG", 23, TEAL, True)
        label(pen, (38, 91), chapters[max(n for n in chapters if n <= i)], 42, WHITE, True)
        label(pen, (1880, 86), "CENTRE RAY    /    FIXED-STEP REPLAY", 22, GREY, True, "rm")
        pen.line((40, 134, 1880, 134), fill="#27424c", width=4)
        pen.line((40, 134, 40+1840*(i+1)/270, 134), fill=TEAL, width=4)
        for dev, (x, y, w, h) in zip(DEVICES, [(40, 163, 1220, 686), (1280, 163, 600, 337),
                                               (1280, 512, 600, 337)]):
            with Image.open(root/dev/"aim"/f"{i:04d}.jpg") as frame:
                require(frame.size == (1280, 720), "wrong viewport")
                canvas.paste(frame.resize((w, h), Image.Resampling.LANCZOS), (x, y))
            pen.rectangle((x, y, x+280, y+39), fill=BACKGROUND)
            label(pen, (x+12, y+19), NAMES[dev], 22, WHITE, True)
        removed += SHOTS.get(i, (0, 0, 0, 0))[3]
        f = max((f for f in SHOTS if f <= i), default=0)
        last = SHOTS.get(f)
        where = "Ready" if not last else "Miss" if not last[3] else "  /  ".join(map(str, last[:3]))
        state = "Reloaded" if 240 <= i < 255 else "No change" if f == 32 else "Saved"
        for k, (title, value) in enumerate([("LAST HIT    X / Y / Z", where),
                                           ("VOXELS REMOVED", str(removed)),
                                           ("WORLD", state), ("MATCHED DEVICES", "3 / 3")]):
            x = 40+465*k
            label(pen, (x, 921), title, 21, GREY, True)
            label(pen, (x, 993), value, 40, GOLD if not k else TEAL, True)
        yield canvas, 2 if i in SHOTS or 158 <= i < 225 else 1
    pen.rectangle((0, 864, 1920, 1080), fill=BACKGROUND)
    label(pen, (40, 904), "MEDIAN PER HIT    /    EDIT + SYNCHRONOUS SAVE", 21, GREY, True)
    for k, dev in enumerate(DEVICES):
        edit, save, _ = costs[dev]
        x = 40+620*k
        label(pen, (x, 959), NAMES[dev], 27, WHITE, True)
        label(pen, (x, 1019), f"{edit/1e6:.2f} ms  +  {save/1e6:.2f} ms", 32, TEAL, True)
    yield canvas, 60


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    samples, costs = collect(args.root)
    args.save.mkdir(parents=True, exist_ok=True)
    with (args.save/"strokes.csv").open("w", newline="") as out:
        csv.writer(out, lineterminator="\n").writerows(samples)
    if args.movie:
        from nav_movie import encode
        args.movie.parent.mkdir(parents=True, exist_ok=True)
        encode(args.movie, movie(args.root, costs), fps=15)


if __name__ == "__main__":
    main()
