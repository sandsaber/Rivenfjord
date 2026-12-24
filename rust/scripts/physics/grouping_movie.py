"""Show both publication policies and separate CPU and post-draw results."""
from statistics import median

from PIL import Image, ImageDraw

from grouping_lab import ARMS, MODES, SCENES
from mine_movie import NAMES
from mine_report import DEVICES
from nav_movie import encode
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from rockfall_report import require

ROSE = "#ffad91"


def canvas(title, caption):
    image = Image.new("RGB", (1920, 1080), BACKGROUND)
    d = ImageDraw.Draw(image)
    label(d, (32, 38), "R I V E N F J O R D     /     SHARED UPDATES     /     4.7", 23, TEAL, True)
    label(d, (30, 101), title, 44, WHITE, True)
    label(d, (1888, 102), caption, 27, GREY, anchor="rm")
    return image, d


def caption(scene, step):
    cues = ([(1, "The keep"), (3, "Cutting the supports"), (5, "The tower drops"),
             (7, "Reload in midair"), (9, "Two cuts overlap"), (10, "The cellar floods"),
             (15, "The tower lands"), (19, "A second impact"), (22, "Rubble blocks the passage")],
            [(1, "The mine"), (3, "The drain closes"), (5, "The span breaks free"),
             (7, "Reload in midair"), (10, "A blind cut"), (11, "Water finds a bypass"),
             (15, "The span lands"), (19, "The wider opening"), (22, "Partial repair")])
    return [s for first, s in cues[scene] if step >= first][-1]


def board(root, tables, scene, i):
    tick = i//3+1
    image, d = canvas(caption(scene, tick), f"{SCENES[scene].upper()}    /    Step {tick:02d} of 24")
    row = tables["events"][scene*24+tick]
    for j, device in enumerate(DEVICES):
        x = 183+574*j
        label(d, (x+278, 177), NAMES[device], 30, WHITE, True, "mm")
        for k, mode in enumerate(MODES):
            pos = 213+k*331
            with Image.open(root/device/mode/f"{scene*72+i:04d}.jpg") as frame:
                require(frame.size == (1280, 720), "wrong capture resolution")
                image.paste(frame.resize((558, 314), Image.Resampling.LANCZOS), (x, pos))
            if j == 0:
                color = (TEAL, GOLD)[k]
                label(d, (24, pos+124), ("A", "C")[k], 40, color, True)
                label(d, (24, pos+173), ("Independent", "Shared")[k], 23, color, True)
                label(d, (24, pos+206), "tracking", 23, GREY)
    d.line((32, 909, 1888, 909), "#28525a", 2)
    for k, (name, value) in enumerate([("Moving cells", f"{row[4]:,}"), ("Water openings", str(row[7])),
                                       ("Downstream", f"{row[9]/1e6:.2f} m³"),
                                       ("4-cell passage", "Open" if row[6] else "Blocked")]):
        x = 36+k*475
        label(d, (x, 951), name, 25, GREY)
        label(d, (x, 1008), value, 35, WHITE, True)
    return image


def cpu_card(tables, scene):
    title = ("Castle", "Mine")[scene]
    image, d = canvas(title+"    /    CPU replay", "Median ms for 24 steps    /    Lower is better")
    keys = ("Full rebuild", "Geometry only", "Collision only", "Support only", "Water only",
            "All independent", "Plus collection", "Shared tracking")
    for j, device in enumerate(DEVICES):
        x = 536+462*j
        label(d, (x, 193), NAMES[device], 29, WHITE, True)
        values = [median(r[6] for r in tables["cpu"][1:]
                         if r[0] == device and r[1] == SCENES[scene] and r[5] == arm)/1000 for arm in ARMS]
        for k, cost in enumerate(values):
            y = 273+k*87
            color = TEAL if k == 5 else GOLD if k == 7 else GREY
            if j == 0:
                label(d, (34, y), ARMS[k], 30, color, True)
                label(d, (102, y), keys[k], 30, color, k in (5, 7))
            d.rounded_rectangle((x, y-10, x+290, y+10), 6, "#193541")
            d.rounded_rectangle((x, y-10, x+round(290*cost/max(values)), y+10), 6, color)
            label(d, (x+412, y), f"{cost:.2f}", 30, color, True, "rm")
    label(d, (960, 1004), "12 matched groups per device    /    Rendering excluded", 28, GREY, anchor="mm")
    return image


def results(tables):
    image, d = canvas("Does sharing save time?", "Complete replay through post-draw")
    for x, name in [(38, "Device"), (548, "Scene"), (914, "Paired savings"), (1325, "Wins"), (1642, "Decision")]:
        label(d, (x, 211), name, 27, GREY, True)
    for i, row in enumerate(tables["summary"][1:]):
        y = 302+i*94
        d.line((32, y-48, 1888, y-48), "#21424c", 1)
        label(d, (38, y), NAMES[row[0]], 32, WHITE, True)
        label(d, (548, y), row[1].title(), 32, WHITE)
        label(d, (914, y), f"{row[5]:+.2f}%", 33, TEAL if row[5] > 0 else ROSE, True)
        label(d, (1325, y), f"{row[8]} / 12", 32, WHITE)
        label(d, (1642, y), "Pass" if row[-1] else "Keep A", 32, GOLD, True)
    label(d, (960, 934), "Threshold    /    5% savings and 10 wins, with limits on frame p95 and opening time",
          28, WHITE, anchor="mm")
    label(d, (960, 1004), "432 matching frame pairs    /    Same-device comparisons", 26, GREY, anchor="mm")
    return image


def frames(root, tables):
    for scene in range(2):
        for i in range(72):
            yield board(root, tables, scene, i), 2
        yield cpu_card(tables, scene), 84
    yield results(tables), 108


def render(root, movie, tables):
    for device in DEVICES:
        for i in range(144):
            a, c = [(root/device/m/f"{i:04d}.jpg").read_bytes() for m in MODES]
            require(a == c, "captured images differ")
    movie.parent.mkdir(parents=True, exist_ok=True)
    encode(movie, frames(root, tables))
