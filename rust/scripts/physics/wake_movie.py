"""Compare live Mac and A16 views with and without local debris wake-up."""
import argparse
import bisect
import csv
from pathlib import Path
import re
import subprocess

from flood_movie import FPS, NAMES
from record_live import receipts
from rockfall_report import require


def audit(folder, wake):
    proof = receipts(folder,NAMES)
    require(proof["pairs"] == 261, "incomplete receipts")
    log = (folder/"server.log").read_text()
    expected = "wake=true woken=3" if wake else "wake=false woken=0"
    require(log.count("SUPPORT tick=") == 1 and
            "SUPPORT tick=720 lot=113 "+expected+" candidates={113: [0, 2, 3]}" in log,
            "wrong support trial")
    town = re.findall(r"^TOWN tick=(\d+) .*?crc=(\w+)", log, re.M)
    require([int(t) for t,_ in town] == list(range(0,781,3)), "incomplete town history")
    captures = {}
    for name in NAMES:
        client = (folder/f"{name}.log").read_text()
        require(client.count("CASTLE DECK tick=720 intact=false") == 1, "wrong visible deck cut")
        with (folder/name/"times.csv").open() as stream:
            rows = [tuple(map(int,row)) for row in csv.reader(stream)]
        require(rows[0][1] <= 9 and rows[-1][1] == 780 and all(
            a[0] < b[0] and a[1] <= b[1] for a,b in zip(rows,rows[1:])), "bad timeline")
        captures[name] = rows
    # Align the runs at the first Mac receipt in the recording. Keep the
    # A16's actual arrival times relative to that same host clock.
    origin = next(ns for ns,t,_ in captures["Mac"] if t >= 720)
    print(folder.name,proof)
    return town,origin,captures


def compose(fixed, wake, output):
    from PIL import Image,ImageDraw
    from rockfall_movie import BACKGROUND,TEAL,GOLD,WHITE,GREY,label

    runs = [audit(fixed,False),audit(wake,True)]
    old,new = [r[0] for r in runs]
    require(old[:241] == new[:241] and old[241] != new[241], "different initial conditions")
    cmd = ["ffmpeg","-v","error","-n","-f","rawvideo","-pix_fmt","rgb24","-s","1920x1192",
           "-framerate",str(FPS),"-i","-","-c:v","libx264","-crf","17","-pix_fmt","yuv420p",
           "-movflags","+faststart",str(output)]
    with subprocess.Popen(cmd,stdin=subprocess.PIPE) as encoder:
        for tick in range(300,800,2):
            image = Image.new("RGB",(1920,1192),BACKGROUND)
            draw = ImageDraw.Draw(image)
            slow = 702 <= tick <= 780
            label(draw,(42,41),"RIVENFJORD    /    11.1    +    SUPPORT REMOVAL",25,TEAL,True)
            label(draw,(1878,41),"0.25x   /   Deck cut" if slow else "60 Hz   /   Jolt",25,GREY,True,"rm")
            for col,folder in enumerate((fixed,wake)):
                x = 42+col*930
                tint = (GOLD,TEAL)[col]
                label(draw,(x,104),("Before   /   Fixed debris","After   /   Local wake-up")[col],36,tint,True)
                _,origin,captures = runs[col]
                now = origin+(tick-720)*10**9//60
                for row,name in enumerate(NAMES):
                    rows = captures[name]
                    _,stamp,idx = rows[bisect.bisect_right([r[0] for r in rows],now)-1]
                    y = 156+row*514
                    label(draw,(x,y),("Mac    /    Metal","Galaxy A16    /    Vulkan")[row],23,WHITE,True)
                    label(draw,(x+906,y),f"TICK   {stamp:03}",22,GREY,True,"rm")
                    with Image.open(folder/name/f"{idx:05d}.jpg") as src:
                        w,h = src.size
                        view = src.resize((906,468),Image.Resampling.LANCZOS,
                            box=((w-h*16/9)/2,h*.075,(w+h*16/9)/2,h*.993))
                        image.paste(view,(x,y+23))
            raw = image.tobytes()
            for _ in range(42 if tick == 798 else 4 if slow else 1):
                encoder.stdin.write(raw)
        encoder.stdin.close()
        require(encoder.wait()==0,"encoding failed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixed",type=Path)
    parser.add_argument("wake",type=Path)
    parser.add_argument("output",type=Path)
    args = parser.parse_args()
    compose(args.fixed,args.wake,args.output)
