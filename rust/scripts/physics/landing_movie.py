"""Compose the fourteen landing runs, aligned by solver tick."""
import argparse
import json
from pathlib import Path
import subprocess

from PIL import Image, ImageDraw

from landing import FRAMES, TRIALS, validate
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from rockfall_report import require

DEVICES = {"Mac": "Mac  /  Metal", "A16": "Galaxy A16  /  Vulkan"}
RED = "#ff907e"
BLUE = "#8cc4fa"
TITLES = {"legacy": "Previous rule", "hard": "Joint strength", "timber": "Timber",
          "soft": "Timber", "brick": "Brick masonry", "mortar": "Brick masonry",
          "weak": "Timber   /   weak left joint"}


def sheet(name, tick, speed):
    canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(canvas)
    label(draw, (40, 35), "RIVENFJORD    /    09.3    +    HARBOUR GALLERY", 22, TEAL, True)
    label(draw, (40, 91), name, 45, WHITE, True)
    label(draw, (1878, 41), f"Jolt    /    60 Hz    /    {speed}", 26, GREY, anchor="rm")
    label(draw, (1878, 90), f"TICK   {tick:03}    /    {tick/60:.2f} s", 32, WHITE, True, "rm")
    draw.line((40, 135, 1880, 135), fill="#27424c", width=4)
    draw.line((40, 135, 40+1840*tick/FRAMES, 135), fill=TEAL, width=4)
    return canvas, draw


def picture(folder, tick, w, h, focus):
    with Image.open(folder/f"{tick//2:04d}.jpg") as frame:
        require(frame.size == (1280, 720), "wrong capture resolution")
        span = min(1280, 720*w/h)
        height = span*h/w
        left = min(1280-span, max(0, 715-span/2))
        top = min(720-height, max(0, focus-height/2))
        return frame.resize((w, h), Image.Resampling.BICUBIC, box=(left, top, left+span, top+height))


def remaining(data, tick):
    return next(row[1] for row in reversed(data["changes"]) if row[0] <= tick)


def joints(draw, x, y, intact):
    for i in range(4):
        draw.rounded_rectangle((x+i*53, y-11, x+i*53+39, y+11), 3, fill="#7a96a2")
        if i < 3:
            at = x+i*53+46
            if i in intact:
                draw.rectangle((at-9, y-4, at+9, y+4), fill=TEAL)
            else:
                for s in (-1, 1):
                    draw.line((at-5, y-s*9, at+5, y+s*9), fill=RED, width=3)


def grid(folder, records, gentle):
    modes = ["soft", "mortar"] if gentle else ["legacy", "hard"]
    title = "Gentle landing    /    3 cm drop" if gentle else "Hard landing    /    2.25 m drop"
    for tick in range(0, 86 if gentle else FRAMES, 2):
        slow = gentle or 30 <= tick < 144
        canvas, draw = sheet(title, tick, "0.5×" if slow else "1×")
        for col, (device, name) in enumerate(DEVICES.items()):
            x = 40 + col*930
            label(draw, (x, 176), name, 30, WHITE, True)
            for row, mode in enumerate(modes):
                data = records[device, mode]
                y = 206 + row*398
                focus = 312 if gentle else 215 + 200*min(1, tick/105)
                canvas.paste(picture(folder/device/mode, tick, 910, 315, focus), (x, y))
                label(draw, (x, y+354), TITLES[mode], 28, (GOLD, TEAL)[row], True)
                intact = remaining(data, tick)
                joints(draw, x+340, y+354, intact)
                hit = data["events"][0]
                text = "In flight" if tick < hit["tick"] else f'{len(intact)} of 3 joints intact'
                label(draw, (x+907, y+354), text, 26, WHITE if len(intact) == 3 else RED, True, "rm")
        line = ("Both materials keep all three joints. Each support reports multiple contacts."
                if gentle else "The previous rule separates the ends first. The new rule breaks the centre joint first.")
        label(draw, (40, 1031), line, 28, GREY)
        yield canvas, 2 if slow else 1


def material(folder, records, device):
    for tick in range(0, FRAMES, 2):
        slow = tick < 130
        canvas, draw = sheet(DEVICES[device] + "    /    35 cm drop", tick, "0.5×" if slow else "1×")
        for col, mode in enumerate(("timber", "brick", "weak")):
            x = 40 + col*618
            data = records[device, mode]
            hit = data["events"][0]
            label(draw, (x, 180), TITLES[mode], 32, (TEAL, GOLD, BLUE)[col], True)
            canvas.paste(picture(folder/device/mode, tick, 602, 494, 373), (x, 220))
            live = tick >= hit["tick"]
            lost = [i for i in range(3) if i not in remaining(data, tick)]
            joints(draw, x, 767, remaining(data, tick))
            label(draw, (x+600, 767), f'{hit["work_j"]/1000:.1f} kJ at impact' if live else "In flight", 28,
                  WHITE, True, "rm")
            for i, ratio in enumerate(ratios(hit)):
                at = x + i*201
                label(draw, (at, 844), ("LEFT", "CENTRE", "RIGHT")[i], 20, GREY, True)
                label(draw, (at, 899), f"{ratio:.0%}" if live else "–", 38, RED if live and ratio > 1 else WHITE, True)
            state = "All joints intact" if not lost else "First break   /   " + ("Left", "Centre", "Right")[hit["failed"]]
            label(draw, (x, 966), state, 26, GREY if not lost else RED, True)
        label(draw, (40, 1034), "Impact demand as a share of joint capacity. The weak left joint retains 15% of its original strength.", 26, GREY)
        yield canvas, 2 if slow else 1


def ratios(hit):
    return [abs(m)/c for m, c in zip(hit["moments_nm"], hit["capacities_nm"])]


def compose(folder, output):
    records = {}
    for device in DEVICES:
        for mode in TRIALS:
            data = json.loads((folder/device/mode/"trace.json").read_text())
            validate(data)
            require(data["trial"] == mode and data["film"] and
                    data["platform"] == ("macOS" if device == "Mac" else "Android"), "mislabeled recording")
            records[device, mode] = data
    require(len({d["revision"] for d in records.values()}) == 1, "different native revisions")
    cmd = ["ffmpeg", "-v", "error", "-n", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", "1920x1080",
           "-framerate", "30", "-i", "-", "-c:v", "libx264", "-crf", "17", "-pix_fmt", "yuv420p",
           "-movflags", "+faststart", str(output)]
    with subprocess.Popen(cmd, stdin=subprocess.PIPE) as encoder:
        scenes = [grid(folder, records, False), grid(folder, records, True),
                  *(material(folder, records, device) for device in DEVICES)]
        for scene in scenes:
            for image, copies in scene:
                raw = image.tobytes()
                encoder.stdin.write(raw*copies)
            for _ in range(30):
                encoder.stdin.write(raw)
        encoder.stdin.close()
        if encoder.wait():
            raise RuntimeError("Movie encoding failed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("output", type=Path)
    options = parser.parse_args()
    compose(options.folder, options.output)
