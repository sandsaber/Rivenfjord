"""Paired captures from the mine, followed by independent timing results."""
from PIL import Image, ImageDraw

from hybrid_movie import header, shot
from mine_movie import NAMES
from mine_report import DEVICES
from nav_movie import encode
from packed_lab import MODES, STEPS
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

ARMS = (("Scalar greedy", GOLD), ("Packed face masks", TEAL))


def scene(root, tick, states):
    canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(canvas)
    step = max(i for i, row in enumerate(states) if row[0] <= tick)
    _, (stone, glass), clear = states[step]
    if 246 <= tick < 366:
        header(draw, "Through the arch", "Three devices    /    Half speed")
        for i, device in enumerate(DEVICES):
            x = 24+628*i
            label(draw, (x, 148), NAMES[device], 30, WHITE, True)
            for j, mode in enumerate(MODES):
                y = 181+j*406
                canvas.paste(shot(root, device, mode, tick, (612, 344)), (x, y))
                name, tint = ARMS[j]
                label(draw, (x, y+373), name, 25, tint, True)
        label(draw, (960, 1031), "Jolt clearance confirmed on all three devices", 27, GREY, anchor="mm")
        return canvas
    device = DEVICES[0 if tick < 117 else 1 if tick < 201 else 2]
    title = ("The sealed gate" if step == 0 else "A hidden checkerboard" if step == 1
             else "Restoring the wall" if step == 8 else "Cutting the arch")
    header(draw, title, f"{NAMES[device]}    /    Half speed")
    for j, mode in enumerate(MODES):
        x = 30+940*j
        name, tint = ARMS[j]
        label(draw, (x, 151), name, 32, tint, True)
        canvas.paste(shot(root, device, mode, tick, (920, 518)), (x, 186))
        label(draw, (x, 760), f"{stone} opaque quads    /    {glass} glass quads", 31, WHITE, True)
        label(draw, (x, 840), "Jolt sweep    /    "+("Clear" if clear else "Blocked"), 30, tint)
    label(draw, (30, 956), "Identical mesh arrays, materials and collision faces", 30, WHITE, True)
    label(draw, (1888, 956), f"State   {step+1} / 9", 28, GREY, anchor="rm")
    for i in range(len(states)):
        draw.rectangle((30+207*i, 1026, 224+207*i, 1035), TEAL if i <= step else "#23434a")
    return canvas


def timings(root, stats):
    canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(canvas)
    header(draw, "From mesh build to final draw", "12 paired samples    /    Median time")
    for i, device in enumerate(DEVICES):
        x = 24+628*i
        label(draw, (x, 155), NAMES[device], 32, WHITE, True)
        canvas.paste(shot(root, device, "packed", 285, (612, 344)), (x, 197))
        for j, (name, tint) in enumerate(ARMS):
            label(draw, (x+387+210*j, 608), ("Scalar", "Packed")[j], 28, tint, True, "rm")
        for k, (title, case, metric) in enumerate([("Arch build", "vault", "build"),
                                                ("7 edits + install", "route", "owner"),
                                                ("To final draw", "route", "elapsed")]):
            y = 696+98*k
            label(draw, (x, y), title, 26, GREY)
            for j, (_, tint) in enumerate(ARMS):
                ms = stats[device][case, metric][j]/1000
                label(draw, (x+387+j*210, y), f"{ms:.2f} ms", 27, tint, True, "rm")
    label(draw, (960, 1020), "Separate timing runs without capture    /    Final draw includes physics waits",
          26, WHITE, anchor="mm")
    return canvas


def frames(root, stats, states):
    for tick in range(0, STEPS, 3):
        yield scene(root, tick, states), 2
    yield timings(root, stats), 110


def render(root, movie, stats, states):
    movie.parent.mkdir(parents=True, exist_ok=True)
    encode(movie, frames(root, stats, states))
