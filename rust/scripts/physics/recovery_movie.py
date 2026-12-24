"""Aligned mine captures with an explicit edit at the process boundary."""
from PIL import Image, ImageDraw

from hybrid_movie import shot
from mine_movie import NAMES
from mine_report import DEVICES
from nav_movie import encode
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label


def canvas(title, caption):
    image = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(image)
    label(draw, (32, 32), "R I V E N F J O R D     /     MINE RECOVERY     /     4.6", 22, TEAL, True)
    label(draw, (30, 86), title, 44, WHITE, True)
    label(draw, (1888, 87), caption, 26, GREY, anchor="rm")
    return image, draw


def board(root, t, summary, cover):
    fault = 133 <= t <= 180
    title = ("Wet pine under load" if t < 122 else "Six beams split" if t <= 132 else
             "One missing velocity" if fault else "Sediment slows the flow" if t < 241 else
             "Late observer joins" if t < 310 else "Water carries grains downstream" if t < 420 else
             "The bypass opens")
    image, d = canvas(title, f"Tick {t}   /   540       Half speed")
    columns = ["Uninterrupted", "Before stop" if t <= 132 else "Restored",
               "Fault injected" if fault else "Observer replay" if t >= 241 else "Checkpoint"]
    for i, name in enumerate(columns):
        label(d, (487+i*558, 153), name, 29, (WHITE, TEAL, GOLD)[i], True, "mm")
    for i, device in enumerate(DEVICES):
        y = 186+i*292
        label(d, (22, y+118), ("Mac", "Galaxy A16", "Galaxy S26")[i], 26, WHITE, True)
        label(d, (22, y+155), ("M5 Pro", "Android", "Ultra")[i], 23, GREY)
        if t >= 400:
            grains, clear = cover[device, t]
            label(d, (22, y+210), f"{clear}/8 clear rows", 22, TEAL, True)
            label(d, (22, y+244), f"{grains} grains", 21, GREY)
        cases = [("continuous", 1), ("interrupt", 1) if t <= 132 else ("resume", 133)]
        if t >= 241:
            cases.append(("viewer", 241))
        elif fault:
            cases.append(("lost_velocity", 133))
        else:
            label(d, (1360, y+102), "Stop at tick 132" if t <= 132 else "408 ticks matched", 33, TEAL, True)
            label(d, (1360, y+155), "12 moving pieces" if t <= 132 else
                  f"{summary[i][3]/1000:.2f} ms to restore", 28, WHITE)
            label(d, (1360, y+199), "SIGKILL" if i == 0 else "Android force-stop", 24, GREY)
        for j, (mode, first) in enumerate(cases):
            frame = shot(root, device, mode, t-first, (508, 286), (640, 360) if fault else None)
            image.paste(frame, (233+j*558, y))
    return image


def pause(root, summary):
    image, d = canvas("The process stops in midair", "Tick 132    /    Edited pause")
    for i, device in enumerate(DEVICES):
        x = 25+628*i
        label(d, (x, 205), NAMES[device], 33, WHITE, True)
        image.paste(shot(root, device, "interrupt", 129, (612, 344)), (x, 250))
        label(d, (x, 660), "SIGKILL" if i == 0 else "Android force-stop", 29, GOLD, True)
        label(d, (x, 725), f"{summary[i][7]:,} bytes on disk", 28, WHITE)
    label(d, (960, 873), "A fresh process loads the field and replays six inputs.", 36, TEAL, True, "mm")
    label(d, (960, 940), "The third column will show the effect of zeroing one piece’s velocity.", 28, GREY, anchor="mm")
    return image


def results(root, summary):
    image, d = canvas("408 of 408 ticks matched on each device", "One uncaptured timing per device")
    for i, device in enumerate(DEVICES):
        x = 25+628*i
        label(d, (x, 188), NAMES[device], 32, WHITE, True)
        image.paste(shot(root, device, "viewer", 210, (612, 344)), (x, 232))
        row = summary[i]
        for j, (name, value) in enumerate([("Restore incl. replay", f"{row[3]/1000:.2f} ms"),
                                           ("Observer states", "300 / 300"), ("Fewer payload bytes", f"{row[-1]:.2f}%")]):
            label(d, (x, 645+j*84), name, 27, GREY)
            label(d, (x+599, 645+j*84), value, 30, TEAL, True, "rm")
    label(d, (960, 958), "Restore excludes app launch. Observer patches are compared with full views.",
          28, WHITE, anchor="mm")
    return image


def frames(root, summary, cover):
    for t in range(1, 541, 3):
        if t == 133:
            yield pause(root, summary), 60
        yield board(root, t, summary, cover), 2
    yield results(root, summary), 100


def render(root, movie, summary, subscriber):
    cover = {(r[0], r[1]): r[-2:] for r in subscriber}
    movie.parent.mkdir(parents=True, exist_ok=True)
    encode(movie, frames(root, summary, cover))
