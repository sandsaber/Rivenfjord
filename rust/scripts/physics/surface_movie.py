"""Pair captures at identical camera ticks. Timing labels come from separate trials."""
import subprocess

from PIL import Image, ImageDraw

from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from support_report import DEVICES
from surface_lab import SIDES
from surface_report import still

MODES = ("cpu", "upload", "resident")
NAMES = ("CPU mesh", "GPU + upload", "GPU resident")
COLORS = (GOLD, TEAL, "#b1caff")


def summary(stats):
    canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(canvas)
    label(draw, (72, 72), "RIVENFJORD     /     R&D 1.9", 30, TEAL, True)
    label(draw, (72, 157), "128³   /   Rebuild and draw every frame", 62, WHITE, True)
    for x, name in [(72, "DEVICE"), (530, "SURFACE PATH"), (1000, "MAIN THREAD"), (1450, "FRAME INTERVAL")]:
        label(draw, (x, 255), name, 25, GREY, True)
    for i, (device, name) in enumerate(DEVICES.items()):
        y = 332+i*210
        draw.line((72, y-42, 1848, y-42), "#304753", 3)
        label(draw, (72, y), name, 38, WHITE, True)
        for j, mode in enumerate(MODES):
            host, frame, _, _ = stats[device, 128, mode]
            label(draw, (530, y+57*j), NAMES[j], 34, COLORS[j], True)
            label(draw, (1000, y+57*j), f"{host:.3f} ms", 34, WHITE)
            label(draw, (1450, y+57*j), f"{frame:.2f} ms", 34, WHITE)
    label(draw, (72, 978), "GPU + upload sends the full grid each frame. GPU resident reuses it on the device.", 30, GREY)
    label(draw, (72, 1026), "Main thread measures host work through submission. Frame interval includes display pacing.", 30, GREY)
    return canvas


def render(root, movie, stats, counts):
    command = ["ffmpeg", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24",
               "-s", "1920x1080", "-r", "30", "-i", "-", "-an", "-c:v", "libx264",
               "-crf", "17", "-pix_fmt", "yuv420p", "-movflags", "+faststart", str(movie)]
    with subprocess.Popen(command, stdin=subprocess.PIPE) as encoder:
        for k, side in enumerate(SIDES):
            for frame in range(1, 48):
                state = int(frame >= 16) + int(frame >= 31)
                canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
                draw = ImageDraw.Draw(canvas)
                label(draw, (42, 48), "RIVENFJORD    /    R&D 1.9", 30, TEAL, True)
                title = ("Intact", "Tower breach", "Cutaway")[state]
                label(draw, (960, 48), f"{side}³    /    {title}", 41, WHITE, True, "mm")
                label(draw, (1878, 48), f"{counts[side][state]:,} exposed faces", 30, GREY, True, "rm")
                draw.line((42, 90, 1878, 90), "#304753", 4)
                draw.line((42, 90, 42+1836*frame/47, 90), TEAL, 4)
                for col, (device, name) in enumerate(DEVICES.items()):
                    x = 42 + col*620
                    label(draw, (x, 134), "Mac M5 Pro" if device == "Mac" else name, 34, WHITE, True)
                    for j, mode in enumerate(MODES[:2]):
                        y = 172 + j*398
                        with Image.open(still(root, device, k, j, frame)) as image:
                            canvas.paste(image.resize((596, 335), Image.Resampling.LANCZOS), (x, y))
                        host, interval, _, _ = stats[device, side, mode]
                        label(draw, (x, y+363), NAMES[j], 24, COLORS[j], True)
                        label(draw, (x+596, y+363), f"Main {host:.2f} ms    /    Frame {interval:.2f} ms",
                              23, WHITE, anchor="rm")
                label(draw, (960, 1019), "Matched camera ticks    •    Timings from 48 separate intact rebuilds per mode    •    1280 × 720",
                      27, GREY, anchor="mm")
                pixels = canvas.tobytes()
                for _ in range(4):
                    encoder.stdin.write(pixels)
        pixels = summary(stats).tobytes()
        for _ in range(150):
            encoder.stdin.write(pixels)
    if encoder.returncode:
        raise subprocess.CalledProcessError(encoder.returncode, command)
