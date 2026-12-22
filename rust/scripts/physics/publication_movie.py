"""Align real local rockfall captures by physics tick and overlay commit telemetry."""
import argparse
from pathlib import Path
import subprocess

from PIL import Image, ImageDraw

from publication_report import summarize
from rockfall_movie import BACKGROUND, DEVICES, GOLD, GREY, TEAL, WHITE, View, label
from rockfall_report import require

MODES = {0: "As ready", 12: "+12 ticks", 24: "+24 ticks", "plan": "Per impact"}
ROOTS = {"NorthWall1": "North wall", "Beacon": "Beacon", "NorthFoot0": "Footing", "Raven": "Raven"}
ALERT = "#ff907e"


def panels(views, frame, workers, delays, title, speed):
    canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(canvas)
    label(draw, (40, 35), "RIVENFJORD    /    09.1a    +    SHATTERED COAST", 22, TEAL, True)
    label(draw, (40, 90), title, 46, WHITE, True)
    label(draw, (1878, 41), f"Jolt    /    {workers} voxel worker{'s' if workers > 1 else ''}    /    {speed}",
          26, GREY, anchor="rm")
    label(draw, (1878, 88), f"FRAME   {frame:03}     /     {frame/60:.2f} s", 32, WHITE, True, "rm")
    draw.line((40, 137, 1880, 137), fill="#27424c", width=4)
    draw.line((40, 137, 40+1840*frame/516, 137), fill=TEAL, width=4)
    for col, device in enumerate(DEVICES):
        x = 40+930*col
        for row, lag in enumerate(delays):
            v, item = views[device, lag, workers]
            if not row:
                label(draw, (x, 176), v.title, 30, v.color, True)
                label(draw, (x+910, 176), "Godot "+item["godot"].split("-")[0], 24, GREY, anchor="rm")
            y = 206+401*row
            zoom = 1 - .41*min(1, max(0, (frame-280)/68))
            # Follow the third hit down to the footing before panning back to Raven.
            pan = min(1, max(0, min((frame-186)/44, (306-frame)/30)))
            pan = pan*pan*(3-2*pan)
            canvas.paste(v.picture(frame, 910, 320, zoom, 158+350*pan), (x, y))
            label(draw, (x, y+356), MODES[lag], 27, WHITE, True)
            current = [(k, entry) for k, entry in item["direct"].items() if entry["request"] <= frame+1]
            status, color = "Waiting for first hit", GREY
            if current:
                key, event = current[-1]
                status = ROOTS[key] + "    /    "
                if frame+1 < event["commit"]:
                    status += "Preparing" if frame < event["ready"] else "Ready, holding"
                else:
                    status += f'Live at tick {event["commit"]}'
                    color = v.color
                    if lag and event["commit"] > event["target"]:
                        status += f'   (+{event["commit"]-event["target"]} late)'
                        color = ALERT
                if frame >= 360:
                    status += f"    /    Spire {v.distance[frame]:.2f} m"
            label(draw, (x+910, y+356), status, 26, color, True, "rm")
    label(draw, (40, 1035), "Live = collider swap at the physics boundary. Spire offset measured from frame 360.", 26, GREY)
    return canvas


def chart(views):
    canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(canvas)
    label(draw, (62, 65), "RIVENFJORD    /    09.1a    +    FOUR DIRECT IMPACTS", 24, TEAL, True)
    label(draw, (60, 147), "When the pieces enter physics", 58, WHITE, True)
    label(draw, (62, 226), "One and four workers on each device   /   Jolt at 60 Hz", 33, GREY)
    for i, caption in enumerate(("Structure", *MODES.values())):
        label(draw, (82+i*360, 335), caption, 33, GOLD, True)
    for j, (key, name) in enumerate(ROOTS.items()):
        y = 432+107*j
        draw.line((62, y-52, 1858, y-52), fill="#27424c", width=2)
        label(draw, (82, y), name, 35, WHITE, True)
        for i, lag in enumerate(MODES):
            ticks = [views[dev, lag, n][1]["direct"][key]["commit"] for dev in DEVICES for n in (1, 4)]
            same = min(ticks) == max(ticks)
            value = str(ticks[0]) if same else f"{min(ticks)} – {max(ticks)}"
            label(draw, (442+i*360, y), value, 38, TEAL if same else WHITE, True)
    label(draw, (65, 893), "Each cell shows the earliest and latest commit tick across four runs.", 31, WHITE)
    label(draw, (65, 964), "Per impact uses 8, 14, 34 and 22 ticks from input. Matching release ticks can still give different paths.", 28, GREY)
    return canvas


def frames(views):
    for start, stop, copies, workers, delays, title, speed in [
        (0, 516, 1, 4, (0, "plan"), "When do the pieces break free?", "1×"),
        (210, 348, 4, 4, (12, 24), "The footing and the tower", "0.25×"),
        (284, 516, 2, 1, (0, "plan"), "Raven and the fifth stone", "0.5×"),
    ]:
        for tick in range(start, stop, 2):
            yield panels(views, tick, workers, delays, title, speed), copies + (22 if tick == stop-2 else 0)
    yield chart(views), 150


def compose(folder, movie):
    paths = {(dev, lag, n): folder/f"{dev}-{lag}-{n}" for dev in DEVICES for lag in MODES for n in (1, 4)}
    report = summarize(list(paths.values()))
    views = {}
    for key, path in paths.items():
        name, lag, n = key
        item = report["runs"][path.name]
        scheduled = (item["offsets"] == [8, 14, 34, 22] if lag == "plan"
                     else not item["offsets"] and item["delay"] == lag)
        require(scheduled and item["workers"] == n and not item["control"]
                and item["platform"] == ("macOS" if name == "Mac" else "Android"), "mislabeled trial")
        views[key] = View(path), item
    cmd = ["ffmpeg", "-v", "error", "-n", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", "1920x1080",
           "-framerate", "30", "-i", "-", "-c:v", "libx264", "-crf", "17", "-pix_fmt", "yuv420p",
           "-movflags", "+faststart", str(movie)]
    with subprocess.Popen(cmd, stdin=subprocess.PIPE) as encoder:
        for image, copies in frames(views):
            raw = image.tobytes()
            for _ in range(copies):
                encoder.stdin.write(raw)
        encoder.stdin.close()
        if encoder.wait():
            raise RuntimeError("Movie encoding failed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("movie", type=Path)
    args = parser.parse_args()
    compose(args.folder, args.movie)
