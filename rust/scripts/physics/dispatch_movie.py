"""Aligned device recordings with timings from separate uncaptured runs."""
from PIL import Image, ImageDraw

from dispatch_lab import MODES, STEPS
from hybrid_movie import shot
from mine_movie import NAMES
from mine_report import DEVICES
from nav_movie import encode
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from wet_deck_report import discharge

ARMS = (("CPU   /   1 thread", TEAL), ("CPU   /   2 threads", WHITE), ("GPU   /   readback", GOLD))


def header(title, caption):
    image = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(image)
    label(draw, (32, 36), "R I V E N F J O R D     /     CPU AND GPU     /     4.5", 23, TEAL, True)
    label(draw, (30, 94), title, 46, WHITE, True)
    label(draw, (1888, 92), caption, 27, GREY, anchor="rm")
    return image, draw


def mosaic(root, tick, title):
    image, draw = header(title, "Three devices    /    Half speed")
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


def detail(root, tick, title, device, films, stats):
    image, draw = header(title, f"{NAMES[device]}    /    {tick/60:.2f} s    /    Half speed")
    top = max(stats[device][m][0] for m in MODES)
    for j, (name, tint) in enumerate(ARMS):
        x = 24+628*j
        data = films[device][MODES[j]]["live"]
        r = data[tick][0]
        label(draw, (x, 178), name, 32, tint, True)
        image.paste(shot(root, device, MODES[j], tick, (612, 344)), (x, 219))
        flow = discharge(data, max(1, tick-28), tick+1)
        label(draw, (x, 615), f"{r[6]+r[7]:,} grains    /    {flow:.2f} m³/s", 28, WHITE, True)
        elapsed, tail = stats[device][MODES[j]]
        label(draw, (x, 709), "540 solver ticks", 26, GREY)
        label(draw, (x+595, 709), f"{elapsed/1000:,.2f} ms", 29, tint, True, "rm")
        draw.rounded_rectangle((x, 762, x+595, 783), 8, "#233f48")
        draw.rounded_rectangle((x, 762, x+round(595*elapsed/top), 783), 7, tint)
        label(draw, (x, 869), "Live frame p95", 26, GREY)
        label(draw, (x+595, 869), f"{tail/1000:.2f} ms", 29, WHITE, True, "rm")
    label(draw, (960, 1000), "Replay includes transfers and waits    /    Live frame intervals measured without capture",
          26, GREY, anchor="mm")
    return image


def results(root, stats):
    image, draw = header("Time to replay 540 ticks", "Median of 12 runs    /    Lower is better")
    for i, device in enumerate(DEVICES):
        x = 24+628*i
        label(draw, (x, 165), NAMES[device], 30, WHITE, True)
        image.paste(shot(root, device, "gpu", 285, (612, 344)), (x, 201))
        for j, (name, tint) in enumerate(ARMS):
            y = 630+98*j
            label(draw, (x, y), name, 27, tint)
            label(draw, (x+593, y), f"{stats[device][MODES[j]][0]/1000:,.2f} ms", 31, tint, True, "rm")
    label(draw, (960, 979), "One deck    /    960 synchronous GPU jobs    /    Exact same-device simulation checks",
          27, GREY, anchor="mm")
    return image


def frames(root, films, stats):
    for tick in range(0, STEPS, 3):
        if tick < 72:
            yield mosaic(root, tick, "One load, three schedules"), 2
        elif tick < 171:
            title = "Wet pine under load" if tick < 122 else "Six beams split into twelve pieces"
            yield detail(root, tick, title, "Mac", films, stats), 2
        elif tick < 222:
            yield mosaic(root, tick, "Sediment slows the flow"), 2
        elif tick < 360:
            yield detail(root, tick, "The current shifts the deposit", "A16", films, stats), 2
        elif tick < 492:
            title = "Downstream transport" if tick < 420 else "Opening the side channel"
            yield detail(root, tick, title, "S26", films, stats), 2
        else:
            yield mosaic(root, tick, "Flow recovers across all three paths"), 2
    yield results(root, stats), 120


def render(root, movie, films, stats):
    movie.parent.mkdir(parents=True, exist_ok=True)
    encode(movie, frames(root, films, stats))
