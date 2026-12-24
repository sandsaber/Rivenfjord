"""Paired page payloads on a five-panel replay, followed by separate timing runs."""
from PIL import Image, ImageDraw

from hybrid_movie import shot
from mine_movie import NAMES
from mine_report import DEVICES
from nav_movie import encode
from purr_lab import MODES, STEPS, TICKS
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

ARMS = (("Private pages", GOLD), ("PurrHash   /   Adaptive", TEAL))
TITLES = ("Five panels from one template", "The first crest", "Three matching crests",
          "Five carvings share three pages", "Only the middle panel changes",
          "A metal patch on one panel", "Matching pages reunite",
          "One more cut", "Five identical crests", "Back to the original stone")


def panel(title, caption):
    canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(canvas)
    label(draw, (30, 30), "R I V E N F J O R D     /     PURRHASH     /     4.2e", 22, TEAL, True)
    label(draw, (28, 83), title, 46, WHITE, True)
    label(draw, (1886, 79), caption, 27, GREY, anchor="rm")
    return canvas, draw


def closeup(root, device, tick, step, row):
    canvas, draw = panel(TITLES[step], NAMES[device]+"    /    Half speed")
    for j, mode in enumerate(MODES):
        x = 30+940*j
        name, tint = ARMS[j]
        label(draw, (x, 151), name, 32, tint, True)
        canvas.paste(shot(root, device, mode, tick, (920, 518)), (x, 186))
        kib = row[4+j]/1024
        label(draw, (x, 765), f"{row[2+j]} pages    /    {kib:g} KiB", 32, WHITE, True)
        label(draw, (x+914, 765), f"{j*row[6]} B in keys", 25, GREY, anchor="rm")
        draw.rounded_rectangle((x, 820, x+916, 842), 8, "#233f48")
        if kib:
            draw.rounded_rectangle((x, 820, x+916*kib/74, 842), 8, tint)
    label(draw, (30, 947), "Live edit data    /    Template and temporary index excluded", 27, GREY)
    label(draw, (1888, 947), f"{row[1][2]:,} solid cells in the middle panel", 28, WHITE, True, "rm")
    for i in range(len(TICKS)):
        draw.rectangle((30+186*i, 1024, 205+186*i, 1033), TEAL if i <= step else "#23434a")
    return canvas


def overview(root, tick, step, row):
    canvas, draw = panel(TITLES[step], "Three devices    /    Half speed")
    for i, device in enumerate(DEVICES):
        x = 24+628*i
        label(draw, (x, 148), NAMES[device], 30, WHITE, True)
        for j, mode in enumerate(MODES):
            y = 181+j*406
            canvas.paste(shot(root, device, mode, tick, (612, 344)), (x, y))
            label(draw, (x, y+373), ARMS[j][0], 24, ARMS[j][1], True)
            label(draw, (x+610, y+373), f"{row[4+j]/1024:g} KiB", 25, WHITE, anchor="rm")
    label(draw, (960, 1031), "Live edit payload    /    Exact byte comparison before sharing", 27, GREY, anchor="mm")
    return canvas


def timings(root, stats):
    canvas, draw = panel("64 panels with different cuts", "Warm lookup    /    Median of 12 pairs")
    for i, device in enumerate(DEVICES):
        x = 24+628*i
        label(draw, (x, 152), NAMES[device], 32, WHITE, True)
        canvas.paste(shot(root, device, "adaptive", 144, (612, 344)), (x, 188))
        methods = [("direct", "Byte search"), ("standard", "DefaultHasher"), ("murmur", "MurmurHash3"),
                   ("xxh3", "XXH3"), ("purr", "PurrHash")]
        for j, (method, title) in enumerate(methods):
            y = 585+j*82
            tint = TEAL if method == "purr" else GOLD if method == "xxh3" else WHITE
            us = stats[device]["varied", method][2]
            label(draw, (x, y), title, 26, tint, True)
            label(draw, (x+603, y), f"{us:g} µs", 26, tint, True, "rm")
    label(draw, (960, 1020), "Lookup includes index construction    /    No duplicate pages in this workload",
          26, GREY, anchor="mm")
    return canvas


def frames(root, states, stats):
    for tick in range(0, STEPS, 3):
        step = max(i for i, start in enumerate(TICKS) if tick >= start)
        if 288 <= tick < 414:
            yield overview(root, tick, step, states[step]), 2
        else:
            device = DEVICES[0 if tick < 105 else 1 if tick < 198 else 2]
            yield closeup(root, device, tick, step, states[step]), 2
    yield timings(root, stats), 130


def render(root, movie, states, stats):
    movie.parent.mkdir(parents=True, exist_ok=True)
    encode(movie, frames(root, states, stats))
