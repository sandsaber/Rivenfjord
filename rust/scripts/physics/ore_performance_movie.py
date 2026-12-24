"""Show matching ore frames and timing windows from separate uncaptured passes."""
from PIL import Image, ImageDraw

from mine_movie import NAMES
from mine_report import DEVICES
from nav_movie import encode
from ore_lab import TICKS
from ore_report import read
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from rockfall_report import require

MODES = ("legacy", "ore")
TINT = {"legacy": GOLD, "ore": TEAL}
TITLE = {"legacy": "Before", "ore": "After"}


def picture(root, device, mode, tick, size):
    with Image.open(root/device/mode/f"{tick//3:04d}.jpg") as frame:
        require(frame.size == (1280, 720), "wrong capture resolution")
        return frame.resize(size, Image.Resampling.LANCZOS)


def header(draw, title, caption):
    label(draw, (32, 32), "R I V E N F J O R D     /     GOLD MINE     07", 21, GOLD, True)
    label(draw, (30, 82), title, 44, WHITE, True)
    label(draw, (1886, 82), caption, 25, GREY, anchor="rm")


def detail(root, rows, traces, device, tick):
    image = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(image)
    header(draw, NAMES[device], "Same camera and strikes    /    Timings from separate runs")
    strikes = [e for e in traces[device, "ore"]["events"] if e[0] <= tick]
    for i, mode in enumerate(MODES):
        x = 32+i*936
        row = rows[device, mode]
        tint = TINT[mode]
        label(draw, (x, 154), TITLE[mode], 34, tint, True)
        label(draw, (x+894, 154), f'Median strike    {row["pick_ms"]:.2f} ms', 29, WHITE, True, "rm")
        image.paste(picture(root, device, mode, tick, (920, 518)), (x, 190))
        if tick < 612:
            draw.ellipse((x+456, 445, x+464, 453), WHITE, outline=BACKGROUND)
        label(draw, (x, 748), "Longest frame at each mining strike", 24, GREY)
        times = traces[device, mode]["times"]
        for j, (t, *_) in enumerate(traces[device, mode]["events"][:7]):
            peak = max(times[t:t+4])/1000
            h = max(3, int(124*peak/125))
            left = x+j*133
            color = tint if j < len(strikes) else "#32505b"
            draw.rounded_rectangle((left, 952-h, left+116, 952), 3, color)
            label(draw, (left+58, min(892, 927-h)), f"{peak:.1f}", 24,
                  WHITE if j < len(strikes) else GREY, True, "mm")
        y = 952-int(124*33.33/125)
        for k in range(0, 915, 14):
            draw.line((x+k, y, x+k+7, y), WHITE, 1)
    gold = strikes[-1][3] if strikes else 0
    label(draw, (32, 1019), f"GOLD    {gold:03}     /     206", 29, GOLD, True)
    label(draw, (1886, 1019), "Frame time in ms    /    Strike and next 3 frames    /    Dashed line at 33.3 ms", 24, GREY, anchor="rm")
    return image


def overview(root, rows, tick):
    image = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(image)
    header(draw, "Last support removed" if tick >= 612 else "Mining complete", "206 gold cells    /    18 roof rocks")
    for i, device in enumerate(DEVICES):
        x = 26+628*i
        label(draw, (x, 148), NAMES[device], 30, WHITE, True)
        for j, mode in enumerate(MODES):
            y = 186+j*410
            image.paste(picture(root, device, mode, tick, (612, 344)), (x, y))
            label(draw, (x, y+372), TITLE[mode], 25, TINT[mode], True)
            row = rows[device, mode]
            label(draw, (x+610, y+372), f'Mesh + collision    {row["mesh_shape_ms"]:.2f} ms',
                  24, WHITE, anchor="rm")
    label(draw, (960, 1031), "Median of seven updates    /    75% render scale on A16, 100% on Mac and S26 Ultra",
          25, GREY, anchor="mm")
    return image


def frames(root, rows):
    traces = {(d, m): read(root, d+"Timing", m, False) for d in DEVICES for m in MODES}
    for device in ("A16", "Mac", "S26"):
        for tick in range(72, 396, 3):
            yield detail(root, rows, traces, device, tick), 1
    for tick in range(396, TICKS, 3):
        image = overview(root, rows, tick)
        yield image, 1
    yield image, 48


def render(root, movie, rows):
    encode(movie, frames(root, rows))
