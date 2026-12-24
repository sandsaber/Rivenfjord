"""Show the paired Jolt wall replay with region stamps from the recorded journal."""
from PIL import Image, ImageDraw

from hybrid_movie import header, shot
from journal_lab import MODES, STEPS
from mine_movie import NAMES
from nav_movie import encode
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

PHASES = (
    (0, "A sealed haulage tunnel", "384 cells", "Cart blocked"),
    (60, "Finish change only", "1 painted cell", "Support ticket valid"),
    (144, "First cut held for later", "36 removed", "Back layer intact"),
    (210, "Second cut opens the tunnel", "20 new removals", "Cart clear"),
    (276, "Late first result rejected", "328 cells", "Cart stays clear"),
    (345, "Repeat cut changes nothing", "0 new removals", "Cart stays clear"),
    (480, "Repair blocks the track", "1 cell restored", "Cart blocked"),
    (540, "Restored from the saved cut", "Old lifetime rejected", "Cart blocked"),
)


def detail(root, data, device, tick):
    canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(canvas)
    phase = max(i for i, row in enumerate(PHASES) if row[0] <= tick)
    _, title, change, status = PHASES[phase]
    header(draw, title, f"{NAMES[device]}    /    Half speed")
    event = (0, 1, 2, 3, 3, 4, 5, 6)[phase]
    for j, mode in enumerate(MODES):
        x = 30+940*j
        label(draw, (x, 151), ("Independent guard", "Shared journal")[j], 32, (GOLD, TEAL)[j], True)
        label(draw, (x+912, 151), "Jolt sweep", 24, GREY, anchor="rm")
        canvas.paste(shot(root, device, mode, tick, (920, 518)), (x, 186))
    label(draw, (30, 782), change, 35, WHITE, True)
    label(draw, (30, 847), status, 30, TEAL if 3 <= phase <= 5 else GOLD, True)
    label(draw, (30, 923), "Wall split at X = 16 and Z = 16", 25, GREY)
    label(draw, (30, 970), "The two images should agree.", 25, GREY)
    stamps = {}
    regions = data["regions"]
    for k in range(0, len(regions), 16):
        _, at, x, _, z, _, *values = regions[k:k+16]
        if at <= event:
            stamps[x, z] = values[5:]
    label(draw, (968, 754), "Region revisions    /    occupancy · finish", 25, GREY)
    for (x, z), (epoch, solid, finish, _, _) in stamps.items():
        px, py = 970+x*462, 792+z*98
        draw.rounded_rectangle((px, py, px+448, py+86), 8, fill="#17323a")
        name = ("Front", "Back")[z]+f"   X{x}"
        label(draw, (px+16, py+43), name, 25, GREY)
        revision = f"{solid}  ·  {finish}" if epoch == 0 else "Reloaded"
        label(draw, (px+430, py+43), revision, 30, TEAL, True, "rm")
    for j in range(len(PHASES)):
        x = 30+j*233
        draw.rectangle((x, 1031, x+220, 1040), TEAL if j <= phase else "#23434a")
    return canvas


def overview(root, films, stats, tick, timing):
    canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(canvas)
    header(draw, "Wall edits and publication" if timing else "The late result leaves the route open",
           "Separate runs without recording" if timing else "Identical commands    /    Half speed")
    devices = list(films)
    origin = (1920-628*len(devices))//2+8
    for i, device in enumerate(devices):
        x = origin+628*i
        label(draw, (x, 149), NAMES[device], 30, WHITE, True)
        for j, mode in enumerate(MODES):
            y = 183+j*409
            canvas.paste(shot(root, device, mode, tick, (612, 344)), (x, y))
            label(draw, (x, y+373), ("Independent", "Journal")[j], 25, (GOLD,TEAL)[j], True)
            arm = ("A", "C")[j]
            value = (f"{stats[device][arm+'_busy_us']/1000:.2f} ms owner time" if timing else "Clear after late result")
            label(draw, (x+610, y+373), value, 24, WHITE, anchor="rm")
    note = ("Median owner time over five edits    /    12 matched groups    /    No local mesh optimisation"
            if timing else "One cut held back    /    One cut accepted    /    No duplicate removals")
    label(draw, (960, 1031), note, 25, GREY, anchor="mm")
    return canvas


def frames(root, films, stats):
    devices = list(films)
    for tick in range(0, STEPS, 3):
        if 348 <= tick < 459:
            yield overview(root, films, stats, tick, False), 2
        else:
            index = 0 if tick < 144 else 1 if tick < 276 or tick >= 480 else 2
            device = devices[index % len(devices)]
            yield detail(root, films[device]["journal"], device, tick), 2
    for tick in range(306, 456, 3):
        yield overview(root, films, stats, tick, True), 2


def render(root, movie, films, stats):
    encode(movie, frames(root, films, stats))
