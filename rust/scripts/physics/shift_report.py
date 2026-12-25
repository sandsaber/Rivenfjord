"""Compare uncaptured runs and independent camera passes at matching mine ticks."""
import argparse
import csv
from pathlib import Path
from statistics import median

from grouping_report import p95
from mine_report import DEVICES
from shift_lab import START, compare, load, require


def collect(root):
    tables = {
        "summary": [["device", "mode", "setup_us", "peak_pages", "loaded", "evicted", "rebuilds",
                     "interval_p50_us", "interval_p95_us", "interval_max_us", "work_p95_us",
                     "loading_samples", "loading_mean_us", "other_mean_us", "loading_over_10ms",
                     "other_over_10ms"]],
        "recovery": [["device", "event", "stop", "attempted_tick", "written_bytes", "save_us",
                      "restored_tick", "restore_us", "cells_removed", "roof_clearance_mm",
                      "restored_sha256", "final_sha256"]],
        "routes": [["device", "mode", "tick", "z_cell", "pedestrian", "cart", "batch_to_probe_us"]],
        "flow": [["tick", "removed", "first_clearance_mm", "second_clearance_mm", "z47_ml_per_step",
                  "bypass_ml_per_step", "upstream_ml", "middle_ml", "downstream_ml", "side_ml"]],
    }
    reference = None
    for device in DEVICES:
        timing = load(root/(device+"Timing"), False)
        film = load(root/device, True)
        for group in (timing, film):
            compare(group)
            platform = "macOS" if device == "Mac" else "Android"
            require(all(r["platform"] == platform for r in group.values()), "wrong platform")
            ref = group["resident"]
            if reference is None:
                reference = ref
            require(ref["live"] == reference["live"] and ref["markers"] == reference["markers"],
                    "device or capture drift")
        for mode, data in timing.items():
            for row in data["probes"]:
                tables["routes"].append([device, mode, *row])
        for mode in ("resident", "stream"):
            data = timing[mode]
            frames = data["frames"]
            times = [r[-1] for r in frames]
            loads = [r[-1] for r in frames if r[3]]
            other = [r[-1] for r in frames if not r[3]]
            tables["summary"].append([
                device, mode, data["setup_us"], max(r[2] for r in frames), data["loaded"],
                data["evicted"], data["rebuilt"], median(times), p95(times), max(times),
                p95([r[-2] for r in frames]), len(loads), round(sum(loads)/len(loads)) if loads else "",
                round(sum(other)/len(other)), sum(t > 10000 for t in loads), sum(t > 10000 for t in other)])
        for event, after in (("torn", "rollback"), ("committed", "resume")):
            before, restored = timing[event], timing[after]
            tick = START[after]
            row = reference["live"][tick-1]
            tables["recovery"].append([
                device, event, before["stop"], *before["saves"][-1], tick, restored["recover_us"],
                row[1], row[5], restored["loaded_digest"], restored["markers"]["1800"]])
    arrival = next(r[0] for r in reference["live"] if r[12])
    for r in reference["live"]:
        if r[0] % 30 == 0 or r[0] in (1, 72, 215, 239, 369, 375, 378, 385, arrival):
            tables["flow"].append([r[0], r[1], r[3], r[5], r[6], r[7], *r[10:]])
    return tables


def frames(root, tables):
    from PIL import Image, ImageDraw, ImageOps
    from mine_movie import NAMES
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    trace = load(root/"Mac", True)
    rows = trace["resident"]["live"]
    arrival = next(r[0] for r in rows if r[12])
    captions = [(1, "Cut a path through two walls"), (60, "Breach the reservoir"),
                (120, "Cut the first pair of posts"), (150, "First roof falls across the track"),
                (213, "Open a bypass through two chunks"), (270, "Follow the track downstream"),
                (330, "Remove the last support"), (360, "Second roof in free fall"),
                (381, "Resume inside the fall"), (420, "Leave the flooded section"),
                (780, "Return to the first collapse"), (arrival, "Water reaches the lower gallery"),
                (1320, "Follow the flood through the bypass")]
    for i, sample in enumerate(trace["stream"]["frames"]):
        t, mask, n = sample[:3]
        row = rows[t-1]
        canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
        draw = ImageDraw.Draw(canvas)
        label(draw, (40, 35), "RIVENFJORD    /    DEEP SHIFT", 22, TEAL, True)
        title = next(title for start, title in reversed(captions) if start <= t)
        label(draw, (38, 91), title, 44, WHITE, True)
        label(draw, (1878, 41), f"TICK   {t:04}   /   1800", 25, GREY, True, "rm")
        label(draw, (1878, 90), f"{row[1]} voxels removed     {sum(row[10:])/1e6:.2f} m³", 29, WHITE, True, "rm")
        draw.line((40, 135, 1880, 135), fill="#27424c", width=4)
        draw.line((40, 135, 40+1840*t/1800, 135), fill=TEAL, width=4)
        for col, device in enumerate(DEVICES):
            x = 40+620*col
            label(draw, (x, 173), NAMES[device], 30, WHITE, True)
            for y, mode, j in [(207, "resident", i), (571, "committed" if i < 126 else "resume",
                                                     i if i < 126 else i-126)]:
                with Image.open(root/device/mode/f"{j:04d}.jpg") as frame:
                    canvas.paste(ImageOps.fit(frame, (600, 338), Image.Resampling.LANCZOS), (x, y))
                badge = "16 chunks   /   continuous" if y == 207 else (
                    f"{n} chunks   /   " + ("streaming" if i < 126 else "restarted"))
                draw.rectangle((x, y, x+268, y+37), fill=BACKGROUND)
                label(draw, (x+10, y+18), badge, 20, TEAL if y == 207 else GOLD, True)
        for k in range(16):
            x, y = 40+45*(k//2), 946+29*(k%2)
            draw.rectangle((x, y, x+39, y+23), fill=GOLD if mask & (1 << k) else "#26414a")
        label(draw, (40, 1031), "Loaded terrain   /   2 × 8 chunks", 21, GREY)
        label(draw, (462, 964), f"Roof clearance     {row[3]/1000:.2f} m    /    {row[5]/1000:.2f} m", 28, WHITE, True)
        label(draw, (462, 1020), f"Bypass     {row[13]/1000:,.1f} L        Lower gallery     {row[12]/1000:,.1f} L", 26, TEAL)
        label(draw, (1878, 970), "Simulation time   /   "+("1×" if i < 150 else "3×"), 26, GREY, anchor="rm")
        label(draw, (1878, 1020), "Aligned by tick", 23, GREY, anchor="rm")
        yield canvas, 2
        if t == 378:
            card = canvas.copy()
            pen = ImageDraw.Draw(card)
            pen.rectangle((0, 920, 1919, 1079), fill=BACKGROUND)
            label(pen, (40, 963), "Process stopped   /   roof still 1.435 m above the track", 35, GOLD, True)
            label(pen, (40, 1024), "Area unloaded. The lower row continues in fresh processes from checkpoint 378.", 28, WHITE)
            yield card, 60

    card = Image.new("RGB", (1920, 1080), BACKGROUND)
    pen = ImageDraw.Draw(card)
    label(pen, (80, 90), "RIVENFJORD    /    DEEP SHIFT", 25, TEAL, True)
    label(pen, (76, 182), "All three devices reached the same world state", 56, WHITE, True)
    label(pen, (80, 282), "Partial write    →    tick 369 + replay          Published save    →    tick 378 + resume", 35, GOLD)
    for x, name in zip((80, 570, 950, 1350), ("Device", "16 chunks", "4–6 chunks", "Load save 378")):
        label(pen, (x, 422), name, 32, GREY, True)
    for k, device in enumerate(DEVICES):
        y = 520+k*100
        values = [r[8] for r in tables["summary"][1:] if r[0] == device]
        values.append(tables["recovery"][2*k+2][7])
        label(pen, (80, y), NAMES[device], 36, WHITE, True)
        for x, us in zip((570, 950, 1350), values):
            label(pen, (x, y), f"{us/1000:.2f} ms", 36, TEAL, True)
    label(pen, (80, 870), "First two columns of times show p95 between simulation batches in one uncaptured run.", 29, GREY)
    label(pen, (80, 935), "Save load includes validation and world restore. Process startup and meshing are separate.", 29, GREY)
    yield card, 110


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    tables = collect(args.root)
    args.save.mkdir(parents=True, exist_ok=True)
    for name, rows in tables.items():
        with (args.save/(name+".csv")).open("w", newline="") as output:
            csv.writer(output, lineterminator="\n").writerows(rows)
    if args.movie:
        from nav_movie import encode
        args.movie.parent.mkdir(parents=True, exist_ok=True)
        encode(args.movie, frames(args.root, tables))


if __name__ == "__main__":
    main()
