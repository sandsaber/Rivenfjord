"""Show sampled geometry and recorded telemetry from the nine load windows."""
import json
import subprocess
from pathlib import Path

from PIL import Image, ImageDraw

from endurance_lab import WINDOWS
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from support_report import DEVICES

NAMES = {"a": "R&D 1.10", "b": "Switch forecast", "c": "Adaptive"}
COLORS = {"a": WHITE, "b": GOLD, "c": TEAL}
TRACK = "#29404a"
ROUTES = ["CPU build", "GPU upload", "GPU reuse", "Keep mesh"]


def sensor_value(device, sample):
    if device == "Mac":
        return sample[7]/10 if sample[7] else 100.
    return sample[3]/10


def graph(draw, x, device, series, t):
    lo, hi = (0, 170) if device == "Mac" else (24, 39)
    y = 735
    draw.rounded_rectangle((x, y, x+596, y+171), 12, "#102933")
    samples = [s for s in series if s[0] <= t]
    value = sensor_value(device, samples[-1])
    metric = "SYSTEM LOAD     /     INITIAL" if device == "Mac" else "SKIN TEMPERATURE"
    reading = f"{value:.0f}%" if device == "Mac" else f"{value:.1f} °C"
    label(draw, (x+20, y+35), metric, 21, GREY, True)
    label(draw, (x+576, y+35), reading, 32, TEAL, True, "rm")
    points = []
    for s in samples:
        a = x+20+556*s[0]/series[-1][0]
        b = y+152-85*min(1, max(0, (sensor_value(device, s)-lo)/(hi-lo)))
        points.append((a, b))
    draw.line((x+20, y+152, x+576, y+152), TRACK, 2)
    if len(points)>1:
        draw.line(points, TEAL, 4)
    a, b = points[-1]
    draw.ellipse((a-5, b-5, a+5, b+5), fill=TEAL)


def last_slide(stats, sensors):
    canvas = Image.new("RGB", (1920,1080), BACKGROUND)
    draw = ImageDraw.Draw(canvas)
    label(draw, (65, 68), "RIVENFJORD    /    R&D 1.11", 29, TEAL, True)
    label(draw, (65, 148), "Three minutes of edits and 20 seconds of recovery", 55, WHITE, True)
    for i, (device, name) in enumerate(DEVICES.items()):
        x = 65+i*610
        label(draw, (x, 255), name, 41, WHITE, True)
        label(draw, (x, 332), "POLICY", 23, GREY, True)
        label(draw, (x+375, 332), "SWITCHES", 23, GREY, True, "rm")
        label(draw, (x+540, 332), "KEPT", 23, GREY, True, "rm")
        for j, mode in enumerate("abc"):
            y = 395+j*72
            totals = stats[device, mode][0]
            label(draw, (x, y), NAMES[mode], 29, COLORS[mode], True)
            label(draw, (x+375, y), str(totals[4]), 31, WHITE, True, "rm")
            label(draw, (x+540, y), f"{totals[2]:,}", 31, WHITE, True, "rm")
        series = sensors[device]
        graph(draw, x-20, device, series, series[-1][0])
        vals = [sensor_value(device, s) for s in series]
        unit = "%" if device == "Mac" else " °C"
        label(draw, (x, 647), f"Peak {max(vals):.1f}{unit}    /    End {vals[-1]:.1f}{unit}", 28, GREY, True)
    label(draw, (960, 987), "Kept = unchanged surface displayed again. System load includes the whole Mac.",
          30, GREY, anchor="mm")
    return canvas


def render(root, movie, stats, runs, sensors):
    traces = {d: json.loads((Path(root)/d/"sustained"/"trace.json").read_text()) for d in DEVICES}
    command = ["ffmpeg", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24",
               "-s", "1920x1080", "-r", "30", "-i", "-", "-an", "-c:v", "libx264",
               "-crf", "17", "-pix_fmt", "yuv420p", "-movflags", "+faststart", str(movie)]
    with subprocess.Popen(command, stdin=subprocess.PIPE) as encoder:
        for index in range(180):
            w, sec = divmod(index,20)
            eco = int(sec>=14)
            mode = WINDOWS[w]
            canvas = Image.new("RGB", (1920,1080), BACKGROUND)
            draw = ImageDraw.Draw(canvas)
            label(draw, (42, 52), "RIVENFJORD    /    R&D 1.11", 30, TEAL, True)
            label(draw, (960, 52), NAMES[mode], 42, COLORS[mode], True, "mm")
            label(draw, (1878, 52), f"Load   {index+1:03d} / 180 s", 31, WHITE, True, "rm")
            for j, phase in enumerate(WINDOWS):
                x = 42 + 204*j
                draw.rectangle((x, 97, x+197, 107), fill=TRACK)
                if j<=w:
                    draw.rectangle((x, 97, x+197*(1 if j<w else (sec+1)/20), 107), fill=COLORS[phase])
            for i, (device, name) in enumerate(DEVICES.items()):
                x = 42+i*620
                label(draw, (x, 158), "Mac M5 Pro" if device=="Mac" else name, 34, WHITE, True)
                window = traces[device]["runs"][w]
                sample = next(f for f in reversed(window["frames"]) if f[0]<=(sec+.5)*1000)
                label(draw, (x+596, 158), ROUTES[sample[2]], 26, COLORS[mode], True, "rm")
                with Image.open(root/device/"sustained"/f"{index:04d}.jpg") as image:
                    canvas.paste(image.resize((596,335), Image.Resampling.LANCZOS), (x,201))
                row = runs[device,w,eco]
                for offset, key, value in [(0, "MEDIAN", f"{row['p50_us']/1000:.2f} ms"),
                                           (218, "P95", f"{row['p95_us']/1000:.2f} ms"),
                                           (434, "KEPT", f"{int(row['keep'])}")]:
                    label(draw, (x+offset, 592), key, 22, GREY, True)
                    label(draw, (x+offset, 653), value, 31, WHITE, True)
                graph(draw, x, device, sensors[device], window["start_ms"]+sample[0])
            caption = "Test power-saving request    /    Adaptive policy only" if eco else "Live sensor feedback    /    Normal power request"
            label(draw, (960, 962), caption, 30, GOLD if eco else WHITE, True, "mm")
            label(draw, (960, 1026), "One replay snapshot per load second    •    Phase frame intervals and unchanged surfaces kept",
                  25, GREY, anchor="mm")
            pixels = canvas.tobytes()
            for _ in range(4):
                encoder.stdin.write(pixels)
        pixels = last_slide(stats, sensors).tobytes()
        for _ in range(180):
            encoder.stdin.write(pixels)
    if encoder.returncode:
        raise subprocess.CalledProcessError(encoder.returncode, command)
