"""Jolt flight at half speed with projected centres and uncaptured query times."""
from PIL import Image, ImageDraw

from hybrid_movie import shot
from inertia_lab import MODES, STEPS
from mine_movie import NAMES
from mine_report import DEVICES
from nav_movie import encode
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

TITLES = ("Diagonal only", "Full tensor")
COLORS = (GOLD, TEAL)


def panel(title, caption):
    canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(canvas)
    label(draw, (30, 30), "R I V E N F J O R D     /     HARBOUR DISTRICT     /     4.2d", 22, TEAL, True)
    label(draw, (28, 83), title, 46, WHITE, True)
    label(draw, (1886, 79), caption, 27, GREY, anchor="rm")
    return canvas, draw


def picture(root, films, device, mode, tick, width, tint):
    image = shot(root, device, mode, tick, (width, round(width*9/16)))
    draw = ImageDraw.Draw(image)
    points = films[device][mode]["frames"][tick//3]
    for x, y, _ in points:
        cx, cy = round(x*width/1280), round(y*image.height/720)
        radius = round(width*.012)
        for r, color, weight in [(radius+1, BACKGROUND, 5), (radius, WHITE, 2)]:
            draw.ellipse((cx-r, cy-r, cx+r, cy+r), outline=color, width=weight)
        draw.ellipse((cx-4, cy-4, cx+4, cy+4), fill=tint, outline=BACKGROUND)
    return image


def closeup(root, films, device, tick):
    title = ("Iron cargo shifts the centre" if tick < 90 else "Release from the crane" if tick < 132
             else "First cut in flight" if tick < 177 else "Second cut in flight" if tick < 235
             else "Three fragments on the quay")
    canvas, draw = panel(title, NAMES[device]+"    /    Half speed")
    for j, mode in enumerate(MODES):
        x = 30+940*j
        tint = COLORS[j]
        label(draw, (x, 151), TITLES[j], 32, tint, True)
        canvas.paste(picture(root, films, device, mode, tick, 920, tint), (x, 186))
        data = films[device][mode]
        points = data["frames"][tick//3]
        masses = "  +  ".join(f"{p[2]/1000:.2f} t" for p in points)
        label(draw, (x, 764), masses, 32, WHITE, True)
        label(draw, (x, 854), "Initial inverse inertia error", 27, GREY)
        err = data["errors"][0]*100
        label(draw, (x+912, 854), f"{err:.2f}%" if err >= .001 else "< 0.001%", 30, tint, True, "rm")
    label(draw, (30, 992), "Rings mark the projected centres of mass", 28, WHITE, True)
    label(draw, (1888, 992), "Timber and iron    /    Jolt 3D", 28, TEAL, anchor="rm")
    return canvas


def overview(root, films, tick):
    canvas, draw = panel("Landing after two cuts", "Three devices    /    Half speed")
    for i, device in enumerate(DEVICES):
        x = 24+628*i
        label(draw, (x, 148), NAMES[device], 30, WHITE, True)
        for j, mode in enumerate(MODES):
            y = 181+j*406
            canvas.paste(picture(root, films, device, mode, tick, 612, COLORS[j]), (x, y))
            label(draw, (x, y+373), TITLES[j], 25, COLORS[j], True)
    label(draw, (960, 1031), "Same cuts and impulses    /    Three centres of mass per run", 27, GREY, anchor="mm")
    return canvas


def timings(root, stats):
    canvas, draw = panel("Computing the full tensor", "12 paired runs    /    Median time")
    for i, device in enumerate(DEVICES):
        x = 24+628*i
        label(draw, (x, 152), NAMES[device], 32, WHITE, True)
        canvas.paste(shot(root, device, "tensor", 174, (612, 344)), (x, 188))
        for j, title in enumerate(("Direct", "Cached")):
            label(draw, (x+385+210*j, 608), title, 28, COLORS[j], True, "rm")
        for k, (title, case) in enumerate([("Small cut", "notch"), ("9 queries", "queries"),
                                           ("Full sequence", "sequence")]):
            y = 696+98*k
            label(draw, (x, y), title, 26, GREY)
            for j, tint in enumerate(COLORS):
                ms = stats[device][case][j]/1000
                label(draw, (x+385+j*210, y), f"{ms:.3f} ms", 27, tint, True, "rm")
    label(draw, (960, 1018), "Separate timing runs    /    Full sequence includes mesh rebuilds and reload",
          26, WHITE, anchor="mm")
    return canvas


def frames(root, films, stats):
    for tick in range(0, STEPS, 3):
        if 225 <= tick < 345:
            yield overview(root, films, tick), 2
        else:
            device = DEVICES[0 if tick < 114 else 1 if tick < 177 else 2]
            yield closeup(root, films, device, tick), 2
    yield timings(root, stats), 120


def render(root, movie, films, stats):
    movie.parent.mkdir(parents=True, exist_ok=True)
    encode(movie, frames(root, films, stats))
