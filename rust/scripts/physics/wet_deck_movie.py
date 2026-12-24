"""Aligned device recordings. The chart follows the filmed section flux."""
from PIL import Image, ImageDraw

from hybrid_movie import shot
from mine_movie import NAMES
from mine_report import DEVICES
from nav_movie import encode
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from wet_deck_lab import MODES, STEPS
from wet_deck_report import discharge, load_kg

ARMS = (("Pine   /   fixed bed", GOLD), ("Pine   /   erosion", TEAL), ("Oak   /   erosion", "#c1adff"))


def header(title, caption):
    image = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(image)
    label(draw, (32, 36), "R I V E N F J O R D     /     THE FLOODED MINE     /     4.4", 23, TEAL, True)
    label(draw, (30, 94), title, 46, WHITE, True)
    label(draw, (1888, 92), caption, 27, GREY, anchor="rm")
    return image, draw


def mosaic(root, tick, title):
    image, draw = header(title, "Three Jolt replays    /    Half speed")
    for j, (name, tint) in enumerate(ARMS):
        x = 213+566*j
        label(draw, (x+276, 161), name, 29, tint, True, "mm")
        for i, device in enumerate(DEVICES):
            y = 193+291*i
            if j == 0:
                label(draw, (28, y+117), ("Mac", "Galaxy A16", "Galaxy S26")[i], 26, WHITE, True)
                label(draw, (28, y+157), ("M5 Pro", "Android", "Ultra")[i], 24, GREY)
            image.paste(shot(root, device, MODES[j], tick, (506, 285)), (x+23, y))
    return image


def chart(draw, x, tick, rows, color):
    # Use the same axis extent for all three panels.
    for y in [757, 822, 887]:
        draw.line((x, y, x+595, y), "#2c414e", 2)
    points = []
    for t in range(0, tick+1, 3):
        q = discharge(rows, max(1, t-28), t+1)
        points.append((x+round(595*t/STEPS), 887-round(65*q)))
    if len(points) > 1:
        draw.line(points, color, 4)
    for t in (rows[-1][0][1], rows[-1][0][2], 420):
        if 0 < t <= tick:
            px = x+round(595*t/STEPS)
            draw.line((px, 752, px, 898), GREY, 1)
    px, py = points[-1]
    draw.ellipse((px-6, py-6, px+6, py+6), fill=WHITE)


def detail(root, tick, title, device, films):
    image, draw = header(title, f"{NAMES[device]}    /    {tick/60:.2f} s    /    Half speed")
    for j, (name, tint) in enumerate(ARMS):
        x = 24+628*j
        rows = films[device][MODES[j]]
        r = rows[tick][0]
        label(draw, (x, 178), name, 32, tint, True)
        image.paste(shot(root, device, MODES[j], tick, (612, 344)), (x, 219))
        status = "Held" if not r[1] else "Split"
        label(draw, (x, 612), f"{status} at {r[3]/1000:.1f} kN", 29, WHITE, True)
        flow = discharge(rows, max(1, tick-28), tick+1)
        label(draw, (x, 697), "Section flow", 26, GREY)
        label(draw, (x+596, 697), f"{flow:.2f} m³/s", 32, tint, True, "rm")
        chart(draw, x, tick, rows, tint)
        label(draw, (x, 936), f"{load_kg(*r[25:27])/1000:.2f} t washed out", 25, WHITE)
        label(draw, (x+596, 936), f"{load_kg(*r[8:10])/1000:.2f} t dug out", 25, WHITE, anchor="rm")
    label(draw, (960, 1026), "Flow across the deck section    /    Trailing 0.5 s    /    Common scale from 0 to 2 m³/s",
          26, GREY, anchor="mm")
    return image


def results(root, stats):
    image, draw = header("Flow through the pine debris", "Unrecorded runs    /    m³/s")
    for i, device in enumerate(DEVICES):
        x = 24+628*i
        label(draw, (x, 165), NAMES[device], 30, WHITE, True)
        image.paste(shot(root, device, "pine", 468, (612, 344)), (x, 201))
        for j, text in enumerate(("Before collapse", "Jammed", "Before digging", "After digging")):
            y = 610+81*j
            label(draw, (x, y), text, 28, GREY)
            for k, mode in enumerate(MODES[:2]):
                label(draw, (x+455+135*k, y), f"{stats[device][mode][j+3]:.2f}", 31, ARMS[k][1], True, "rm")
    label(draw, (846, 1000), "Fixed bed", 30, GOLD, True, "rm")
    label(draw, (920, 1000), "Erosion enabled", 30, TEAL, True)
    return image


def frames(root, films, stats):
    for tick in range(0, STEPS, 3):
        if tick < 54:
            yield mosaic(root, tick, "9.24 tonnes of sand and gravel"), 2
        elif tick < 177:
            title = "Transferring the load" if tick < 120 else "Pine breaks first"
            yield detail(root, tick, title, "Mac", films), 2
        elif tick < 222:
            yield mosaic(root, tick, "A deposit blocks the channel"), 2
        elif tick < 408:
            yield detail(root, tick, "Water starts carrying grains away", "A16", films), 2
        elif tick < 504:
            yield detail(root, tick, "Excavating a side channel", "S26", films), 2
        else:
            yield mosaic(root, tick, "The channel partially recovers"), 2
    yield results(root, stats), 115


def render(root, movie, films, stats):
    movie.parent.mkdir(parents=True, exist_ok=True)
    encode(movie, frames(root, films, stats))
