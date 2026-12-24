"""Paired viewport captures and measured work, aligned by simulation tick."""
from PIL import Image, ImageDraw

from hybrid_movie import header, shot
from journal_movie import PHASES
from mine_movie import NAMES
from mine_report import DEVICES
from nav_movie import encode
from patch_lab import MODES, STEPS
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

STAGES = PHASES + (
    (600, "The wall loses its footing", "22 base cells removed", "Support check with gravity off"),
    (693, "One foot reconnects the span", "One cell restored", "One isolated cell remains"),
)


def detail(root, data, device, tick):
    canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(canvas)
    phase = max(i for i, row in enumerate(STAGES) if row[0] <= tick)
    _, title, change, status = STAGES[phase]
    header(draw, title, f"{NAMES[device]}    /    Half speed")
    for j, mode in enumerate(MODES):
        x = 30+940*j
        tint = (GOLD, TEAL)[j]
        label(draw, (x, 151), ("Independent", "Shared journal")[j], 32, tint, True)
        canvas.paste(shot(root, device, mode, tick, (920, 518)), (x, 186))
        if phase < 8:
            _, counts, builds = data[mode]["support"][phase]
        else:
            counts = data[mode]["footing"][phase-8][0]
        label(draw, (x, 758), f"{counts[0]} anchored    /    {counts[1]} unsupported", 31, WHITE, True)
        if phase < 8:
            for index, name in enumerate(("Mesh", "Collider", "Support")):
                col = x+index*310
                label(draw, (col, 826), f"{name}   {builds[index]}", 26, GREY)
                for k in range(builds[index]):
                    draw.rounded_rectangle((col+40*k, 865, col+40*k+32, 881), 4, tint)
        else:
            label(draw, (x, 848), f"Detached islands    {counts[2]}", 29, tint, True)
    label(draw, (30, 953), change, 30, WHITE, True)
    label(draw, (1885, 953), status, 30, TEAL, True, "rm")
    for j in range(len(STAGES)):
        x = 30+j*187
        draw.rectangle((x, 1026, x+174, 1035), TEAL if j <= phase else "#23434a")
    return canvas


def overview(root, stats, tick, timing):
    canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(canvas)
    header(draw, "Five edits through final draw" if timing else "The cart clears the opening",
           "12 matched groups per device" if timing else "Jolt sweep    /    Half speed")
    for i, device in enumerate(DEVICES):
        x = 24+628*i
        label(draw, (x, 148), NAMES[device], 30, WHITE, True)
        for j, mode in enumerate(MODES):
            y = 181+j*406
            canvas.paste(shot(root, device, mode, tick, (612, 344)), (x, y))
            label(draw, (x, y+373), ("Independent", "Shared")[j], 25, (GOLD, TEAL)[j], True)
            arm = ("A", "C")[j]
            value = (f"{stats[device][arm+'_total_us']/1000:.2f} ms elapsed" if timing
                     else f"{stats[device][arm+'_cart_us']/1000:.2f} ms to clear")
            label(draw, (x+610, y+373), value, 24, WHITE, anchor="rm")
    note = ("Median elapsed time    /    Measurements exclude video capture" if timing
            else "Second stroke to the first successful sweep    /    Separate timing runs")
    label(draw, (960, 1031), note, 25, GREY, anchor="mm")
    return canvas


def frames(root, films, stats):
    for tick in range(0, STEPS, 3):
        if 342 <= tick < 459:
            yield overview(root, stats, tick, False), 2
        else:
            device = DEVICES[0 if tick < 144 else 1 if tick < 342 or tick >= 600 else 2]
            yield detail(root, films[device], device, tick), 2
    for tick in range(306, 456, 3):
        yield overview(root, stats, tick, True), 2


def render(root, movie, films, stats):
    encode(movie, frames(root, films, stats))
