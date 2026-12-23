"""Three matched viewport captures. Timings come only from the two uncaptured passes."""
import json
import subprocess

from PIL import Image, ImageDraw

from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, font, label
from walk_lab import FILM, SHOTS
from walk_report import NAMES, p95

TITLES = ["Mac M5 Pro","Galaxy A16","Galaxy S26 Ultra"]
TRACK = "#26404a"
PANEL = "#102933"
FPS = 20


def measurements(root):
    results = {}
    for name in NAMES:
        data = json.loads((root/name/"walk"/"trace.json").read_text())
        for mode in (*FILM,"fixed","rigid"):
            frames = [t for run in data["runs"] if run["mode"]==mode for t in run["frames"]]
            results[name,mode] = (len(frames)*1e6/sum(frames),p95(frames)/1000)
    return results


def panel(mode,metrics):
    image = Image.new("RGB",(960,540),BACKGROUND)
    draw = ImageDraw.Draw(image)
    label(draw,(44,48),"RIVENFJORD     /     HARBOUR WALK",24,TEAL,True)
    title = "Camera only" if mode=="camera" else ("1 walker" if mode=="1" else mode+" walkers")
    label(draw,(42,118),title,62,WHITE,True)
    for x,head in [(44,"DEVICE"),(580,"FPS"),(884,"FRAME P95")]:
        label(draw,(x,204),head,22,GREY,True,"lm" if x==44 else "rm")
    for i,name in enumerate(NAMES):
        fps,ms = metrics[name,mode]
        y = 266+64*i
        label(draw,(44,y),TITLES[i],32,WHITE,True)
        label(draw,(580,y),f"{fps:.1f}",35,TEAL,True,"rm")
        label(draw,(884,y),f"{ms:.2f} ms",32,GOLD,True,"rm")
    label(draw,(44,479),"Two measured passes per device   /   video captured separately",23,GREY)
    return image


def summary(metrics):
    canvas = Image.new("RGB",(1920,1080),BACKGROUND)
    draw = ImageDraw.Draw(canvas)
    label(draw,(74,84),"RIVENFJORD     /     HARBOUR WALK",31,TEAL,True)
    label(draw,(72,176),"How much does a crowd add to the frame?",58,WHITE,True)
    label(draw,(74,258),"P95 frame time in milliseconds    /    same city, route and camera",33,GREY)
    for i,name in enumerate(NAMES):
        x = 68+i*600
        draw.rounded_rectangle((x,336,x+576,880),16,PANEL)
        label(draw,(x+32,395),TITLES[i],37,WHITE,True)
        for j,(mode,desc) in enumerate([("camera","Camera only"),("1","1 walker"),("10","10 walkers"),
                                       ("50","50 walkers"),("100","100 walkers"),("rigid","100 poses held")]):
            y = 486+j*64
            tone = TEAL if mode=="100" else WHITE
            label(draw,(x+32,y),desc,31,tone,True)
            label(draw,(x+534,y),f"{metrics[name,mode][1]:.2f}",34,tone,True,"rm")
    label(draw,(960,966),"Held poses follow the same paths with joint animation disabled.",32,GREY,anchor="mm")
    return canvas


def render(root,movie,table):
    metrics = measurements(root)
    profiles = {row[0]:row[1] for row in table}
    cmd = ["ffmpeg","-v","error","-n","-f","rawvideo","-pix_fmt","rgb24","-s","1920x1080",
           "-framerate",str(FPS),"-i","-","-c:v","libx264","-crf","17","-pix_fmt","yuv420p",
           "-movflags","+faststart",str(movie)]
    with subprocess.Popen(cmd,stdin=subprocess.PIPE) as encoder:
        for index,mode in enumerate(FILM):
            card = panel(mode,metrics)
            canvas = Image.new("RGB",(1920,1080),BACKGROUND)
            draw = ImageDraw.Draw(canvas)
            canvas.paste(card,(960,540))
            for sample in range(SHOTS):
                for i,name in enumerate(NAMES):
                    x,y = i%2*960,i//2*540
                    with Image.open(root/name/"walk"/f"{index*SHOTS+sample:04d}.jpg") as frame:
                        if frame.size!=(1280,720):
                            raise ValueError(f"{name} capture size changed")
                        canvas.paste(frame.resize((960,540),Image.Resampling.LANCZOS),(x,y))
                    text = TITLES[i]+"    /    "+profiles[name].upper()
                    draw.rounded_rectangle((x+18,y+16,x+45+draw.textlength(text,font=font(23,True)),y+60),8,BACKGROUND)
                    label(draw,(x+31,y+38),text,23,WHITE,True)
                draw.rectangle((958,0,961,1079),BACKGROUND)
                draw.rectangle((0,538,1919,541),BACKGROUND)
                draw.rectangle((1004,1053,1844,1059),TRACK)
                draw.rectangle((1004,1053,1004+840*(sample+1)/SHOTS,1059),TEAL)
                encoder.stdin.write(canvas.tobytes())
            for _ in range(FPS//2):
                encoder.stdin.write(canvas.tobytes())
        pixels = summary(metrics).tobytes()
        for _ in range(FPS*5):
            encoder.stdin.write(pixels)
    if encoder.returncode:
        raise subprocess.CalledProcessError(encoder.returncode,cmd)
