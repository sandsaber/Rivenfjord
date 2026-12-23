"""Compose actual device captures by host arrival time, preserving the rollback."""
from bisect import bisect_right
import csv
from functools import lru_cache
import subprocess
from statistics import median

from PIL import Image, ImageDraw, ImageOps

from drift_movie import NAMES
from city_report import flood_states
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from rockfall_report import require

FPS = 30
PANEL = "#102933"
TRACK = "#29404a"
TITLES = ["Mac M5 Pro", "Galaxy A16", "Galaxy S26 Ultra"]
WIDTH = 596
HEIGHT = 426


def recording(folder, name):
    with (folder/name/"times.csv").open() as stream:
        samples = [tuple(map(int, row)) for row in csv.reader(stream)]
    require(samples and samples[0][1] <= 9 and samples[-1][1] == 780 and
            all(a[0] < b[0] for a,b in zip(samples,samples[1:])), "bad recording")
    reverse = [b[0] for a,b in zip(samples,samples[1:]) if b[1] < a[1]]
    require(len(reverse) == 1, "expected one visible rollback")
    return samples, [s[0] for s in samples], reverse[0]


@lru_cache(maxsize=12)
def picture(path):
    with Image.open(path) as view:
        # The clients already put a tick label at the top. Replace it with
        # the host-side capture metadata at a legible size for three views.
        scene = view.crop((0, round(view.height*.075), view.width, view.height))
        return ImageOps.fit(scene, (WIDTH, HEIGHT), method=Image.Resampling.LANCZOS)


def event(tick, recovering, resumed):
    if recovering:
        return "Server offline   /   clients reconnect", GOLD
    if resumed and tick < 650:
        return "Checkpoint 600 restored   /   the room keeps falling", TEAL
    for start, title in [
        (681, "The cellar keeps filling after recovery"),
        (650, "The upper floor settles on the quay"),
        (582, "The last support gives way"),
        (498, "Players remove the remaining walls of house 117"),
        (439, "The lower breach opens and debris enters the cellar"),
        (411, "Two breaches feed the cellar"),
        (346, "Falling masonry hits the harbour district"),
        (255, "The tower falls towards the waterfront"),
        (102, "The castle loses its gallery supports"),
        (0, "One Jolt server   /   126 houses   /   three clients"),
    ]:
        if tick >= start:
            return title, WHITE


def render(folder, movie, states, lots, rows):
    captures = [recording(folder, name) for name in NAMES]
    # The same tick after a rollback can have a different world checksum.
    before = flood_states((folder/"server.log").read_text())
    begin = max(r[0][0][0] for r in captures)
    end = max(next(ns for ns,t,_ in r[0] if t == 780) for r in captures)
    resume = max(r[2] for r in captures)
    # Use the first displayed 609 as a visual marker, not a kill timestamp.
    lost = max(next(ns for ns,t,_ in r[0] if t >= 609) for r in captures)
    data = {(r[1],r[0]):r for r in rows}
    command = ["ffmpeg", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24",
               "-s", "1920x1080", "-r", str(FPS), "-i", "-", "-an", "-c:v", "libx264",
               "-crf", "17", "-pix_fmt", "yuv420p", "-movflags", "+faststart", str(movie)]
    gap = []
    with subprocess.Popen(command, stdin=subprocess.PIPE) as encoder:
        now = begin
        while True:
            sample = [r[0][bisect_right(r[1], now)-1] for r in captures]
            tick = min(s[1] for s in sample)
            spread = max(s[1] for s in sample)-tick
            gap.append(spread)
            recovering = lost <= now < resume
            title, color = event(tick, recovering, now >= resume)
            speed = 1 if recovering else (.5 if 250 <= tick <= 498 or 560 <= tick <= 705 else 1)
            canvas = Image.new("RGB",(1920,1080), BACKGROUND)
            draw = ImageDraw.Draw(canvas)
            label(draw, (42,43), "RIVENFJORD     /     R&D 1.12     +     SHATTERED COAST", 25, TEAL, True)
            label(draw, (42,103), title, 46, color, True)
            label(draw, (1878,45), f"PLAYBACK    {speed:g}×", 25, GREY, True, "rm")
            label(draw, (1878,103), f"Capture gap    {spread} ticks", 30, WHITE, True, "rm")
            draw.rectangle((42,151,1878,158), TRACK)
            draw.rectangle((42,151,42+1836*tick/780,158), GOLD if recovering else TEAL)
            for t in (102,346,439,582,600,681):
                x = 42+1836*t/780
                draw.line((x,145,x,164),GOLD if t==600 else WHITE,3)
            for i,(name,(_,at,index)) in enumerate(zip(NAMES,sample)):
                x = 42+620*i
                label(draw,(x,210),TITLES[i],32,WHITE,True)
                label(draw,(x+WIDTH,210),f"TICK   {at:03d}",26,TEAL,True,"rm")
                canvas.paste(picture(folder/name/f"{index:05d}.jpg"), (x,250))
                draw.rounded_rectangle((x,695,x+WIDTH,882),12,PANEL)
                state = before[at] if sample[i][0] < captures[i][2] else states[at]
                for dx,tag,value in [(20,"HOUSES HIT",str(lots[at][2])),
                                     (218,"CELLAR",f"{state['ml']/1e6:.2f} m³"),
                                     (420,"DEPTH",f"{state['depth']:.2f} m")]:
                    label(draw,(x+dx,740),tag,20,GREY,True)
                    label(draw,(x+dx,792),value,32,WHITE,True)
                label(draw,(x+20,847),"WORLD CRC",20,GREY,True)
                label(draw,(x+WIDTH-20,847),state["digest"].upper(),24,TEAL,True,"rm")
            caption = "Live viewport arrivals   /   USB forwarding on Android   /   60 Hz simulation"
            if recovering:
                caption = "Server process killed after tick 609. The last durable checkpoint is tick 600."
            elif now >= resume:
                caption = "All three clients resumed at tick 600 with the same world checksum."
            label(draw,(960,943),caption,30,GOLD if recovering else WHITE,True,"mm")
            label(draw,(960,1010),"The glass mesh updates only when the server changes the breach mask.",26,GREY,anchor="mm")
            encoder.stdin.write(canvas.tobytes())
            if now == end:
                break
            now = min(end, now+round(speed*1e9/FPS))
        for _ in range(FPS):
            encoder.stdin.write(canvas.tobytes())
        canvas = Image.new("RGB",(1920,1080),BACKGROUND)
        draw = ImageDraw.Draw(canvas)
        label(draw,(60,70),"RIVENFJORD     /     R&D 1.12",28,TEAL,True)
        label(draw,(60,155),"How often should the cellar glass rebuild?",52,WHITE,True)
        label(draw,(60,233),"Frame time p95 in milliseconds    /    one uncaptured run per mode",30,GREY)
        for i,name in enumerate(NAMES):
            x = 42+620*i
            draw.rounded_rectangle((x,306,x+WIDTH,809),16,PANEL)
            label(draw,(x+25,369),TITLES[i],34,WHITE,True)
            for dx,tag in [(25,"MODE"),(412,"BUILDS"),(564,"P95 ms")]:
                label(draw,(x+dx,444),tag,22,GREY,True,"lm" if dx==25 else "rm")
            for j,(mode,desc) in enumerate([("periodic","Periodic probes"),("disabled","No forced probes"),
                                            ("adaptive","Adaptive probes"),("cached","Only on change")]):
                row = data[name,mode]
                y = 520+j*76
                col = TEAL if mode=="cached" else WHITE
                label(draw,(x+25,y),desc,28,col,True)
                label(draw,(x+412,y),str(sum(row[12:15])),29,col,True,"rm")
                label(draw,(x+564,y),f"{row[8]:.2f}",29,col,True,"rm")
        label(draw,(960,893),"One intact pane and three breaches required four builds per client.",34,TEAL,True,"mm")
        label(draw,(960,974),"Clients agreed after recovery. Individual debris paths diverged from continuous play.",28,GREY,anchor="mm")
        pixels = canvas.tobytes()
        for _ in range(6*FPS):
            encoder.stdin.write(pixels)
    if encoder.returncode:
        raise subprocess.CalledProcessError(encoder.returncode, command)
    print("Capture gap, ticks at playback cadence", median(gap), max(gap))
