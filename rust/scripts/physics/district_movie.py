"""Pair two live harbour captures by arrival time after verifying every receipt."""
import argparse
import csv
from pathlib import Path
import subprocess

from flood_movie import FPS, NAMES, timeline
from record_live import receipts
from rockfall_report import require


def compose(folder, movie, stage):
    from PIL import Image, ImageDraw
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    proof = receipts(folder, NAMES)
    require(proof["pairs"] == 261, "incomplete comparison")
    log = (folder/"server.log").read_text()
    require("CHAIN tick=450 source=109 panel=7 target=108 " in log, "different impact")
    captures = {}
    for name in NAMES:
        with (folder/name/"times.csv").open() as stream:
            rows = [tuple(map(int, row)) for row in csv.reader(stream)]
        require(rows[0][1] <= 9 and rows[-1][1] == 780 and all(
            a[0] < b[0] and a[1] <= b[1] for a, b in zip(rows, rows[1:])), "bad timeline")
        captures[name] = rows
    frames = list(timeline(captures))
    gaps = sorted(abs(a[1]-b[1]) for a,b in frames)
    print(proof, "gap in ticks (median, p95, max)", gaps[len(gaps)//2], gaps[(95*len(gaps)-1)//100], gaps[-1])
    cmd = ["ffmpeg","-v","error","-n","-f","rawvideo","-pix_fmt","rgb24","-s","1920x820",
           "-framerate",str(FPS),"-i","-","-c:v","libx264","-crf","17","-pix_fmt","yuv420p",
           "-movflags","+faststart",str(movie)]
    with subprocess.Popen(cmd, stdin=subprocess.PIPE) as encoder:
        for i,pair in enumerate(frames):
            image = Image.new("RGB",(1920,820),BACKGROUND)
            draw = ImageDraw.Draw(image)
            t = min(row[1] for row in pair)
            slow = 380 <= t <= 510
            event = "The gallery breaks loose" if t >= 102 else "The harbour before impact"
            if t >= 346:
                event = "The tower hits the quay"
            if t >= 450:
                event = "A wall from house 109 strikes house 108"
            if stage != "10.6":
                require("CUT tick=555 lot=108 " in log, "missing second cut")
                if t >= 450:
                    event = "One section stands on its own pier"
                if t >= 555:
                    event = "Test cut removes the remaining pier"
            label(draw,(40,40),f"RIVENFJORD    /    {stage}     +     HARBOUR DISTRICT",23,TEAL,True)
            label(draw,(40,99),event,44,WHITE,True)
            label(draw,(1880,41),"One Jolt server    /    60 Hz",26,GREY,anchor="rm")
            label(draw,(1880,99),"0.5x   /   Impact" if slow else "1x   /   Live",30,WHITE,True,"rm")
            for col, (name,(_,tick,idx)) in enumerate(zip(NAMES,pair)):
                x = 40+col*932
                tint = (GOLD,TEAL)[col]
                label(draw,(x,174),("Mac    /    Metal","Galaxy A16    /    Vulkan")[col],30,tint,True)
                label(draw,(x+908,174),f"TICK    {tick:03}",28,WHITE,True,"rm")
                with Image.open(folder/name/f"{idx:05d}.jpg") as view:
                    # Remove the duplicate in-game HUD. Preserve the same central view.
                    w,h = view.size
                    image.paste(view.resize((908,475),Image.Resampling.LANCZOS,
                                box=((w-h*16/9)/2,h*.07,(w+h*16/9)/2,h)),(x,208))
            label(draw,(40,750),f"{t//3+1} / 261 matching updates",31,WHITE,True)
            label(draw,(1880,750),"Paired by arrival time on the Mac",26,GREY,anchor="rm")
            raw = image.tobytes()
            for _ in range(30 if i == len(frames)-1 else 2 if slow else 1):
                encoder.stdin.write(raw)
        encoder.stdin.close()
        require(encoder.wait()==0,"encoding failed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder",type=Path)
    parser.add_argument("output",type=Path)
    parser.add_argument("stage")
    args = parser.parse_args()
    compose(args.folder,args.output,args.stage)
