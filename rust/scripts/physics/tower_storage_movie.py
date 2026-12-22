"""Show both storage modes and both physical devices, aligned by simulation tick."""
import argparse
import json
from pathlib import Path
import subprocess

from PIL import Image, ImageDraw

from landing_movie import DEVICES
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from rockfall_report import require
from tower_storage import compare, FRAMES, TRIALS, size

PHASE = {"intact": "Five intact towers", "first": "First breach saved",
         "second": "Second breach", "reload": "First save reloaded"}
NOTES = {"intact": "Both modes reuse the same 22 templates across 55 castle parts.",
         "first": "Raven loses six pieces. The other four towers retain their original fields.",
         "second": "The first version of the wall stays readable while the second hit opens a new hole.",
         "reload": "The second hole closes. The first opening and its six fragments return from disk."}


def stage(data, tick):
    return next(row for row in reversed(data["stages"]) if tick >= row["tick"])


def render(folder, records, device, tick, rate):
    image = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(image)
    label(draw, (40, 42), "RIVENFJORD    /    09.5     +     FIVE TOWERS", 23, TEAL, True)
    title = DEVICES[device] if device else "Shared storage on both devices"
    label(draw, (40, 103), title, 48, WHITE, True)
    label(draw, (1880, 43), f"60 Hz     /     {rate}     /     TICK   {tick:03}", 25, GREY, True, "rm")
    pair = [(device, m) for m in TRIALS] if device else [(d, "shared") for d in DEVICES]
    phase = stage(records[pair[0]], tick)["name"]
    label(draw, (1880, 104), PHASE[phase], 37, WHITE, True, "rm")
    for col, key in enumerate(pair):
        host, mode = key
        x = 40 + col*932
        data = stage(records[key], tick)
        colour = TEAL if mode == "shared" else GOLD
        name = ("Shared blocks" if mode == "shared" else "Dense arrays") if device else DEVICES[host]
        label(draw, (x, 178), name, 32, colour, True)
        label(draw, (x+908, 178), f'{len(data["fragments"])} fragments', 25, GREY, anchor="rm")
        with Image.open(folder/host/mode/f"{tick//2:04d}.jpg") as frame:
            require(frame.size == (1280,720), "incorrect viewport")
            image.paste(frame.resize((908,511), Image.Resampling.LANCZOS), (x,209))
        amount = size(data["held"])
        label(draw, (x, 775), "VOXEL BUFFERS", 22, GREY, True)
        label(draw, (x+908, 775), f"{amount/1048576:.3f} MiB", 39, colour, True, "rm")
        draw.rounded_rectangle((x,819,x+908,840), 8, "#25414b")
        draw.rounded_rectangle((x,819,x+round(908*amount/1900000),840), 8, colour)
    dense, shared = (size(stage(records[device or "Mac", m],tick)["held"]) for m in TRIALS)
    label(draw, (40, 925), f"{1-shared/dense:.1%} less field memory", 43, TEAL, True)
    label(draw, (1880, 925), "Includes indices, edits and retained wall snapshots", 26, GREY, anchor="rm")
    label(draw, (40, 1010), NOTES[phase], 31, WHITE)
    return image.tobytes()


def compose(folder, output):
    records = {}
    for device in DEVICES:
        for mode in TRIALS:
            data = json.loads((folder/device/mode/"trace.json").read_text())
            require(data["film"] and data["platform"] == ("macOS" if device == "Mac" else "Android"),
                    "wrong capture")
            records[device, mode] = data
        compare(*(records[device, m] for m in TRIALS))
    require(records["Mac","shared"]["stages"] == records["A16","shared"]["stages"], "different device results")
    cmd = ["ffmpeg", "-v", "error", "-n", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", "1920x1080",
           "-framerate", "30", "-i", "-", "-c:v", "libx264", "-crf", "17", "-pix_fmt", "yuv420p",
           "-movflags", "+faststart", str(output)]
    with subprocess.Popen(cmd, stdin=subprocess.PIPE) as encoder:
        for device in [*DEVICES, None]:
            for tick in range(0,FRAMES,2):
                slow = not device and (40 <= tick < 78 or 132 <= tick < 196)
                raw = render(folder, records, device, tick, "0.5×" if slow else "1×")
                encoder.stdin.write(raw)
                if slow:
                    encoder.stdin.write(raw)
                if tick in (0, 200, 262):
                    still = render(folder, records, device, tick, "Hold")
                    for _ in range(24 if device else 35):
                        encoder.stdin.write(still)
        encoder.stdin.close()
        require(encoder.wait() == 0, "encoding failed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    compose(args.folder, args.output)
