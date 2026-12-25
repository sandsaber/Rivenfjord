"""Compare Free Dig's synchronous and queued saves, including a torn checkpoint."""
import argparse
import csv
from pathlib import Path
from statistics import median

from aim_report import DEVICES, SHOTS, require, validate


def read_run(path, backend, slots, capture=False):
    require((path/"done").read_text() == backend, "incomplete run or wrong renderer")
    for slot in ("shift.0", "shift.1"):
        data = (path/slot).read_bytes()
        require(data and data == slots.setdefault(slot, data), "different final slot")
    rows = []
    if capture:
        require((path/"saved").read_text() == backend, "missing process boundary")
    for name in (["pages.csv", "resume.csv"] if capture else ["pages.csv"]):
        with (path/name).open() as source:
            rows.extend(list(map(int, row)) for row in csv.reader(source))
    return rows


def acknowledgements(rows):
    confirmed = 27
    receipts = {}
    for row in rows:
        require(len(row) == 22 and confirmed <= row[20] <= row[1], "invalid confirmation")
        if row[20] > confirmed:
            confirmed = row[20]
            require(row[21] > 0, "missing save completion time")
            receipts[confirmed] = row[21]
    return receipts


def check_crash(path, sync, crash):
    require(len(crash) == 270, "incomplete recovery")
    acknowledgements(crash)
    require(crash[151][1] == 38 and crash[151][20] == crash[152][1] == crash[152][20] == 37,
            "wrong recovery point")
    require(crash[153][14:18] == list(SHOTS[151]) and crash[-1][20] == 39, "retry missing")
    for i, row in enumerate(crash):
        reference = sync[141 if i == 152 else i]
        require(row[0] == i and row[1:3] == reference[1:3] and row[13] == reference[13],
                f"geometry or world tick mismatch at {i}")
    partial = (path/"torn.part").read_bytes()
    require(len(partial) > 4 and len(partial) == 4+int.from_bytes(partial[:4], "little")
            and (path/"shift.1").read_bytes().startswith(partial), "invalid partial record")
    for i in [0, *SHOTS, 152, 153, 225, 240]:
        expected = {152: 141, 153: 151}.get(i, i)
        for ext in ("mesh", "probe", "world"):
            data = (path/f"{i}.{ext}").read_bytes()
            require(data and data == (path.parent/"aim"/f"{expected}.{ext}").read_bytes(),
                    f"wrong {ext} after stroke at {i}")


def collect(root):
    samples = [["device", "order", "frame", "tick", "sync_hit_ns", "async_hit_ns",
                "sync_save_ns", "enqueue_ns", "completion_ns"]]
    recordings, slots = {}, {}
    for device in DEVICES:
        path = root/device
        backend = (path/"crash/done").read_text()
        require(backend in (("Metal", "Metal-offscreen") if device == "Mac" else ("Vulkan",)),
                "unexpected backend")
        sync = read_run(path/"aim", backend, slots, True)
        validate(sync)
        crash = read_run(path/"crash", backend, slots, True)
        check_crash(path/"crash", sync, crash)
        recordings[device] = (backend, crash)
        for order, base in [("sync-first", root), ("async-first", root/"reverse")]:
            control = read_run(base/device/"aim-time", backend, slots)
            async_rows = read_run(base/device/"save-time", backend, slots)
            validate(control)
            validate([row[:20] for row in async_rows])
            receipts = acknowledgements(async_rows)
            require(set(receipts) == set(range(28, 40)), "timed shots must each have a receipt")
            for i in SHOTS:
                a, b = control[i], async_rows[i]
                if a[17]:
                    samples.append([device, order, i, a[1], a[18], b[18], a[19], b[19], receipts[b[1]]])
    return samples, recordings


def movie(root, samples, recordings):
    from PIL import Image, ImageDraw
    from mine_movie import NAMES
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    chapters = {0: "Same aim, two save paths", 16: "Cut through the rail wall",
                62: "Open the cart route", 76: "Dig through natural rock",
                111: "Widen the side passage", 141: "Commit tick 37",
                151: "Stop D5 during the write for tick 38",
                152: "Reopen tick 37 without the last cut",
                153: "Repeat the unconfirmed stroke", 154: "Check the reopened passage",
                166: "Leave the edited chunks behind", 190: "Return to the first cut",
                240: "D4 restarts normally", 255: "Keep digging in both worlds"}
    for i in range(270):
        canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
        pen = ImageDraw.Draw(canvas)
        label(pen, (40, 35), "RIVENFJORD    /    D5     +     FREE DIG", 22, TEAL, True)
        label(pen, (38, 89), chapters[max(n for n in chapters if n <= i)], 41, WHITE, True)
        label(pen, (1880, 86), "FIXED-STEP REPLAY", 22, GREY, True, "rm")
        pen.line((40, 130, 1880, 130), fill="#27424c", width=4)
        pen.line((40, 130, 40+1840*(i+1)/270, 130), fill=TEAL, width=4)
        for col, dev in enumerate(DEVICES):
            x = 40+620*col
            backend, trace = recordings[dev]
            label(pen, (x, 165), NAMES[dev], 29, WHITE, True)
            label(pen, (x+598, 165), backend.upper().replace("-", " "), 19, GREY, True, "rm")
            for y, folder, title, ink in [(195, "aim", "D4   /   SYNC", GOLD),
                                          (550, "crash", "D5   /   ASYNC", TEAL)]:
                with Image.open(root/dev/folder/f"{i:04d}.jpg") as frame:
                    require(frame.size == (1280, 720), "wrong viewport")
                    canvas.paste(frame.resize((600, 338), Image.Resampling.LANCZOS), (x, y))
                pen.rectangle((x, y, x+177, y+34), fill=BACKGROUND)
                label(pen, (x+10, y+17), title, 18, ink, True)
            tick, confirmed = trace[i][1], trace[i][20]
            label(pen, (x, 934), "D5   /   VISIBLE        CONFIRMED", 20, GREY, True)
            label(pen, (x+72, 998), str(tick), 37, WHITE, True)
            label(pen, (x+249, 998), str(confirmed), 37, TEAL, True)
            state = "Restored" if i == 152 else "Writing" if tick != confirmed else "Saved"
            label(pen, (x+580, 996), state, 30, GOLD if tick != confirmed else TEAL, True, "rm")
        yield canvas, {151: 32, 152: 42, 153: 25, 155: 16}.get(i, 1)
    pen.rectangle((0, 900, 1920, 1080), fill=BACKGROUND)
    for col, dev in enumerate(DEVICES):
        x = 40+620*col
        sync, queued = [median(r[k] for r in samples if r[0] == dev)/1e6 for k in (4, 5)]
        label(pen, (x, 935), "MEDIAN HIT ON THE MAIN THREAD", 19, GREY, True)
        label(pen, (x, 984), f"{sync:.2f}  →  {queued:.2f} ms", 33, WHITE, True)
    label(pen, (40, 1045), "24 hits per mode and device    /    Both final save slots match byte for byte.", 24, TEAL, True)
    yield canvas, 60


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    samples, recordings = collect(args.root)
    args.save.mkdir(parents=True, exist_ok=True)
    with (args.save/"hits.csv").open("w", newline="") as out:
        csv.writer(out, lineterminator="\n").writerows(samples)
    if args.movie:
        from nav_movie import encode
        args.movie.parent.mkdir(parents=True, exist_ok=True)
        encode(args.movie, movie(args.root, samples, recordings), fps=15)


if __name__ == "__main__":
    main()
