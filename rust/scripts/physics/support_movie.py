"""Show the paired Raven captures at half speed with independently measured costs."""
from bisect import bisect_right
import subprocess

from PIL import Image, ImageDraw

from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label


def render(root, movie, stats, devices, trials, ticks):
    command = ["ffmpeg", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24",
               "-s", "2016x1080", "-r", "30", "-i", "-", "-an", "-c:v", "libx264",
               "-crf", "17", "-pix_fmt", "yuv420p", "-movflags", "+faststart", str(movie)]
    with subprocess.Popen(command, stdin=subprocess.PIPE) as encoder:
        for index in range(150):
            tick = index*2
            step = bisect_right(ticks, tick)-1
            canvas = Image.new("RGB", (2016, 1080), BACKGROUND)
            draw = ImageDraw.Draw(canvas)
            label(draw, (32, 37), "RIVENFJORD    /    R&D 01     •     Raven tower", 28, TEAL, True)
            title = ("Anchor paths" if step < 0 else "First cut  /  build the index" if step == 0
                     else "Cut the wall" if step < 12 else "Repair the wall" if step == 12
                     else "Cut the last bridge" if step < 16 else "Wall detached")
            label(draw, (1008, 37), title, 32, WHITE, True, "mm")
            label(draw, (1984, 37), f"EDIT  {step+1:02} / 17     •     0.5×", 26, GREY, True, "rm")
            draw.line((32, 70, 1984, 70), "#314954", 3)
            draw.line((32, 70, 32+1952*tick/298, 70), TEAL, 3)
            for column, (device, name) in enumerate(devices.items()):
                x = 32 + column*656
                label(draw, (x, 101), name, 29, WHITE, True)
                for i, trial in enumerate(trials):
                    y = 128 + i*418
                    color = (GOLD, TEAL)[i]
                    _, times, rows = stats[device, trial]
                    path = root/device/"film"/trial/f"{index:04d}.jpg"
                    with Image.open(path) as frame:
                        canvas.paste(frame.resize((640, 360), Image.Resampling.LANCZOS), (x, y))
                    label(draw, (x, y+386), ("Full scan", "Incremental")[i], 26, color, True)
                    if step >= 0:
                        count = rows[step]["affected"]
                        label(draw, (x+332, y+386), f"{count:,} cells", 24, GREY, anchor="mm")
                        label(draw, (x+640, y+386), f"{times[step]:,.1f} µs", 28, color, True, "rm")
                full, local = (stats[device, trial][0] for trial in trials)
                if step == len(ticks)-1:
                    label(draw, (x, 988), f"17 edits    {full:.2f} → {local:.2f} ms", 27, WHITE, True)
                    label(draw, (x+622, 988), f"{full/local:.2f}×", 31, TEAL, True, "rm")
                elif step >= 0:
                    peak = max(stats[device, mode][1][step] for mode in trials)
                    for i, mode in enumerate(trials):
                        length = 640*stats[device, mode][1][step]/peak
                        draw.rectangle((x, 977+i*15, x+length, 985+i*15), (GOLD, TEAL)[i])
            label(draw, (1008, 1041), "Support time   /   median of 12 separate runs per mode"
                  "      •      Cells in the update region      •      Matching wall and fragment data",
                  25, GREY, anchor="mm")
            pixels = canvas.tobytes()
            hold = {48: 32, 198: 15, 254: 15, 298: 54}.get(tick, 0)
            for _ in range(2+hold):
                encoder.stdin.write(pixels)
    if encoder.returncode:
        raise subprocess.CalledProcessError(encoder.returncode, command)
