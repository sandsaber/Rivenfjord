"""Audit all positions, water ledgers and restart receipts before composing the film."""
import argparse
import csv
from pathlib import Path
from statistics import median

from cave_lab import STOP, load, require
from grouping_report import p95
from mine_report import DEVICES


def collect(root):
    tables = {
        "runs": [["device", "mode", "ticks", "median_two_steps_us", "p95_two_steps_us",
                  "interval_p95_us", "boundary_p95_us", "peak_pages", "evictions",
                  "rss_samples", "sampled_peak_rss_kib"]],
        "crossings": [["device", "tick", "resident_interval_us", "stream_interval_us", "page_mask"]],
        "recovery": [["device", "stop", "tick", "shaft_ml", "restored_sha256", "final_sha256"]],
        "ledger": [["tick", "upper_ml", "shaft_ml", "lower_ml", "capacity_ml", "dry_ml", "side_ml",
                    "regions", "connected", "sha256"]],
    }
    reference = None
    for device in DEVICES:
        runs = load(root/(device+"Timing"), False)
        film = load(root/device, True)
        for group in (runs, film):
            if reference is None:
                reference = group["resident"]["rows"]
            require(group["resident"]["rows"] == reference, "device or capture mismatch")
            require(all(r["platform"] == ("macOS" if device == "Mac" else "Android")
                        for r in group.values()), "wrong device")
        steps = runs["stream"]["samples"]
        crossings = [b[0] for a, b in zip(steps, steps[1:]) if b[3] != a[3]]
        require(len(crossings) == 12, "wrong boundary count")
        for t in crossings:
            i = t//2-1
            tables["crossings"].append([device, t, runs["resident"]["samples"][i][2],
                                         steps[i][2], steps[i][3]])
        for mode in ("resident", "stream"):
            run = runs[mode]
            samples, rss = run["samples"], run["rss_kib"]
            boundary = [s[2] for s in samples if s[0] in crossings]
            tables["runs"].append([device, mode, len(run["rows"]), median(s[1] for s in samples),
                                   p95([s[1] for s in samples]), p95([s[2] for s in samples]), p95(boundary),
                                   max(bin(s[3]).count("1") for s in samples), samples[-1][5], len(rss), max(rss)])
        tables["recovery"].append([device, runs["interrupt"]["stop"], STOP, reference[STOP-1][2],
                                   runs["resume"]["loaded_digest"], reference[-1][-1]])
    tables["ledger"].extend(reference)
    return tables


def movie(root, tables):
    from PIL import Image, ImageDraw
    from mine_movie import NAMES
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    scenes = [(0, "Stacked caves    /    No route through solid rock"),
              (30, "One layer of stone still seals the reservoir"),
              (60, "The drill connects two chambers across the seam"),
              (66, "Water reaches the gallery below"),
              (100, "Plug the shaft    /    The last water lands"),
              (122, "Sealed again    /    The lower pool holds"),
              (180, "Reopen the seam and flood the gallery"),
              (232, "Follow the track to the isolated green pool"),
              (272, "Both edited pages have left the streaming window"),
              (300, "Return to the shaft    /    Flow continued off screen"),
              (398, "Second crossing    /    The side pool stays at 32,500 L"),
              (468, "Reload the edited walls and collision shapes"),
              (550, "Full to the ceiling    /    Excess stays upstream")]
    for index in range(300):
        t = 2*index+2
        row = tables["ledger"][t]
        title = next(text for start, text in reversed(scenes) if t >= start)
        card = Image.new("RGB", (1920, 1080), BACKGROUND)
        pen = ImageDraw.Draw(card)
        label(pen, (40, 35), "RIVENFJORD    /    B1     +     RIFT", 22, TEAL, True)
        label(pen, (38, 88), title, 41, WHITE, True)
        label(pen, (1880, 38), f"TICK    {t:03}   /   600", 23, GREY, True, "rm")
        label(pen, (1880, 88), "168,125 L", 32, TEAL, True, "rm")
        pen.line((40, 130, 1880, 130), fill="#27424c", width=4)
        pen.line((40, 130, 40+1840*t/600, 130), fill=TEAL, width=4)
        for col, device in enumerate(DEVICES):
            x = 40+620*col
            label(pen, (x, 165), NAMES[device], 30, WHITE, True)
            mode = "interrupt" if t <= STOP else "resume"
            bottom = index if t <= STOP else index-STOP//2
            for y, folder, number, name, tint in [
                    (195, "resident", index, "RESIDENT", GREY),
                    (550, mode, bottom, "STREAMED" if t <= STOP else "RESTORED", TEAL)]:
                with Image.open(root/device/folder/f"{number:04d}.jpg") as frame:
                    require(frame.size == (1280,720), "wrong capture dimensions")
                    card.paste(frame.resize((600,338), Image.Resampling.LANCZOS), (x,y))
                pen.rectangle((x,y,x+137,y+30), fill=BACKGROUND)
                label(pen, (x+9,y+15), name, 18, tint, True)
        for i, (name, value, tint) in enumerate([
                ("Reservoir", row[1], TEAL), ("Shaft", row[2], GOLD),
                ("Lower gallery", row[3], "#92affd"), ("Isolated pool", row[6], "#81d7ab")]):
            x = 40+465*i
            label(pen, (x, 935), name.upper(), 22, GREY, True)
            label(pen, (x, 992), f"{value/1000:,.1f} L", 37, tint, True)
            pen.rectangle((x,1031,x+425,1039), fill="#27424c")
            if value:
                pen.rectangle((x,1031,x+425*value/[135625000,7000000,58750000,32500000][i],1039), fill=tint)
        yield card, 2 if t < 230 or t > 528 else 1
        if t == STOP:
            pen.rectangle((0,898,1919,1079), fill=BACKGROUND)
            label(pen, (40,951), "Process stopped    /    5,000 L still falling", 42, GOLD, True)
            label(pen, (40,1017), "Bottom row resumes in a fresh process. Playback follows simulation ticks and omits launch time.", 27, WHITE)
            yield card, 70
    card = Image.new("RGB", (1920,1080), BACKGROUND)
    pen = ImageDraw.Draw(card)
    label(pen, (68,72), "RIVENFJORD    /    B1     +     RESULTS", 27, TEAL, True)
    label(pen, (66,155), "Resident and streamed worlds matched at every tick", 52, WHITE, True)
    label(pen, (68,230), "600 steps    /    Two round trips    /    Ten page evictions    /    Zero water lost", 32, GREY)
    for x, name in zip((70,560,940,1400), ("Streamed run", "Two steps", "Crossing p95", "Peak RSS sample")):
        label(pen, (x,370), name, 30, GREY, True)
    for i, run in enumerate(tables["runs"][2::2]):
        y = 470+i*118
        for x, value in zip((70,560,940,1400), (NAMES[run[0]], f"{run[3]/1000:.3f} ms",
                                                f"{run[6]/1000:.2f} ms", f"{run[-1]/1024:.1f} MiB")):
            label(pen, (x,y), value, 38, WHITE, True)
    label(pen, (70,900), "Timing excludes recording. Median solver cost per two ticks. Crossing p95 is the slowest of 12 intervals.", 26, GREY)
    label(pen, (70,962), "Rock pages and Jolt shapes stream. The hydraulic graph stays resident.", 31, TEAL, True)
    yield card, 105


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
        encode(args.movie, movie(args.root, tables))


if __name__ == "__main__":
    main()
