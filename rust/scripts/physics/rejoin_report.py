"""Audit the contact restart against a continuous run and a cold solver."""
import argparse
import csv
from hashlib import sha256
import json
from math import dist
from pathlib import Path
import re

from mine_report import DEVICES
from rejoin_lab import TRIALS, WORLD, validate, require

TICKS = list(range(120,601))
SHOTS = list(range(123,601,3))


def lines(folder, name):
    return (folder/(name+".jsonl")).read_bytes().splitlines()


def episode(row, pair):
    return pair in [[owner.get("Member", {}).get("id") for owner in contact] for contact in row["contacts"]]


def receipts(data, digests, hit):
    validate(data)
    restart = data["trial"] == "restart"
    if restart:
        require(data["joined_at"] == hit and data["lost_at"] == hit-1, "wrong boundary")
    for t, epoch, digest, count, ack in data["frames"]:
        require(digests[t] == digest, "client packet mismatch")
        require(ack == int(t >= hit)+int(t > 360), "early or repeated acknowledgement")
    photos = SHOTS.copy()
    if restart:
        index = sum(t < hit for t in SHOTS)
        photos[index:index] = [-1,-2]
    require(data["photos"] == (photos if data["film"] else []), "bad capture timeline")


def audit(path, film, devices=DEVICES):
    log = path/"restart"
    stop = json.loads((log/"stop.json").read_text())
    require(stop["signal"]==9 and stop["fresh_process"], "process never replaced")
    hit = int((log/"parked").read_text())
    raw = lines(path/"reference", "reference")
    old, new = lines(log,"stop"), lines(log,"resume")
    require(len(raw)==len(TICKS) and len(old)==hit-120 and old+new==raw, "replay drift")
    frames = {t:json.loads(b) for t,b in zip(TICKS, raw)}
    digests = {t:sha256(b).hexdigest() for t,b in zip(TICKS, raw)}
    impact = frames[hit]["contact"]
    pair = impact["pair"]
    require(impact["tick"]==hit and impact["impulse"]>20 and 1<=pair[0]<=4<pair[1]<=16,
            "no moving stone and timber impact")
    require(not episode(frames[hit-1],pair) and episode(frames[hit],pair)
            and episode(frames[hit+1],pair), "no persistent contact")
    require(any(d["last"]["tick"]==hit and d["last"]["impulse"]==impact["impulse"]
                for d in frames[hit]["damage"]), "missing impact record")
    for t,row in frames.items():
        expected = 4+12*(t>180)+12*(t>360)
        require(row["tick"]==t and row["world"]==WORLD and row["applied"]==int(t>180)+int(t>360),
                "out-of-order commands")
        require([b["key"] for b in row["bodies"]] == [{"id":i+1, "generation":1} for i in range(expected)],
                "missing or duplicated debris")
    cold = lines(log,"cold")
    require(len(cold)==len(new) and cold[0]==new[0] and cold[1]!=new[1], "cold control insensitive")
    ledger = []
    for t,record in enumerate(cold,hit):
        other, ref = json.loads(record),frames[t]
        require(other["fluid"] == ref["fluid"] and [b["key"] for b in other["bodies"]] ==
                [b["key"] for b in ref["bodies"]], "invalid cold control")
        error = max(dist(a["position"], b["position"]) for a,b in zip(ref["bodies"],other["bodies"]))
        ledger.append([t,len(ref["bodies"]),len(ref["contacts"]),int(episode(ref,pair)),
                       sum(d["strikes"] for d in ref["damage"]),round(1000*error,6),digests[t]])
    require(any(not r[3] for r in ledger) and max(r[5] for r in ledger)>0, "missing separation or drift")
    clients = {}
    for actor, device in enumerate(devices,1):
        for trial in TRIALS:
            data = json.loads((path/device/trial/"trace.json").read_text())
            require(data["actor"]==actor and data["trial"]==trial and data["film"]==film
                    and data["platform"]==("macOS" if device=="Mac" else "Android"), "wrong client")
            receipts(data,digests,hit)
            clients[device,trial] = data
    return frames, clients, ledger


def collect(root):
    frames, clients, ledger = audit(root/"timing",False)
    captured, film, replay = audit(root/"movie",True)
    require(captured==frames and ledger==replay, "movie changed simulation")
    tables = {"clients":[["device","last_tick","joined_tick","cursor_frames","connection_attempts",
                          "disconnect_to_applied_us","film_gap_us","pending_action","initial_epoch","final_epoch"]],
              "contacts":[["tick","bodies","contact_pairs","impact_pair_reported","strikes",
                           "cold_max_position_error_mm","packet_sha256"], *ledger]}
    for device in DEVICES:
        d=clients[device,"restart"]
        tables["clients"].append([device,d["lost_at"],d["joined_at"],len(d["frames"]),d["retries"],
                                  d["gap_us"],film[device,"restart"]["gap_us"],d["pending_at_loss"],
                                  d["frames"][0][1],d["frames"][-1][1]])
    log = root/"timing/restart"
    def metric(name,key):
        match = re.search(key+r" (\d+)",(log/(name+".log")).read_text())
        require(match, "missing server timer")
        return int(match[1])
    hit = ledger[0][0]
    event = frames[hit]["contact"]
    tables["server"] = [["base_tick","impact_tick","beam","rock","impulse_newton_seconds","save_us","setup_us",
                         "base_bytes","impact_bytes","supervisor_pause_ms","max_cold_error_mm"],
                        [120,hit,*event["pair"],event["impulse"],metric("stop","save_us"),metric("resume","setup_us"),
                         (log/"base.jolt").stat().st_size,(log/"impact.jolt").stat().st_size,
                         json.loads((log/"stop.json").read_text())["launch_delay_ms"],max(r[5] for r in ledger)]]
    return tables,frames,film


def movie(root, tables, frames, film):
    from PIL import Image, ImageDraw, ImageOps
    from mine_movie import NAMES
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    hit = tables["server"][1][1]
    impact = frames[hit]["contact"]
    indices = {k:{t:i for i,t in enumerate(v["photos"])} for k,v in film.items()}

    def picture(device, trial, tick, height=338):
        index = indices[device,trial][tick]
        with Image.open(root/"movie"/device/trial/f"{index:04d}.jpg") as frame:
            require(frame.size==(1280,720), "wrong capture resolution")
            return ImageOps.fit(frame,(600,height),Image.Resampling.LANCZOS)

    def layout(t, title):
        canvas = Image.new("RGB",(1920,1080),BACKGROUND)
        pen = ImageDraw.Draw(canvas)
        label(pen,(40,35),"RIVENFJORD    /    UNDERFLOW     +     JOLT",22,TEAL,True)
        label(pen,(38,88),title,44,WHITE,True)
        label(pen,(1880,40),"ONE AUTHORITY    /    THREE CLIENTS",22,GREY,True,"rm")
        label(pen,(1880,87),f"TICK    {t}   /   600",32,WHITE,True,"rm")
        pen.line((40,130,1880,130),fill="#27424c",width=4)
        pen.line((40,130,40+1840*(t-120)/480,130),fill=TEAL,width=4)
        for col,device in enumerate(DEVICES):
            label(pen,(40+620*col,171),NAMES[device],30,WHITE,True)
        return canvas,pen

    def stop_card(offline):
        t = hit-int(offline)
        title = "Connection lost   /   last accepted frame" if offline else "Reconnected   /   first restored frame"
        image, pen = layout(t,title)
        for col,device in enumerate(DEVICES):
            x = 40+620*col
            image.paste(picture(device,"restart",-1 if offline else -2),(x,216))
            gap = tables["clients"][col+1][5]
            text = "Holding the last pose" if offline else f"Link restored in {gap/1000:.0f} ms"
            label(pen,(x,615),text,32,GOLD if offline else TEAL,True)
        if offline:
            heading = f"The server saved tick {hit} and stopped before sending it."
            note = "The Mac still has an unacknowledged cut. Both phones keep the last complete view."
        else:
            heading = f"Stone {impact['pair'][1]} hit beam {impact['pair'][0]} at {impact['impulse']:.1f} N·s."
            note = "The replacement replayed the contact and acknowledged the retry. No extra debris appeared."
        label(pen,(40,766),heading,40,WHITE,True)
        label(pen,(40,853),note,30,GREY)
        label(pen,(40,990),"Held for inspection. Rejoin times come from the separate run without recording.",25,GREY)
        return image

    titles = [(120,"Loose beams on the middle floor"), (180,"First cut   /   twelve stones fall"),
              (hit,"The same contact continues"), (315,"Approaching the second shaft"),
              (363,"A second cut after reconnection"), (450,"Water reaches the lower gallery")]
    for t in SHOTS:
        if t-3 < hit <= t:
            yield stop_card(True),55
            yield stop_card(False),70
        image, pen = layout(t,next(name for at,name in reversed(titles) if at<=t))
        for col,device in enumerate(DEVICES):
            x = 40+620*col
            for y,trial,tag,tint in [(205,"reference","CONTINUOUS",TEAL),(568,"restart","RESTART TEST",GOLD)]:
                image.paste(picture(device,trial,t),(x,y))
                pen.rectangle((x,y,x+183,y+34),fill=BACKGROUND)
                label(pen,(x+9,y+17),tag,19,tint,True)
        frame = frames[t]
        strikes = sum(d["strikes"] for d in frame["damage"])
        for x,name,value in [(40,"BODIES",len(frame["bodies"])),(402,"CONTACT PAIRS",len(frame["contacts"])),
                             (858,"DAMAGE STRIKES",strikes),(1330,"CONFIRMED CUTS",frame["ack"])]:
            label(pen,(x,954),name,22,GREY,True)
            label(pen,(x,1016),str(value),42,WHITE,True)
        label(pen,(1880,1020),"0.5× playback",23,GREY,anchor="rm")
        yield image,2

    card = Image.new("RGB",(1920,1080),BACKGROUND)
    pen = ImageDraw.Draw(card)
    label(pen,(78,78),"UNDERFLOW    /    RECOVERY AUDIT",26,TEAL,True)
    label(pen,(74,172),"All three clients received every authoritative state",54,WHITE,True)
    for x,title in zip((80,640,1020,1450),("Device","Received","Last → next tick","Rejoin time")):
        label(pen,(x,318),title,32,GREY,True)
    for i,device in enumerate(DEVICES):
        row = tables["clients"][i+1]
        for x,value in zip((80,640,1020,1450),(NAMES[device],f"{row[3]} / 481",f"{hit-1} → {hit}",f"{row[5]/1000:.1f} ms")):
            label(pen,(x,425+i*107),value,39,TEAL if x>80 else WHITE,True)
    error = tables["server"][1][-1]
    label(pen,(80,805),f"Peak position error    /    Cold load   {error:.1f} mm       Replay   0 mm",37,GOLD,True)
    label(pen,(80,902),"Times include the 400 ms restart delay. The clients stayed open during process loss.",28,GREY)
    yield card,102


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root",type=Path)
    parser.add_argument("--save",type=Path,required=True)
    parser.add_argument("--movie",type=Path)
    args = parser.parse_args()
    tables, frames, film = collect(args.root)
    args.save.mkdir(exist_ok=True,parents=True)
    for name,rows in tables.items():
        with (args.save/(name+".csv")).open("w",newline="") as stream:
            csv.writer(stream,lineterminator="\n").writerows(rows)
    if args.movie:
        from nav_movie import encode
        args.movie.parent.mkdir(exist_ok=True,parents=True)
        encode(args.movie,movie(args.root,tables,frames,film))


if __name__=="__main__":
    main()
