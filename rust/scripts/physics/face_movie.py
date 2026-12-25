"""Show measured MultiMesh writes over three independent device captures."""
from PIL import Image, ImageDraw

from face_lab import ARMS, MODES, require
from grouping_movie import caption
from mine_movie import NAMES
from mine_report import DEVICES
from nav_movie import encode
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

COLORS = ("#8abcea", TEAL, GOLD)
TITLES = ("F   Full", "P   Ranges", "H   Adaptive")
SCENES = ("castle", "mine")


def canvas(title, caption_text):
    image = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(image)
    label(draw, (32, 30), "R I V E N F J O R D     /     FACE BUFFERS     /     4.7b", 21, TEAL, True)
    label(draw, (30, 78), title, 41, WHITE, True)
    label(draw, (1888, 80), caption_text, 26, GREY, anchor="rm")
    return image, draw


def board(root, scene, i, steps):
    tick = i//3+1
    image, draw = canvas(caption(scene, tick), f"{SCENES[scene].upper()}    /    Step {tick:02d} of 24")
    for col, title in enumerate(TITLES):
        x = 484+556*col
        label(draw, (x, 135), title, 28, COLORS[col], True, "mm")
        row = steps.get((SCENES[scene], ARMS[col], tick))
        info = f"{row[10]/1024:,.1f} KiB   /   {row[9]} writes" if row else "No face changes"
        label(draw, (x, 170), info, 23, GREY, anchor="mm")
    for row, device in enumerate(DEVICES):
        y = 201+291*row
        label(draw, (26, y+117), ("Mac", "Galaxy A16", "Galaxy S26")[row], 26, WHITE, True)
        label(draw, (26, y+158), ("M5 Pro", "Android", "Ultra")[row], 24, GREY)
        for col, mode in enumerate(MODES):
            with Image.open(root/device/mode/f"{scene*72+i:04d}.jpg") as frame:
                require(frame.size == (1280, 720), "invalid image size")
                image.paste(frame.resize((496, 279), Image.Resampling.LANCZOS), (236+556*col, y))
    return image


def costs(root, tables, scene):
    name = SCENES[scene]
    image, draw = canvas(name.title()+"    /    Face records sent", "24 steps    /    Same uploads on all three devices")
    baseline = None
    for j, arm in enumerate(ARMS):
        x = 25+j*628
        label(draw, (x, 177), TITLES[j], 32, COLORS[j], True)
        with Image.open(root/"Mac"/MODES[j]/f"{scene*72+36:04d}.jpg") as frame:
            image.paste(frame.resize((610, 343), Image.Resampling.LANCZOS), (x, 217))
        rows = [r for r in tables["steps"][1:] if r[:2] == [name, arm]]
        total = sum(r[10] for r in rows)
        baseline = baseline or total
        label(draw, (x, 624), f"{total/1e6:,.2f} MB", 40, WHITE, True)
        draw.rounded_rectangle((x, 677, x+596, 698), 8, "#25434d")
        draw.rounded_rectangle((x, 677, x+round(596*total/baseline), 698), 8, COLORS[j])
        for k, (title, value) in enumerate([("Buffer writes", sum(r[9] for r in rows)),
                                             ("New face records", sum(r[5] for r in rows)),
                                             ("Tail moves", sum(r[6] for r in rows))]):
            label(draw, (x, 772+65*k), title, 27, GREY)
            label(draw, (x+596, 772+65*k), f"{value:,}", 28, WHITE, True, "rm")
    label(draw, (960, 1000), "Active prefix checked against the full reference by GPU readback",
          26, GREY, anchor="mm")
    return image


def result(tables):
    image, draw = canvas("Rendered replay    /    time saved", "Paired medians    /    Positive is faster")
    for x, text in [(35, "Device"), (540, "Scene"), (923, "P vs F"), (1292, "H vs F"), (1630, "H wins")]:
        label(draw, (x, 202), text, 28, GREY, True)
    data = tables["summary"][1:]
    for i, (p, h) in enumerate(zip(data[::2], data[1::2])):
        y = 289+97*i
        draw.line((35, y-47, 1885, y-47), "#22414a", 1)
        label(draw, (35, y), NAMES[p[0]], 32, WHITE, True)
        label(draw, (540, y), p[1].title(), 32, WHITE)
        for x, entry in [(923, p), (1292, h)]:
            label(draw, (x, y), f"{entry[5]:+.2f}%", 33, TEAL if entry[5] > 0 else GOLD, True)
        label(draw, (1630, y), f"{h[8]} / 12", 32, WHITE)
    label(draw, (960, 929), "F   Full     /     P   Ranges     /     H   Adaptive", 29, WHITE, anchor="mm")
    matched = sum(r[3] for r in tables["images"][1:])
    label(draw, (960, 995), f"{matched} of 864 image pairs match byte for byte    /    Separate capture runs",
          25, GREY, anchor="mm")
    return image


def frames(root, tables):
    steps = {tuple(r[:3]): r for r in tables["steps"][1:]}
    for scene in range(2):
        for i in range(72):
            yield board(root, scene, i, steps), 2
        yield costs(root, tables, scene), 84
    yield result(tables), 108


def render(root, movie, tables):
    movie.parent.mkdir(parents=True, exist_ok=True)
    encode(movie, frames(root, tables))
