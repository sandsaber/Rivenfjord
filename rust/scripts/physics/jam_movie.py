"""Compare the same Jolt timbers against reinforced and standard pins."""
from PIL import Image, ImageDraw

from jam_lab import STEPS
from mine_movie import NAMES
from mine_report import DEVICES
from nav_movie import encode
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from rockfall_report import require

MODES = ("braced", "break")
COLORS = (TEAL, GOLD)
NAMES_RACK = ("Reinforced", "Standard")


def shot(root, device, mode, tick, size):
    with Image.open(root/device/mode/f"{tick//3:04d}.jpg") as frame:
        require(frame.size == (1280, 720), "wrong capture resolution")
        return frame.resize(size, Image.Resampling.LANCZOS)


def state(trace, tick):
    row = trace["rows"][tick//6]
    failure = trace["failure"]
    if failure >= 0 and tick >= failure+66:
        return row, f'Released at {trace["failure_n"]/1000:.2f} kN'
    return row, f'{row[7]/1000:.1f} kN'


def intro(root, films, tick):
    image = shot(root, "A16", "break", tick, (1920, 1080))
    draw = ImageDraw.Draw(image)
    draw.rectangle((0, 0, 1920, 76), BACKGROUND)
    label(draw, (35, 38), "R I V E N F J O R D     /     THE TIMBER JAM", 26, TEAL, True)
    label(draw, (1880, 38), NAMES["A16"], 28, WHITE, True, "rm")
    row, _ = state(films["A16", "break"], tick)
    title = "Breach the lake wall" if tick < 270 else "The current lifts the timbers"
    draw.rectangle((0, 987, 1920, 1080), BACKGROUND)
    label(draw, (35, 1033), title, 36, WHITE, True)
    label(draw, (1880, 1033), f'{(2110000000-row[12])/1e6:.1f} m³ released', 30, GOLD, True, "rm")
    return image


def detail(root, films, tick):
    image = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(image)
    label(draw, (32, 34), "R I V E N F J O R D     /     GALAXY A16", 23, TEAL, True)
    label(draw, (29, 86), "Same flood, different pins", 48, WHITE, True)
    label(draw, (1886, 79), f"{(tick-66)/60:.1f} s since breach", 29, GREY, anchor="rm")
    for j, mode in enumerate(MODES):
        x = 30+j*940
        trace = films["A16", mode]
        row, status = state(trace, tick)
        label(draw, (x, 155), NAMES_RACK[j], 34, COLORS[j], True)
        label(draw, (x+902, 155), f'Pin limit   {trace["limit"]/1000:.1f} kN', 26, GREY, anchor="rm")
        image.paste(shot(root, "A16", mode, tick, (920, 518)), (x, 192))
        label(draw, (x, 754), "Load", 28, WHITE, True)
        label(draw, (x+909, 754), status, 30, COLORS[j], True, "rm")
        draw.rectangle((x, 792, x+916, 805), "#24444c")
        if row[7] > 0:
            draw.rectangle((x, 792, x+min(916, int(916*row[7]/22000)), 805), COLORS[j])
        for offset, text, value in [(0, "Level drop", f"{row[4]-row[5]:.2f} m"),
                                    (323, "Flow", f"{row[8]:.2f} m³/s"),
                                    (635, "Beyond rack", f"{row[9]/1e6:.1f} m³")]:
            label(draw, (x+offset, 854), text, 24, GREY)
            label(draw, (x+offset, 912), value, 38, WHITE, True)
    label(draw, (960, 1026), "Filtered water load on the pins    /    Net flow across the rack    /    100 ms samples",
          25, GREY, anchor="mm")
    return image


def replay(root, rows, films, tick, end=False):
    image = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(image)
    label(draw, (29, 57), "Water past the rack" if end else "Breakthrough", 46, WHITE, True)
    label(draw, (1885, 57), "Independent timing runs" if end else f"Half speed     /     {(tick-66)/60:.2f} s since breach",
          28, GREY, anchor="rm")
    for i, device in enumerate(DEVICES):
        x = 26+628*i
        label(draw, (x, 136), NAMES[device], 30, WHITE, True)
        for j, mode in enumerate(MODES):
            y = 172+j*410
            image.paste(shot(root, device, mode, tick, (612, 344)), (x, y))
            label(draw, (x, y+374), NAMES_RACK[j], 25, COLORS[j], True)
            _, text = state(films[device, mode], tick)
            if end:
                r = rows[device, mode]
                text = f'{r["net_m3"]:.1f} m³    /    {r["fps"]:.1f} fps'
            label(draw, (x+610, y+374), text, 24, WHITE, anchor="rm")
    caption = ("24 s replay    /    60 Hz simulation    /    A16 at 75% scale, Mac and S26 Ultra at 100%" if end else
               "Load on the pins    /    The timber locations and release times come from each recording")
    label(draw, (960, 1024), caption, 24, GREY, anchor="mm")
    return image


def frames(root, rows, films):
    for tick in range(0, 990, 3):
        yield (intro(root, films, tick) if tick < 360 else detail(root, films, tick)), 1
    for tick in range(468, 864, 3):
        yield replay(root, rows, films, tick), 2
    for tick in range(1140, STEPS, 3):
        yield replay(root, rows, films, tick, True), 1


def render(root, movie, rows, films):
    encode(movie, frames(root, rows, films))
