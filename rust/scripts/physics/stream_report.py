"""Validate both D2 routes against Deep Shift and compare resident vertex bytes."""
import argparse
import csv
from hashlib import sha256
import json
from pathlib import Path
from statistics import median

from rockfall_report import require

DEVICES = ("Mac", "A16", "S26")
EVENTS = {0: 27, 20: 29, 40: 30, 64: 42, 79: 43, 106: 44, 125: 45,
          225: 45, 240: 45, 255: 46}
BANDS = {0: 2, 139: 3, 147: 4, 153: 5, 159: 6, 166: 7,
         185: 6, 193: 5, 199: 4, 204: 3, 210: 2}
DIRTY = {20: 20, 40: 20, 64: 20, 106: 48, 125: 48, 255: 20}


def validate_trace(rows, stream, timed):
    require(len(rows) == 270, "incomplete route")
    mask = builds = drops = 0
    for i, row in enumerate(rows):
        frame, tick, active, changes, built, evicted, size, ns = row
        band = BANDS[max(f for f in BANDS if f <= i)]
        desired = (63 << (2*band-2)) & 65535 if stream else 65535
        restart = stream and i == 240
        if not i or restart:
            builds = bin(desired).count("1")
            drops = 0
            dirty = desired if restart and timed else 0
        else:
            dirty = (desired ^ mask) | DIRTY.get(i, 0)
            builds += bin(dirty & desired).count("1")
            drops += bin(mask & ~desired).count("1")
        mask = desired
        require(frame == i and tick == EVENTS[max(f for f in EVENTS if f <= i)]
                and (active, changes, built, evicted) == (mask, dirty, builds, drops)
                and size > 0 and ns >= 0, f"page trace mismatch at {i}")


def check_state(path, frame, reference):
    tick, probes, mesh, world = reference
    require(EVENTS[frame] == tick and bytes(probes) == (path/f"{frame}.probe").read_bytes(),
            f"sweep mismatch at {frame}")
    for ext, digest in [("mesh", mesh), ("world", world)]:
        data = (path/f"{frame}.{ext}").read_bytes()
        require(data and sha256(data).hexdigest() == digest, f"{ext} mismatch at {frame}")


def collect(root):
    ref = root/"reference"
    checks = json.loads((ref/"control.json").read_text())
    require([r[0] for r in checks] == sorted(set(EVENTS.values()))
            and json.loads((ref/"restored.json").read_text()) == checks[-2:],
            "Godot restart mismatch")
    control = {row[0]: row for row in checks}
    for t, probes, _, _ in checks:
        require(probes == [t >= 30, t >= 42, t >= 45, t >= 45], "unexpected reference passage")
    results = [["device", "backend", "mode", "peak_vertex_bytes", "builds", "evictions",
                "redraw_median_us", "redraw_p95_us", "max_crossing_ns", "max_edit_ns"]]
    traces = {}
    for device in DEVICES:
        path = root/device
        backend = (path/"stream/done").read_text()
        expected = "Metal" if device == "Mac" else "Vulkan"
        require(backend in (expected, expected+"-offscreen"), "unexpected backend")
        require((path/"stream/saved").read_text() == backend, "missing process boundary")
        for mode in ("resident", "stream"):
            streamed = mode == "stream"
            capture = path/mode
            for f, tick in EVENTS.items():
                check_state(capture, f, control[tick])
            if streamed:
                require((capture/"0225.jpg").read_bytes() == (capture/"0240.jpg").read_bytes(),
                        "view changed across restart")
            for timed in (False, True):
                folder = path/(mode+"-time") if timed else capture
                require((folder/"done").read_text() == backend, "inconsistent renderer")
                for slot in ("shift.0", "shift.1"):
                    require((folder/slot).read_bytes() == (root/"Mac/stream"/slot).read_bytes(),
                            "different checkpoint")
                rows = []
                files = ["pages.csv"]
                if streamed and not timed:
                    files.append("resume.csv")
                for name in files:
                    with (folder/name).open() as source:
                        rows.extend(list(map(int, row)) for row in csv.reader(source))
                validate_trace(rows, streamed, timed)
                trace = [(r[2], r[6]) for r in rows]
                require(traces.setdefault(mode, trace) == trace, "vertex allocation mismatch")
            intervals = sorted(map(int, (folder/"intervals.us").read_text().split()))
            require(len(intervals) == 260 and min(intervals) > 0, "missing redraw samples")
            results.append([device, backend, mode, max(r[6] for r in rows),
                            rows[-1][4] + (rows[239][4] if streamed else 0), rows[239][5],
                            median(intervals), intervals[246],
                            max(rows[f][7] for f in BANDS if f) if streamed else "",
                            max(rows[f][7] for f in DIRTY)])
    return checks, results, traces


def movie(root, traces):
    from PIL import Image, ImageDraw
    from mine_movie import NAMES
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    titles = {0: "Load the rail tunnel", 20: "Cut one layer at the chunk boundary",
              40: "A miner fits through the opening", 64: "Widen the cut for the cart",
              79: "Repeat the cut without rebuilding", 94: "Turn toward the side tunnel",
              106: "Cut into the second boundary", 125: "Open the side tunnel",
              136: "Leave both cuts behind", 166: "Only four chunks remain loaded",
              185: "Return to the edited chunks", 225: "Check both passages again",
              240: "Restart the streaming host from disk", 255: "Keep digging after restart"}
    for i, (mask, size) in enumerate(traces["stream"]):
        card = Image.new("RGB", (1920, 1080), BACKGROUND)
        pen = ImageDraw.Draw(card)
        label(pen, (40, 35), "RIVENFJORD    /    D2     +     DEEP SHIFT", 22, TEAL, True)
        label(pen, (38, 89), titles[max(f for f in titles if f <= i)], 42, WHITE, True)
        label(pen, (1880, 86), "RUST    /    FIXED-STEP REPLAY", 22, GREY, True, "rm")
        pen.line((40, 130, 1880, 130), fill="#27424c", width=4)
        pen.line((40, 130, 40+1840*(i+1)/270, 130), fill=TEAL, width=4)
        for col, device in enumerate(DEVICES):
            x = 40+620*col
            label(pen, (x, 165), NAMES[device], 29, WHITE, True)
            backend = (root/device/"stream/done").read_text().upper().replace("-", " ")
            label(pen, (x+598, 165), backend, 19, GREY, True, "rm")
            for y, mode, ink in [(195, "resident", GOLD), (550, "stream", TEAL)]:
                with Image.open(root/device/mode/f"{i:04d}.jpg") as frame:
                    require(frame.size == (1280, 720), "wrong viewport")
                    card.paste(frame.resize((600, 338), Image.Resampling.LANCZOS), (x, y))
                count = bin(traces[mode][i][0]).count("1")
                pen.rectangle((x, y, x+179, y+34), fill=BACKGROUND)
                label(pen, (x+10, y+17), f"{mode.upper()}   /   {count}", 18, ink, True)
        label(pen, (40, 936), "STREAMED CHUNKS", 20, GREY, True)
        for page in range(16):
            x, y = 40 + 44*(page//2), 970 + 30*(page%2)
            pen.rectangle((x, y, x+37, y+24), fill=TEAL if mask & (1 << page) else "#28444d")
        for x, name, bits, foot, cart in [(500, "RAIL TUNNEL", 20, 40, 64),
                                          (965, "SIDE TUNNEL", 48, 125, 125)]:
            label(pen, (x, 936), name, 20, GREY, True)
            state = "Unloaded" if mask & bits != bits else (
                "Miner + cart" if i >= cart else "Miner only" if i >= foot else "Blocked")
            label(pen, (x, 995), state, 35, WHITE, True)
        label(pen, (1430, 936), "STREAMED VERTEX BUFFERS", 20, GREY, True)
        label(pen, (1430, 995), f"{size/1048576:.2f} MiB", 35, TEAL, True)
        yield card, 2 if 136 <= i < 225 else 1
    pen.rectangle((0, 900, 1920, 1080), fill=BACKGROUND)
    saving = 1-max(v for _, v in traces["stream"])/max(v for _, v in traces["resident"])
    label(pen, (40, 950), f"{saving:.1%} fewer peak vertex bytes    /    42 chunk builds vs 28", 38, TEAL, True)
    label(pen, (40, 1020), "All 60 checks matched the Deep Shift reference for cells, triangles, world state and passage.", 28, WHITE)
    yield card, 48


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    checks, results, traces = collect(args.root)
    args.save.mkdir(parents=True, exist_ok=True)
    with (args.save/"runs.csv").open("w", newline="") as stream:
        csv.writer(stream, lineterminator="\n").writerows(results)
    with (args.save/"control.json").open("w") as stream:
        json.dump(checks, stream, indent=2)
        stream.write("\n")
    print("60 checkpoints matched")
    if args.movie:
        from nav_movie import encode
        args.movie.parent.mkdir(parents=True, exist_ok=True)
        encode(args.movie, movie(args.root, traces), fps=15)


if __name__ == "__main__":
    main()
