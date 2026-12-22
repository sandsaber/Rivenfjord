"""Compare live castle graphics. Timing runs never capture viewport images."""
import argparse
import json
from pathlib import Path
from math import sin
import re
from statistics import median
import subprocess

from drift_movie import NAMES, audit, recording
from flood_movie import FPS
from rockfall_report import require

RUNS = {"before": ("before", "before2", "before3"), "after": ("after1", "after2", "after3")}


def graphics(folder, name, candidate):
    log = (folder/f"{name}.log").read_text()
    expected = "high" if name == "Mac" or (name == "S26" and candidate) else "low"
    require(f"PROFILE {expected} for {expected}:" in log, "unexpected profile")
    match = re.search(r"CASTLE GRAPHICS (.+)", log)
    if not match:
        # Original 10.2 builds printed the profile but no viewport settings.
        require(folder.name in ("before", "before2"), "missing graphics settings")
        return None
    data = json.loads(match[1])
    require(data["profile"] == expected, "profile readback mismatch")
    high = expected == "high"
    require(data["scale"] == (1 if high else .75) and data["aa"] == int(high)
            and data["shadow_range"] == (100 if high else 42)
            and data["shadow_mode"] == int(high), "wrong quality settings")
    require(data["room_culling"] == (candidate and name == "A16"), "wrong room culling")
    if name != "Mac":
        require(data["height"] == (1080 if high else 720), "unexpected phone viewport")
    return data


def measurements(root, runs_by_mode=RUNS, layout=None):
    results = {}
    for mode, runs in runs_by_mode.items():
        samples = {name: [] for name in NAMES}
        for run in runs:
            folder = root/run
            report, _ = audit(folder)
            meta = json.loads((folder/"frames.json").read_text())
            require(not meta["record"] and report["final_crc32c"] == meta["receipts"]["final_crc32c"],
                    "wrong timing run")
            for name in NAMES:
                graphics(folder, name, mode != "before")
                log = (folder/f"{name}.log").read_text()
                if layout is not None:
                    check_town(meta, log, name, mode, layout)
                row = json.loads(re.search(r"CASTLE PERF (.+)",log)[1])
                require(row == meta[name+"_perf"] and row["variant"] == "drift" and row["elapsed_ms"] > 0
                        and abs(row["frames"]*1000/row["elapsed_ms"]-row["fps"]) < .1,
                        "frame report mismatch")
                samples[name].append(dict(fps=row["fps"], p95=row["frame_ms"][1],
                                          p99=row["frame_ms"][2], worst=row["frame_ms"][3],
                                          over25=round(100*row["over"][0]/row["frames"],2),
                                          draws=row["draw_calls"][0], shadows=row["shadow_calls"][0],
                                          **({"primitives":row["primitives"][0]} if layout is not None else {})))
        results[mode] = {name:{k:median(r[k] for r in rows) for k in rows[0]}
                         for name,rows in samples.items()}
    return results


CITY_RUNS = {mode: tuple(f"{mode}{i}" for i in range(1,4)) for mode in ("bare","full","auto")}


def check_town(meta, log, name, mode, layout):
    data = json.loads(re.search(r"CASTLE TOWN (.+)",log)[1])
    require(data == meta[name+"_town"] and data["mode"] == mode, "wrong city mode")
    if mode == "bare":
        require(data["houses"] == 0, "city in the control")
        return
    require(all(data[k] == layout[k] for k in layout), "city layout mismatch")
    batched = mode in ("auto","impact") and name == "A16"
    require(data["groups"] == (25 if batched else data["houses"]+1), "wrong batching")
    require(data["near"] == (43 if batched else 0), "wrong detail band")
    if batched:
        match = re.search(r"CASTLE MERGE (.+)", log)
        require(match, "missing tile counts")
        merged = json.loads(match[1])
        require(0 < merged["after"] < merged["before"], "no tile reduction")


IMPACT_RUNS = {"impact": ("bench1","bench2","bench3")}


def impacts(folder):
    log = (folder/"server.log").read_text()
    hits = [dict(tick=int(t), lot=int(i), member=int(m), speed=float(v), impulse=float(j))
            for t,i,m,v,j in re.findall(r"BREAK tick=(\d+) lot=(\d+) member=(\d+) speed=([\d.]+) impulse=([\d.]+)",log)]
    require(hits and len({h["lot"] for h in hits}) == len(hits), "missing or repeated impact")
    require(any(90 <= h["member"] <= 102 for h in hits), "no Salt tower contact")
    require(all(h["speed"] >= 1.5 and h["impulse"] >= 1000 for h in hits), "weak contact")
    rows = {}
    for t,hot,active,broken in re.findall(r"TOWN tick=(\d+) hot=(\d+) active=(\d+) broken=(\d+)",log):
        tick = int(t)
        count = sum(h["tick"] <= tick for h in hits)
        live = sum(h["tick"] <= tick < h["tick"]+210 for h in hits)
        require(tick not in rows and live <= min(int(hot),8) and int(hot) <= 24
                and (int(active), int(broken)) == (live, count), "invalid activation")
        rows[tick] = dict(hot=int(hot), active=live, broken=count)
    require(list(rows) == list(range(0,781,3)) and rows[0]["hot"] == 0, "missing town snapshot")
    expected = sorted((h["lot"],h["tick"]) for h in hits)
    panels = {}
    for name in NAMES:
        client = (folder/f"{name}.log").read_text()
        seen = re.findall(r"CASTLE BREAK lot=(\d+) tick=(\d+) panels=(\d+)",client)
        require(sorted((int(i),int(t)) for i,t,_ in seen) == expected, "different damaged lots")
        for i,_,n in seen:
            require(int(n) in (10,14) and panels.setdefault(i,int(n)) == int(n), "panel mismatch")
    return dict(hits=hits, panels=sum(panels.values()), peak_hot=max(r["hot"] for r in rows.values()),
                peak_active=max(r["active"] for r in rows.values()), final_active=rows[780]["active"]), rows


def compare(root, town=False, impact=False):
    folder = root/"session"
    summary, states, frames = recording(folder)
    summary["graphics"] = {name:graphics(folder,name,True) for name in NAMES}
    if town or impact:
        meta = json.loads((folder/"frames.json").read_text())
        layout = {key: meta["Mac_town"][key] for key in ("layout","houses","districts","markets","boats","towers")}
        require(meta["record"] and layout["houses"] > 100, "missing town capture")
        for name in NAMES:
            check_town(meta, (folder/f"{name}.log").read_text(), name, "impact" if impact else "auto", layout)
        summary["town"] = layout
        summary["medians"] = measurements(root, IMPACT_RUNS if impact else CITY_RUNS, layout)
        if impact:
            summary["impact"], counts = impacts(folder)
            summary["trials"] = [impacts(root/name)[0] for name in IMPACT_RUNS["impact"]]
            for tick,row in counts.items():
                states[tick].update(row)
    else:
        summary["medians"] = measurements(root)
    return summary, states, frames



def compose(root, output, town=False, impact=False):
    from PIL import Image, ImageDraw
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    report, states, frames = compare(root,town,impact)
    first = report["impact"]["hits"][0]["tick"] if impact else 0
    (root/"summary.json").write_text(json.dumps(report,indent=2)+"\n")
    colors = [GOLD,TEAL,"#B5C4FF"]
    names = ["Mac M5 Pro", "Galaxy A16", "Galaxy S26 Ultra"]
    cmd = ["ffmpeg","-v","error","-n","-f","rawvideo","-pix_fmt","rgb24","-s","2304x1296",
           "-framerate",str(FPS),"-i","-","-c:v","libx264","-crf","16","-pix_fmt","yuv420p",
           "-movflags","+faststart",str(output)]
    with subprocess.Popen(cmd, stdin=subprocess.PIPE) as encoder:
        for group in frames:
            image = Image.new("RGB",(2304,1296),BACKGROUND)
            draw = ImageDraw.Draw(image)
            t = min(row[1] for row in group)
            state = states[t]
            event = "Castle collapse" if t < 180 else "Inside the cellar"
            if state["upper"]:
                event = "Water breaks through the glass"
            if state["opened"]:
                event = "The east wall gives way"
            if state["opened"] and t >= state["opened"]+80:
                event = "Floating timber and submerged stone"
            title = "10.3       +       GRAPHICS COMPARISON"
            if town:
                title = "10.4       +       HARBOUR TOWN"
                event = ["The harbour approach", "East gate and ridge terraces", "South market district"][min(t//260,2)]
            slow = impact and first-25 <= t < first+90
            if impact:
                title = "10.5       /       THE SALT TOWER"
                event = "The tower falls towards the quays"
                if state["broken"]:
                    event = f'Houses hit    {state["broken"]} / 126       •       Simulating    {state["active"]}'
                if slow:
                    title += "       /       0.5×"
            label(draw,(42,44),"RIVENFJORD     /     "+title,25,TEAL,True)
            label(draw,(42,109),event,50,WHITE,True)
            label(draw,(2262,44),"ONE JOLT SERVER     /     60 Hz",24,GREY,True,"rm")
            label(draw,(2262,110),f"{t//3+1} / 261 matching updates",34,WHITE,True,"rm")
            for i,(name,(_,tick,idx)) in enumerate(zip(NAMES,group)):
                x = 42 + i*748
                color = colors[i]
                settings = report["graphics"][name]
                label(draw,(x,192),names[i],37,color,True)
                label(draw,(x+724,194),f"TICK    {tick:03}",26,WHITE,True,"rm")
                mode = "FXAA" if settings["aa"] else "No AA"
                profile = settings["profile"].upper()
                label(draw,(x,244),f'{profile}     /     {settings["width"]} × {settings["height"]}     /     {settings["scale"]:g}× 3D     /     {mode}',25,GREY)
                with Image.open(root/"session"/name/f"{idx:05d}.jpg") as view:
                    w,h = view.size
                    require((w,h) == (settings["width"],settings["height"]), "capture size changed")
                    # All crops have equal angular width, including on wider phone panels.
                    hw = h*8/9
                    image.paste(view.resize((724,379),Image.Resampling.LANCZOS,
                                box=(w/2-hw,h*.07,w/2+hw,h)),(x,281))
                    # Pan the detail view from the falling beam to the floating crate.
                    room = min(1,max(0,(tick-170)/105))
                    drift = min(1,max(0,(tick-455)/160))
                    cx = w/2 - h*.48*drift
                    cy = h*(.42+.29*room+.05*drift)
                    if town:
                        cx = w/2+h*.38*sin(tick/119.)
                        cy = h*.54
                    if impact:
                        landing = min(1,max(0,(tick-first+35)/95))
                        cx = w/2 - h*(.07+.10*landing)
                        cy = h*(.40+.16*landing)
                    half = hw*.4
                    hh = half*192/724
                    image.paste(view.resize((724,192),Image.Resampling.LANCZOS,
                                box=(cx-half,cy-hh,cx+half,cy+hh)),(x,710))
                label(draw,(x,685),"DETAIL    /    2.5×",20,color,True)
                label(draw,(x+724,685),"CRC    "+states[tick]["crc"],20,GREY,True,"rm")
                draw.rounded_rectangle((x,922,x+724,930),4,"#25414b")
                if tick:
                    draw.rounded_rectangle((x,922,x+round(724*tick/780),930),4,color)
                if impact:
                    values = report["medians"]["impact"][name]
                    for j,(tag,value) in enumerate([("FPS",f'{values["fps"]:.1f}'),
                            ("P95 FRAME",f'{values["p95"]:.1f} ms'),("ACTIVE LOTS",str(states[tick]["hot"]))]):
                        left = x+j*242
                        label(draw,(left,991),tag,22,GREY,True)
                        label(draw,(left,1055),value,39,color,True)
                    continue
                if town:
                    for j,(key,tag) in enumerate([("bare","CASTLE"),("full","FULL CITY"),("auto","FINAL")]):
                        left = x+j*242
                        value = report["medians"][key][name]["fps"]
                        label(draw,(left,991),tag,22,GREY,True)
                        label(draw,(left,1055),f"{value:.1f} FPS",37,color if j == 2 else WHITE,True)
                    continue
                before = report["medians"]["before"][name]
                after = report["medians"]["after"][name]
                for j,(tag,key,fmt) in enumerate([("FPS","fps",".1f"),("P95 FRAME   /   ms","p95",".2f")]):
                    left = x + j*352
                    label(draw,(left,991),tag,22,GREY,True)
                    label(draw,(left,1055),format(before[key],fmt),39,GREY)
                    draw.line((left+121,1055,left+163,1055),color,width=3)
                    draw.line([(left+152,1045),(left+163,1055),(left+152,1065)],color,width=3)
                    label(draw,(left+185,1055),format(after[key],fmt),43,color,True)
            draw.line((42,1129,2262,1129),"#29454e",width=2)
            baseline = f'{report["town"]["houses"]} houses in both city modes' if town else "10.2 baseline to 10.3"
            if impact:
                baseline = "Local collisions     /     " + str(report["impact"]["peak_hot"]) + " of 126 lots at peak"
            label(draw,(42,1180),baseline+"    /    Median of three runs without capture per setting",31,WHITE,True)
            label(draw,(42,1241),"Video paired by frame arrival on the Mac. Each panel shows its latest accepted tick. Mac capped at 60 FPS.",26,GREY)
            raw = image.tobytes()
            encoder.stdin.write(raw)
            if slow:
                encoder.stdin.write(raw)
        for _ in range(60):
            encoder.stdin.write(raw)
        encoder.stdin.close()
        require(encoder.wait()==0,"encoding failed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("output", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--town",action="store_true")
    mode.add_argument("--impact",action="store_true")
    args = parser.parse_args()
    compose(args.root,args.output,args.town,args.impact)
