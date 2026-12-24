"""One pass at game speed and a synchronized replay with the intact control."""
from PIL import Image, ImageDraw

from mine_movie import COLORS, NAMES
from nav_movie import encode
from ore_lab import TICKS
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from rockfall_report import require


def picture(root, device, tick, size):
    trial = "held" if device == "Control" else "ore"
    with Image.open(root/device/trial/f"{tick//3:04d}.jpg") as frame:
        require(frame.size == (1280, 720), "wrong capture resolution")
        return frame.resize(size, Image.Resampling.LANCZOS)


def frames(root, rows, events):
    for tick in range(0, TICKS, 3):
        device = "Mac" if tick < 360 else "A16" if tick < 570 else "S26"
        image = picture(root, device, tick, (1920, 1080))
        draw = ImageDraw.Draw(image)
        actions = [e for e in events if e[0] <= tick]
        count = len(actions)
        gold = actions[-1][3] if actions else 0
        heading = "Follow the gold seam"
        if count:
            heading = f"Strike {min(7, count)} of 7     /     {actions[-1][2]} cells mined"
        if 360 <= tick < 480:
            heading = "The roof holds after mining"
        if 480 <= tick < 612:
            heading = "One timber still carries the roof"
        if tick >= 612:
            heading = "Last support lost     /     18 rocks released"
        draw.rectangle((0, 0, 1920, 77), BACKGROUND)
        label(draw, (35, 38), "R I V E N F J O R D     /     GOLD MINE     07", 25, GOLD, True)
        label(draw, (1880, 38), NAMES[device], 30, COLORS[device], True, "rm")
        draw.rectangle((0, 983, 1920, 1080), BACKGROUND)
        label(draw, (35, 1031), heading, 34, WHITE, True)
        label(draw, (1300, 1031), f"GOLD    {gold:03}", 32, GOLD, True)
        supports = 2-int(tick >= 480)-int(tick >= 612)
        label(draw, (1880, 1031), f"PROPS    {supports} / 2", 32, TEAL if supports else "#ffaa83", True, "rm")
        if tick < 612:
            for radius, color in [(6, BACKGROUND), (4, WHITE)]:
                draw.ellipse((960-radius, 540-radius, 960+radius, 540+radius), color)
        draw.rectangle((0, 980, int(1920*(tick+3)/TICKS), 983), TEAL)
        yield image, 1
    # Hold the last instant before the decisive strike, then show all four takes.
    for tick in range(555, TICKS, 3):
        image = Image.new("RGB", (1920, 1080), BACKGROUND)
        draw = ImageDraw.Draw(image)
        for i, device in enumerate(("Control", "Mac", "A16", "S26")):
            x, y = 960*(i % 2), 540*(i // 2)
            image.paste(picture(root, device, tick, (956, 538)), (x+2, y+1))
            draw.rectangle((x, y, x+959, y+54), BACKGROUND)
            if device == "Control":
                label(draw, (x+18, y+27), "Mac M5 Pro    /    Props intact", 26, WHITE, True)
                label(draw, (x+940, y+27), "CONTROL", 23, GREY, True, "rm")
            else:
                label(draw, (x+18, y+27), NAMES[device], 26, COLORS[device], True)
                caption = "One prop left" if tick < 612 else "Roof released"
                if tick >= 765:
                    caption = f'{rows[device]["fps"]:.1f} fps    /    p95  {rows[device]["p95_ms"]:.1f} ms'
                label(draw, (x+940, y+27), caption, 24, WHITE, True, "rm")
        draw.rectangle((0, 1024, 1920, 1080), BACKGROUND)
        note = "HALF SPEED     /     Same mining strokes on all four views"
        if tick >= 765:
            note = "Uncaptured runs    /    Fixed 60 Hz simulation    /    100% scale on Mac and S26 Ultra, 75% on A16"
        label(draw, (960, 1052), note, 24, TEAL, True, "mm")
        yield image, 18 if tick == 609 else 2
    yield image, 52


def render(root, movie, rows, events):
    encode(movie, frames(root, rows, events))
