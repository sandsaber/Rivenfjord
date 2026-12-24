"""Show the three measured paths on each device. Capture runs have no timing role."""
from PIL import Image, ImageDraw

from grouping_lab import SCENES, require
from grouping_movie import caption
from mine_movie import NAMES
from mine_report import DEVICES
from nav_movie import encode
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from transient_lab import MODES

BLUE = "#8abcea"
COLORS = (BLUE, GOLD, TEAL)
TITLES = ("A   Independent", "C   Retained journal", "T   One step")


def canvas(title, caption_text):
    image = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(image)
    label(draw, (32, 32), "R I V E N F J O R D     /     TRANSIENT UPDATES     /     4.7a", 21, TEAL, True)
    label(draw, (30, 82), title, 42, WHITE, True)
    label(draw, (1888, 84), caption_text, 26, GREY, anchor="rm")
    return image, draw


def board(root, scene, i):
    tick = i//3+1
    image, draw = canvas(caption(scene, tick), f"{SCENES[scene].upper()}    /    Step {tick:02d} of 24")
    for col, title in enumerate(TITLES):
        label(draw, (495+551*col, 149), title, 29, COLORS[col], True, "mm")
    for row, device in enumerate(DEVICES):
        y = 185+294*row
        label(draw, (27, y+120), ("Mac", "Galaxy A16", "Galaxy S26")[row], 26, WHITE, True)
        label(draw, (27, y+160), ("M5 Pro", "Android", "Ultra")[row], 24, GREY)
        for col, mode in enumerate(MODES):
            with Image.open(root/device/mode/f"{scene*72+i:04d}.jpg") as frame:
                require(frame.size == (1280, 720), "invalid image size")
                image.paste(frame.resize((508, 286), Image.Resampling.LANCZOS), (241+551*col, y))
    return image


def costs(root, tables, scene):
    name = SCENES[scene]
    image, draw = canvas(name.title()+"    /    CPU replay", "Median ms for 24 steps    /    Lower is better")
    for col, device in enumerate(DEVICES):
        x = 26+627*col
        label(draw, (x, 176), NAMES[device], 31, WHITE, True)
        with Image.open(root/device/MODES[2]/f"{scene*72+36:04d}.jpg") as frame:
            image.paste(frame.resize((610, 343), Image.Resampling.LANCZOS), (x, 216))
        data = next(r for r in tables["models"][1:] if r[:2] == [device, name])
        peak = max(data[2:5])
        for j, value in enumerate(data[2:5]):
            y = 618+98*j
            label(draw, (x, y), TITLES[j], 26, COLORS[j], True)
            label(draw, (x+599, y), f"{value/1000:.3f} ms", 30, WHITE, True, "rm")
            draw.rounded_rectangle((x, y+31, x+599, y+43), 6, "#253e4a")
            draw.rounded_rectangle((x, y+31, x+round(599*value/peak), y+43), 6, COLORS[j])
    label(draw, (960, 962), "12 matched groups per device    /    Drawing measured separately", 28, GREY, anchor="mm")
    return image


def result(tables):
    image, draw = canvas("One-step tracking with rendering", "Paired savings    /    Positive is faster")
    for x, text in [(35, "Device"), (540, "Scene"), (923, "T vs A"), (1292, "T vs C"), (1659, "Wins vs A")]:
        label(draw, (x, 202), text, 28, GREY, True)
    data = tables["summary"][1:]
    for i, (a, c) in enumerate(zip(data[::2], data[1::2])):
        y = 289+97*i
        draw.line((35, y-47, 1885, y-47), "#22414a", 1)
        label(draw, (35, y), NAMES[a[0]], 32, WHITE, True)
        label(draw, (540, y), a[1].title(), 32, WHITE)
        for x, entry in [(923, a), (1292, c)]:
            label(draw, (x, y), f"{entry[5]:+.2f}%", 33, TEAL if entry[5] > 0 else GOLD, True)
        label(draw, (1659, y), f"{a[8]} / 12", 32, WHITE)
    label(draw, (960, 935), "Target vs A    /    5% savings and 10 wins, subject to frame and opening latency limits",
          27, WHITE, anchor="mm")
    checks = [r for r in tables["images"][1:] if r[0] == "primary" and r[5] != r[6]]
    note = "All frame triplets match" if not checks else "Image mismatch    /    "+", ".join(
        f"{device} {scene}, frame {frame}" for device, scene, frame in sorted({(r[1], r[2], r[7]) for r in checks}))
    label(draw, (960, 996), note, 25, GREY, anchor="mm")
    return image


def frames(root, tables):
    for scene in range(2):
        for i in range(72):
            yield board(root, scene, i), 2
        yield costs(root, tables, scene), 84
    yield result(tables), 108


def render(root, movie, tables):
    movie.parent.mkdir(parents=True, exist_ok=True)
    encode(movie, frames(root, tables))
