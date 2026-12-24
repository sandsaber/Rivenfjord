"""Paired captures from the tidal keep and a separate timing comparison."""
from PIL import Image, ImageDraw

from hybrid_movie import shot
from mine_movie import NAMES
from mine_report import DEVICES
from nav_movie import encode
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from selection_lab import MODES, STEPS, TICKS

ARMS = (("Full scan", GOLD), ("Adaptive", TEAL))
TITLES = ("The tidal keep", "A new flag colour", "Opening the gate", "A small obstruction",
          "The outer walls come down", "The harbour bridge", "Cutting the central span",
          "The crossing is restored", "Rebuilding the keep", "The walls return", "Quiet water")


def panel(title, caption):
    canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(canvas)
    label(draw, (30, 30), "R I V E N F J O R D     /     ADAPTIVE UPDATES     /     4.3", 22, TEAL, True)
    label(draw, (28, 83), title, 46, WHITE, True)
    label(draw, (1886, 79), caption, 27, GREY, anchor="rm")
    return canvas, draw


def closeup(root, device, tick, step, data):
    canvas, draw = panel(TITLES[step], NAMES[device]+"    /    Half speed")
    for j, mode in enumerate(MODES):
        x = 30+940*j
        name, tint = ARMS[j]
        _, row, count, blocked, _ = data[mode][step]
        label(draw, (x, 151), name, 32, tint, True)
        canvas.paste(shot(root, device, mode, tick, (920, 518)), (x, 186))
        label(draw, (x, 765), f"{row[6]:,} cells checked for visible faces", 30, WHITE, True)
        draw.rounded_rectangle((x, 818, x+916, 837), 7, "#233f48")
        if row[6]:
            draw.rounded_rectangle((x, 818, x+max(6, 916*row[6]/64**3), 837), 6, tint)
        for c, title in enumerate(("Surface", "Occupancy")):
            choice = ("Local" if row[5] & (1 << c) else "Full") if row[1] else "Reuse"
            label(draw, (x+420*c, 886), title+"    /    "+choice, 27, tint)
    label(draw, (30, 989), f"{row[0]:,} edited cells    /    {count:,} faces on screen and off", 27, GREY)
    label(draw, (1888, 989), "Gate sample    /    "+("Solid" if blocked else "Air"), 28, WHITE, anchor="rm")
    return canvas


def overview(root, tick, step, films):
    canvas, draw = panel(TITLES[step], "Three devices    /    Half speed")
    for i, device in enumerate(DEVICES):
        x = 24+628*i
        label(draw, (x, 148), NAMES[device], 30, WHITE, True)
        for j, mode in enumerate(MODES):
            y = 181+j*406
            canvas.paste(shot(root, device, mode, tick, (612, 344)), (x, y))
            label(draw, (x, y+373), ARMS[j][0], 24, ARMS[j][1], True)
            checked = films[device][mode][step][1][6]
            label(draw, (x+609, y+373), f"{checked:,} cells checked", 24, WHITE, anchor="rm")
    label(draw, (960, 1031), "Each replay checks cell occupancy and all six face directions", 27, GREY, anchor="mm")
    return canvas


def timings(root, stats):
    canvas, draw = panel("Castle edits and reversals", "Median of 12 groups    /    Lower is better")
    for i, device in enumerate(DEVICES):
        x = 24+628*i
        label(draw, (x, 152), NAMES[device], 32, WHITE, True)
        canvas.paste(shot(root, device, "adaptive", 402, (612, 344)), (x, 188))
        methods = [("full", "Full scan", GOLD), ("local", "Local only", WHITE), ("basic", "Adaptive", TEAL),
                   ("extended", "Extra features", GREY), ("offline", "Hindsight replay", GREY)]
        for j, (method, title, tint) in enumerate(methods):
            y = 585+j*82
            ms = stats[device][method][0]
            label(draw, (x, y), title, 26, tint, True)
            label(draw, (x+603, y), f"{ms:.2f} ms", 26, tint, True, "rm")
    label(draw, (960, 1020), "89 updates per run    /    Timings exclude calibration, rendering and recording",
          26, GREY, anchor="mm")
    return canvas


def frames(root, films, stats):
    for tick in range(0, STEPS, 3):
        step = max(i for i, start in enumerate(TICKS) if tick >= start)
        if 240 <= tick < 345:
            yield overview(root, tick, step, films), 2
        else:
            device = DEVICES[0 if tick < 105 else 1 if tick < 198 else 2]
            yield closeup(root, device, tick, step, films[device]), 2
    yield timings(root, stats), 130


def render(root, movie, films, stats):
    movie.parent.mkdir(parents=True, exist_ok=True)
    encode(movie, frames(root, films, stats))
