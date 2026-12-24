"""Local Jolt captures, aligned by simulation tick. No timing during capture."""
from PIL import Image, ImageDraw

from hybrid_movie import shot
from hybrid_room_lab import MODES, STEPS, TICKS
from mine_movie import NAMES
from mine_report import DEVICES
from nav_movie import encode
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

ARMS = (("Authored joints", GOLD), ("Full voxel grid", WHITE), ("Hybrid", TEAL))
TITLES = ("Four load-bearing walls", "East wall released", "Back wall released", "One wall left",
          "A cut through the stone", "Opening a doorway", "Repairing the sill", "Opening it again",
          "Trimming the bearing", "Last joint released", "Another hit in flight")


def header(title, caption):
    image = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(image)
    label(draw, (30, 34), "R I V E N F J O R D     /     HARBOUR LOFT     /     4.3a", 23, TEAL, True)
    label(draw, (30, 94), title, 46, WHITE, True)
    label(draw, (1888, 92), caption, 27, GREY, anchor="rm")
    return image, draw


def mosaic(root, tick, title):
    image, draw = header(title, "Three Jolt replays    /    Half speed")
    for j, (name, tint) in enumerate(ARMS):
        x = 225+562*j
        label(draw, (x+276, 161), name, 29, tint, True, "mm")
        for i, device in enumerate(DEVICES):
            y = 193+291*i
            if j == 0:
                label(draw, (30, y+118), ("Mac", "Galaxy A16", "Galaxy S26")[i], 26, WHITE, True)
                label(draw, (30, y+157), ("M5 Pro", "Android", "Ultra")[i], 24, GREY)
            image.paste(shot(root, device, MODES[j], tick, (506, 285)), (x+23, y))
    return image


def detail(root, tick, step, device, films):
    title = "The cart tests the opening" if 159 <= tick < 210 else TITLES[step+1]
    image, draw = header(title, NAMES[device]+"    /    Half speed")
    for j, (name, tint) in enumerate(ARMS):
        x = 24+628*j
        data = films[device][MODES[j]]
        state = data["frames"][step][1][2]
        label(draw, (x, 180), name, 32, tint, True)
        image.paste(shot(root, device, MODES[j], tick, (612, 344)), (x, 224))
        outcome = ("Unsupported cut" if state[0] else
                   "Door open" if step in (4, 6, 7) else "Door blocked")
        label(draw, (x, 621), outcome, 32, tint, True)
        label(draw, (x, 705), f"{state[2]:,} solid cells", 28, WHITE)
        label(draw, (x, 765), f"{state[5]:,} cells materialised", 28, WHITE)
        draw.rounded_rectangle((x, 823, x+598, 841), 8, "#233f48")
        if state[5]:
            draw.rounded_rectangle((x, 823, x+round(598*state[5]/20448), 841), 8, tint)
        label(draw, (x, 903), f"{state[7]} contact cells at the deck", 25, GREY)
    label(draw, (960, 1020), "All modes share the same starting room and receive the same commands", 27, GREY,
          anchor="mm")
    return image


def results(root, stats):
    image, draw = header("Ten edits including collision updates", "Median of 18 runs    /    Capture excluded")
    for i, device in enumerate(DEVICES):
        x = 24+628*i
        label(draw, (x, 170), NAMES[device], 30, WHITE, True)
        image.paste(shot(root, device, "hybrid", 177, (612, 344)), (x, 207))
        row = stats[device]["install"]
        for j in (1, 2):
            name, tint = ARMS[j]
            label(draw, (x, 615+78*(j-1)), name, 27, tint, True)
            label(draw, (x+594, 615+78*(j-1)), f"{row[j]/1000:.2f} ms", 30, tint, True, "rm")
        label(draw, (x, 814), f"{row[3]:.1f}% paired saving", 33, TEAL, True)
        label(draw, (x, 882), f"{row[4]} of 18 pairs faster", 26, GREY)
    label(draw, (960, 1017), "CPU time through installation    /    Authored joints cannot reproduce the opening",
          26, GREY, anchor="mm")
    return image


def frames(root, films, stats):
    for tick in range(0, STEPS, 3):
        step = sum(t <= tick for t in TICKS)-1
        if tick < 114 or tick >= 300:
            yield mosaic(root, tick, TITLES[step+1]), 2
        else:
            device = DEVICES[0 if tick < 159 else 1 if tick < 216 else 2]
            yield detail(root, tick, step, device, films), 2
    yield results(root, stats), 115


def render(root, movie, films, stats):
    movie.parent.mkdir(parents=True, exist_ok=True)
    encode(movie, frames(root, films, stats))
