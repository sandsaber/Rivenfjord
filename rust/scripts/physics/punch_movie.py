"""Show simultaneous fixed-tick captures and independent per-cut measurements."""
import subprocess

from PIL import Image, ImageDraw

from punch_lab import TRIALS
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from support_report import DEVICES

TITLES = ("Star punch", "Two strokes", "Timber joint")
ROWS = ("Tight   /   inline", "Inset   /   inline", "Inset   /   deferred")
COLORS = (GOLD, "#aecaff", TEAL)


def render(root, movie, stats, cleared):
    def detail(device, trial, step, cuts, tick):
        if tick == 178:
            count = sum(cleared[device, trial, c] for c in cuts)
            return f"{count} / {8 if step == 0 else 6*len(cuts)} fully clear"
        return f"Cut {step+1}     {stats[device, trial][step]:.2f} ms"

    render_panels(root, movie, "1.6", TRIALS, ROWS, detail,
                  "Live contacts throughout    •    15 mm inset on exposed faces    •    Median CPU cut + remesh, 12 runs",
                  "Fully clear    /    All mesh bounds passed the front face together at least once")


def render_panels(root, movie, version, trials, names, detail, caption, final, card=None):
    command = ["ffmpeg", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24",
               "-s", "1920x1360", "-r", "30", "-i", "-", "-an", "-c:v", "libx264",
               "-crf", "17", "-pix_fmt", "yuv420p", "-movflags", "+faststart", str(movie)]
    with subprocess.Popen(command, stdin=subprocess.PIPE) as encoder:
        for i, title in enumerate(TITLES):
            cuts = ((0,), (1, 2), (3,))[i]
            for frame in range(90):
                tick = 2*frame
                step = cuts[-1] if tick >= 66 else cuts[0]
                canvas = Image.new("RGB", (1920, 1360), BACKGROUND)
                draw = ImageDraw.Draw(canvas)
                label(draw, (30, 36), f"RIVENFJORD    /    R&D {version}", 29, TEAL, True)
                label(draw, (960, 36), title, 35, WHITE, True, "mm")
                label(draw, (1890, 36), "Jolt    /    60 Hz    /    0.5×", 25, GREY, True, "rm")
                draw.line((30, 69, 1890, 69), "#314954", 3)
                draw.line((30, 69, 30+1860*tick/178, 69), TEAL, 3)
                for col, (device, name) in enumerate(DEVICES.items()):
                    x = 30 + 624*col
                    label(draw, (x, 99), name, 28, WHITE, True)
                    for j, trial in enumerate(trials):
                        y = 124+j*391
                        src = root/device/"film"/trial/f"{90*i+frame:04d}.jpg"
                        with Image.open(src) as image:
                            canvas.paste(image.resize((612, 344), Image.Resampling.LANCZOS), (x, y))
                        label(draw, (x, y+367), names[j], 23, COLORS[j], True)
                        if tick >= 30:
                            text = detail(device, trial, step, cuts, tick)
                            label(draw, (x+606, y+367), text, 23, WHITE, True, "rm")
                label(draw, (960, 1330), final if tick == 178 else caption, 24, GREY, anchor="mm")
                pixels = canvas.tobytes()
                hold = 34 if tick == 178 else 10 if tick == 32 or (i == 1 and tick == 68) else 0
                for _ in range(2+hold):
                    encoder.stdin.write(pixels)
        if card is not None:
            pixels = card.tobytes()
            for _ in range(165):
                encoder.stdin.write(pixels)
    if encoder.returncode:
        raise subprocess.CalledProcessError(encoder.returncode, command)
