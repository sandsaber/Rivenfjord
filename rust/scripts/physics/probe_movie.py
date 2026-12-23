"""Show the nine replay windows and mark actual switches on each timeline."""
import json
import subprocess

from PIL import Image, ImageDraw

from endurance_lab import WINDOWS
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from support_report import DEVICES

NAMES = {"a": "Every 120 builds", "b": "No forced probes", "c": "Adaptive probes"}
ROUTES = ("CPU", "GPU upload", "GPU reuse")
PANEL = "#102933"
TRACK = "#29404a"


def heading(title, right):
    canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
    draw = ImageDraw.Draw(canvas)
    label(draw, (42, 59), "RIVENFJORD    /    R&D 1.11a", 30, TEAL, True)
    label(draw, (960, 59), title, 44, WHITE, True, "mm")
    label(draw, (1878, 59), right, 30, GREY, True, "rm")
    return canvas, draw


def closing(totals):
    canvas, draw = heading("CPU / GPU switches", "60 s per mode")
    label(draw, (960, 170), "480 surface edits per mode on each device", 41, WHITE, True, "mm")
    for i, (device, name) in enumerate(DEVICES.items()):
        x = 42+i*620
        draw.rounded_rectangle((x, 262, x+596, 877), 18, PANEL)
        label(draw, (x+24, 321), name, 39, WHITE, True)
        for dx, text in [(24, "MODE"), (301, "SWITCHES"), (425, "RETURNS"), (567, "P95 ms")]:
            label(draw, (x+dx, 410), text, 20, GREY, True, "lm" if dx==24 else "rm")
        for j, (mode, desc) in enumerate(NAMES.items()):
            y = 491+j*130
            row = totals[device, mode]
            color = TEAL if mode=="c" else WHITE
            label(draw, (x+24, y), desc, 23, color, True)
            for dx, text in [(301, str(row["switches"])), (425, str(row["returns"])),
                             (567, f'{row["p95_us"]/1000:.2f}')]:
                label(draw, (x+dx, y), text, 30, color, True, "rm")
            scale = max(1, max(totals[device, m]["switches"] for m in NAMES))
            draw.rectangle((x+24, y+39, x+568, y+49), TRACK)
            if row["switches"]:
                draw.rectangle((x+24, y+39, x+24+544*row["switches"]/scale, y+49), color)
    label(draw, (960, 949), "A return switches back after a single build. Bars scale per device.", 30, WHITE, anchor="mm")
    label(draw, (960, 1014), "P95 shows the median of three 20-second windows.", 26, GREY, anchor="mm")
    return canvas


def render(root, movie, totals, records, events):
    traces = {d: json.loads((root/d/"probes"/"trace.json").read_text()) for d in DEVICES}
    command = ["ffmpeg", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24",
               "-s", "1920x1080", "-r", "30", "-i", "-", "-an", "-c:v", "libx264",
               "-crf", "17", "-pix_fmt", "yuv420p", "-movflags", "+faststart", str(movie)]
    with subprocess.Popen(command, stdin=subprocess.PIPE) as encoder:
        for index in range(180):
            w, sec = divmod(index, 20)
            at = (sec+.5)*1000
            canvas, draw = heading(NAMES[WINDOWS[w]], f"Window  {w+1} / 9")
            for j in range(9):
                x = 42+204*j
                draw.rectangle((x, 110, x+197, 118), TRACK)
                if j <= w:
                    draw.rectangle((x, 110, x+197*(1 if j<w else (sec+1)/20), 118), TEAL)
            for i, (device, name) in enumerate(DEVICES.items()):
                x = 42+i*620
                label(draw, (x, 179), name, 36, WHITE, True)
                frames = traces[device]["runs"][w]["frames"]
                sample = next(f for f in reversed(frames) if f[0] <= at)
                label(draw, (x+596, 179), ROUTES[sample[2]], 27, TEAL, True, "rm")
                with Image.open(root/device/"probes"/f"{index:04d}.jpg") as image:
                    canvas.paste(image.resize((596, 335), Image.Resampling.LANCZOS), (x, 222))
                row = records[device, w]
                draw.rounded_rectangle((x, 584, x+596, 887), 14, PANEL)
                for dx, key in [(22, "switches"), (235, "probes"), (424, "p95_us")]:
                    text = f'{row[key]/1000:.2f} ms' if key=="p95_us" else str(int(row[key]))
                    label(draw, (x+dx, 628), "P95" if key=="p95_us" else key.upper(), 23, GREY, True)
                    label(draw, (x+dx, 692), text, 34, WHITE, True)
                draw.rectangle((x+22, 748, x+574, 821), TRACK)
                for t, _, _, probe, _ in events[device, w]:
                    px = x+22+552*t/20000
                    # A probe and the next frame's return often share a pixel.
                    y = 752 if probe else 787
                    draw.line((px, y, px, y+30), GOLD if probe else TEAL, 5)
                cursor = x+22+552*at/20000
                draw.line((cursor, 735, cursor, 831), WHITE, 3)
                label(draw, (x+22, 853), "0 s", 20, GREY)
                label(draw, (x+574, 853), "20 s", 20, GREY, anchor="rm")
            label(draw, (935, 951), "Forced probe", 29, GOLD, True, "rm")
            label(draw, (985, 951), "Other switch", 29, TEAL, True)
            label(draw, (960, 1016), "One replay snapshot per second   /   Totals and switch times for the full window",
                  26, GREY, anchor="mm")
            pixels = canvas.tobytes()
            for _ in range(4):
                encoder.stdin.write(pixels)
        pixels = closing(totals).tobytes()
        for _ in range(180):
            encoder.stdin.write(pixels)
    if encoder.returncode:
        raise subprocess.CalledProcessError(encoder.returncode, command)
