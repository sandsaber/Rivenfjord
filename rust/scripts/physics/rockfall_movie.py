"""Compose the eight 9.1 viewport captures at their original simulation ticks."""
import argparse
from functools import lru_cache
import json
from math import dist
import os
from pathlib import Path
import subprocess

from PIL import Image, ImageDraw, ImageFont

from rockfall_report import analyze, energy, require

BACKGROUND = "#081921"
WHITE = "#f4f4ed"
TEAL = "#65e4d1"
GOLD = "#ffca72"
GREY = "#a9bdc2"
DEVICES = ["Mac", "A16"]


@lru_cache(None)
def font(size, bold):
    default = "/System/Library/Fonts/Supplemental/Arial" + (" Bold" if bold else "") + ".ttf"
    return ImageFont.truetype(os.getenv("RV_BOLD" if bold else "RV_FONT", default), size)


def label(draw, pos, value, size=28, fill=WHITE, bold=False, anchor="lm"):
    draw.text(pos, value, fill=fill, font=font(size, bold), anchor=anchor)


class View:
    def __init__(self, path):
        self.path = path
        data = json.loads((path/"trace.json").read_text())
        self.stats = analyze(data)
        require(data["recorded"] and data["rendered"], "expected captured frames")
        self.poses = {row["frame"]: row for row in data["poses"]}
        self.gravity = data["gravity"]
        self.title = "Mac  /  Metal" if data["platform"] == "macOS" else "Galaxy A16  /  Vulkan"
        self.color = GOLD if data["platform"] == "macOS" else TEAL
        self.ref = self.poses[360]
        self.distance = {i: dist(self.ref["center"], self.poses[i]["center"]) for i in range(360, 516)}

    def picture(self, tick, width, height, zoom, focus_y=158, focus_x=825):
        with Image.open(self.path/f"{tick//2:04d}.jpg") as frame:
            require(frame.size == (1280, 720), "expected 720p source")
            w = min(1280, 720*width/height) * zoom
            h = w*height/width
            x = max(0, min(1280-w, focus_x-w/2))
            y = max(0, min(720-h, focus_y-h*.45))
            return frame.resize((width, height), Image.Resampling.BICUBIC,
                                box=(x, y, min(1280, x+w), min(720, y+h)))


def header(draw, title, mode, tick, stage="09.1"):
    label(draw, (42, 37), f"RIVENFJORD    /    {stage}     +     SHATTERED COAST", 21, TEAL, True)
    label(draw, (40, 88), title, 46, WHITE, True)
    label(draw, (1878, 41), mode, 26, GREY, anchor="rm")
    label(draw, (1878, 87), f"TICK   {tick:03}    /    {tick/60:.2f} s", 32, WHITE, True, "rm")
    draw.line((42, 133, 1878, 133), fill="#27424c", width=4)
    draw.line((42, 133, 42+1836*tick/516, 133), fill=TEAL, width=4)


def wide(canvas, draw, views, tick):
    header(draw, "Five impacts at the castle", "Local Jolt   /   4 voxel workers   /   1×", tick)
    for column, device in enumerate(DEVICES):
        v = views[device, 4, "hit"]
        x = 40+930*column
        label(draw, (x, 176), v.title, 31, v.color, True)
        label(draw, (x+910, 176), "Godot "+v.stats["godot"].split("-")[0], 24, GREY, anchor="rm")
        zoom = 1 - .30*min(1, max(0, (tick-250)/80))
        canvas.paste(v.picture(tick, 910, 578, zoom), (x, 209))
        hits = [h for h in v.stats["contacts"] if h["frame"] <= tick]
        if hits:
            hit = hits[-1]
            label(draw, (x, 834), f'{len(hits):02}    {hit["member"]}', 34, WHITE, True)
            label(draw, (x+910, 834), f'Contact   {hit["frame"]}', 24, v.color, anchor="rm")
            label(draw, (x, 897), f'{hit["closing_mps"]:.2f} m/s   estimated approach', 29)
            label(draw, (x, 947), f'{hit["normal_ns"]/1000:,.0f} kN·s   normal impulse', 29)
        else:
            label(draw, (x, 842), "Tracking the first stone", 32, GREY)
    label(draw, (40, 1030), "Same launches and 60 Hz clock. Each device solves its own collapse.", 28, GREY)


def grid(canvas, draw, views, tick, workers):
    if workers:
        title, mode = "One worker vs four", "Fifth shot   /   voxel workers   /   0.5×"
        rows = [(1, "hit", "1 worker"), (4, "hit", "4 workers")]
    else:
        title, mode = "What does the fifth stone change?", "4 voxel workers   /   0.5×"
        rows = [(4, "control", "No fifth stone"), (4, "hit", "Fifth stone")]
    header(draw, title, mode, tick)
    for col, device in enumerate(DEVICES):
        x = 40+930*col
        for row, (count, kind, desc) in enumerate(rows):
            v = views[device, count, kind]
            if not row:
                label(draw, (x, 172), v.title, 29, v.color, True)
            y = 201+402*row
            canvas.paste(v.picture(tick, 910, 326, .55), (x, y))
            label(draw, (x, y+359), desc, 26, WHITE, True)
            if tick >= 360:
                pose = v.poses[tick]
                ref_y = v.ref["center"][1]
                delta = (energy(pose, v.gravity, ref_y)-energy(v.ref, v.gravity, ref_y))/1e6
                label(draw, (x+910, y+359), f'{v.distance[tick]:.3f} m      ΔE  {delta:+.3f} MJ',
                      28, v.color, True, "rm")
            else:
                label(draw, (x+910, y+359), "Before contact", 25, GREY, anchor="rm")
    label(draw, (40, 1039), "Spire centre offset and change in mechanical energy since tick 360. Contact at tick 361.", 25, GREY)


def frames(views):
    for layout, start in ((0, 0), (1, 314), (2, 336)):
        for tick in range(start, 516, 2):
            canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
            draw = ImageDraw.Draw(canvas)
            if layout == 0:
                wide(canvas, draw, views, tick)
            else:
                grid(canvas, draw, views, tick, layout == 2)
            yield canvas, (1 if layout == 0 else 2) + (28 if tick == 514 else 0)


def native_chart(folder):
    # This scene is a different experiment from the interactive rockfall.
    report = json.loads((folder/"repeat.json").read_text())
    runs = report["runs"]
    require(len(runs) == 8 and all(r["first_difference"] is None for r in runs.values()),
            "native runs were not identical within each platform")
    a, b = [json.loads((folder/f"{dev}-1-t1.json").read_text())["frames"] for dev in ("desktop", "device")]
    curve = [max(dist(x["position"], y["position"]) for x, y in zip(left, right)) for left, right in zip(a, b)]
    result = report["comparisons"]["desktop_to_device"]
    require(max(curve) == result["max_m"] and len(curve) == 361 and report["bodies"] == 25, "wrong traces")
    ceiling = int(max(curve))+1
    for i in range(91):
        tick = i*4
        canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
        draw = ImageDraw.Draw(canvas)
        label(draw, (66, 65), "RIVENFJORD    /    09.1     +     SEPARATE TEST", 24, TEAL, True)
        label(draw, (64, 135), "Native Jolt replay", 62, WHITE, True)
        label(draw, (64, 211), "25 bodies   /   360 steps   /   1 and 4 threads   /   No Godot", 31, GREY)
        for j, (dev, name) in enumerate((("desktop", "Mac"), ("device", "Galaxy A16"))):
            x = 70 + 905*j
            draw.rounded_rectangle((x,275,x+872,424), radius=16, fill="#102d37")
            label(draw, (x+28,319), name, 32, GOLD if not j else TEAL, True)
            label(draw, (x+28,378), "4 matching runs on this device", 35, WHITE, True)
        label(draw, (70,501), "Largest position gap between devices", 36, WHITE, True)
        label(draw, (1840,501), f"{max(curve[:tick+1]):.3f} m", 40, GOLD, True, "rm")
        for value in range(ceiling+1):
            y = 870-value*290/ceiling
            draw.line((170,y,1830,y), fill="#27424c", width=2)
            label(draw, (138,y), f"{value} m", 26, GREY, anchor="rm")
        for t in range(0,361,60):
            label(draw, (170+t*1660/360,916), str(t), 24, GREY, anchor="mm")
        points = [(170+t*1660/360, 870-v*290/ceiling) for t,v in enumerate(curve[:tick+1])]
        draw.line(points, fill=GOLD, width=6)
        x,y = points[-1]
        draw.ellipse((x-8,y-8,x+8,y+8), fill=GOLD)
        label(draw, (66,1004), f'First difference at tick {result["first_difference"][0]}     /     First 1 cm gap at tick {result["first_cm_difference"][0]}', 32, WHITE)
        label(draw, (1850,1004), "Simulation tick", 26, GREY, anchor="rm")
        yield canvas, 1 if i < 90 else 78


def compose(folder, movie, native):
    views = {(device, n, kind): View(folder/f"{device}-{n}-{kind}")
             for device in DEVICES for n in (1, 4) for kind in ("hit", "control")}
    for (device, n, kind), view in views.items():
        stats = view.stats
        require(stats["workers"] == n and stats["control"] == (kind == "control")
                and stats["platform"] == ("macOS" if device == "Mac" else "Android"), "mislabeled input")
    cmd = ["ffmpeg", "-v", "error", "-n", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", "1920x1080",
           "-framerate", "30", "-i", "-", "-c:v", "libx264", "-crf", "17", "-pix_fmt", "yuv420p",
           "-movflags", "+faststart", str(movie)]
    with subprocess.Popen(cmd, stdin=subprocess.PIPE) as encoder:
        for image, copies in frames(views):
            raw = image.tobytes()
            for _ in range(copies):
                encoder.stdin.write(raw)
        if native:
            for image, copies in native_chart(native):
                raw = image.tobytes()
                for _ in range(copies):
                    encoder.stdin.write(raw)
        encoder.stdin.close()
        if encoder.wait():
            raise RuntimeError("Movie encoding failed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("movie", type=Path)
    parser.add_argument("--native", type=Path)
    options = parser.parse_args()
    compose(options.folder, options.movie, options.native)
