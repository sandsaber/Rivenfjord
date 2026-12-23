"""Align captured Jolt frames by cut tick and show independent CPU timings."""
import subprocess

from PIL import Image, ImageDraw

from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from slice_lab import TRIALS
from support_report import DEVICES

TITLES = ("Star cut", "Two inclined cuts", "Loss of support")
LABELS = ("Oblique", "Simplified", "Voronoi")
COLORS = (GOLD, "#aecaff", TEAL)


def render(root, movie, stats, geometry):
    command = ["ffmpeg", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24",
               "-s", "1920x1360", "-r", "30", "-i", "-", "-an", "-c:v", "libx264",
               "-crf", "17", "-pix_fmt", "yuv420p", "-movflags", "+faststart", str(movie)]
    with subprocess.Popen(command, stdin=subprocess.PIPE) as encoder:
        for i, title in enumerate(TITLES):
            for frame in range(90):
                tick = 2*frame
                step = (0, 1, 3)[i] + int(i == 1 and tick >= 104)
                canvas = Image.new("RGB", (1920, 1360), BACKGROUND)
                draw = ImageDraw.Draw(canvas)
                label(draw, (30, 36), "RIVENFJORD    /    R&D 1.5", 29, TEAL, True)
                label(draw, (960, 36), title, 35, WHITE, True, "mm")
                label(draw, (1890, 36), ("Smooth" if i == 2 else "Cubes") + "    •    Jolt    /    0.5×",
                      25, GREY, True, "rm")
                draw.line((30, 69, 1890, 69), "#314954", 3)
                draw.line((30, 69, 30+1860*tick/178, 69), TEAL, 3)
                for col, (device, name) in enumerate(DEVICES.items()):
                    x = 30 + 624*col
                    label(draw, (x, 99), name, 28, WHITE, True)
                    for j, trial in enumerate(TRIALS):
                        y = 124+j*391
                        src = root/device/"film"/trial/f"{90*i+frame:04d}.jpg"
                        with Image.open(src) as image:
                            canvas.paste(image.resize((612, 344), Image.Resampling.LANCZOS), (x, y))
                        label(draw, (x, y+367), LABELS[j], 23, COLORS[j], True)
                        if tick >= 30:
                            _, interior, pieces, extra, _ = geometry[trial, step]
                            label(draw, (x+305, y+367), f"{interior:,} cut triangles", 22, GREY, anchor="mm")
                            label(draw, (x+600, y+367), f"{stats[device, trial][step]:.2f} ms",
                                  24, COLORS[j], True, "rm")
                caption = "Colour identifies each cut piece    •    CPU cut + full remesh    /    median of 12 runs"
                if tick >= 30:
                    caption += f"    •    {pieces} pieces" + (" + 1 unsupported panel" if extra else "")
                label(draw, (960, 1330), caption, 24, GREY, anchor="mm")
                pixels = canvas.tobytes()
                hold = 23 if tick == 44 or (i == 1 and tick == 114) else 0
                for _ in range(2+hold):
                    encoder.stdin.write(pixels)
    if encoder.returncode:
        raise subprocess.CalledProcessError(encoder.returncode, command)
