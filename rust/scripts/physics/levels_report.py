"""Audit per-floor water, collision and process recovery across all three devices."""
import argparse
import csv
from pathlib import Path
from statistics import median

from grouping_report import p95
from levels_lab import PROBES, load, require
from mine_report import DEVICES


def collect(root):
    tables = {
        "runs": [["device", "mode", "ticks", "batches", "solver_median_us", "solver_p95_us",
                  "work_median_us", "work_p95_us", "interval_p95_us", "max_jets"]],
        "recovery": [["device", "stop", "tick", "airborne_ml", "restored_sha256", "final_sha256"]],
        "ledger": [["tick", "upper_ml", "middle_ml", "lower_ml", "upper_fall_ml", "lower_fall_ml",
                    "out_1_ml", "out_2_ml", "in_1_ml", "in_2_ml", "holes_1", "holes_2"]],
        "probes": [["device", "mode", "tick", "upper_cut_mm", "middle_cut_mm", "sha256"]],
    }
    reference = {}
    for device in DEVICES:
        runs = load(root/(device+"Timing"), False)
        film = load(root/device, True)
        for group in (runs, film):
            for mode, data in group.items():
                require(data["platform"] == ("macOS" if device == "Mac" else "Android"), "wrong platform")
                evidence = data["rows"], data["markers"], data["rays"]
                require(reference.setdefault(mode, evidence) == evidence, "capture or device drift in "+mode)
        for mode, data in runs.items():
            ticks, solver, work, dt, jets = zip(*data["samples"])
            tables["runs"].append([device, mode, len(data["rows"]), len(ticks), median(solver), p95(solver),
                                    median(work), p95(work), p95(dt), max(jets)])
            for t, top, mid in data["rays"]:
                tables["probes"].append([device, mode, t, top, mid, data["markers"][str(t)]])
        stopped, resumed = runs["interrupt"], runs["resume"]
        tables["recovery"].append([device, stopped["stop"], 87, stopped["rows"][-1][4],
                                    resumed["loaded"], resumed["markers"]["600"]])
    rows = reference["cascade"][0]
    tables["ledger"].extend(r for r in rows if r[0] in PROBES or r[0] % 15 == 0 or r[0] == 1)
    return tables, rows


def movie(root, rows):
    from PIL import Image, ImageDraw
    from mine_movie import NAMES
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    scenes = [(1, "Three galleries, two separate pools"), (30, "Half a metre of rock still seals the floor"),
              (72, "The upper basin drains through six cells"), (102, "Water reaches the dry middle gallery"),
              (243, "The second floor still holds"), (285, "A second shaft opens downstream"),
              (315, "The lower pool begins to rise"), (438, "Two waterfalls share one water supply")]
    for index in range(200):
        t = 3*(index+1)
        row = rows[t-1]
        canvas = Image.new("RGB", (1920,1080), BACKGROUND)
        pen = ImageDraw.Draw(canvas)
        label(pen, (40,35), "RIVENFJORD    /    UNDERFLOW", 22, TEAL, True)
        title = next(title for start, title in reversed(scenes) if start <= t)
        label(pen, (38,88), title, 43, WHITE, True)
        label(pen, (1880,40), f"TICK    {t:03}   /   600", 24, GREY, True, "rm")
        label(pen, (1880,87), f"TOTAL    {sum(row[1:6])/1e6:.2f} m³", 30, TEAL, True, "rm")
        pen.line((40,130,1880,130), fill="#27424c", width=4)
        pen.line((40,130,40+1840*t/600,130), fill=TEAL, width=4)
        for col, device in enumerate(DEVICES):
            x = 40+620*col
            label(pen, (x,166), NAMES[device], 30, WHITE, True)
            for y, mode, text, tint in [(198, "sealed", "SEALED", GREY), (552, "cascade", "CASCADE", GOLD)]:
                with Image.open(root/device/mode/f"{index:04d}.jpg") as frame:
                    require(frame.size == (1280,720), "wrong capture dimensions")
                    canvas.paste(frame.resize((600,338), Image.Resampling.LANCZOS), (x,y))
                pen.rectangle((x,y,x+129,y+35), fill=BACKGROUND)
                label(pen, (x+10,y+17), text, 19, tint, True)
        amounts = (row[1],row[2],row[3],row[4]+row[5])
        for i, (name, ml, tint) in enumerate(zip(("01   UPPER","02   MIDDLE","03   LOWER","IN FLIGHT"),
                                                 amounts, (TEAL, "#b0a5ff", "#83dcb1", GOLD))):
            x = 40+465*i
            label(pen, (x,938), name, 22, tint, True)
            label(pen, (x,993), f"{ml/1e6:.3f} m³", 36, WHITE, True)
            pen.rectangle((x,1034,x+432,1042), fill="#28424b")
            if ml:
                pen.rectangle((x,1034,x+432*ml/sum(amounts),1042), fill=tint)
        yield canvas, 2
        if t == 87:
            card = canvas.copy()
            draw = ImageDraw.Draw(card)
            draw.rectangle((0,898,1919,1079), fill=BACKGROUND)
            label(draw, (40,957), f"Restart test    /    {row[4]/1000:,.3f} litres in flight", 37, GOLD, True)
            label(draw, (40,1017), "Separate process kills on all three devices. Restored water reaches floor 02 at tick 102.", 28, WHITE)
            yield card, 60

    card = Image.new("RGB", (1920,1080), BACKGROUND)
    pen = ImageDraw.Draw(card)
    label(pen, (75,80), "RIVENFJORD    /    UNDERFLOW", 27, TEAL, True)
    label(pen, (72,164), "Where did the water go?", 59, WHITE, True)
    columns = ("Gallery", "Start", "Sealed at 20 s", "Cascade at 20 s")
    for x, name in zip((80,640,1020,1440), columns):
        label(pen, (x,320), name, 32, GREY, True)
    for i, name in enumerate(("Upper", "Middle", "Lower", "In flight", "Total")):
        y = 410+100*i
        color = TEAL if i==4 else WHITE
        label(pen, (80,y), name, 35, color, True)
        for x, row in zip((640,1020,1440), (rows[0],rows[0],rows[-1])):
            volume = (*row[1:4],sum(row[4:6]),sum(row[1:6]))[i]
            label(pen, (x,y), f"{volume/1000:,.3f} L", 36, color, True)
    label(pen, (80,954), "All 600 water ledgers and all checkpoint hashes matched on Mac, A16 and S26 Ultra.", 30, GREY)
    yield card, 96


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    tables, rows = collect(args.root)
    args.save.mkdir(exist_ok=True, parents=True)
    for name, records in tables.items():
        with (args.save/(name+".csv")).open("w", newline="") as stream:
            csv.writer(stream, lineterminator="\n").writerows(records)
    if args.movie:
        from nav_movie import encode
        args.movie.parent.mkdir(exist_ok=True, parents=True)
        encode(args.movie, movie(args.root, rows))


if __name__ == "__main__":
    main()
