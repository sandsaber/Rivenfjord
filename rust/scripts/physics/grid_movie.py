"""Show the solver's actual 2x2 assignments beside the corresponding views."""
import base64

from PIL import Image, ImageDraw

from grid_lab import MODES, STEPS, WIDTH, decode
from hybrid_movie import header, shot
from mine_movie import NAMES
from mine_report import DEVICES, stats
from nav_movie import encode
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

FINE = "#45bcdb"
DRY = "#2c4650"
SILL = "#f98372"
TITLES = ("Uniform grid", "Adaptive grid")


def panel(image, draw, x, data, tick):
    water, detail = decode(data["rows"][tick//6])
    walls = base64.b64decode(data["walls"])
    total = walls.count(0)
    blocks = detail.count(2)//4
    # Rotate the plan so that the lake is on the left. Use the actual flags
    # from the last 10 Hz sample, including the dry part of the tunnel.
    for i, ml in enumerate(water):
        if walls[i]:
            continue
        z, column = divmod(i, WIDTH)
        coarse = detail[i] == 2
        if coarse and (z%2 or column%2):
            continue
        size = 18 if coarse else 8
        px, py = x+10*z, 729+10*column
        color = GOLD if coarse else (FINE if ml else DRY)
        if i in data["blocked"]:
            color = SILL
        draw.rectangle((px, py, px+size, py+size), color)
    # Inlet footprints are pinned while the water arrives. Outline the
    # actual mask, including its short lifetime after the gate closes.
    pinned = [i for i, v in enumerate(detail) if v == 1]
    if pinned:
        columns = [i%WIDTH for i in pinned]
        x0, x1 = x+10*(min(pinned)//WIDTH), x+10*(max(pinned)//WIDTH+1)
        y0, y1 = 729+10*min(columns), 729+10*(max(columns)+1)
        draw.rectangle((x0, y0, x1, y1), outline=WHITE, width=3)
    left = x+516
    label(draw, (left, 763), f"{total - 3*blocks} control volumes", 32, WHITE, True)
    for j, (name, value, color) in enumerate((
        ("0.5 m wet cells", sum(ml>0 and d!=2 for ml, d in zip(water, detail)), FINE),
        ("1 m cells", blocks, GOLD),
        ("Sill", "", SILL),
        ("Pinned at inlet", len(pinned), WHITE) if pinned else ("Dry cells", "", DRY)
    )):
        y = 832+j*51
        draw.rectangle((left, y-10, left+20, y+10), color)
        label(draw, (left+38, y), name, 25, GREY)
        label(draw, (x+905, y), str(value), 26, WHITE, True, "rm")


def detail_frame(root, films, device, tick, title):
    image = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(image)
    header(draw, title, f"{NAMES[device]}    /    {tick/60:.2f} s")
    for j, mode in enumerate(MODES):
        x = 30+j*940
        label(draw, (x, 151), TITLES[j], 32, (TEAL, GOLD)[j], True)
        label(draw, (x+912, 151), "0.5 m" if not j else "0.5 m + 1 m", 26, GREY, anchor="rm")
        image.paste(shot(root, device, mode, tick, (920, 518)), (x, 186))
        panel(image, draw, x, films[device][mode], tick)
    return image


def overview(root, films, timings, tick, end):
    image = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(image)
    header(draw, "Grid step cost" if end else "Calm water before the breach",
           "Separate timing runs" if end else f"All three devices    /    {tick/60:.2f} s")
    for i, device in enumerate(DEVICES):
        x = 26+628*i
        label(draw, (x, 149), NAMES[device], 30, WHITE, True)
        for j, mode in enumerate(MODES):
            y = 183+j*409
            data = films[device][mode]
            image.paste(shot(root, device, mode, tick, (612, 344)), (x, y))
            label(draw, (x, y+373), TITLES[j], 25, (TEAL,GOLD)[j], True)
            if end:
                run = timings[device][mode]
                note = f"{stats(run['grid_us'])['median_ms']*1000:.0f} µs   /   {stats(run['times'])['fps']:.1f} fps"
            else:
                blocks = decode(data["rows"][tick//6])[1].count(2)//4
                note = f"{base64.b64decode(data['walls']).count(0)-3*blocks} control volumes"
            label(draw, (x+610, y+373), note, 24, WHITE, anchor="rm")
    foot = ("Median grid step including binding    /    1,800 frames per run    /    No recording"
            if end else "Each calm block replaces four fine cells with one shared water level")
    label(draw, (960, 1031), foot, 25, GREY, anchor="mm")
    return image


def frames(root, films, timings):
    for tick in range(0, STEPS, 3):
        if tick < 420:
            device, title = "S26", "Three spillways feed a dry channel"
        elif tick < 780:
            device, title = "A16", "Flow past the stone sill"
        elif tick < 1032:
            device, title = "Mac", "Quiet patches merge"
        elif tick < 1134:
            yield overview(root, films, timings, tick, False), 1
            continue
        elif tick < 1428:
            device, title = "S26", "Opening the lake wall"
        else:
            device, title = "A16", "Fine cells return with the wave"
        yield detail_frame(root, films, device, tick, title), 1
    for tick in range(1500, 1740, 3):
        yield overview(root, films, timings, tick, True), 1


def render(root, movie, films, timings):
    encode(movie, frames(root, films, timings))
