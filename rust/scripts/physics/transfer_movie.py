"""Playback at half simulation speed with the update range for each frame."""
from PIL import Image, ImageDraw

from hybrid_movie import header, shot
from mine_movie import NAMES
from mine_report import DEVICES, stats
from nav_movie import encode
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from transfer_lab import MODES, STEPS

TITLES = ("Full buffer", "Active range")
COLORS = (GOLD, TEAL)


def detail(root, films, device, tick, title):
    image = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(image)
    header(draw, title, f"{NAMES[device]}     /     {tick/60:.2f} s     /     Half speed")
    data = films[device]["active"]
    count = data["rows"][tick][0]
    capacity = data["capacity"]
    for i, mode in enumerate(MODES):
        x = 30+940*i
        color = COLORS[i]
        label(draw, (x, 154), TITLES[i], 32, color, True)
        label(draw, (x+920, 154), f"{count:,} particles", 26, GREY, anchor="rm")
        image.paste(shot(root, device, mode, tick, (920, 518)), (x, 190))
        records = count if i else capacity
        label(draw, (x, 776), "Instance data this step", 26, GREY)
        label(draw, (x+915, 776), f"{records/16:.2f} KiB", 32, WHITE, True, "rm")
        draw.rectangle((x, 826, x+916, 858), "#23404b")
        if records:
            draw.rectangle((x, 826, x+round(916*records/capacity), 858), color)
        for k in range(1, 16):
            mark = x+round(916*k/16)
            draw.line((mark, 826, mark, 858), BACKGROUND, width=3)
    note = f"{1-count/capacity:.1%} fewer bytes in the particle update" if count else "Empty range    /    No particle upload"
    label(draw, (960, 942), note, 37, TEAL, True, "mm")
    label(draw, (960, 1017), "Identical water states    /    64 bytes per instance    /    Surface textures excluded",
          25, GREY, anchor="mm")
    return image


def overview(root, films, timings, tick, end):
    image = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(image)
    header(draw, "Particle updates over 12 seconds" if end else "Opening all three spillways",
           "Separate runs without recording" if end else f"Half speed     /     {(tick-336)/60:.2f} s since opening")
    for i, device in enumerate(DEVICES):
        x = 26+628*i
        label(draw, (x, 149), NAMES[device], 30, WHITE, True)
        for j, mode in enumerate(MODES):
            y = 183+j*409
            data = films[device][mode]
            image.paste(shot(root, device, mode, tick, (612, 344)), (x, y))
            label(draw, (x, y+373), TITLES[j], 25, COLORS[j], True)
            if end:
                result = timings[device][mode]
                note = f"{result['bytes']/1048576:.1f} MiB   /   {stats(result['times'])['fps']:.1f} fps"
            else:
                records = data["rows"][tick][0] if j else data["capacity"]
                note = f"{records/16:.2f} KiB per step"
            label(draw, (x+610, y+373), note, 24, WHITE, anchor="rm")
    foot = ("720 simulation steps    /    Requested buffer writes    /    Same particle count in both modes"
            if end else "One lake    /    Three outlets    /    1,024 slots on A16 and 2,048 on Mac and S26 Ultra")
    label(draw, (960, 1031), foot, 25, GREY, anchor="mm")
    return image


def frames(root, films, timings):
    for tick in range(0, STEPS, 3):
        if 336 <= tick < 450:
            yield overview(root, films, timings, tick, False), 2
            continue
        if tick < 225:
            device, title = "Mac", "One spillway"
        elif tick < 336:
            device, title = "A16", "Closing the gate"
        elif tick < 531:
            device, title = "S26", "Three streams share one buffer"
        elif tick < 610:
            device, title = "A16", "Three streams on the low profile"
        else:
            device, title = "Mac", "Last drops and an empty buffer"
        yield detail(root, films, device, tick, title), 2
    for tick in range(468, 588, 3):
        yield overview(root, films, timings, tick, True), 2


def render(root, movie, films, timings):
    encode(movie, frames(root, films, timings))
