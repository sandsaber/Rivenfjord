"""Align nine device captures by fixture and edit tick."""
from bisect import bisect_right
from statistics import median
import subprocess

from PIL import Image, ImageDraw

from adaptive_lab import CASES, TICKS, TRIALS
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from support_report import DEVICES

TITLES = ("Raven tower", "Four-pier bridge", "Merchant house", "Solid block")
LABELS = ("Full scan", "Incremental", "Adaptive")
COLORS = (GOLD, "#a9c5ff", TEAL)
METHOD = {"dense": "Full scan  /  dense", "budget": "Switch to full scan",
          "cooldown": "Full scan  /  cooldown", "build": "Build index", "repair": "Local repair"}


def render(root, movie, stats, decisions, times):
    command = ["ffmpeg", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24",
               "-s", "1920x1360", "-r", "30", "-i", "-", "-an", "-c:v", "libx264",
               "-crf", "17", "-pix_fmt", "yuv420p", "-movflags", "+faststart", str(movie)]
    with subprocess.Popen(command, stdin=subprocess.PIPE) as encoder:
        for i, kind in enumerate(CASES):
            for frame in range(75):
                tick = 2*frame
                step = bisect_right(TICKS, tick)-1
                totals = tick >= 136
                canvas = Image.new("RGB", (1920, 1360), BACKGROUND)
                draw = ImageDraw.Draw(canvas)
                label(draw, (30, 36), "RIVENFJORD    /    R&D 1.1", 29, TEAL, True)
                label(draw, (960, 36), f"0{i+1}     {TITLES[i]}", 35, WHITE, True, "mm")
                right = "17 edits   /   support total" if totals else f"EDIT  {step+1:02} / 17     •     0.5×"
                label(draw, (1890, 36), right, 25, GREY, True, "rm")
                draw.line((30, 69, 1890, 69), "#314954", 3)
                draw.line((30, 69, 30+1860*tick/148, 69), TEAL, 3)
                choice = decisions[kind, "adaptive"][TICKS[step]][0] if step >= 0 else None
                for col, (device, title) in enumerate(DEVICES.items()):
                    x = 30 + 624*col
                    label(draw, (x, 99), title, 28, WHITE, True)
                    if totals:
                        factor = stats[device, kind, "full"][0]/stats[device, kind, "adaptive"][0]
                        label(draw, (x+610, 99), f"{factor:.2f}×", 28, TEAL, True, "rm")
                    for j, trial in enumerate(TRIALS):
                        y = 124+j*391
                        src = root/device/"film"/trial/f"{75*i+frame:04d}.jpg"
                        with Image.open(src) as image:
                            canvas.paste(image.resize((612, 344), Image.Resampling.LANCZOS), (x, y))
                        text = LABELS[j]
                        if trial == "adaptive" and choice and not totals:
                            text += "   •   " + METHOD[choice]
                        label(draw, (x, y+367), text, 23, COLORS[j], True)
                        if step >= 0:
                            if totals:
                                elapsed = f"{stats[device, kind, trial][0]:.3f} ms"
                            else:
                                ns = median(run[step] for run in times[device, kind, trial])
                                elapsed = f"{ns/1000:,.1f} µs"
                            label(draw, (x+610, y+367), elapsed, 25, COLORS[j], True, "rm")
                caption = ("Full scan / adaptive speedup    •    Includes first build and aborted work"
                           if totals else "Support time   /   median of 12 timed runs per mode")
                label(draw, (960, 1330), caption+"     •     Same edits on each device", 24, GREY, anchor="mm")
                hold = 30 if tick == 148 else 0
                if tick in TICKS and (choice == "budget" or (kind == "solid" and step == 13)):
                    hold = 27
                pixels = canvas.tobytes()
                for _ in range(2+hold):
                    encoder.stdin.write(pixels)
    if encoder.returncode:
        raise subprocess.CalledProcessError(encoder.returncode, command)
