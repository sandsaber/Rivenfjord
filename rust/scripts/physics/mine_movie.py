"""Show the same camera samples on each device, separate from the timing pass."""
from PIL import Image, ImageDraw

from mine_lab import FRAMES, SHOTS
from nav_movie import encode
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from rockfall_report import require

NAMES = {"Mac": "Mac M5 Pro", "A16": "Galaxy A16", "S26": "Galaxy S26 Ultra"}
COLORS = {"Mac": GOLD, "A16": TEAL, "S26": "#c2baff"}
PANELS = [(24, 126, 1280, 720), (1320, 126, 576, 324), (1320, 522, 576, 324)]
NOTES = (
    "Under the castle   /   Two levels, eight routes",
    "The lower landing   /   A timber walkway to the castle stairs",
    "Loaded carts   /   A shadow follows the headlamp",
    "The fork   /   Follow the lower track or climb to the vein",
    "Moving trolley   /   A lantern rides with the cart",
    "Crystal chamber   /   Two routes rejoin at the lake approach",
    "Old workings   /   A trestle crosses the natural cavern",
    "Upper deck   /   Ten metres above the lower line",
    "Shaft seven   /   The last lift beside the water",
    "Flooded excavation   /   Light on the water",
)


def frames(root, tours):
    for i, title in enumerate(SHOTS):
        devices = list(NAMES)
        # Keep the phones large for contiguous sections of the tour.
        lead = (i // 3) % 3
        order = devices[lead:]+devices[:lead]
        base = Image.new("RGB", (1920, 1080), BACKGROUND)
        draw = ImageDraw.Draw(base)
        label(draw, (25, 30), "R I V E N F J O R D     /     THE ABANDONED MINE", 19, TEAL, True)
        label(draw, (22, 79), title, 51, WHITE, True)
        label(draw, (1896, 73), f"{i+1:02}   /   {len(SHOTS)}", 32, GOLD, True, "rm")
        for device, (x, y, w, h) in zip(order, PANELS):
            row = tours[device][i]
            cy = y+h+29
            label(draw, (x, cy), NAMES[device], 26, COLORS[device], True)
            if w > 600:
                label(draw, (x+275, cy), f'{row["profile"].upper()}   /   {row["scale"]:.0%} scale', 22, GREY)
            label(draw, (x+w, cy), f'{row["fps"]:.1f} FPS    /    p95  {row["p95_ms"]:.1f} ms',
                  24, WHITE, True, "rm")
        label(draw, (24, 975), NOTES[i], 32, WHITE, True)
        label(draw, (24, 1031), "Matched camera positions at 20 fps. Each view was timed separately for 2.5 seconds before recording.", 23, GREY)
        for j in range(FRAMES):
            image = base.copy()
            for device, (x, y, w, h) in zip(order, PANELS):
                with Image.open(root/device/"mine"/f"{i*FRAMES+j:04d}.jpg") as frame:
                    require(frame.size == (1280, 720), "wrong capture resolution")
                    image.paste(frame if w == 1280 else frame.resize((w, h), Image.Resampling.LANCZOS), (x, y))
            draw = ImageDraw.Draw(image)
            for k in range(len(SHOTS)):
                x = 24+k*188
                draw.rectangle((x, 918, x+179, 923), "#24444c")
                if k <= i:
                    draw.rectangle((x, 918, x+(179 if k < i else int(179*(j+1)/FRAMES)), 923), TEAL)
            yield image, 1
    end = image.copy()
    draw = ImageDraw.Draw(end)
    draw.rectangle((0, 925, 1920, 1080), BACKGROUND)
    label(draw, (24, 967), "All ten views    /    Average FPS and p95 frame time", 28, WHITE, True)
    for x, device in zip((24, 632, 1240), NAMES):
        row = tours[device][-1]
        label(draw, (x, 1026), f'{NAMES[device]}     {row["fps"]:.1f} FPS   /   {row["p95_ms"]:.1f} ms',
              28, COLORS[device], True)
    yield end, 65


def render(root, tours, movie):
    encode(movie, frames(root, tours))
