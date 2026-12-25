"""Compare both paths on all three devices with a common clock through the fall."""
import json
from math import ceil
import subprocess

from PIL import Image, ImageDraw

from nav_lab import CASES, SAMPLES, WIDTH
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from walk_report import NAMES

TITLES = ["Mac M5 Pro","Galaxy A16","Galaxy S26 Ultra"]
FPS = 20
PANEL = "#102933"


def bottleneck(root):
    # All three traces were checked for equality before rendering.
    data = json.loads((root/"Mac/routes/trace.json").read_text())
    paths = {run["spec"]:run["trace"] for run in data["runs"]}
    yield from maps([paths[100],paths[-100]],("Open passage","Support loss"),(TEAL,GOLD),(False,True))


def status(path, seconds):
    index = min(int(seconds*2),len(path)-1)
    current = path[index]
    done = sum(p<WIDTH for p in current)
    if index==len(path)-1:
        return done,0,[]
    following = path[index+1]
    people = [(a,b) for a,b in zip(current,following) if a>=WIDTH]
    return done,sum(a==b for a,b in people),people


def maps(paths, headings, tones, closures):
    duration = max(len(p)-1 for p in paths)/2
    for i in range(ceil(duration*FPS/3)+1):
        seconds = min(duration,i*3/FPS)
        canvas = Image.new("RGB",(1920,1080),BACKGROUND)
        draw = ImageDraw.Draw(canvas)
        label(draw,(74,66),"100 residents    /    one clock",46,WHITE,True)
        label(draw,(1840,66),f"{seconds:04.1f} s     •     3× playback",32,GREY,True,"rm")
        for col,path in enumerate(paths):
            x = 93+930*col
            done,waiting,people = status(path,seconds)
            label(draw,(x,164),headings[col],34,tones[col],True)
            label(draw,(x+798,164),f"{done} arrived   /   {waiting} waiting",28,WHITE,True,"rm")
            draw.rounded_rectangle((x,218,x+798,902),14,PANEL)
            draw.rectangle((x,232,x+798,242),TEAL)
            for a,b in [(4,9),(12,17)]:
                draw.rectangle((x+a*38,408,x+b*38,674),"#305061")
            if closures[col] and seconds>=.5:
                draw.rectangle((x+342,408,x+456,674),"#ae513b")
            t = (seconds*2)%1
            for a,b in people:
                px = x+19+38*((1-t)*(a%WIDTH)+t*(b%WIDTH))
                py = 237+38*((1-t)*(a//WIDTH)+t*(b//WIDTH))
                draw.ellipse((px-12,py-12,px+12,py+12),GOLD if a==b else WHITE)
            if not people:
                label(draw,(x+399,710),f"All clear at {(len(path)-1)/2:g} s",34,TEAL,True,"mm")
        for j,(tag,color) in enumerate([("Moving",WHITE),("Waiting",GOLD),("No crossing","#6297ba"),
                                        ("Fallen room","#db6d53"),("Exit",TEAL)]):
            x = 140+j*352
            draw.ellipse((x,977,x+25,1002),color)
            label(draw,(x+40,990),tag,28,GREY)
        yield canvas,1


def gallery(root, table):
    rows = {(r[0],r[2],r[3]):r for r in table}
    for count in (1,10,50,100):
        canvas = Image.new("RGB",(1920,1080),BACKGROUND)
        draw = ImageDraw.Draw(canvas)
        label(draw,(42,40),"RIVENFJORD     /     HARBOUR CROSSING",24,TEAL,True)
        label(draw,(42,100),f"{count} pedestrian"+("s" if count>1 else ""),48,WHITE,True)
        for col,name in enumerate(NAMES):
            label(draw,(42+620*col,163),TITLES[col],29,WHITE,True)
        for sample in range(SAMPLES):
            draw.rectangle((584,16,1919,137),BACKGROUND)
            text = "Shared clock    /    last support releases at 0.5 s" if sample<40 else "Each route plays to its own finish    /    accelerated"
            label(draw,(1874,48),text,27,GREY,anchor="rm")
            lead = rows["Mac",count,"closed"]
            note = f"{lead[6]} redirected    /    {lead[4]} reached the market"
            label(draw,(1874,103),note,32,WHITE,True,"rm")
            for line,mode in enumerate(("open","closed")):
                index = CASES.index(count if not line else -count)
                tone = TEAL if not line else GOLD
                y = 198+407*line
                for col,name in enumerate(NAMES):
                    x = 42+620*col
                    row = rows[name,count,mode]
                    folder = root/name/"routes"
                    with Image.open(folder/f"{index*SAMPLES+sample:04d}.jpg") as frame:
                        if frame.size!=(1280,720):
                            raise ValueError(f"{name} capture size changed")
                        canvas.paste(frame.resize((596,335),Image.Resampling.LANCZOS),(x,y))
                    duration = row[8]
                    at = sample*.05 if sample<40 else 2+(duration-2)*(sample-40)/59
                    draw.rectangle((x,y+335,x+595,y+389),PANEL)
                    draw.rectangle((x,y+335,x+595*at/duration,y+338),tone)
                    label(draw,(x+13,y+364),"OPEN" if not line else "COLLAPSE",21,tone,True)
                    label(draw,(x+304,y+364),f"{at:.1f} / {duration:.1f} s",23,WHITE,True,"mm")
                    label(draw,(x+580,y+364),f"{row[10]:.1f} FPS",22,GREY,True,"rm")
            label(draw,(960,1037),"FPS measured without capture    /    time to the last arrival shown per route",25,GREY,anchor="mm")
            yield canvas,1
        yield canvas,FPS
    yield from bottleneck(root)
    canvas = Image.new("RGB",(1920,1080),BACKGROUND)
    draw = ImageDraw.Draw(canvas)
    label(draw,(74,84),"RIVENFJORD     /     HARBOUR CROSSING",31,TEAL,True)
    label(draw,(72,176),"When the central passage closes",58,WHITE,True)
    label(draw,(74,258),"Last arrival in seconds    /    every pedestrian reached an exit on every device",32,GREY)
    for i,desc in enumerate(("PEOPLE","OPEN","COLLAPSE","REDIRECTED","A16 FPS • FALL")):
        label(draw,(126+356*i,383),desc,26,GREY,True)
    for j,count in enumerate((1,10,50,100)):
        a,b = [rows["A16",count,m] for m in ("open","closed")]
        y = 480+110*j
        for i,value in enumerate((str(count),f"{a[8]:.1f}",f"{b[8]:.1f}",str(b[6]),f"{b[10]:.1f}")):
            label(draw,(126+356*i,y),value,44,[WHITE,TEAL,GOLD,WHITE,WHITE][i],True)
    label(draw,(960,963),"Local route decisions    /    one recorded Jolt collapse    /    0.5 s per cell",30,GREY,anchor="mm")
    yield canvas,5*FPS


def render(root,movie,table):
    encode(movie,gallery(root,table))


def encode(movie,frames, *, fps=FPS):
    cmd = ["ffmpeg","-v","error","-n","-f","rawvideo","-pix_fmt","rgb24","-s","1920x1080",
           "-framerate",str(fps),"-i","-","-c:v","libx264","-crf","17","-pix_fmt","yuv420p",
           "-movflags","+faststart",str(movie)]
    with subprocess.Popen(cmd,stdin=subprocess.PIPE) as encoder:
        for image,copies in frames:
            raw = image.tobytes()
            for _ in range(copies):
                encoder.stdin.write(raw)
    if encoder.returncode:
        raise subprocess.CalledProcessError(encoder.returncode,cmd)
