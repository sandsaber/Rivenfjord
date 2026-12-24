"""Pair the two materials by tick and show the unrecorded timing controls."""
from PIL import Image, ImageDraw

from grain_lab import MODES, TICKS
from hybrid_movie import header, shot
from mine_movie import NAMES
from mine_report import DEVICES
from nav_movie import encode
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

COLORS = (GOLD, "#97c9fb")


def image_base(title, caption):
    canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(canvas)
    header(draw, title, caption)
    return canvas, draw


def detail(root, data, angles, device, tick):
    title = ("Two dry columns" if tick < 30 else "The pile spreads" if tick < 300
             else "A section through the pile" if tick < 480 else "Flow through the open hatch")
    canvas, draw = image_base(title, f"{NAMES[device]}    /    Tick {tick+1}    /    Half speed")
    for j, material in enumerate(MODES):
        x = 30+940*j
        tint = COLORS[j]
        _, moves, visits, blocks, quiet = data[device, material][tick//3]
        label(draw, (x, 151), material.upper(), 32, tint, True)
        label(draw, (x+910, 151), "38,976 grains", 26, GREY, anchor="rm")
        canvas.paste(shot(root, device, material, tick, (920, 518)), (x, 186))
        if quiet >= 60 and tick < 480:
            status = f"At rest    /    {angles[material]:.1f}° mean radial slope"
        else:
            status = f"{moves:,} moves this tick"
        label(draw, (x, 764), status, 32, WHITE, True)
        for k, (name, value) in enumerate((("Dense scan", 38976), ("Active cells", visits))):
            y = 832+k*72
            label(draw, (x, y), name, 25, GREY)
            draw.rectangle((x+180, y-7, x+763, y+7), "#243c49")
            if value:
                draw.rectangle((x+180, y-7, x+180+max(2, round(value*583/38976)), y+7), GREY if k == 0 else tint)
            label(draw, (x+910, y), f"{value:,}", 26, WHITE, True, "rm")
        label(draw, (x, 984), f"{blocks} of 144 blocks visited by the active solver", 25, tint)
    label(draw, (960, 1040), "Both schedules checked against each other after every step", 23, GREY, anchor="mm")
    return canvas


def overview(root, data, tick):
    title = ("The same input on three devices" if tick < 300 else "All blocks asleep"
             if tick < 480 else "A 16 × 16 hatch opens")
    canvas, draw = image_base(title, f"Tick {tick+1}    /    Half speed")
    for i, device in enumerate(DEVICES):
        x = 24+628*i
        label(draw, (x, 148), NAMES[device], 30, WHITE, True)
        for j, material in enumerate(MODES):
            y = 181+j*406
            canvas.paste(shot(root, device, material, tick, (612, 344)), (x, y))
            label(draw, (x, y+373), material.upper(), 25, COLORS[j], True)
            _, moved, _, blocks, _ = data[device, material][tick//3]
            label(draw, (x+610, y+373), f"{moved:,} moves   /   {blocks} blocks visited",
                  23, WHITE, anchor="rm")
    label(draw, (960, 1031), "Cutaway view   /   Only the camera hides the front half" if tick >= 300
          else "Radius 16   /   Initial height 48   /   38,976 grains per column", 25, GREY, anchor="mm")
    return canvas


def timing(root, tables, tick):
    canvas, draw = image_base("Dense scan vs active cells", "Unrecorded runs    /    4,992 grains")
    for i, device in enumerate(DEVICES):
        x = 30+626*i
        label(draw, (x, 158), NAMES[device], 31, WHITE, True)
        for j, material in enumerate(MODES):
            canvas.paste(shot(root, device, material, tick, (292, 164)), (x+j*304, 203))
            row = next(r for r in tables["summary"] if (r["device"],r["material"]) == (device,material))
            y = 434+j*271
            label(draw, (x, y), material.upper(), 26, COLORS[j], True)
            label(draw, (x+404, y), "Dense", 24, GREY, anchor="rm")
            label(draw, (x+588, y), "Active", 24, GREY, anchor="rm")
            for k, (phase, name) in enumerate((("release", "Release"), ("idle", "120 idle ticks"), ("wake", "First wake tick"))):
                yy = y+57+k*60
                label(draw, (x, yy), name, 25, WHITE)
                for n, arm in enumerate(("dense", "active")):
                    v = row[f"{arm}_{phase}_us"]
                    text = f"{v/1000:.3f} ms" if phase != "wake" else f"{v:g} µs"
                    label(draw, (x+404+n*184, yy), text, 25, TEAL if n else WHITE, True, "rm")
    label(draw, (960, 1018), "Median solver time   /   12 paired releases   /   4 × 4 test hatch   /   Rendering excluded",
          26, GREY, anchor="mm")
    return canvas


def frames(root, data, tables):
    angles = {row["material"]: row["angle_deg"] for row in tables["deposits"] if row["height"] == 48}
    for t in range(0, TICKS, 3):
        if 105 <= t < 198 or 390 <= t < 540:
            yield overview(root, data, t), 2
        else:
            device = "Mac" if t < 105 else "A16" if t < 300 or t >= 540 else "S26"
            yield detail(root, data, angles, device, t), 2
    for t in range(264, 414, 3):
        yield timing(root, tables, t), 2


def render(root, movie, data, tables):
    encode(movie, frames(root, data, tables))
