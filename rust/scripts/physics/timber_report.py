"""Check the replay against the analytic limits, export rows and compose the three captures."""
import argparse
import csv
import json
from pathlib import Path
from statistics import median

from mine_report import DEVICES
from rockfall_report import require
from timber_lab import CASES, STEPS, validate


def read_run(root, device, film):
    path = root/(device if film else device+"Timing")/"timber"/"trace.json"
    data = json.loads(path.read_text())
    require(data["film"] == film and data["platform"] == ("macOS" if device == "Mac" else "Android"),
            "wrong platform or capture mode")
    validate(data)
    return data["rows"]


def measurements(root):
    for device in DEVICES:
        rows = read_run(root, device, False)
        print(device, "median split (us)", median(row["split_us"] for row in rows))
        for row in rows:
            yield dict(device=device, test=row["test"], material=row["key"], grain_axis=row["axis"],
                       wet=int(row["wet"]), damage_pct=row["damage"], mass_kg=row["mass_kg"],
                       strength_pa=int(row["strength_pa"]), failure_n=round(row["failure_n"], 3),
                       split_n=row["split_n"], split_us=row["split_us"], left_cells=row["cells"][0],
                       right_cells=row["cells"][1], left_drop_mm=row["drop_mm"][0],
                       right_drop_mm=row["drop_mm"][1])


def frames(root):
    from PIL import Image, ImageDraw
    from hybrid_movie import header, shot
    from mine_movie import NAMES
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    films = {d: read_run(root, d, True) for d in DEVICES}
    names = ("Dry timber", "Wet timber", "Across the grain", "30% loss of bending strength")
    for case in range(len(CASES)):
        # Rotate the large view. All three live captures share the same input tick.
        order = DEVICES[case % 3:] + DEVICES[:case % 3]
        rows = films[order[0]][2*case:2*case+2]
        for t in range(0, STEPS, 3):
            tick = case*STEPS+t
            load = min(130, max(0, t-18))*100
            image = Image.new("RGB", (1920, 1080), BACKGROUND)
            draw = ImageDraw.Draw(image)
            header(draw, names[case], "4 m span    /    250 × 250 mm    /    0.1 kN per step")
            for i, device in enumerate(order):
                x, y = ((32, 148), (1280, 148), (1280, 532))[i]
                size = (1216, 684) if i == 0 else (608, 342)
                label(draw, (x, y-18), NAMES[device], 23, GREY, True)
                image.paste(shot(root, device, "timber", tick, size), (x, y))
            label(draw, (32, 863), "Applied load per intact beam", 25, GREY)
            label(draw, (1248, 863), f"{load/1000:.1f} kN", 29, WHITE, True, "rm")
            for i, row in enumerate(rows):
                x, y = 32+943*i, 937
                failed = load >= row["split_n"]
                color = GOLD if failed else TEAL
                label(draw, (x, y), ("PINE", "OAK")[i], 33, color, True)
                label(draw, (x+117, y), f"{row['mass_kg']:.0f} kg", 27, GREY)
                label(draw, (x+910, y), f"Split at {row['split_n']/1000:.1f} kN" if failed else "Holding",
                      29, WHITE, True, "rm")
                draw.rectangle((x, 979, x+910, 992), "#253d45")
                width = int(910*min(load,row["split_n"])/13000)
                if width:
                    draw.rectangle((x, 979, x+width, 992), color)
                note = "64 + 64 cells    /    Reload verified" if failed else "128 cells    /    Self-weight included"
                label(draw, (x, 1031), note, 24, GREY)
            yield image, 2


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    rows = list(measurements(args.root))
    with args.save.open("w", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
    if args.movie:
        from nav_movie import encode
        args.movie.parent.mkdir(parents=True, exist_ok=True)
        encode(args.movie, frames(args.root))


if __name__ == "__main__":
    main()
