"""Check the three-device replay before publishing measurements or video."""
import argparse
import csv
from pathlib import Path
from statistics import median

from grouping_report import p95
from mine_report import DEVICES
from mine_updates import MODES, load, require


def collect(root):
    tables = {
        "runs": [["device", "mode", "setup_us", "rebuilt", "page_bytes", "edited_work_us",
                  "publish_us", "work_us", "elapsed_us", "interval_median_us", "interval_p95_us",
                  "interval_max_us", "rss_samples", "sampled_peak_rss_kib"]],
        "dispatch": [["device", "order", "full_us", "independent_us", "shared_us", "shared_minus_independent_us"]],
        "events": [["device", "mode", "tick", "removed", "page_mask", "rebuilt", "edit_us",
                    "publish_us", "work_us", "interval_us"]],
        "audit": [["tick", "mesh_and_collider_sha256", "snapshot_sha256"]],
        "flow": [["tick", "removed", "release_a", "height_a_mm", "release_b", "height_b_mm",
                  "crossing_ml", "bypass_ml", "water_id", "field_id", "upper_ml", "middle_ml",
                  "lower_ml", "side_ml"]],
    }
    reference = None
    for device in DEVICES:
        runs = load(root, device, False)
        film = load(root, device, True)
        if reference is None:
            reference = film["full"]
            tables["audit"].extend(reference["audit"])
            tables["flow"].extend(reference["live"])
        require(film["full"]["audit"] == reference["audit"], "different geometry or saves")
        for group in (runs, film):
            for key in ("live", "final_state"):
                require(group["full"][key] == reference[key], f"{device} {key} mismatch")
        for cycle in runs["dispatch"]["cycles"]:
            times = [sum(t for t, _ in samples) for _, samples in sorted(cycle)]
            order = "".join(str(i) for i, _ in cycle)
            tables["dispatch"].append([device, order, *times, times[2]-times[1]])
        for mode in MODES[:3]:
            run = runs[mode]
            frames, rss = run["frames"], run["rss_kib"]
            changed = [r for r in frames if r[1]]
            tables["events"].extend([device, mode, *r] for r in changed)
            pages = sum(r[3] for r in changed)
            intervals = [r[7] for r in frames]
            tables["runs"].append([device, mode, run["cold_us"], pages, pages*18**3,
                                   sum(r[6] for r in changed), sum(r[5] for r in changed),
                                   sum(r[6] for r in frames), sum(intervals),
                                   median(intervals), p95(intervals), max(intervals), len(rss), max(rss)])
    return tables


def movie(root, tables):
    from PIL import Image, ImageDraw
    from mine_movie import NAMES
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    scenes = [(0, "Lake behind two barriers"), (12, "Clear the lower gallery"),
              (48, "One layer of rock still holds the lake"),
              (60, "Breach the lake wall"), (150, "One post still carries the span"),
              (240, "Water reaches the loaded span"), (300, "Cut the last post above the water"),
              (326, "The fallen span restricts flow"), (346, "Excavate the side passage"),
              (362, "Water enters the bypass"), (396, "Remove the next support"),
              (422, "The second span drops"), (458, "Open the far connection")]
    records = tables["runs"][1:]
    for i in range(240):
        t = 2*i+2
        row = tables["flow"][t]
        title = max(scene for scene in scenes if scene[0] <= t)[1]
        card = Image.new("RGB", (1920, 1080), BACKGROUND)
        pen = ImageDraw.Draw(card)
        label(pen, (40, 35), "RIVENFJORD    /    C1     +     FLOODED GALLERY", 22, TEAL, True)
        label(pen, (38, 89), title, 42, WHITE, True)
        slow = 298 <= t <= 330 or 418 <= t <= 450
        speed = "0.5×     /     " if slow else ""
        label(pen, (1880, 84), f"{speed}TICK   {t:03} / 480", 24, GREY, True, "rm")
        pen.line((40, 130, 1880, 130), fill="#27424c", width=4)
        pen.line((40, 130, 40+1840*t/480, 130), fill=TEAL, width=4)
        for col, device in enumerate(DEVICES):
            x = 40+620*col
            label(pen, (x, 165), NAMES[device], 30, WHITE, True)
            for y, mode, tint in [(195, "full", GOLD), (550, "shared", TEAL)]:
                with Image.open(root/device/mode/f"{i:04d}.jpg") as frame:
                    require(frame.size == (1280, 720), "wrong viewport")
                    card.paste(frame.resize((600, 338), Image.Resampling.LANCZOS), (x, y))
                pen.rectangle((x, y, x+110, y+33), fill=BACKGROUND)
                label(pen, (x+10, y+16), mode.upper(), 19, tint, True)
        for j, (name, value) in enumerate([("Voxels removed", f"{row[1]}"),
                                           ("First span", f"{row[3]/1000:.2f} m"),
                                           ("Bypass water", f"{row[13]/1000:,.1f} L"),
                                           ("Total water", f"{sum(row[10:])/1000:,.0f} L")]):
            x = 40+j*465
            label(pen, (x, 939), name.upper(), 21, GREY, True)
            label(pen, (x, 1002), value, 40, WHITE, True)
        yield card, 2 if slow else 1
    card = Image.new("RGB", (1920, 1080), BACKGROUND)
    pen = ImageDraw.Draw(card)
    label(pen, (70, 80), "RIVENFJORD    /    C1     +     RESULTS", 27, TEAL, True)
    label(pen, (68, 160), "Same water, contact checks and roof motion", 52, WHITE, True)
    label(pen, (70, 242), "Cumulative update time across 11 edited frames, including page publication", 32, GREY)
    columns = [70, 590, 990, 1430]
    for x, name in zip(columns, ["Device", "Full", "Independent", "Shared"]):
        label(pen, (x, 368), name, 32, TEAL, True)
    for i, device in enumerate(DEVICES):
        y = 470+115*i
        label(pen, (70, y), NAMES[device], 39, WHITE, True)
        for x, r in zip(columns[1:], [r for r in records if r[0] == device]):
            label(pen, (x, y), f"{r[5]/1000:.2f} ms", 38, WHITE, True)
    label(pen, (70, 875), "176 page rebuilds in full mode. Both local policies rebuilt 21.", 33, GOLD, True)
    label(pen, (70, 960), "Fixed replay, 480 ticks. Video capture and timing ran separately.", 28, GREY)
    yield card, 85


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    tables = collect(args.root)
    args.save.mkdir(exist_ok=True, parents=True)
    for name, records in tables.items():
        with (args.save/(name+".csv")).open("w", newline="") as stream:
            csv.writer(stream, lineterminator="\n").writerows(records)
    if args.movie:
        from nav_movie import encode
        args.movie.parent.mkdir(exist_ok=True, parents=True)
        encode(args.movie, movie(args.root, tables), fps=15)


if __name__ == "__main__":
    main()
