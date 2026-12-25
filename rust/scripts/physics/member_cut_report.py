"""Cross-check a cut arch, then compare actual cart traversal with the earlier sweep."""
import argparse
import csv
from pathlib import Path
from statistics import median

from member_cut import MODES, load, require
from mine_report import DEVICES


def collect(root):
    tables = {
        "runs": [["device", "mode", "split_us", "total_kg", "center_error_m", "tensor_relative_error",
                  "early_clear", "debris_contact", "crossed", "drop_mm"]],
        "graph": [["device", "mode", "pair", "dense_us", "hybrid_us"]],
        "fragments": [["mode", "piece", "cells", "delta_sha256"]],
        "support": [["command", "stock", "held", "dynamic_mask", "front_contact_cells",
                     "dense_cells", "hybrid_cells", "hybrid_nodes"]],
    }
    reference = None
    for device in DEVICES:
        runs = load(root, device, False)
        film = load(root, device, True)
        if reference is None:
            reference = runs
            tables["support"].extend(runs["blocked"]["audit"])
            for mode in MODES[1:]:
                for i, size in enumerate(runs[mode]["pieces"]):
                    tables["fragments"].append([mode, i, size, runs[mode]["fragments"][i]])
        for mode, data in runs.items():
            shot = film[mode]
            for sample in (data, shot):
                for key in ("audit", "parent"):
                    require(sample[key] == reference["blocked"][key], f"{device} {mode} {key} mismatch")
                require(sample["fragments"] == reference[mode]["fragments"], "fragment drift")
            tables["runs"].append([device, mode, data["split_us"], *data["moments"], int(shot["clear"]),
                                   int(shot["debris_hit"]), int(shot["crossed"]), shot["drop_mm"]])
            for i, times in enumerate(data["groups"]):
                tables["graph"].append([device, mode, i, *times])
    return tables


def movie(root, tables):
    from PIL import Image, ImageDraw
    from mine_movie import NAMES
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    scenes = [(0, "One bearing will carry the loft"), (108, "The same arch releases seven pieces"),
              (156, "The cart approaches loose stone"), (210, "Only the first cart hits debris"),
              (251, "Reload the support graph"), (276, "Remove the shoulders and release the loft")]
    for i in range(128):
        t = i*3
        card = Image.new("RGB", (1920, 1080), BACKGROUND)
        pen = ImageDraw.Draw(card)
        label(pen, (32, 35), "RIVENFJORD     /     C2     +     ARCH", 23, TEAL, True)
        label(pen, (30, 86), max(s for s in scenes if s[0] <= t)[1], 42, WHITE, True)
        label(pen, (1880, 85), f"0.5×      /      TICK   {t:03}", 25, GREY, True, "rm")
        for j, device in enumerate(DEVICES):
            x = 340+517*j
            label(pen, (x, 150), NAMES[device], 27, WHITE, True)
            for k, mode in enumerate(MODES):
                y = 180+296*k
                with Image.open(root/device/mode/f"{i:04d}.jpg") as frame:
                    require(frame.size == (1280, 720), "wrong capture dimensions")
                    card.paste(frame.resize((504, 284), Image.Resampling.LANCZOS), (x, y))
        for k, (title, motion) in enumerate([("Oblique", "Short throw"),
                                             ("Oblique", "Side throw"), ("Voronoi", "Side throw")]):
            y = 276+296*k
            label(pen, (32, y), title, 36, WHITE, True)
            label(pen, (32, y+47), motion, 27, GREY)
            if t >= 210:
                label(pen, (32, y+98), "BLOCKED" if k == 0 else "CROSSED", 24, GOLD if k == 0 else TEAL, True)
        yield card, 1
    card = Image.new("RGB", (1920, 1080), BACKGROUND)
    pen = ImageDraw.Draw(card)
    label(pen, (70, 75), "RIVENFJORD    /    C2     +     RESULTS", 27, TEAL, True)
    label(pen, (68, 162), "One expanded wall preserved the load path", 52, WHITE, True)
    label(pen, (70, 245), "20,448 dense cells    /    1,920 expanded cells    /    744 removed cells accounted for", 32, GREY)
    for x, name in [(70, "Graph solve"), (715, "Dense"), (1230, "Hybrid")]:
        label(pen, (x, 360), name, 32, TEAL, True)
    for i, device in enumerate(DEVICES):
        y = 470+115*i
        label(pen, (70, y), NAMES[device], 39, WHITE, True)
        for x, index in [(715, 3), (1230, 4)]:
            times = [r[index] for r in tables["graph"][1:] if r[0] == device]
            label(pen, (x, y), f"{median(times)/1000:.3f} ms", 38, WHITE, True)
    label(pen, (70, 883), "Median of 18 paired sequences. Seven graph commands per sequence.", 31, WHITE)
    label(pen, (70, 948), "Excludes profile slicing, mesh publication, Jolt motion and rendering.", 28, GREY)
    yield card, 46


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
        encode(args.movie, movie(args.root, tables), fps=10)


if __name__ == "__main__":
    main()
