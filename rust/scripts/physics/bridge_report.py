"""Cross-check bridge reactions on each device and compose the two comparisons."""
import argparse
import csv
import json
from pathlib import Path

from bridge_lab import LIMIT, TRIALS, validate
from roof_report import DEVICES, require


def collect(root):
    runs = [["device", "trial", "kg", "right_m2", "failure_tick", "peak_pa",
             "force_error_n", "moment_error_nm", "peak_drop_mm"]]
    trace = [["trial", "tick", "cart_x_m", "left_n", "right_n", "left_pa", "right_pa", "residual_nm"]]
    motion = [["device", "tick", "notched_mm", "reload_mm"]]
    results = {}
    reference = {}
    for dev in DEVICES:
        for mode in TRIALS:
            path = root/dev/mode
            data = json.loads((path/"trace.json").read_text())
            require(data["trial"] == mode and data["film"], "wrong capture")
            require(data["platform"] == ("macOS" if dev == "Mac" else "Android"), "wrong platform")
            require(len(list(path.glob("*.jpg"))) == 150, "missing frames")
            failure, force, moment = validate(data)
            baseline = reference.setdefault(mode, data)
            for key in ("seats", "loads", "steps", "released"):
                require(data[key] == baseline[key], f"{dev}/{mode} disagrees on {key}")
            runs.append([dev, mode, data["cargo_kg"], data["seats"][1][2], failure,
                         max(row[5] for row in data["steps"]), force, moment, max(data["drop"])])
            if dev == "Mac" and mode != "reload":
                trace.extend([mode, *row] for row in data["steps"])
            results[dev, mode] = data
        original, restored = (results[dev, name] for name in ("notched", "reload"))
        require(original["steps"] == restored["steps"], "reload changed reaction or failure tick")
        require(original["drop"] == restored["drop"], "reload changed the sampled centre drop")
        for key in ("seats", "loads"):
            require(all(results[dev, mode][key] == restored[key] for mode in ("light", "notched")),
                    "damaged trials used different geometry")
        motion.extend([dev, t, a, b] for t, (a, b) in enumerate(zip(original["drop"], restored["drop"])))
    return runs, trace, motion, results


def movie(root, results):
    from PIL import Image, ImageDraw
    from mine_movie import NAMES
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    titles = {"intact": "INTACT    /    10 t", "notched": "DAMAGED    /    10 t",
              "light": "DAMAGED    /    5 t", "reload": "RELOADED    /    10 t"}
    for chapter, modes in enumerate((("intact", "notched"), ("light", "reload")), 1):
        failure = results["Mac", modes[1]]["released"]
        for frame in range(150):
            t = frame*2
            canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
            pen = ImageDraw.Draw(canvas)
            label(pen, (40, 35), f"RIVENFJORD    /    E4     +     BRIDGE LOADS          {chapter} / 2", 22, TEAL, True)
            title = ("Same 10 t cart, different bearing areas" if chapter == 1
                     else "Same damaged bearing, different loads")
            if chapter == 2 and 110 <= t < 124:
                title = "Restore the bearing from its saved voxels"
            elif t >= failure:
                title = "The right bearing fails under 10 t" if t < 188 else "The middle span breaks into 18 moving sections"
            label(pen, (38, 89), title, 39, WHITE, True)
            label(pen, (1880, 35), f"STEP   {t:03}  /  300", 21, GREY, True, "rm")
            label(pen, (1880, 89), "LIMIT   1.600 MPa", 26, GOLD, True, "rm")
            pen.line((40, 130, 1880, 130), fill="#27424c", width=4)
            pen.line((40, 130, 40+1840*t/300, 130), fill=TEAL, width=4)
            for marker in ([110, failure] if chapter == 2 else [failure]):
                x = 40+1840*marker/300
                pen.line((x, 121, x, 139), fill=GOLD if marker == failure else TEAL, width=4)
            for col, dev in enumerate(DEVICES):
                x = 40+620*col
                label(pen, (x, 165), NAMES[dev], 29, WHITE, True)
                for mode, y, color in zip(modes, (195, 550), (TEAL, GOLD)):
                    run = results[dev, mode]
                    with Image.open(root/dev/mode/f"{frame:04d}.jpg") as image:
                        require(image.size == (1280, 720), "wrong viewport")
                        canvas.paste(image.resize((600, 338), Image.Resampling.LANCZOS), (x, y))
                    pen.rectangle((x, y, x+214, y+34), fill=BACKGROUND)
                    caption = "DAMAGED    /    10 t" if mode == "reload" and t < 110 else titles[mode]
                    label(pen, (x+10, y+17), caption, 18, color, True)
                    pen.rectangle((x+458, y, x+599, y+34), fill=BACKGROUND)
                    label(pen, (x+528, y+17), f'{run["seats"][1][2]:.3f} m²', 18, color, True, "mm")
                    pressure = run["steps"][min(t, len(run["steps"])-1)][5]
                    row = y+316
                    pen.rectangle((x, row-21, x+599, row+21), fill=BACKGROUND)
                    failed = pressure > LIMIT
                    text = "FAILED" if failed else "RIGHT"
                    label(pen, (x+10, row), f"{text}    {pressure/1e6:.3f} MPa", 19, color, True)
                    pen.rounded_rectangle((x+247, row-4, x+580, row+4), radius=4, fill="#27424c")
                    pen.rounded_rectangle((x+247, row-4, x+247+333*min(1, pressure/LIMIT), row+4),
                                          radius=4, fill="#ff815e" if failed else color)
                run = results[dev, modes[1]]
                step = run["steps"][min(t, failure)]
                if t < failure:
                    label(pen, (x, 938), "10 t DAMAGED   /   LEFT", 20, GREY, True)
                    label(pen, (x+308, 938), "RIGHT BEARING", 20, GREY, True)
                    for x0, value in ((x, step[2]), (x+308, step[3])):
                        label(pen, (x0, 999), f"{value/1000:.1f} kN", 36, WHITE, True)
                else:
                    label(pen, (x, 938), "FAILURE STEP", 20, GREY, True)
                    label(pen, (x+308, 938), "CENTRE DROP", 20, GREY, True)
                    label(pen, (x, 999), str(failure), 36, GOLD, True)
                    label(pen, (x+308, 999), f'{run["drop"][t]/1000:.2f} m', 36, WHITE, True)
            yield canvas, (24 if frame in (0, 149) else 18 if t == failure+1 or (t == 110 and chapter == 2)
                           else 3 if failure < t < 224 else 1)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    parser.add_argument("--alternate-mac", type=Path, help="A second Mac run under another editor")
    args = parser.parse_args()
    runs, trace, motion, results = collect(args.root)
    args.save.mkdir(parents=True, exist_ok=True)
    for name, rows in (("runs", runs), ("reactions", trace), ("motion", motion)):
        with (args.save/(name+".csv")).open("w", newline="") as out:
            csv.writer(out, lineterminator="\n").writerows(rows)
    with (args.save/"geometry.csv").open("w", newline="") as out:
        writer = csv.writer(out, lineterminator="\n")
        writer.writerow(["trial", "part", "x_m", "z_m", "area_m2", "mass_kg"])
        for trial in ("intact", "notched"):
            run = results["Mac", trial]
            for name, (x, z, area) in zip(("left", "right"), run["seats"]):
                writer.writerow([trial, name, x, z, area, ""])
            for name, (x, z, kg) in zip(("span", "rails"), run["loads"]):
                writer.writerow([trial, name, x, z, "", kg])
    if args.alternate_mac:
        alt = json.loads((args.alternate_mac/"reload/trace.json").read_text())
        validate(alt)
        mac = results["Mac", "reload"]
        require(alt["platform"] == "macOS" and alt["trial"] == "reload", "wrong alternate")
        require(mac["steps"] == alt["steps"], "alternate changed the support decision")
        with (args.save/"versions.csv").open("w", newline="") as out:
            writer = csv.writer(out, lineterminator="\n")
            writer.writerow(["tick", "matched_mm", "alternate_mm"])
            writer.writerows((i, a, b) for i, (a, b) in enumerate(zip(mac["drop"], alt["drop"])))
    if args.movie:
        from nav_movie import encode
        args.movie.parent.mkdir(parents=True, exist_ok=True)
        encode(args.movie, movie(args.root, results), fps=20)


if __name__ == "__main__":
    main()
