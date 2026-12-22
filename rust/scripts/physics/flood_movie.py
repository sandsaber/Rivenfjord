"""Show simultaneous castle clients by host capture time, preserving USB lag."""
import argparse
import base64
import bisect
import csv
import json
from pathlib import Path
import re
import struct
import subprocess

from record_live import receipts
from rockfall_report import require

NAMES = ("Mac","A16")
FPS = 30


def audit(folder):
    verified = receipts(folder)
    log = (folder/"server.log").read_text()
    require(verified["pairs"] == 261 and "acks=522 " in log and "REJECT" not in log, "incomplete session")
    headers = {}
    multi = "codec=packed4" in log
    pattern = r"FLOOD tick=(\d+) revision=(\d+) hash=(\w+) header=(\S+)"
    for t, version, digest, text in re.findall(pattern,log):
        tick, opened, tank, ml, rate, crate, shape, *hits = struct.unpack("<9I" if multi else "<7I",base64.b64decode(text,validate=True))
        require(tick == int(t) and tick not in headers and tank+ml == 81600000, "invalid water balance")
        require(bool(opened or any(hits)) == bool(shape) == bool(ml) and opened <= tick and rate <= ml, "invalid breach")
        headers[tick] = dict(revision=int(version),crc=digest,opened=opened,ml=ml,crate_um=crate)
        if multi:
            headers[tick].update(upper=hits[0],middle=hits[1],flow_ml=rate,mask=shape)
    require(list(headers) == list(range(0,781,3)), "missing header")
    orders = [(int(t),int(member),int(peer)) for peer,t,member in
              re.findall(r"SPLIT peer=(\d+) tick=(\d+) .*?member=(\d+)",log)]
    peers = {int(i): name for i,name in re.findall(r'JOIN peer=(\d+) name="(Mac|A16)"',log)}
    expected = [(92,"A16"),(128,"Mac")] if multi else [(92,"A16"),(102,"Mac"),(128,"Mac")]
    require([(member,peers[peer]) for t,member,peer in orders] == expected, "wrong inputs")
    if multi:
        hits = [(int(t)+1,int(target),peers[int(peer)]) for peer,t,target in
                re.findall(r"PIERCE peer=(\d+) tick=(\d+) target=(\d+)",log)]
        require([(target,name) for _,target,name in hits] == [(0,"Mac"),(1,"A16")], "wrong glass hits")
        require(hits[0][0] < hits[1][0] < orders[-1][0], "wrong breach order")
        require(len({row["mask"] for row in headers.values()}) == 4, "missing aperture change")
        def jets(name):
            client = (folder/f"{name}.log").read_text()
            require("rejected=0" in client and "SCRIPT ERROR" not in client, "client error")
            return [(int(t),int(mask)) for t,mask in re.findall(r"CASTLE JETS tick=(\d+) mask=(\d+)",client)]
        events = jets("Mac")
        require(events == jets("A16") and [m for _,m in events] == [1,3,7,6], "jets out of sync")
        verified["jets"] = [list(pair) for pair in events]
    opening = orders[-1][0]+1
    for t,row in headers.items():
        require(row["opened"] == (opening if t >= opening else 0) and
                row["revision"] == sum(t > cut for cut,_,_ in orders), "water detached from split")
        if multi:
            for field,(hit,_,_) in zip(("upper","middle"),hits):
                require(row[field] == (hit if t >= hit else 0), "water detached from pane hit")
            row["jets"] = next((mask for start,mask in reversed(events) if t >= start),0)
        require(t == 0 or row["ml"] >= headers[t-3]["ml"], "backwards transfer")
    captures = {}
    for name in NAMES:
        acks = {int(t):h for t,h in re.findall(r'ACK peer=\d+ name="'+name+r'" tick=(\d+) hash=(\w+)',log)}
        require(acks == {t:v["crc"] for t,v in headers.items()}, "incorrect receipts")
        with (folder/name/"times.csv").open() as stream:
            rows = [tuple(map(int,row)) for row in csv.reader(stream)]
        require(rows[0][1] <= 9 and rows[-1][1] == 780 and all(t in headers for _,t,_ in rows)
                and all(a[0] < b[0] and a[1] <= b[1] for a,b in zip(rows,rows[1:])), "bad camera timeline")
        captures[name] = rows
    return verified, headers, captures


def timeline(captures, names=NAMES):
    stamps = {name:[r[0] for r in rows] for name,rows in captures.items()}
    start = max(values[0] for values in stamps.values())
    end = max(next(stamp for stamp,t,_ in rows if t == 780) for rows in captures.values())
    for i in range((end-start)*FPS//10**9+2):
        now = start+i*10**9//FPS
        yield [captures[name][bisect.bisect_right(stamps[name],now)-1] for name in names]


def compose(folder, movie):
    from PIL import Image, ImageDraw
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    verified, headers, captures = audit(folder)
    multi = "jets" in verified
    frames = list(timeline(captures))
    gaps = sorted(abs(a[1]-b[1]) for a,b in frames)
    summary = dict(verified, captures={k:len(v) for k,v in captures.items()},
                   gap_ticks=[gaps[len(gaps)//2],gaps[(95*len(gaps)-1)//100],gaps[-1]],
                   final=headers[780], samples=len(frames))
    print(summary)
    (folder/"timing.json").write_text(json.dumps(summary,indent=2)+"\n")
    cmd = ["ffmpeg","-v","error","-n","-f","rawvideo","-pix_fmt","rgb24","-s","1920x1080",
           "-framerate",str(FPS),"-i","-","-c:v","libx264","-crf","17","-pix_fmt","yuv420p",
           "-movflags","+faststart",str(movie)]
    with subprocess.Popen(cmd, stdin=subprocess.PIPE) as encoder:
        for i,pair in enumerate(frames):
            image = Image.new("RGB",(1920,1080),BACKGROUND)
            draw = ImageDraw.Draw(image)
            t = min(row[1] for row in pair)
            info = headers[t]
            event = ["A16 starts the collapse","A16 breaks the tower joint","Mac detaches the spire",
                     "Mac breaches the east wall"][info["revision"]]
            if multi:
                event = {0: event, 1: "Mac breaks the glass near the waterline", 3: "A16 opens a second breach",
                         7: "Mac breaks the wall and opens the third breach", 6: "The upper opening runs dry"}[info["jets"]]
            elif t > 520:
                event = "Water lifts the cellar crate"
            stage = "10.1" if multi else "10"
            label(draw,(40,40),f"RIVENFJORD    /    {stage}     +     LIVE MULTIPLAYER",23,TEAL,True)
            label(draw,(40,99),event,47,WHITE,True)
            label(draw,(1880,41),"One Jolt server    /    60 Hz",26,GREY,anchor="rm")
            label(draw,(1880,99),f"CAPTURE GAP    {abs(pair[0][1]-pair[1][1])} ticks",30,WHITE,True,"rm")
            for col, (name,(_,tick,idx)) in enumerate(zip(NAMES,pair)):
                x = 40+col*932
                tint = (GOLD,TEAL)[col]
                state = headers[tick]
                label(draw,(x,174),("Mac    /    Metal","Galaxy A16    /    Vulkan")[col],30,tint,True)
                label(draw,(x+908,174),f"TICK    {tick:03}",28,WHITE,True,"rm")
                with Image.open(folder/name/f"{idx:05d}.jpg") as view:
                    # Remove the duplicate in-game HUD. Preserve the same central view.
                    w,h = view.size
                    image.paste(view.resize((908,475),Image.Resampling.LANCZOS,
                                box=((w-h*16/9)/2,h*.07,(w+h*16/9)/2,h)),(x,208))
                stats = [("BODIES",str(25+state["revision"])),("CELLAR",f'{state["ml"]/1e6:.2f} m³'),
                         ("STATE CRC",state["crc"])]
                if multi:
                    stats[0] = ("INFLOW",f'{state["flow_ml"] * 60 / 1e6:.2f} m³/s')
                for n,(tag,value) in enumerate(stats):
                    label(draw,(x+302*n,737),tag,22,GREY,True)
                    label(draw,(x+302*n,798),value,39,tint,True)
                draw.rounded_rectangle((x,856,x+908,871),7,"#25414b")
                if tick:
                    draw.rounded_rectangle((x,856,x+round(908*tick/780),871),7,tint)
            label(draw,(40,946),f"{t//3+1} / 261 matching server updates",38,WHITE,True)
            label(draw,(40,1015),"Paired by arrival time on the Mac. Each view shows the latest update accepted by that client.",27,GREY)
            raw = image.tobytes()
            encoder.stdin.write(raw)
        for _ in range(45):
            encoder.stdin.write(raw)
        encoder.stdin.close()
        require(encoder.wait()==0,"encoding failed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder",type=Path)
    parser.add_argument("output",type=Path)
    args = parser.parse_args()
    compose(args.folder,args.output)
