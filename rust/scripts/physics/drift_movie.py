"""Audit one three-client Jolt run and compose viewports at host arrival time."""
import argparse
import base64
import csv
import json
from math import dist, isfinite
from pathlib import Path
import re
import struct
import subprocess

from flood_movie import FPS, timeline
from record_live import receipts
from rockfall_report import require

NAMES = ("Mac", "A16", "S26")
HEADER = struct.Struct("<10I42f")


def audit(folder):
    report = receipts(folder, NAMES)
    log = (folder/"server.log").read_text()
    require(report["pairs"] == 261 and "acks=783 " in log and "REJECT" not in log, "incomplete run")
    peers = {int(i): name for i, name in re.findall(r'JOIN peer=(\d+) name="(\w+)"', log)}
    wall = re.search(r"SPLIT peer=(\d+) tick=(\d+) .*?member=128\b", log)
    require(wall and peers[int(wall[1])] == "S26", "missing wall strike")
    release = int(wall[2])+1
    rows = {}
    for t, digest, text in re.findall(r"FLOOD tick=(\d+) revision=\d+ hash=(\w+) header=(\S+)", log):
        tick, opened, tank, ml, flow, lift, mask, upper, middle, displaced, *data = HEADER.unpack(
            base64.b64decode(text, validate=True))
        require(int(t) == tick and tick not in rows and tank+ml == 81600000, "invalid water balance")
        require(opened == (release if tick >= release else 0), "release detached from wall")
        require(displaced <= 2600000 and (ml or not displaced), "invalid displacement")
        require(all(map(isfinite, data)), "non-finite pose")
        poses = [data[i:i+7] for i in range(0,42,7)]
        for pose in poses:
            require(abs(sum(v*v for v in pose[3:])-1.) < .001, "invalid rotation")
        require(abs(poses[0][1]*1e6-lift) < 1.1, "wrong crate height")
        if tick and not opened:
            require(poses[3:] == rows[0]["poses"][3:], "early rubble")
        rows[tick] = dict(crc=digest, ml=ml, depth=(ml+displaced)/24e6, displaced=displaced,
                          poses=poses, upper=upper, middle=middle, opened=opened)
    require(list(rows) == list(range(0,781,3)), "missing snapshot")
    end = rows[780]
    require(0 < end["upper"] < end["middle"] < release and end["displaced"] > 0, "missing hits")
    require(all(abs(p[1]-end["depth"]) < .4 for p in end["poses"][:4]), "wood failed to float")
    require(all(p[1] < .45 and p[1]+.3 < end["depth"] for p in end["poses"][4:]), "stone above floor")
    travel = [round(dist(a[:3:2],b[:3:2]),3) for a,b in zip(rows[0]["poses"],end["poses"])]
    require(min(travel[:3]) > .3, "missing horizontal drift")
    report.update(release=release, final_ml=end["ml"], displaced_ml=end["displaced"],
                  horizontal_m=travel, heights_m=[round(p[1],3) for p in end["poses"]])
    for name in NAMES:
        acks = {int(t):h for t,h in re.findall(r'ACK peer=\d+ name="'+name+r'" tick=(\d+) hash=(\w+)',log)}
        require(acks == {t:v["crc"] for t,v in rows.items()}, "incorrect receipts")
        client = (folder/f"{name}.log").read_text()
        require(f"CASTLE SYNC peer={name} tick=780 hash={end['crc']} frames=261" in client
                and "rejected=0" in client and "SCRIPT ERROR" not in client, "client error")
    return report, rows


def recording(folder):
    report, rows = audit(folder)
    cameras = {}
    for name in NAMES:
        with (folder/name/"times.csv").open() as f:
            images = [tuple(map(int, row)) for row in csv.reader(f)]
        require(images[0][1] <= 9 and images[-1][1] == 780 and all(t in rows for _,t,_ in images)
                and all(a[0]<b[0] and a[1]<=b[1] for a,b in zip(images,images[1:])), "bad timeline")
        cameras[name] = images
    frames = list(timeline(cameras, NAMES))
    gaps = sorted(max(t)-min(t) for _,t,_ in (zip(*frame) for frame in frames))
    report.update(captures={k:len(v) for k,v in cameras.items()}, samples=len(frames),
                  gap_ticks=[gaps[len(gaps)//2],gaps[(95*len(gaps)-1)//100],gaps[-1]])
    return report, rows, frames



def compose(folder, output):
    from PIL import Image, ImageDraw
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    report, rows, frames = recording(folder)
    (folder/"timing.json").write_text(json.dumps(report,indent=2)+"\n")
    print(report)
    colors = [GOLD,TEAL,"#B5C4FF"]
    names = ["Mac   /   Metal", "Galaxy A16   /   Vulkan", "Galaxy S26 Ultra   /   Vulkan"]
    cmd = ["ffmpeg","-v","error","-n","-f","rawvideo","-pix_fmt","rgb24","-s","2160x1080",
           "-framerate",str(FPS),"-i","-","-c:v","libx264","-crf","17","-pix_fmt","yuv420p",
           "-movflags","+faststart",str(output)]
    with subprocess.Popen(cmd, stdin=subprocess.PIPE) as encoder:
        for group in frames:
            image = Image.new("RGB",(2160,1080),BACKGROUND)
            draw = ImageDraw.Draw(image)
            t = min(row[1] for row in group)
            gap = max(row[1] for row in group)-t
            state = rows[t]
            event = "A16 starts the castle collapse"
            if state["upper"]:
                event = "Mac breaks the glass near the waterline"
            if state["middle"]:
                event = "A16 opens a second breach"
            if state["opened"]:
                event = "S26 Ultra breaks the wall and releases the debris"
            if state["opened"] and t >= state["opened"]+66:
                event = "Timber rises with the water as stone settles on the floor"
            label(draw,(42,45),"RIVENFJORD     /     10.2       +       CELLAR PHYSICS",24,TEAL,True)
            label(draw,(42,104),event,46,WHITE,True)
            label(draw,(2118,45),"One Jolt server    /    60 Hz",26,GREY,anchor="rm")
            label(draw,(2118,104),f"CAPTURE GAP    {gap} ticks",28,WHITE,True,"rm")
            for i,(name,(_,tick,idx)) in enumerate(zip(NAMES,group)):
                x = 42+i*700
                label(draw,(x,186),names[i],29,colors[i],True)
                label(draw,(x+676,186),f"TICK    {tick:03}",26,WHITE,True,"rm")
                with Image.open(folder/name/f"{idx:05d}.jpg") as view:
                    w,h = view.size
                    image.paste(view.resize((676,353),Image.Resampling.LANCZOS,
                                box=((w-h*16/9)/2,h*.07,(w+h*16/9)/2,h)),(x,218))
                row = rows[tick]
                stats = [("DEPTH",f'{row["depth"]:.2f} m'),
                         ("DISPLACED",f'{row["displaced"]/1000:,.0f} L'),
                         ("STATE CRC",row["crc"])]
                for col,(tag,value) in enumerate(stats):
                    label(draw,(x+222*col,615),tag,21,GREY,True)
                    label(draw,(x+222*col,668),value,37,colors[i],True)
                draw.rounded_rectangle((x,716,x+676,726),5,"#25414b")
                if tick:
                    draw.rounded_rectangle((x,716,x+round(676*tick/780),726),5,colors[i])
            label(draw,(42,802),f"{t//3+1} / 261 matching updates",35,WHITE,True)
            label(draw,(42,860),f'{state["ml"]/1e6:.2f} m³ in the cellar',31,TEAL,True)
            label(draw,(42,927),"Frames paired by arrival time on the Mac.",24,GREY)
            label(draw,(42,970),"Compare checksums at equal ticks.",24,GREY)
            label(draw,(746,795),"HEIGHT ABOVE FLOOR",22,GREY,True)
            series = [("Water",TEAL,lambda row: row["depth"]),
                      ("Beam",GOLD,lambda row: row["poses"][3][1]),
                      ("Stone","#FF917C",lambda row: row["poses"][4][1])]
            for m in range(4):
                y = 1018-m*48
                draw.line((810,y,2118,y),"#23404A",2)
                label(draw,(792,y),f"{m} m",19,GREY,anchor="rm")
            for i,(name,color,read) in enumerate(series):
                label(draw,(1200+i*315,795),f"{name}    {read(state):.2f} m",26,color,True)
                points = [(810+round(1308*k/780),1018-round(48*read(rows[k]))) for k in range(0,t+1,3)]
                if len(points)>1:
                    draw.line(points,fill=color,width=5)
                x,y = points[-1]
                draw.ellipse((x-6,y-6,x+6,y+6),fill=color)
            raw = image.tobytes()
            encoder.stdin.write(raw)
        for _ in range(54):
            encoder.stdin.write(raw)
        encoder.stdin.close()
        require(encoder.wait()==0,"encoding failed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    compose(args.folder,args.output)
