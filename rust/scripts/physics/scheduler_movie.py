"""Show the recorded route for each rebuild and independent aggregate costs."""
import subprocess

from PIL import Image, ImageDraw

from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from scheduler_report import POLICIES, SIDES, STEPS
from support_report import DEVICES

COLOURS = {"cpu": GOLD, "upload": "#c5aeff", "resident": TEAL}
ROUTES = {"cpu": "CPU", "upload": "GPU upload", "resident": "GPU reuse"}
NAMES = ("CPU only", "GPU only", "Auto")


def summary(stats):
    canvas = Image.new("RGB", (1920, 1360), BACKGROUND)
    draw = ImageDraw.Draw(canvas)
    label(draw, (72, 90), "RIVENFJORD     /     R&D 1.10", 32, TEAL, True)
    label(draw, (72, 191), "128³   /   Frame pacing under repeated edits", 58, WHITE, True)
    label(draw, (72, 267), "144 measured requests per policy and device    •    Lower times are better", 31, GREY)
    for x, name in [(72, "DEVICE"), (520, "POLICY"), (900, "MAIN THREAD"), (1270, "FRAME"), (1590, "P95 FRAME")]:
        label(draw, (x, 375), name, 25, GREY, True)
    for i, (device, name) in enumerate(DEVICES.items()):
        y = 474+i*246
        draw.line((72, y-52, 1848, y-52), "#304753", 3)
        label(draw, (72, y), name, 38, WHITE, True)
        for j, p in enumerate(POLICIES):
            colour = TEAL if p == "c" else WHITE
            label(draw, (520, y+65*j), NAMES[j], 34, colour, True)
            for x, value in zip([900, 1270, 1590], stats[device, 128, p]):
                label(draw, (x, y+65*j), f"{value:.2f} ms", 34, colour)
    label(draw, (72, 1210), "Main thread measures host work through submission. Frame includes display pacing.", 31, GREY)
    label(draw, (72, 1277), "The two fixed policies use the same scene, edits and warm buffers as Auto.", 30, GREY)
    return canvas


def render(root, movie, stats, groups, faces):
    command = ["ffmpeg", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24",
               "-s", "1920x1360", "-r", "30", "-i", "-", "-an", "-c:v", "libx264",
               "-crf", "17", "-pix_fmt", "yuv420p", "-movflags", "+faststart", str(movie)]
    with subprocess.Popen(command, stdin=subprocess.PIPE) as encoder:
        for k, side in enumerate(SIDES):
            for tick in range(STEPS):
                canvas = Image.new("RGB", (1920, 1360), BACKGROUND)
                draw = ImageDraw.Draw(canvas)
                state = (tick//8) % 3
                title = ("Intact", "Tower breach", "Cutaway")[state]
                label(draw, (42, 48), "RIVENFJORD    /    R&D 1.10", 31, TEAL, True)
                label(draw, (960, 48), f"{side}³    /    {title}", 41, WHITE, True, "mm")
                label(draw, (1878, 48), f"{faces[side][state]:,} exposed faces", 30, GREY, True, "rm")
                draw.line((42, 90, 1878, 90), "#304753", 4)
                draw.line((42, 90, 42+1836*(tick+1)/STEPS, 90), TEAL, 4)
                for col, (device, name) in enumerate(DEVICES.items()):
                    x = 42 + col*620
                    label(draw, (x, 131), "Mac M5 Pro" if device == "Mac" else name, 32, WHITE, True)
                    for j, p in enumerate(POLICIES):
                        y = 165 + j*380
                        at = ((3*k+j)*STEPS+tick)//2
                        with Image.open(root/device/"abc"/"abc"/f"{at:04d}.jpg") as image:
                            canvas.paste(image.resize((596, 335), Image.Resampling.LANCZOS), (x, y))
                        route = groups[device, "abc", side, p][tick]["path"]
                        label(draw, (x, y+356), NAMES[j], 23, WHITE, True)
                        label(draw, (x+281, y+356), ROUTES[route], 23, COLOURS[route], True, "mm")
                        label(draw, (x+596, y+356), f"{stats[device, side, p][1]:.2f} ms / frame",
                              23, GREY, anchor="rm")
                label(draw, (960, 1323), f"Request {tick+1:02d} / 48    •    Routes replayed from the first run    •    Frame medians over all three orders",
                      25, GREY, anchor="mm")
                pixels = canvas.tobytes()
                for _ in range(4):
                    encoder.stdin.write(pixels)
        pixels = summary(stats).tobytes()
        for _ in range(150):
            encoder.stdin.write(pixels)
    if encoder.returncode:
        raise subprocess.CalledProcessError(encoder.returncode, command)
