"""Show physical playback and the independent viewport and upload probes."""
from PIL import Image, ImageDraw

from budget_lab import TRIALS
from punch_movie import COLORS, render_panels
from rockfall_movie import BACKGROUND, GREY, TEAL, WHITE, label
from support_report import DEVICES

ROWS = ("Original", "Deferred", "Adaptive")


def render(root, movie, stats, geometry):
    def detail(device, trial, step, cuts, tick):
        if tick == 178:
            saved, swaps, _ = map(sum, zip(*(geometry[trial, c] for c in cuts)))
            return f"{swaps} swaps    /    {saved:,} triangles saved"
        if not step:
            return f"GPU    {stats[device, trial][1]:.3f} ms"
        return f"{sum(geometry[trial, c][1] for c in cuts)} mesh swaps after edits"

    card = Image.new("RGB", (1920, 1360), BACKGROUND)
    draw = ImageDraw.Draw(card)
    label(draw, (82, 88), "RIVENFJORD    /    R&D 1.7", 32, TEAL, True)
    label(draw, (82, 185), "GPU frame time and mesh uploads", 68, WHITE, True)
    label(draw, (84, 265), "Static star cut    /    1280 × 720    /    Median of 12 windows per mode", 32, GREY)
    for x, name in [(80, "DEVICE"), (550, "MODE"), (950, "1 PANEL"), (1240, "16 PANELS"), (1560, "UPLOADS")]:
        label(draw, (x, 382), name, 29, GREY, True)
    for i, (d, device) in enumerate(DEVICES.items()):
        y = 470 + i*254
        draw.line((80, y-52, 1840, y-52), "#314954", 3)
        label(draw, (80, y), device, 40, WHITE, True)
        for j, t in enumerate(TRIALS):
            m = stats[d, t]
            yy = y+j*70
            label(draw, (550, yy), ROWS[j], 34, COLORS[j], True)
            for x, n in [(950, 1), (1240, 16)]:
                label(draw, (x, yy), f"{m[n]:.3f} ms", 34, WHITE)
            label(draw, (1560, yy), f"{m['pump']:.2f} ms" if j else "—", 34, COLORS[j])
    label(draw, (80, 1240), "Uploads   /   Total main-thread time on later mesh replacements across four cuts",
          32, GREY)
    label(draw, (80, 1300), "The GPU probe runs separately from playback. Lower times are better.", 29, TEAL)
    render_panels(root, movie, "1.7", TRIALS, ROWS, detail,
                  "Adaptive    /    1.5 ms soft budget    •    GPU timings from the separate static star test",
                  "After the last stroke    /    Visual meshes only    •    Jolt contacts stay active", card)
