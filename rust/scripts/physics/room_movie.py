"""Paired Jolt recordings at half speed with uncaptured support measurements."""
from PIL import Image, ImageDraw

from hybrid_movie import shot
from mine_movie import NAMES
from mine_report import DEVICES
from nav_movie import encode
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from room_lab import MODES, SOLVERS, STEPS

TITLES = ("Full scan", "Tile graph", "Path repair", "Box graph")
COLORS = (GOLD, TEAL, WHITE, GREY)


def panel(title, caption):
    canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(canvas)
    label(draw, (30, 30), "R I V E N F J O R D     /     HARBOUR DISTRICT     /     4.2c", 22, TEAL, True)
    label(draw, (28, 83), title, 46, WHITE, True)
    label(draw, (1886, 79), caption, 27, GREY, anchor="rm")
    return canvas, draw


def closeup(root, films, device, tick):
    step = sum(tick >= t for t in (60, 132, 204, 288))
    title = ("Two copies of one baked room", "Front wall released", "Two bearings left",
             "One wall carries the room", "The second room stays intact")[step]
    canvas, draw = panel(title, NAMES[device]+"    /    Half speed")
    for j, mode in enumerate(MODES):
        x = 30+940*j
        tint = COLORS[j]
        state = films[device][mode]["states"][step]
        label(draw, (x, 151), TITLES[j], 32, tint, True)
        canvas.paste(shot(root, device, mode, tick, (920, 518)), (x, 186))
        label(draw, (x, 761), f"{state[0]:,} anchored    /    {state[1]:,} released", 30, WHITE, True)
        for k, side in enumerate(("Front", "East", "Back", "West")):
            left = x+232*k
            color = tint if k >= step else "#3d565f"
            draw.rounded_rectangle((left, 834, left+218, 845), 4, color)
            label(draw, (left, 886), side, 26, GREY if k < step else WHITE)
    label(draw, (30, 1002), "Jolt    /    Four wall bodies and one upper compound", 28, WHITE, True)
    label(draw, (1888, 1002), f"{4-step} of 4 bearings intact", 28, TEAL, anchor="rm")
    return canvas


def collapse(root, films, tick):
    canvas, draw = panel("The last support gives way", "Jolt    /    Half speed")
    for i, device in enumerate(DEVICES):
        x = 24+628*i
        label(draw, (x, 148), NAMES[device], 30, WHITE, True)
        for j, mode in enumerate(MODES):
            y = 181+j*406
            canvas.paste(shot(root, device, mode, tick, (612, 344)), (x, y))
            label(draw, (x, y+373), TITLES[j], 25, COLORS[j], True)
            drop = films[device][mode]["drop"][tick//3]/1000
            label(draw, (x+610, y+373), f"{drop:.2f} m drop", 25, WHITE, anchor="rm")
    label(draw, (960, 1031), "13,728 voxels leave the structure together", 27, GREY, anchor="mm")
    return canvas


def timings(root, stats):
    canvas, draw = panel("Support time for four wall cuts", "12 paired runs    /    Lower is better")
    for i, device in enumerate(DEVICES):
        x = 24+628*i
        label(draw, (x, 152), NAMES[device], 32, WHITE, True)
        canvas.paste(shot(root, device, "tree", 423, (612, 344)), (x, 188))
        values = [stats[device]["four", mode][0]/1e6 for mode in SOLVERS]
        for j, ms in enumerate(values):
            y = 592+j*101
            label(draw, (x, y), TITLES[j], 28, COLORS[j], True)
            label(draw, (x+605, y), f"{ms:.3f} ms", 28, COLORS[j], True, "rm")
            draw.rounded_rectangle((x, y+30, x+605*ms/max(values), y+43), 4, COLORS[j])
    label(draw, (960, 1018), "Median sum including fragment extraction    /    Separate runs without capture",
          26, WHITE, anchor="mm")
    return canvas


def frames(root, films, stats):
    for tick in range(0, STEPS, 3):
        if 255 <= tick < 366:
            yield collapse(root, films, tick), 2
        else:
            device = DEVICES[0 if tick < 105 else 1 if tick < 201 else 2]
            yield closeup(root, films, device, tick), 2
    yield timings(root, stats), 120


def render(root, movie, films, stats):
    movie.parent.mkdir(parents=True, exist_ok=True)
    encode(movie, frames(root, films, stats))
