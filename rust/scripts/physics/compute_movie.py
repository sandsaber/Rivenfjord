"""Show real viewport captures alongside independent compute measurements."""
import subprocess

from PIL import Image, ImageDraw

from compute_lab import SIDES
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from support_report import DEVICES

TRACK = "#233b46"
ROWS = (("CPU   /   Rust", "cpu", WHITE), ("GPU   /   round trip", "total", GOLD),
        ("GPU   /   resident", "resident", TEAL), ("GPU   /   batch of 9, per pass", "per_pass", "#a9c7ff"))


def slide(n, stats, geometry):
    canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(canvas)
    label(draw, (42, 48), "RIVENFJORD     /     R&D 1.8", 29, TEAL, True)
    label(draw, (960, 47), f"{n}³    /    {n**3:,} voxels", 42, WHITE, True, "mm")
    label(draw, (1878, 48), f"{geometry[n][1]:,} surface cells", 29, GREY, True, "rm")
    draw.line((42, 91, 1878, 91), TRACK, 4)
    for col, (key, device) in enumerate(DEVICES.items()):
        x = 42 + col*620
        m = stats[key, n]
        label(draw, (x, 135), "Mac M5 Pro" if key == "Mac" else device, 34, WHITE, True)
        label(draw, (x+596, 135), "MASKS MATCH", 19, TEAL, True, "rm")
        peak = max(m[k] for _, k, _ in ROWS)
        for j, (name, k, colour) in enumerate(ROWS):
            y = 544 + 79*j
            label(draw, (x, y), name, 25, colour, True)
            label(draw, (x+596, y), f"{m[k]/1000:.3f} ms", 28, WHITE, True, "rm")
            draw.rectangle((x, y+28, x+596, y+35), TRACK)
            draw.rectangle((x, y+28, x+596*m[k]/peak, y+35), colour)
        draw.rounded_rectangle((x, 855, x+596, 989), 14, "#102933")
        for dx, name, value in [(24, "BUFFER READBACK", f"{m['read']/1000:.3f} ms"),
                                (315, "COPY THROUGHPUT", f"{m['gb_s']:.2f} GB/s")]:
            label(draw, (x+dx, 892), name, 19, GREY, True)
            label(draw, (x+dx, 945), value, 34, WHITE, True)
    label(draw, (960, 1033), "Median of 36 runs    •    Bars scaled per device    •    Resident includes submit and wait    •    Capture timed separately",
          24, GREY, anchor="mm")
    return canvas


def render(root, movie, stats, geometry):
    command = ["ffmpeg", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24",
               "-s", "1920x1080", "-r", "30", "-i", "-", "-an", "-c:v", "libx264",
               "-crf", "17", "-pix_fmt", "yuv420p", "-movflags", "+faststart", str(movie)]
    with subprocess.Popen(command, stdin=subprocess.PIPE) as encoder:
        for i, n in enumerate(SIDES):
            chart = slide(n, stats, geometry)
            for frame in range(60):
                canvas = chart.copy()
                for col, key in enumerate(DEVICES):
                    path = root/key/"film"/"compute"/f"{60*i+frame:04d}.jpg"
                    with Image.open(path) as image:
                        canvas.paste(image.resize((596, 335), Image.Resampling.LANCZOS), (42+620*col, 172))
                ImageDraw.Draw(canvas).line((42, 91, 42+1836*(frame+1)/60, 91), TEAL, 4)
                pixels = canvas.tobytes()
                for _ in range(3):
                    encoder.stdin.write(pixels)
    if encoder.returncode:
        raise subprocess.CalledProcessError(encoder.returncode, command)
