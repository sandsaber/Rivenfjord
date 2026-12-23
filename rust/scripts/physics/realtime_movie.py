"""Replay the captured GPU bursts on each device's measured wall clock."""
from bisect import bisect_right
from functools import lru_cache
import subprocess

from PIL import Image, ImageDraw, ImageOps

from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from support_report import DEVICES

NAMES = ["Mac M5 Pro", "Galaxy A16", "Galaxy S26 Ultra"]
PANEL = "#102933"
TRACK = "#29404a"
TITLES = [
    "First burst at native display speed",
    "The next launch uses the previous frame times",
    "Fast camera pan",
    "Back to the near view",
    "Two MiB available for fragments",
    "Power saving requested",
    "A 100 ms stall tests catch-up",
    "The next launch responds to the stall",
]


@lru_cache(maxsize=24)
def picture(path, height):
    with Image.open(path) as image:
        return ImageOps.fit(image.convert("RGB"),(596,height),method=Image.Resampling.LANCZOS)


def sample(root, data, device, index, seconds, height):
    frames = data[device]["runs"][index]["frames"]
    count = bisect_right([f[3] for f in frames],seconds*1e6)
    tick = sum(f[1] for f in frames[:count])
    pos = index*30+max(0,tick//6-1)
    return picture(root/device/f"realtime/{pos:04d}.jpg",height),tick


def heading(title, tag):
    canvas = Image.new("RGB",(1920,1080),BACKGROUND)
    draw = ImageDraw.Draw(canvas)
    label(draw,(42,47),"RIVENFJORD      /      R&D 2.1      +      GPU DEBRIS",26,TEAL,True)
    label(draw,(42,110),title,46,WHITE,True)
    label(draw,(1878,48),tag,28,GREY,True,"rm")
    return canvas, draw


def control(root, data, seconds):
    canvas, draw = heading("Same 180 steps at 30 draws per second",f"Wall time   {seconds:.2f} s")
    for i, device in enumerate(DEVICES):
        x = 42+i*620
        label(draw,(x,186),NAMES[i],33,WHITE,True)
        for k, (title, tint) in enumerate([("One step per draw",GOLD),("Elapsed time",TEAL)]):
            y = 257+389*k
            image, tick = sample(root,data,device,k,seconds,310)
            canvas.paste(image,(x,y+34))
            label(draw,(x,y),title,27,tint,True)
            label(draw,(x+596,y),f"{tick:03d} / 180",26,WHITE,True,"rm")
            draw.rectangle((x,y+344,x+596,y+352),TRACK)
            draw.rectangle((x,y+344,x+596*tick/180,y+352),tint)
    label(draw,(960,1040),"16,384 fragments    /    1.5 s of physics    /    replays follow measured wall time",
          26,GREY,anchor="mm")
    return canvas


def burst(root, data, rows, index, seconds):
    canvas, draw = heading(TITLES[index-2],f"Burst {index-1} / 8     •     0.5× wall time")
    for j in range(8):
        x = 42+j*230
        draw.rectangle((x,155,x+222,163),TRACK)
        if j<=index-2:
            draw.rectangle((x,155,x+222*(1 if j<index-2 else min(1,seconds/1.5)),163),TEAL)
    for i, device in enumerate(DEVICES):
        x = 42+i*620
        row = rows[device,index]
        pic, tick = sample(root,data,device,index,seconds,365)
        canvas.paste(pic,(x,250))
        label(draw,(x,209),NAMES[i],33,WHITE,True)
        label(draw,(x+596,209),f"{int(row['fragments']):,} pieces",26,TEAL,True,"rm")
        draw.rounded_rectangle((x,635,x+596,895),14,PANEL)
        for dx, name, text in [(22,"SIM TIME",f"{tick/120:.2f} s"), (205,"P95",f"{row['p95_us']/1000:.1f} ms"),
                               (411,"FULL FLIGHT",f"{row['flight_us']/1e6:.3f} s")]:
            label(draw,(x+dx,677),name,21,GREY,True)
            label(draw,(x+dx,726),text,33,WHITE,True)
        # Orange shows time due. Teal shows the ticks that actually completed.
        frames = data[device]["runs"][index]["frames"]
        pos = 0
        points = [(x+22,868)]
        for _,n,_,end in frames:
            if end>seconds*1e6:
                break
            pos += n
            points.append((x+22+552*min(1,end/1.56e6),868-98*pos/180))
        draw.line((x+22,868,x+22+552*1.5/1.56,770),GOLD,4)
        if len(points)>1:
            draw.line(points,TEAL,4)
        px,py = points[-1]
        draw.ellipse((px-6,py-6,px+6,py+6),TEAL)
    label(draw,(938,962),"Target clock",29,GOLD,True,"rm")
    label(draw,(982,962),"Completed steps",29,TEAL,True)
    caption = "Sixteen pillars    /    120 Hz physics    /    timings exclude allocation and video capture"
    if index == 8:
        caption = "Peak queued steps     " + "     /     ".join(
            f"{NAMES[i]}    {int(rows[d,index]['peak_pending'])}" for i,d in enumerate(DEVICES))
    label(draw,(960,1030),caption,26,GREY,anchor="mm")
    return canvas


def closing(rows):
    canvas,draw = heading("1.5 seconds of motion", "180 fixed steps")
    for i, device in enumerate(DEVICES):
        x = 42+i*620
        draw.rounded_rectangle((x,211,x+596,865),16,PANEL)
        label(draw,(x+26,276),NAMES[i],38,WHITE,True)
        for j,(name,idx) in enumerate([("One step per draw",0),("Elapsed time",1),("Injected stall",8)]):
            r = rows[device,idx]
            tint = GOLD if not j else TEAL
            y = 382+115*j
            label(draw,(x+25,y),name,29,WHITE,True)
            label(draw,(x+568,y),f"{r['flight_us']/1e6:.3f} s",32,tint,True,"rm")
            draw.rectangle((x+25,y+40,x+568,y+52),TRACK)
            draw.rectangle((x+25,y+40,x+25+543*r["flight_us"]/6.1e6,y+52),tint)
        counts = [int(rows[device,j]["fragments"]) for j in range(2,10)]
        label(draw,(x+25,731),"ADAPTIVE FRAGMENT RANGE",22,GREY,True)
        label(draw,(x+25,792),f"{min(counts):,}  –  {max(counts):,}",35,TEAL,True)
    label(draw,(960,946),"The first two runs used the same 30 Hz pacing. The stall ran at native display speed.",
          30,WHITE,anchor="mm")
    label(draw,(960,1015),"Local effects only    /    separate launches    /    no changes to Jolt authority",25,GREY,anchor="mm")
    return canvas


def render(root,movie,rows,data):
    command = ["ffmpeg","-v","error","-y","-f","rawvideo","-pix_fmt","rgb24","-s","1920x1080",
               "-r","30","-i","-","-an","-c:v","libx264","-crf","17","-pix_fmt","yuv420p",
               "-movflags","+faststart",str(movie)]
    with subprocess.Popen(command,stdin=subprocess.PIPE) as encoder:
        for i in range(186):
            encoder.stdin.write(control(root,data,(i+1)/30).tobytes())
        for index in range(2,10):
            for i in range(96):
                encoder.stdin.write(burst(root,data,rows,index,(i+1)/60).tobytes())
        pixels = closing(rows).tobytes()
        for _ in range(156):
            encoder.stdin.write(pixels)
    if encoder.returncode:
        raise subprocess.CalledProcessError(encoder.returncode,command)
