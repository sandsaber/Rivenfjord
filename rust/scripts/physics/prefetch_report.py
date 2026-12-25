"""Check the D3 reversal route and compare both timing orders."""
import argparse
import csv
import json
from pathlib import Path
from statistics import mean

from rockfall_report import require
from stream_report import DEVICES, EVENTS, check_state

BANDS = {0: 2, 1: 0, 20: 2, 137: 3, 143: 4, 149: 5, 158: 4, 162: 3,
         169: 4, 174: 5, 177: 6, 182: 7, 191: 6, 197: 5, 202: 4, 207: 3, 212: 2}
EDITS = {20: 4, 40: 20, 64: 20, 106: 48, 125: 48, 255: 20}
TRAVEL = range(131, 225)


def validate(rows, predicted, timed):
    require(len(rows) == 270, "incomplete route")
    mask = builds = drops = 0
    for i, row in enumerate(rows):
        frame, tick, active, changes, sync, evictions, size, ns, jobs, hits, stale, reused, extra, crc = row
        band = BANDS[max(f for f in BANDS if f <= i)]
        desired = sum(3 << (2*b) for b in range(8) if abs(b-band) <= 1)
        if i in (0, 240):
            builds = 6
            drops = 0
            dirty = desired if timed and i else 0
            counts = [0]*4
        else:
            dirty = (mask ^ desired) | EDITS.get(i, 0)
            builds += bin(dirty & desired).count("1")
            drops += bin(mask & ~desired).count("1")
        mask = desired
        require((frame, tick, active, changes, sync+hits, evictions) ==
                (i, EVENTS[max(f for f in EVENTS if f <= i)], desired, dirty, builds, drops),
                f"incorrect residency or rebuild at frame {i}")
        require(all(a <= b for a, b in zip(counts, row[8:12]))
                and 0 <= reused <= hits and hits+stale <= jobs and jobs-counts[0] <= 1
                and size > 0 and ns >= 0 and extra >= 0, f"invalid counters at {i}")
        counts = row[8:12]
        if not predicted:
            require(not any(counts) and not extra, "prefetch in synchronous baseline")
        if timed:
            require(not crc, "diagnostics in timing run")
    if predicted:
        require(rows[20][10] == rows[239][10] == 1, "stale halo case not exercised")
        require(rows[239][11] > 1 and rows[239][12] > 0, "missing staged buffers before restart")


def compare(sync, ahead):
    require(len(sync) == len(ahead), "different replay lengths")
    for i, (a, b) in enumerate(zip(sync, ahead)):
        require(a[6] == b[6] and a[13] == b[13], f"active geometry mismatch at {i}")


def collect(root):
    ref = Path(__file__).resolve().parents[3]/"research/d2-stream/control.json"
    control = {r[0]: r for r in json.loads(ref.read_text())}
    runs = [["device", "order", "mode", "travel_p95_us", "travel_max_us", "travel_sum_us",
             "redraw_p95_us", "over_18ms", "peak_vertex_bytes", "jobs", "accepted",
             "rejected", "gpu_reuses", "sync_builds"]]
    travel = [["device", "order", "mode", "frame", "update_ns"]]
    captures = {}
    for device in DEVICES:
        backend = "Metal" if device == "Mac" else "Vulkan"
        for order, base in [("capture", root), ("sync-first", root), ("ahead-first", root/"reverse")]:
            pair = []
            timed = order != "capture"
            for mode in ("sync", "ahead"):
                path = base/device/(mode+"-time" if timed else mode)
                require((path/"done").read_text() == backend, "wrong backend")
                for slot in ("shift.0", "shift.1"):
                    require((path/slot).read_bytes() == (root/"Mac/sync"/slot).read_bytes(),
                            "different world checkpoint")
                rows = []
                for name in (["pages.csv"] if timed else ["pages.csv", "resume.csv"]):
                    with (path/name).open() as source:
                        rows.extend(list(map(int, row)) for row in csv.reader(source))
                validate(rows, mode == "ahead", timed)
                pair.append(rows)
                if not timed:
                    require((path/"saved").read_text() == backend, "missing restart marker")
                    for frame, tick in EVENTS.items():
                        check_state(path, frame, control[tick])
                    for i in range(270):
                        name = f"{i:04d}.jpg"
                        data = (path/name).read_bytes()
                        require(data and data == (root/device/"sync"/name).read_bytes(),
                                f"{device} image mismatch at frame {i}")
                    captures[device, mode] = rows
                    continue
                intervals = sorted(map(int, (path/"intervals.us").read_text().split()))
                require(len(intervals) == 260 and min(intervals) > 0, "missing redraws")
                samples = sorted(rows[i][7] for i in TRAVEL)
                travel.extend([device, order, mode, i, rows[i][7]] for i in TRAVEL)
                runs.append([device, order, mode, samples[89]/1000, samples[-1]/1000,
                             sum(samples)/1000, intervals[246], sum(t > 18000 for t in intervals),
                             max(r[6]+r[12] for r in rows), *rows[239][8:12], rows[239][4]+rows[-1][4]])
            compare(*pair)
    return runs, travel, captures


def movie(root, runs, captures):
    from PIL import Image, ImageDraw
    from mine_movie import NAMES
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    titles = {0: "Prepare the next two chunks", 20: "A cut invalidates one prepared neighbour",
              40: "Open the narrow passage", 64: "Widen it for the cart",
              79: "Repeat the cut without rebuilding", 97: "Turn to the side tunnel",
              106: "Break the first layer", 125: "Clear the second crossing",
              132: "Watch the loading window move", 154: "Reverse and discard the old prediction",
              165: "Turn back toward the far end", 185: "Return to the edited wall",
              225: "Check both openings", 240: "Restart with an empty cache",
              255: "Dig again after restart"}
    for i in range(270):
        card = Image.new("RGB", (1920, 1080), BACKGROUND)
        pen = ImageDraw.Draw(card)
        label(pen, (40, 35), "RIVENFJORD    /    D3     +     DEEP SHIFT", 22, TEAL, True)
        label(pen, (38, 89), titles[max(f for f in titles if f <= i)], 40, WHITE, True)
        label(pen, (1880, 86), "FIXED-STEP REPLAY", 22, GREY, True, "rm")
        pen.line((40, 130, 1880, 130), fill="#27424c", width=4)
        pen.line((40, 130, 40+1840*(i+1)/270, 130), fill=TEAL, width=4)
        for col, device in enumerate(DEVICES):
            x = 40+620*col
            label(pen, (x, 165), NAMES[device], 29, WHITE, True)
            label(pen, (x+598, 165), "METAL" if not col else "VULKAN", 19, GREY, True, "rm")
            for y, mode, ink in [(195, "sync", GOLD), (550, "ahead", TEAL)]:
                with Image.open(root/device/mode/f"{i:04d}.jpg") as frame:
                    require(frame.size == (1280, 720), "wrong viewport")
                    card.paste(frame.resize((600, 338), Image.Resampling.LANCZOS), (x, y))
                rows = captures[device, mode]
                count = rows[i][4] + (rows[239][4] if i >= 240 else 0)
                title = "D2   SYNC" if mode == "sync" else "D3   PREFETCH"
                pen.rectangle((x, y, x+599, y+33), fill=BACKGROUND)
                label(pen, (x+10, y+16), title, 18, ink, True)
                label(pen, (x+588, y+16), f"{count} on-demand builds", 18, WHITE, True, "rm")
            current = captures[device, "ahead"][i]
            label(pen, (x, 930), "ACTIVE CHUNKS", 19, GREY, True)
            for page in range(16):
                a, b = x+34*(page//2), 965+28*(page%2)
                pen.rectangle((a, b, a+28, b+22), fill=TEAL if current[2] & (1 << page) else "#28444d")
            label(pen, (x+326, 930), "GPU BUFFER REUSES", 19, GREY, True)
            label(pen, (x+326, 991), str(current[11]), 38, TEAL, True)
        yield card, 2 if 131 <= i < 225 else 1
    pen.rectangle((0, 900, 1920, 1080), fill=BACKGROUND)
    for col, device in enumerate(DEVICES):
        x = 40+620*col
        times = [mean(r[3] for r in runs if r[0] == device and r[2] == m)/1000 for m in ("sync","ahead")]
        label(pen, (x, 933), "TRAVEL UPDATE   /   MEAN OF TWO P95s", 19, GREY, True)
        label(pen, (x, 984), f"{times[0]:.2f}  →  {times[1]:.2f} ms", 33, WHITE, True)
    peaks = [max(r[8] for r in runs if r[2] == m)/1048576 for m in ("sync", "ahead")]
    label(pen, (40, 1045), f"810 matched frame pairs     /     Peak vertex buffers including prefetch "
          f"{peaks[0]:.2f} → {peaks[1]:.2f} MiB", 24, TEAL, True)
    yield card, 60


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    runs, travel, captures = collect(args.root)
    args.save.mkdir(parents=True, exist_ok=True)
    for name, rows in (("runs", runs), ("travel", travel)):
        with (args.save/(name+".csv")).open("w", newline="") as stream:
            csv.writer(stream, lineterminator="\n").writerows(rows)
    if args.movie:
        from nav_movie import encode
        args.movie.parent.mkdir(parents=True, exist_ok=True)
        encode(args.movie, movie(args.root, runs, captures), fps=15)


if __name__ == "__main__":
    main()
