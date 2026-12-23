"""Align captured views and show edit latency from the independent timed runs."""
from bisect import bisect_right
from statistics import median
import subprocess

from PIL import Image, ImageDraw

from adaptive_lab import CASES, TICKS
from adaptive_movie import TITLES
from projection_lab import BUILDS
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from support_report import DEVICES


def render(root, movie, stats, times, study="1.2", boxes=None):
    labels = {"1.2": ("Before", "Cached lookup"), "1.3": ("R&D 1.2", "Indexed columns"),
              "1.4": ("Separate passes", "Shared blocks")}[study]
    command = ["ffmpeg", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24",
               "-s", "1920x1080", "-r", "30", "-i", "-", "-an", "-c:v", "libx264",
               "-crf", "17", "-pix_fmt", "yuv420p", "-movflags", "+faststart", str(movie)]
    with subprocess.Popen(command, stdin=subprocess.PIPE) as encoder:
        for i, kind in enumerate(CASES):
            for frame in range(75):
                tick = frame*2
                step = bisect_right(TICKS, tick)-1
                totals = tick >= 136
                canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
                draw = ImageDraw.Draw(canvas)
                label(draw, (30, 40), f"RIVENFJORD     /     R&D {study}", 28, TEAL, True)
                label(draw, (960, 40), TITLES[i], 36, WHITE, True, "mm")
                right = "17 edits    /    total" if totals else f"EDIT  {step+1:02} / 17     •     0.5×"
                label(draw, (1890, 40), right, 25, GREY, True, "rm")
                draw.line((30, 78, 1890, 78), "#314954", 3)
                draw.line((30, 78, 30+1860*tick/148, 78), TEAL, 3)
                for col, (device, title) in enumerate(DEVICES.items()):
                    x = 30 + 624*col
                    label(draw, (x, 116), title, 30, WHITE, True)
                    values = []
                    for j, build in enumerate(BUILDS):
                        y = 152+j*413
                        src = root/device/"film"/build/"adaptive"/f"{75*i+frame:04d}.jpg"
                        with Image.open(src) as image:
                            canvas.paste(image.resize((612, 344), Image.Resampling.LANCZOS), (x, y))
                        color = (GOLD, TEAL)[j]
                        label(draw, (x, y+371), labels[j], 25, color, True)
                        if step >= 0:
                            value = (stats[device, kind, build] if totals else
                                     median(run[step] for run in times[device, kind, build])/1000)
                            values.append(value)
                            label(draw, (x+610, y+371), f"{value:,.2f} ms", 27, color, True, "rm")
                    if values:
                        for j, elapsed in enumerate(values):
                            width = 610*elapsed/max(values)
                            draw.rectangle((x, 970+j*15, x+width, 979+j*15), (GOLD, TEAL)[j])
                    if totals:
                        label(draw, (x+610, 116), f"{values[0]/values[1]:.2f}×", 29, TEAL, True, "rm")
                caption = ("Edit + CPU rebuild    /    12 timed runs per build"
                           "      •      Same material slots and vertex arrays      •      Separate device captures")
                if boxes is not None:
                    caption = "Support + box preparation    /    12 runs per build    •    "
                    if tick >= TICKS[-1]:
                        caption += f"Turquoise outlines show {boxes[kind]} moving collision boxes"
                    else:
                        caption += "Same edits, mesh and collision shapes"
                label(draw, (960, 1040), caption, 24, GREY, anchor="mm")
                pixels = canvas.tobytes()
                for _ in range(2 + (40 if tick == 148 else 0)):
                    encoder.stdin.write(pixels)
    if encoder.returncode:
        raise subprocess.CalledProcessError(encoder.returncode, command)
