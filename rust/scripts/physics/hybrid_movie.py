"""Show the paired water takes. Live particle counts come from each recording."""
from PIL import Image, ImageDraw

from hybrid_lab import MODES, STEPS
from mine_movie import NAMES
from mine_report import DEVICES
from nav_movie import encode
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from rockfall_report import require

COLORS = (GOLD, TEAL)
TITLES = {"grid": "Grid", "hybrid": "Fixed parcels", "adaptive": "Adaptive parcels"}


def shot(root, device, mode, tick, size, focus=None):
    with Image.open(root/device/mode/f"{tick//3:04d}.jpg") as frame:
        require(frame.size == (1280, 720), "wrong capture resolution")
        box = None
        if focus:
            x, y = focus
            box = (x-432, y-243, x+432, y+243)
        return frame.resize(size, Image.Resampling.LANCZOS, box=box)


def header(draw, title, caption):
    label(draw, (30, 30), "R I V E N F J O R D     /     THE LOWER MINE", 22, TEAL, True)
    label(draw, (28, 83), title, 46, WHITE, True)
    label(draw, (1886, 79), caption, 27, GREY, anchor="rm")


def detail(root, tick, films, modes, device, title, focus=None):
    image = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(image)
    header(draw, title, NAMES[device] + ("     /     Close-up at half speed" if focus else ""))
    adaptive = "adaptive" in modes
    for j, mode in enumerate(modes):
        data = films[device, mode]
        row = data["rows"][tick//6]
        x = 30+j*940
        label(draw, (x, 155), TITLES[mode], 34, COLORS[j], True)
        note = f"{row[1]:,} in flight" if mode != "grid" else "Direct transfer"
        if adaptive:
            note = f"{tick/60:.2f} s" if tick < 720 else f"Gate +{(tick-720)/60:.2f} s"
        label(draw, (x+896, 155), note, 27, GREY, anchor="rm")
        image.paste(shot(root, device, mode, tick, (920, 518), focus), (x, 192))
        if adaptive:
            label(draw, (x, 784), "Active particles", 26, GREY)
            label(draw, (x+916, 784), f"{row[1]:,} / {data['budget']:,}", 29, COLORS[j], True, "rm")
            draw.rectangle((x, 827, x+916, 841), "#213c46")
            if row[1]:
                draw.rectangle((x, 827, x+round(916*row[1]/data["budget"]), 841), COLORS[j])
            label(draw, (x, 899), "Water in flight", 26, GREY)
            label(draw, (x+916, 899), f"{sum(row[4])/1000:,.2f} L", 28, WHITE, True, "rm")
    if adaptive:
        note = f"Adaptive totals     /     {row[10]:,} merges     /     {row[11]:,} impact splits"
        if tick < 720 and row[10] == 0:
            note = "No matching pairs in the broken jet"
        label(draw, (960, 1002), note, 29, TEAL, True, "mm")
        return image
    label(draw, (32, 777), "Water in flight", 28, WHITE, True)
    label(draw, (1885, 777), f"{sum(row[4])/1000:,.2f} L", 31, TEAL, True, "rm")
    for j, name in enumerate(("Wall breach", "Spillway", "Moving debris")):
        x = 32+j*628
        value = row[4][j]
        label(draw, (x, 857), name, 25, GREY)
        label(draw, (x+582, 857), f"{value/1000:,.2f} L", 27, WHITE, True, "rm")
        draw.rectangle((x, 894, x+582, 905), "#213c46")
        if value:
            draw.rectangle((x, 894, x+max(2, round(582*value/sum(row[4]))), 905), TEAL)
    label(draw, (960, 1000), "Share of airborne water by source    /    Each parcel returns its volume to the grid on landing",
          26, GREY, anchor="mm")
    return image


def overview(root, rows, films, modes, tick, end):
    image = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(image)
    header(draw, "Water update cost" if end else "From lip to landing",
           "Separate runs without recording" if end else f"Half speed     /     {(tick-720)/60:.2f} s since opening")
    for i, device in enumerate(DEVICES):
        x = 26+628*i
        label(draw, (x, 149), NAMES[device], 30, WHITE, True)
        for j, mode in enumerate(modes):
            y = 183+j*409
            image.paste(shot(root, device, mode, tick, (612, 344)), (x, y))
            label(draw, (x, y+373), TITLES[mode], 25, COLORS[j], True)
            if end:
                r = rows[device, mode]
                note = f'{r["median_water_us"]/1000:.2f} ms    /    {r["fps"]:.1f} fps'
            else:
                r = films[device, mode]["rows"][tick//6]
                if "adaptive" in modes:
                    note = f"{r[1]:,} in flight"
                else:
                    note = f"{r[4][1]/1000:,.1f} L in flight" if j else "Direct transfer"
            label(draw, (x+610, y+373), note, 24, WHITE, anchor="rm")
    foot = ("Median wet update    /    60 Hz simulation    /    75% render scale on A16, 100% on Mac and S26 Ultra"
            if end else "Only spillway parcels counted here    /    Same lake level, camera path and opening schedule at the start")
    if "adaptive" in modes and not end:
        foot = "Live particles from all sources    /    The gate opens at the same tick in both runs"
    label(draw, (960, 1031), foot, 24, GREY, anchor="mm")
    return image


def frames(root, rows, films, modes):
    if "adaptive" in modes:
        for tick in range(66, 246, 3):
            yield detail(root, tick, films, modes, "Mac", "Breach spray stays separate"), 1
        for tick in range(720, 852, 3):
            yield overview(root, rows, films, modes, tick, False), 2
        for device, start, stop, title in (
            ("Mac", 852, 930, "Merging in the falling stream"),
            ("A16", 930, 1020, "Room for spray on impact"),
            ("S26", 1020, 1110, "Heavy rebounds split in two"),
            ("A16", 1110, 1200, "Last drops after the gate closes"),
        ):
            for tick in range(start, stop, 3):
                yield detail(root, tick, films, modes, device, title, (640, 387)), 2
        for tick in range(825, 945, 3):
            yield overview(root, rows, films, modes, tick, True), 2
        return
    for tick in range(0, 720, 3):
        if tick < 258:
            yield detail(root, tick, films, modes, "Mac", "Breach the lake wall"), 1
        elif tick < 510:
            yield detail(root, tick, films, modes, "S26", "Spray around the sleepers"), 1
        else:
            yield detail(root, tick, films, modes, "A16", "The rack gives way"), 1
    for tick in range(720, 879, 3):
        yield overview(root, rows, films, modes, tick, False), 2
    for tick in range(879, STEPS, 3):
        yield detail(root, tick, films, modes, "S26", "Waterfall and rebound", (640, 387)), 2
    for tick in range(825, 945, 3):
        yield overview(root, rows, films, modes, tick, True), 2


def render(root, movie, rows, films, adaptive=False):
    encode(movie, frames(root, rows, films, MODES[1:] if adaptive else MODES[:2]))
