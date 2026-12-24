"""Synchronized mine breach takes, with in-scene volumes measured at the cross section."""
from PIL import Image, ImageDraw

from flood_lab import MODES, STEPS
from mine_movie import NAMES
from mine_report import DEVICES
from nav_movie import encode
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from rockfall_report import require

COLORS = (TEAL, GOLD)
TITLES = ("Clear tunnel", "Cave-in")


def shot(root, device, mode, tick, size):
    with Image.open(root/device/mode/f"{tick//3:04d}.jpg") as frame:
        require(frame.size == (1280, 720), "wrong capture resolution")
        return frame.resize(size, Image.Resampling.LANCZOS)


def sample(trace, tick):
    return trace["rows"][-1 if tick >= STEPS-3 else tick//15]


def heading(draw, title, caption):
    label(draw, (32, 32), "R I V E N F J O R D      /      DRAINAGE LEVEL     03", 22, TEAL, True)
    label(draw, (30, 82), title, 46, WHITE, True)
    label(draw, (1886, 82), caption, 27, GREY, anchor="rm")


def closeup(root, films, tick):
    image = shot(root, "Mac", "rubble", tick, (1920, 1080))
    draw = ImageDraw.Draw(image)
    draw.rectangle((0, 0, 1920, 81), BACKGROUND)
    label(draw, (34, 41), "R I V E N F J O R D     /     BENEATH THE LAKE", 26, TEAL, True)
    label(draw, (1884, 41), NAMES["Mac"], 28, WHITE, True, "rm")
    trace = films["Mac", "rubble"]
    events = [event for event in trace["events"] if event[0] <= tick]
    count = len(events)
    if tick < 78:
        title = "The reservoir"
        caption = "4.22 m above the lower tracks"
    elif tick < 288:
        title = "Break the supports" if count < 4 else "The roof falls"
        caption = f"{2-count//2} props left" if count < 4 else "18 rocks released"
    else:
        holes = events[-1][3]
        title = "Strike the lake wall" if count == 4 else ("Blind cut    /    Still dry" if not holes else "Through-cut    /    Water enters")
        caption = f'Opening   {holes*.04:.2f} m²     /     {sample(trace, tick)[1]/1e6:.1f} m³ released'
    draw.rectangle((0, 982, 1920, 1080), BACKGROUND)
    label(draw, (34, 1031), title, 35, WHITE, True)
    label(draw, (1884, 1031), caption, 30, GOLD, True, "rm")
    return image


def comparison(root, films, tick):
    image = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(image)
    if tick < 876:
        device, title = "A16", "Water reaches the junction"
    elif tick < 1128:
        device, title = "S26", "Backwater at the cave-in"
    elif tick < 1302:
        device, title = "Mac", "The bypass fills"
    else:
        device, title = "A16", "Beyond the fallen roof"
    heading(draw, title, f"{NAMES[device]}     /     {(tick-373)/60:.1f} s since breach")
    for j, mode in enumerate(MODES):
        x = 32+j*936
        trace = films[device, mode]
        _, lost, pores, over, free, bypass, behind, _, near, far = sample(trace, tick)
        label(draw, (x, 154), TITLES[j], 34, COLORS[j], True)
        label(draw, (x+902, 154), f"Lake loss   {lost/1e6:.1f} m³", 25, GREY, anchor="rm")
        image.paste(shot(root, device, mode, tick, (920, 518)), (x, 190))
        for k, (name, value) in enumerate([("Main line", pores+over+free), ("Bypass", bypass)]):
            y = 768+k*63
            label(draw, (x, y), name, 25, WHITE, True)
            draw.rectangle((x+159, y-7, x+718, y+7), "#22434e")
            if value > 0:
                draw.rectangle((x+159, y-7, x+159+int(559*min(1, value/65e6)), y+7), COLORS[j])
            label(draw, (x+897, y), f"{value/1e6:.2f} m³", 26, COLORS[j], True, "rm")
        label(draw, (x, 921), f"Upstream   {near:.2f} m      /      Downstream   {far:.2f} m", 28, WHITE, True)
    label(draw, (960, 1024), "Net volume past the 12.5 m mark on each route. Depth gauges at 10 m and 21 m.",
          25, GREY, anchor="mm")
    return image


def overview(root, rows, tick):
    image = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(image)
    heading(draw, "Time to reach 5 cm of water", "21 m from the wall    /    Timings from separate runs")
    for i, device in enumerate(DEVICES):
        x = 26+628*i
        label(draw, (x, 148), NAMES[device], 30, WHITE, True)
        for j, mode in enumerate(MODES):
            y = 183+j*409
            image.paste(shot(root, device, mode, tick, (612, 344)), (x, y))
            label(draw, (x, y+373), TITLES[j], 25, COLORS[j], True)
            row = rows[device, mode]
            label(draw, (x+610, y+373), f'{row["arrival_s"]:.2f} s    /    {row["fps"]:.1f} fps',
                  25, WHITE, anchor="rm")
    label(draw, (960, 1034), "Matched camera at 20 fps    /    60 Hz simulation    /    A16 at 75% scale, Mac and S26 Ultra at 100%",
          24, GREY, anchor="mm")
    return image


def frames(root, rows, films):
    for tick in range(0, STEPS, 3):
        if tick < 624:
            image = closeup(root, films, tick)
        else:
            image = comparison(root, films, tick)
        yield image, 1
    for tick in range(1302, STEPS, 3):
        yield overview(root, rows, tick), 1
    yield overview(root, rows, STEPS-3), 38


def render(root, movie, rows, films):
    encode(movie, frames(root, rows, films))
