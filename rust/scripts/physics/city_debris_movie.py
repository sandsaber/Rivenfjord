"""Compose three live captures by host arrival time, leaving timing runs separate."""
from bisect import bisect_right
import csv
from statistics import median
import subprocess

from PIL import Image, ImageDraw

from city_movie import FPS, PANEL, TITLES, TRACK, WIDTH, picture
from city_debris_report import COUNTS, COVER
from drift_movie import NAMES
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from rockfall_report import require


def recording(folder):
    with (folder/"times.csv").open() as stream:
        samples = [tuple(map(int, row)) for row in csv.reader(stream)]
    require(samples and samples[0][1] <= 9 and samples[-1][1]==780 and
            all(a[0]<b[0] and a[1]<=b[1] for a,b in zip(samples,samples[1:])),
            "incomplete or reversed capture")
    return [s[0] for s in samples], samples


def title(tick):
    for start, text in [
        (681,"The cellar keeps filling through three breaches"),
        (582,"The last bearing fails. Each client adds its own debris."),
        (498,"Players remove the last three walls of house 117"),
        (441,"The lower breach opens"),
        (411,"Water enters the castle cellar"),
        (346,"The tower strikes the waterfront"),
        (102,"The gallery breaks away"),
        (0,"One Jolt server, three local debris budgets"),
    ]:
        if tick>=start:
            return text


def render(folder,movie,states,lots,table):
    captures = [recording(folder/name) for name in NAMES]
    now = max(times[0] for times,_ in captures)
    end = max(next(ns for ns,t,_ in samples if t==780) for _,samples in captures)
    p95 = {(row[0],row[1]):row[5]/1000 for row in table}
    command = ["ffmpeg","-v","error","-n","-f","rawvideo","-pix_fmt","rgb24","-s","1920x1080",
               "-r",str(FPS),"-i","-","-an","-c:v","libx264","-crf","17","-pix_fmt","yuv420p",
               "-movflags","+faststart",str(movie)]
    gap = []
    with subprocess.Popen(command,stdin=subprocess.PIPE) as encoder:
        while True:
            sample = [frames[bisect_right(times,now)-1] for times,frames in captures]
            tick = min(s[1] for s in sample)
            spread = max(s[1] for s in sample)-tick
            gap.append(spread)
            speed = .25 if 576<=tick<678 else (.5 if 320<=tick<404 else 1)
            canvas = Image.new("RGB",(1920,1080),BACKGROUND)
            draw = ImageDraw.Draw(canvas)
            label(draw,(42,43),"RIVENFJORD     /     R&D 2.3     +     SHATTERED COAST",25,TEAL,True)
            label(draw,(42,102),title(tick),45,WHITE,True)
            label(draw,(1878,45),f"PLAYBACK    {speed:g}×",25,GREY,True,"rm")
            label(draw,(1878,103),f"Capture gap    {spread} ticks",30,WHITE,True,"rm")
            draw.rectangle((42,151,1878,158),TRACK)
            draw.rectangle((42,151,42+1836*tick/780,158),TEAL)
            for i,(name,(_,at,index)) in enumerate(zip(NAMES,sample)):
                x = 42+620*i
                label(draw,(x,210),TITLES[i],32,WHITE,True)
                label(draw,(x+WIDTH,210),f"TICK   {at:03d}",26,TEAL,True,"rm")
                canvas.paste(picture(folder/name/f"{index:05d}.jpg"),(x,250))
                draw.rounded_rectangle((x,696,x+WIDTH,883),12,PANEL)
                walls = next(mask for t,mask in reversed(COVER) if t<=at)
                for dx,tag,value in [(20,"HOUSES HIT",str(lots[at][2])),
                                     (218,"WALLS LEFT",str(bin(walls).count("1"))),
                                     (410,"CELLAR",f"{states[at]['ml']/1e6:.2f} m³")]:
                    label(draw,(x+dx,740),tag,20,GREY,True)
                    label(draw,(x+dx,792),value,32,WHITE,True)
                label(draw,(x+20,847),"LOCAL BUDGET",20,GREY,True)
                label(draw,(x+WIDTH-20,847),f"{COUNTS[name]:,} pieces",26,GOLD,True,"rm")
            caption = "All clients confirmed the same 261 world states."
            if 582<=tick<681:
                caption = "The GPU fragments have no effect on authoritative collisions or flooding."
            label(draw,(960,946),caption,31,WHITE,True,"mm")
            label(draw,(960,1010),"Live viewport arrivals    /    USB forwarding on Android    /    60 Hz simulation",25,GREY,anchor="mm")
            encoder.stdin.write(canvas.tobytes())
            if now==end:
                break
            now = min(end,now+round(speed*1e9/FPS))
        canvas = Image.new("RGB",(1920,1080),BACKGROUND)
        draw = ImageDraw.Draw(canvas)
        label(draw,(60,85),"RIVENFJORD    /    R&D 2.3",30,TEAL,True)
        label(draw,(60,180),"What did the debris cost during the collapse?",53,WHITE,True)
        label(draw,(60,255),"P95 frame interval    /    1.5 s after support loss    /    separate runs without capture",32,GREY)
        for i,name in enumerate(NAMES):
            x = 42+620*i
            draw.rounded_rectangle((x,348,x+WIDTH,758),16,PANEL)
            label(draw,(x+28,415),TITLES[i],35,WHITE,True)
            for j,(mode,desc) in enumerate([("off","No debris"),("on",f"{COUNTS[name]:,} pieces")]):
                y = 520+j*102
                label(draw,(x+28,y),desc,30,GREY,True)
                label(draw,(x+WIDTH-28,y),f"{p95[mode,name]:.2f} ms",36,TEAL if j else WHITE,True,"rm")
        label(draw,(960,863),"Five houses hit    /    four walls removed    /    three breaches",39,TEAL,True,"mm")
        label(draw,(960,948),"One run per mode. Setup time excluded.",30,GREY,anchor="mm")
        pixels = canvas.tobytes()
        for _ in range(5*FPS):
            encoder.stdin.write(pixels)
    if encoder.returncode:
        raise subprocess.CalledProcessError(encoder.returncode,command)
    print("Capture gap in ticks, median and maximum",median(gap),max(gap))
