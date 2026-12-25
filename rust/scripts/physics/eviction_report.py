"""Audit the full region replay, interest window and each individual packet receipt."""
import argparse
import csv
from hashlib import sha256
import json
from pathlib import Path
import re

from eviction_lab import DELAY, END, RETURN, SECOND, TRIALS, WORLD, validate, require
from mine_report import DEVICES
from rejoin_report import episode

MODES = ("depart", "bridge", "finish")


def receipts(data, packets, hit):
    validate(data)
    role = data["actor"]
    restart = data["trial"] == "restart"
    shots = []
    previous = None
    gap = 0
    for t, epoch, digest, count, ack, pages in data["frames"]:
        expected = 1+int(t >= hit)+int(t >= SECOND) if restart else 1
        require(epoch == expected and digest == sha256(packets[t]).hexdigest(), "wrong epoch or payload")
        packet = json.loads(packets[t])
        away = hit <= t < RETURN
        require(count == len(packet.get("bodies", [])) and pages == (3 if away else 4)
                and ack == packet["ack"], "wrong published view")
        if previous is not None and previous[1] != epoch:
            require(previous[0] == data["gaps"][gap][0] and t == (
                hit + DELAY*int(role == 1) if epoch == 2 else SECOND), "incorrect return boundary")
            shots.append(-previous[1])
            gap += 1
        if t and t % 3 == 0:
            shots.append(t)
        previous = (t, epoch)
    require(gap == len(data["gaps"]), "missing retry")
    require(data["photos"] == (shots if data["film"] else []), "bad film order")


def audit(path, film, devices=DEVICES):
    log = path/"restart"
    stops = json.loads((log/"stops.json").read_text())
    require(len(stops) == 2 and all(signal == 9 and size > 0 for _, signal, size in stops)
            and stops[1][0] == SECOND, "expected two process deaths")
    hit = stops[0][0]
    require(72 < hit < RETURN-DELAY, "invalid collision time")

    def read(name, ext):
        return (path/("reference" if name == "reference" else "restart")/
                (name+"."+ext)).read_bytes().splitlines()

    trace = read("reference", "jsonl")
    packets = read("reference", "wire")
    require(len(trace) == len(packets) == END+1, "short control")
    for ext, control in [("jsonl", trace), ("wire", packets)]:
        for mode, start, end in zip(MODES, (0,hit,SECOND), (hit,SECOND,END+1)):
            require(read(mode, ext) == control[start:end], "divergence in "+mode+" "+ext)
    owners = [list(map(int, line.split())) for mode in MODES for line in read(mode, "owners")]
    require(len(owners) == END+1, "missing ownership")
    states = [json.loads(line) for line in trace]
    event = states[hit]["journal"]["hit"]
    pair = event["pair"]
    require(event["tick"] == hit and event["impulse"] > 20 and 1 <= pair[0] <= 4 < pair[1] <= 12
            and not episode(states[hit-1], pair) and episode(states[hit], pair)
            and any(d["last"]["tick"] == hit and d["last"]["impulse"] == event["impulse"]
                    for d in states[hit]["damage"]), "missing new stone-on-beam impact")
    ledger = []
    for t, state in enumerate(states):
        hidden = hit <= t < RETURN
        viewers = 0 if hidden else (1 if len(devices)==1 else (3 if t < hit else 7))
        require(owners[t] == [t, viewers, int(not hidden)], "multiple owners or missing eviction")
        expected = [n for n in (48,210,264) if n < t]
        j = state["journal"]
        require(state["tick"] == t and j["world"] == WORLD and j["accepted"] == expected
                and j["hit"] == (event if t >= hit else None) and
                state["ack"] == (len(expected) if t >= hit else 0), "command history changed")
        count = 4+8*int(t>48)+8*int(t>264)
        require([b["key"] for b in state["bodies"]] == [{"id":i+1, "generation":1} for i in range(count)]
                and all(b["tick"] == t for b in state["bodies"]), "lost or duplicate owner")
        require(state["path"] == (48 < t <= 210 or t > 264), "wrong shaft connectivity")
        require(min(state["ml"]) >= 0 and sum(state["ml"]) == 168125000 and state["ml"][3] == 32500000,
                "water balance drift")
        if hidden:
            require(json.loads(packets[t]) == dict(away=True, tick=t, journal=j, ack=state["ack"]),
                    "stale region sent to viewers")
        else:
            require(packets[t] == trace[t], "incomplete live state")
        ledger.append([t, viewers, "archive" if hidden else "live", count, len(state["contacts"]),
                       sum(d["strikes"] for d in state["damage"]), len(expected), state["ack"],
                       int(state["path"]), *state["ml"], sha256(trace[t]).hexdigest()])
    require(states[RETURN]["ml"][2] > states[hit]["ml"][2] and
            states[SECOND]["ml"][0] == states[264]["ml"][0] and states[264]["ml"][1] == 0,
            "water paused or crossed a plug")
    clients = {}
    for actor, device in enumerate(devices, 1):
        for trial in TRIALS:
            data = json.loads((path/device/trial/"trace.json").read_text())
            require(data["actor"] == actor and data["trial"] == trial and data["film"] == film and
                    data["platform"] == ("macOS" if device=="Mac" else "Android"), "wrong device")
            receipts(data, packets, hit)
            clients[device,trial] = data
    return states, clients, ledger


def collect(root):
    states, clients, ledger = audit(root/"timing", False)
    recorded, film, replay = audit(root/"movie", True)
    require(recorded == states and ledger == replay, "recording changed the experiment")
    tables = {"clients":[["device","first_tick","receipts","lost_tick","resumed_tick","pending",
                          "disconnect_to_packet_us","final_epoch"]],
              "ledger":[["tick","viewers_mask","owner","bodies","contacts","strikes","accepted","ack",
                         "path","upper_ml","shaft_ml","lower_ml","side_ml","sha256"], *ledger]}
    for device in DEVICES:
        data = clients[device,"restart"]
        ticks = [row[0] for row in data["frames"]]
        for last, pending, duration in data["gaps"]:
            tables["clients"].append([device,ticks[0],len(ticks),last,ticks[ticks.index(last)+1],
                                      pending,duration,data["frames"][-1][1]])
    path = root/"timing/restart"
    def metric(mode, key):
        match = re.search(key+r" (\d+)", (path/(mode+".log")).read_text())
        require(match, "missing timer")
        return int(match[1])
    tables["server"] = [["tick","signal","checkpoint_bytes","save_and_drop_us","startup_replay_us",
                         "return_with_audit_us"]]
    for i, stop in enumerate(json.loads((path/"stops.json").read_text())):
        tables["server"].append([*stop,metric(MODES[i],"save_us"),metric(MODES[i+1],"setup_us"),
                                  metric("bridge","catchup_us") if not i else ""])
    return tables, states, film


def movie(root, tables, states, clients):
    from PIL import Image, ImageDraw
    from mine_movie import NAMES
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    hit = int(tables["server"][1][0])
    checkpoints = {hit: 1, SECOND: 2}

    def picture(device, trial, key, width):
        i = clients[device,trial]["photos"].index(key)
        with Image.open(root/"movie"/device/trial/f"{i:04d}.jpg") as frame:
            require(frame.size == (1280,720), "wrong capture size")
            height = 338
            return frame.resize((width,height), Image.Resampling.LANCZOS)

    def layout(t, title):
        image = Image.new("RGB",(1920,1080),BACKGROUND)
        pen = ImageDraw.Draw(image)
        label(pen,(40,35),"RIVENFJORD    /    B2     +     RIFT",22,TEAL,True)
        label(pen,(38,87),title,42,WHITE,True)
        label(pen,(1880,38),"NATIVE JOLT    /    60 Hz",22,GREY,True,"rm")
        label(pen,(1880,88),f"TICK    {t:03}   /   {END}",31,WHITE,True,"rm")
        pen.line((40,130,1880,130),fill="#27424c",width=4)
        pen.line((40,130,40+1840*t/END,130),fill=TEAL,width=4)
        columns = []
        devices = DEVICES[:2] if t < RETURN else DEVICES
        width = 600
        for col,device in enumerate(devices):
            x = 40+(width+20)*col
            columns.append((device,x,width))
            label(pen,(x,169),NAMES[device],30,WHITE,True)
            role = ("CONTROLLER","OBSERVER","LATE JOIN")[col]
            label(pen,(x+width,169),role,21,GREY,True,"rm")
        if t < RETURN:
            label(pen,(1280,169),"Galaxy S26 Ultra",30,GREY,True)
            label(pen,(1880,169),"LATE JOIN",21,GREY,True,"rm")
            bottom = 540 if t == hit else 893
            pen.rectangle((1280,200,1880,bottom),fill="#102b35")
            label(pen,(1312,252),"Waiting for the region",32,WHITE,True)
            label(pen,(1312,322),f"First snapshot at tick {RETURN}",28,TEAL,True)
            pen.rectangle((1312,379,1848,387),fill="#31525d")
            pen.rectangle((1312,379,1312+536*t/RETURN,387),fill=TEAL)
            label(pen,(1312,448),"No earlier state on this phone",24,GREY)
            if t != hit:
                row = states[t]
                label(pen,(1312,568),"WATER BALANCE    /    LITRES",22,GREY,True)
                for i,(name,amount) in enumerate(zip(("Reservoir","Shaft","Lower gallery","Isolated pool"),row["ml"])):
                    label(pen,(1312,640+i*58),name,27,WHITE)
                    label(pen,(1848,640+i*58),f"{amount/1000:,.1f}",28,TEAL,True,"rm")
        return image, pen, columns

    scenes = [(0,"Four beams below the reservoir"),(48,"Eight stones fall through the new shaft"),
              (hit,"Region offline    /    The A16 is back first"),
              (hit+DELAY,"The controller retries the first cut"),
              (RETURN,"The region returns and a third client joins"),
              (192,"Closing the shaft from above"),(SECOND,"The plug holds after the second restart"),
              (265,"A new cut releases eight more stones"),(321,"Second impact    /    Twenty bodies")]
    for t in range(3,END+1,3):
        for at, epoch in checkpoints.items():
            if not t-3 < at <= t:
                continue
            title = ("First stop    /    Last viewer leaves at impact" if epoch==1
                     else "Second stop    /    Plug saved before acknowledgement")
            card, draw, columns = layout(at,title)
            for device,x,width in columns:
                card.paste(picture(device,"restart",-epoch,width),(x,210))
                label(draw,(x,610),f"Holding tick {at-1}",29,GOLD,True)
            if epoch==1:
                impact = states[at]["journal"]["hit"]
                text = f"Stone {impact['pair'][1]} hits beam {impact['pair'][0]}    /    {impact['impulse']:.1f} N·s"
                note = "Both terrain pages, debris and the water graph leave memory. The checkpoint owns the region."
            else:
                text = "The Mac will retry command 2. Both observers must receive the sealed shaft."
                note = "The next server verifies the plug, water, damage and body ownership before sending a frame."
            label(draw,(40,748),text,37,WHITE,True)
            label(draw,(40,826),note,29,GREY)
            label(draw,(40,1008),"Actual disconnect frames held for inspection. Restart delays are measured separately.",24,TEAL)
            yield card, 68
        card, draw, columns = layout(t,next(name for at,name in reversed(scenes) if t>=at))
        for device,x,width in columns:
            waiting = device == "Mac" and hit <= t < hit+DELAY
            for y, trial, key, tag, tint in [
                    (200,"reference",t,"CONTINUOUS",TEAL),
                    (555,"restart",-1 if waiting else t,"RECONNECTING" if waiting else "RESTART TEST",GOLD)]:
                card.paste(picture(device,trial,key,width),(x,y))
                draw.rectangle((x,y,x+191,y+32), fill=BACKGROUND)
                label(draw,(x+10,y+16),tag,19,tint,True)
        row = states[t]
        away = hit <= t < RETURN
        values = [("REGION OWNER", "Archive" if away else "Live Jolt"),
                  ("BODIES",str(len(row["bodies"]))),("SHAFT","Open" if row["path"] else "Closed"),
                  ("LOWER POOL",f"{row['ml'][2]/1000:,.1f} L"),("ACKNOWLEDGED",str(row["ack"]))]
        for x,(name,value) in zip((40,454,734,1060,1560),values):
            label(draw,(x,937),name,19,GREY,True)
            label(draw,(x,983),value,37,WHITE,True)
        note = ("Hidden state from verified replay. The viewers receive only a heartbeat." if away
                else "Matched camera ticks. The water cutaway exposes the stones and beams.")
        label(draw,(40,1042),note,23,TEAL)
        label(draw,(1880,1042),"0.5× playback",23,GREY,anchor="rm")
        yield card, 2
        if t==RETURN:
            yield card, 28

    card = Image.new("RGB",(1920,1080),BACKGROUND)
    draw = ImageDraw.Draw(card)
    label(draw,(70,75),"RIVENFJORD    /    B2     +     RECOVERY AUDIT",25,TEAL,True)
    label(draw,(68,160),"361 server states matched the uninterrupted run",54,WHITE,True)
    label(draw,(70,236),"Three commands accepted once each    /    20 bodies    /    168,125 L conserved",33,GREY)
    for x,text in zip((70,541,858,1350),("Device","Receipts","First restart","Second restart")):
        label(draw,(x,390),text,32,GREY,True)
    for i,device in enumerate(DEVICES):
        records = [row for row in tables["clients"][1:] if row[0]==device]
        def delay(row):
            elapsed = row[tables["clients"][0].index("disconnect_to_packet_us")]
            require(elapsed >= 400000, "missing restart delay")
            return f"{elapsed/1000:.0f} ms"
        values = [NAMES[device], str(records[0][2]), delay(records[0]) if i<2 else "Joined at 156",
                  delay(records[-1])]
        for x,value in zip((70,541,858,1350),values):
            label(draw,(x,497+i*108),value,38,WHITE if x==70 else TEAL,True)
    label(draw,(70,875),"Mac skipped 12 off-screen updates. The A16 received every tick. The S26 joined from a full snapshot.",29,WHITE)
    label(draw,(70,955),"Disconnect to first complete packet, including a 400 ms launch delay. Timing excludes recording.",26,GREY)
    yield card, 104


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root",type=Path)
    parser.add_argument("--save",type=Path,required=True)
    parser.add_argument("--movie",type=Path)
    args = parser.parse_args()
    tables, states, film = collect(args.root)
    args.save.mkdir(exist_ok=True,parents=True)
    for name,rows in tables.items():
        with (args.save/(name+".csv")).open("w",newline="") as stream:
            csv.writer(stream,lineterminator="\n").writerows(rows)
    if args.movie:
        from nav_movie import encode
        args.movie.parent.mkdir(exist_ok=True,parents=True)
        encode(args.movie,movie(args.root,tables,states,film))


if __name__=="__main__":
    main()
