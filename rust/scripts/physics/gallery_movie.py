"""Align both gallery recordings by simulation step and plot the measured section loads."""
import argparse
import json
from pathlib import Path
import subprocess

from PIL import Image, ImageDraw

from gallery import TRIALS, validate
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from rockfall_report import require

DEVICES = {"Mac": "Mac  /  Metal", "A16": "Galaxy A16  /  Vulkan"}
RED = "#ff907e"
BLUE = "#8cc4fa"


def picture(path, tick, width, height):
    with Image.open(path/f"{tick//2:04d}.jpg") as frame:
        require(frame.size == (1280, 720), "wrong capture resolution")
        span = min(1280, 720*width/height)
        return frame.resize((width, height), Image.Resampling.BICUBIC,
                            box=(640-span/2, 0, 640+span/2, 720))


def sheet(title, tick, speed):
    canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(canvas)
    label(draw, (40, 35), "RIVENFJORD    /    09.2    +    HARBOUR GALLERY", 22, TEAL, True)
    label(draw, (40, 91), title, 46, WHITE, True)
    label(draw, (1878, 41), f"Jolt    /    60 Hz    /    {speed}", 26, GREY, anchor="rm")
    label(draw, (1878, 88), f"TICK   {tick:03}     /     {tick/60:.2f} s", 32, WHITE, True, "rm")
    draw.line((40, 137, 1880, 137), fill="#27424c", width=4)
    draw.line((40, 137, 40+1840*tick/360, 137), fill=TEAL, width=4)
    return canvas, draw


def current(data, tick):
    return next(row for row in reversed(data["stages"]) if tick >= row["tick"])


def heat(draw, x, y, width, ratios):
    for i, value in enumerate(ratios):
        color = RED if value > 1 else GOLD if value > .65 else TEAL if value > .25 else "#33828a"
        x0 = x + round(width*i/len(ratios))
        x1 = x + round(width*(i+1)/len(ratios))
        draw.rectangle((x0, y, x1-2, y+10+round(38*min(1., value))), fill=color)


def transfer(folder, records):
    for tick in range(0, 360, 2):
        speed = 2 if tick < 240 else 1
        canvas, draw = sheet("How the gallery carries a 400 kg crate", tick, "0.5×" if speed == 2 else "1×")
        for col, (device, title) in enumerate(DEVICES.items()):
            x = 40 + 930*col
            data = records[device, "thin"]
            row = current(data, tick)
            count = len(row["props"])
            released = tick >= data["released_at"]
            peak = max(row["ratios"])
            status = "Released" if released else ("Both posts out", "Outer post only", "Both posts in")[count]
            label(draw, (x, 180), title, 32, WHITE, True)
            label(draw, (x+910, 180), status, 29, RED if not count else TEAL, True, "rm")
            canvas.paste(picture(folder/device/"thin", tick, 910, 512), (x, 214))
            if released:
                drop = data["heights"][0] - data["heights"][tick]
                label(draw, (x, 800), f"Crate drop    {drop:.2f} m", 37, WHITE, True)
                label(draw, (x, 877), f'{data["pieces"]} moving pieces     /     {data["accounted"]:,} samples accounted for', 28, TEAL)
                label(draw, (x, 949), f'Break requested at {data["failed_at"]}     /     Bodies active at {data["released_at"]}', 26, GREY)
            else:
                forces = [row["root_n"], *([0.]*(2-count)), *row["props_n"]]
                for i, (name, force) in enumerate(zip(("Fixed wall", "Inner post", "Outer post"), forces)):
                    left = x + i*310
                    label(draw, (left, 772), name, 25, GREY)
                    label(draw, (left, 820), f"{force/1000:.1f} kN", 33, WHITE, True)
                    draw.rectangle((left, 856, left+275, 867), fill="#24424d")
                    if force > 0:
                        draw.rectangle((left, 856, left+275*force/sum(forces), 867), fill=(BLUE, GOLD, TEAL)[i])
                heat(draw, x, 897, 910, row["ratios"])
                label(draw, (x, 983), f"Peak bending stress   {peak:.0%} of limit", 28, RED if peak > 1 else WHITE, True)
        label(draw, (40, 1040), "The strip follows 64 sections from wall to tip. Red sections exceed the timber limit.", 26, GREY)
        yield canvas, speed


def variants(folder, device, records):
    for tick in range(0, 360, 2):
        slow = 146 <= tick < 246
        canvas, draw = sheet(DEVICES[device], tick, "0.5×" if slow else "1×")
        for i, (trial, name) in enumerate(zip(TRIALS, ("Vertical check   /   1 m", "Beam   /   1 m", "Beam   /   2 m"))):
            x = 40 + i*618
            data = records[device, trial]
            row = current(data, tick)
            failed = 0 <= data["released_at"] <= tick
            label(draw, (x, 183), name, 32, (GREY, GOLD, TEAL)[i], True)
            canvas.paste(picture(folder/device/trial, tick, 602, 552), (x, 222))
            ratio = row["legacy"] if trial == "legacy" else max(row["ratios"])
            state = "Released" if failed else "Overloaded" if ratio > 1 else "Standing"
            label(draw, (x, 834), state, 33, RED if ratio > 1 else WHITE, True)
            if trial == "legacy":
                line = "No vertical section failure"
            elif failed:
                line = f'Crate drop   {data["heights"][0]-data["heights"][tick]:.2f} m'
            else:
                line = f"Peak stress   {ratio:.0%} of limit"
            label(draw, (x, 910), line, 29, GREY)
        label(draw, (40, 1014), "Same 8 m span and 400 kg cargo. Doubling the depth also doubles the timber mass.", 29)
        yield canvas, 2 if slow else 1


def compose(folder, output):
    records = {}
    for device in DEVICES:
        for mode in TRIALS:
            data = json.loads((folder/device/mode/"trace.json").read_text())
            validate(data)
            require(data["trial"] == mode and data["film"] and
                    data["platform"] == ("macOS" if device == "Mac" else "Android"), "mislabeled recording")
            records[device, mode] = data
    require(len({r["revision"] for r in records.values()}) == 1, "different native revisions")
    cmd = ["ffmpeg", "-v", "error", "-n", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", "1920x1080",
           "-framerate", "30", "-i", "-", "-c:v", "libx264", "-crf", "17", "-pix_fmt", "yuv420p",
           "-movflags", "+faststart", str(output)]
    with subprocess.Popen(cmd, stdin=subprocess.PIPE) as encoder:
        for scene in [transfer(folder, records), *(variants(folder, d, records) for d in DEVICES)]:
            for image, copies in scene:
                encoder.stdin.write(image.tobytes()*copies)
        encoder.stdin.close()
        if encoder.wait():
            raise RuntimeError("Movie encoding failed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("output", type=Path)
    options = parser.parse_args()
    compose(options.folder, options.output)
