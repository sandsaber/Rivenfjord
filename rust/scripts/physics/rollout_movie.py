"""Show the paired sea gate captures with separate, unrecorded timings."""
from PIL import Image, ImageDraw

from hybrid_movie import shot
from mine_movie import NAMES
from mine_report import DEVICES
from nav_movie import encode
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from rollout_lab import MODES, STEPS, TICKS

ARMS = (("Scalar", GOLD), ("Engine default", TEAL))


def panel(title, caption):
    canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(canvas)
    label(draw, (30, 30), "R I V E N F J O R D     /     THE SEA GATE     /     ENGINE DEFAULTS", 22, TEAL, True)
    label(draw, (28, 83), title, 46, WHITE, True)
    label(draw, (1886, 79), caption, 27, GREY, anchor="rm")
    return canvas, draw


def sequence(root, stats, counts):
    for tick in range(0, STEPS, 3):
        step = max(i for i, t in enumerate(TICKS) if t <= tick)
        title = ("Two beacons" if not step else "Opening the sea gate" if step <= 5 else
                 "Cutting the bridge" if step < 10 else "Removing the west light" if step == 10 else
                 "Both lights restored")
        if tick < 42 or 198 <= tick < 288 or tick >= 354:
            canvas, draw = panel(title, "Three devices    /    Half speed")
            for i, device in enumerate(DEVICES):
                x = 24+628*i
                label(draw, (x, 148), NAMES[device], 30, WHITE, True)
                for j, mode in enumerate(MODES):
                    y = 181+j*406
                    canvas.paste(shot(root, device, mode, tick, (612, 344)), (x, y))
                    label(draw, (x, y+373), ARMS[j][0], 24, ARMS[j][1], True)
                    label(draw, (x+608, y+373), f"{counts[step]:,} quads", 24, WHITE, anchor="rm")
            label(draw, (960, 1031), "Mesh arrays and collision triangles matched after every cut", 27, GREY, anchor="mm")
        else:
            device = DEVICES[0 if tick < 108 else 1 if tick < 198 else 2]
            canvas, draw = panel(title, NAMES[device]+"    /    Half speed")
            times = stats[device]["install"]
            for j, mode in enumerate(MODES):
                x = 30+940*j
                name, tint = ARMS[j]
                label(draw, (x, 151), name, 32, tint, True)
                canvas.paste(shot(root, device, mode, tick, (920, 518)), (x, 186))
                label(draw, (x, 775), f"{counts[step]:,} quads    /    {2*counts[step]:,} collider triangles", 29, WHITE)
                length = round(910*times[j][0]/max(r[0] for r in times[:2]))
                draw.rounded_rectangle((x, 842, x+length, 864), 9, tint)
                label(draw, (x, 912), f"{times[j][0]/1000:.2f} ms    /    12 mesh and collider updates", 29, tint, True)
            label(draw, (30, 1010), "Median of 12 runs without capture    /    CPU time through installation", 26, GREY)
        yield canvas, 2
    canvas, draw = panel("Twelve updates per run", "Median CPU time    /    Lower is better")
    for i, device in enumerate(DEVICES):
        x = 24+628*i
        label(draw, (x, 155), NAMES[device], 32, WHITE, True)
        canvas.paste(shot(root, device, "default", 375, (612, 344)), (x, 190))
        base, current = stats[device]["install"][:2]
        for j, (name, tint) in enumerate(ARMS):
            label(draw, (x, 590+j*80), name, 29, tint, True)
            label(draw, (x+604, 590+j*80), f"{(base,current)[j][0]/1000:.2f} ms", 30, tint, True, "rm")
        label(draw, (x, 812), f"{current[1]:.1f}% paired saving", 38, WHITE, True)
        label(draw, (x, 890), f"{current[2]} of 12 pairs faster", 28, GREY)
    label(draw, (960, 1016), "Build and install only    /    Frame intervals are reported separately", 28, GREY, anchor="mm")
    yield canvas, 110


def render(root, movie, stats, counts):
    movie.parent.mkdir(parents=True, exist_ok=True)
    encode(movie, sequence(root, stats, counts))
