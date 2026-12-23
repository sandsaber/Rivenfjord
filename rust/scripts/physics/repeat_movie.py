"""Audit and compose two three-client runs of the repeated quay cuts."""
import argparse
import bisect
import csv
from pathlib import Path
import re
import subprocess

from record_live import receipts
from rockfall_report import require

NAMES = ("Mac", "A16", "S26")
CUTS = [(624,110,0), (681,113,1), (720,113,0)]


def audit(folder, wake, rooms=False):
    proof = receipts(folder,NAMES)
    log = (folder/"server.log").read_text()
    require(proof["pairs"] == 261 and "acks=783 " in log and "REJECT" not in log,
            "incomplete receipts")
    peers = dict(re.findall(r'JOIN peer=(\d+) name="(Mac|A16|S26)"',log))
    if rooms:
        requests = re.findall(r"^WALL_REQUEST peer=(\d+) tick=\d+ lot=117 wall=(\d+) at=(\d+)",log,re.M)
        orders = sorted((int(t),int(wall),peers[peer]) for peer,wall,t in requests)
        require(orders == [(450,2,"A16"),(504,1,"S26"),(564,0,"Mac"),(630,3,"Mac")],
                "different room inputs")
        events = re.findall(r"^WALL tick=(\d+) lot=117 wall=\d+ remaining=(\d+) rigid=(\w+)",log,re.M)
        require([(int(t),int(mask),rigid) for t,mask,rigid in events] ==
                [(t,m,str(wake).lower()) for t,m in [(450,11),(504,9),(564,8),(630,0)]],
                "different room releases")
    else:
        requests = re.findall(r"REQUEST peer=(\d+) tick=\d+ lot=(\d+) side=(\d+) at=(\d+)",log)
        orders = sorted((int(t),int(lot),int(side),peers[peer]) for peer,lot,side,t in requests)
        require(orders == [(*cut,name) for cut,name in zip(CUTS,("A16","S26","Mac"))],
                "wrong sender or target")
        events = re.findall(r"^SUPPORT tick=(\d+) lot=\d+ wake=(\w+) woken=(\d+)",log,re.M)
        require([(int(t),flag) for t,flag,_ in events] ==
                [(t,str(wake).lower()) for t,_,_ in CUTS], "wrong server mode")
        require(bool(sum(int(n) for _,_,n in events)) == wake,"wrong activation count")
    town = re.findall(r"^TOWN tick=(\d+) .*?crc=(\w+)",log,re.M)
    require([int(t) for t,_ in town] == list(range(0,781,3)), "incomplete district history")
    captures = {}
    for name in NAMES:
        client = (folder/f"{name}.log").read_text()
        if rooms:
            seen = re.findall(r"CASTLE ROOM tick=(\d+) lot=117 remaining=(\d+)",client)
            require(len(seen)==4 and all(0<=int(at)-int(t)<=9 and mask==expected
                    for (at,mask),(t,expected,_) in zip(seen,events)), "wrong support visibility")
        else:
            seen = re.findall(r"CASTLE BAY tick=(\d+) lot=(\d+) side=(\d+) intact=false",client)
            require(len(seen)==len(CUTS) and all(0 <= int(at)-t <= 9 and (int(i),int(j)) == (lot,side)
                    for (at,i,j),(t,lot,side) in zip(seen,CUTS)), "different visible cuts")
        with (folder/name/"times.csv").open() as stream:
            rows = [tuple(map(int,row)) for row in csv.reader(stream)]
        require(rows[0][1] <= 9 and rows[-1][1] == 780 and all(
            a[0] < b[0] and a[1] <= b[1] for a,b in zip(rows,rows[1:])), "bad timeline")
        captures[name] = rows
    origin = next(ns for ns,t,_ in captures["Mac"] if t >= (630 if rooms else CUTS[0][0]))
    print(folder.name,proof,events)
    return town,origin,captures


def compose(control,repeat,output,rooms=False):
    from PIL import Image,ImageDraw
    from rockfall_movie import BACKGROUND,TEAL,GOLD,WHITE,GREY,label

    runs = [audit(control,False,rooms),audit(repeat,True,rooms)]
    old,new = [r[0] for r in runs]
    first = 150 if rooms else 209
    require(old[:first] == new[:first] and old[first:] != new[first:], "wrong pre-cut comparison")
    cmd = ["ffmpeg","-v","error","-n","-f","rawvideo","-pix_fmt","rgb24","-s","2220x1136",
           "-framerate","30","-i","-","-c:v","libx264","-crf","17","-pix_fmt","yuv420p",
           "-movflags","+faststart",str(output)]
    titles = [(0,"The tower falls across the quays"),(624,"A16 removes the west half of bay 110"),
              (681,"S26 Ultra removes the east half of bay 113"),(720,"Mac cuts the remaining half of bay 113")]
    captions = ("CONTROL    /    Sleeping walls stay fixed","11.2    /    Connected walls wake")
    header = "11.2     +     HARBOUR SUPPORTS"
    if rooms:
        titles = [(0,"Four walls support the upper floor"),(450,"A16 removes the front wall"),
                  (504,"S26 Ultra removes the second wall"),(564,"One wall still holds the room"),
                  (630,"Mac removes the last support"),(706,"The connected room keeps its roof")]
        captions = ("CONTROL    /    Seven separate bodies","11.3    /    One rigid room")
        header = "11.3     +     ROOM COLLAPSE"
    with subprocess.Popen(cmd,stdin=subprocess.PIPE) as encoder:
        for tick in range(270,802,2):
            image = Image.new("RGB",(2220,1136),BACKGROUND)
            draw = ImageDraw.Draw(image)
            slow = 610 <= tick <= 726 if rooms else 608 <= tick <= 780
            label(draw,(36,38),"RIVENFJORD     /     "+header,25,TEAL,True)
            label(draw,(36,94),next(title for t,title in reversed(titles) if tick>=t),43,WHITE,True)
            label(draw,(2184,42),"Jolt    /    60 Hz",26,GREY,anchor="rm")
            label(draw,(2184,94),"0.25x   /   Support cuts" if slow else "1x   /   Live",30,WHITE,True,"rm")
            for row,folder in enumerate((control,repeat)):
                _,origin,captures = runs[row]
                # All three views use the Mac clock, preserving USB lag.
                now = origin+(tick-(630 if rooms else CUTS[0][0]))*10**9//60
                y = 158+row*486
                label(draw,(36,y),captions[row],27,(GOLD,TEAL)[row],True)
                for col,name in enumerate(NAMES):
                    rows = captures[name]
                    _,stamp,idx = rows[bisect.bisect_right([r[0] for r in rows],now)-1]
                    x = 36+col*722
                    with Image.open(folder/name/f"{idx:05d}.jpg") as src:
                        w,h = src.size
                        # Use the same centre crop for all three aspect ratios.
                        scale = 1-.29*min(1,max(0,(tick-392)/76)) if rooms else 1-.22*min(1,max(0,(tick-500)/80))
                        half = h*scale*.882
                        top = h*(.52-.467*scale)
                        view = src.resize((704,374),Image.Resampling.LANCZOS,
                            box=(w/2-half,max(.075*h,top),w/2+half,top+.936*h*scale))
                        image.paste(view,(x,y+30))
                    label(draw,(x,y+432),("Mac","Galaxy A16","Galaxy S26 Ultra")[col],25,WHITE,True)
                    label(draw,(x+704,y+432),f"TICK   {stamp:03}",22,GREY,True,"rm")
            raw = image.tobytes()
            for _ in range(42 if tick == 800 else 4 if slow else 1):
                encoder.stdin.write(raw)
        encoder.stdin.close()
        require(encoder.wait()==0,"encoding failed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("control",type=Path)
    parser.add_argument("repeat",type=Path)
    parser.add_argument("output",type=Path)
    parser.add_argument("--rooms",action="store_true",help="Compare the loose and compound upper storeys")
    args = parser.parse_args()
    compose(args.control,args.repeat,args.output,args.rooms)
