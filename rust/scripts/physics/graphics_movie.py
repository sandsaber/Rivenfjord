"""Compare live castle graphics. Timing runs never capture viewport images."""
import argparse
import json
from pathlib import Path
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


def measurements(root):
    results = {}
    for mode, runs in RUNS.items():
        samples = {name: [] for name in NAMES}
        for run in runs:
            folder = root/run
            report, _ = audit(folder)
            meta = json.loads((folder/"frames.json").read_text())
            require(not meta["record"] and report["final_crc32c"] == meta["receipts"]["final_crc32c"],
                    "wrong timing run")
            for name in NAMES:
                graphics(folder, name, mode == "after")
                log = (folder/f"{name}.log").read_text()
                row = json.loads(re.search(r"CASTLE PERF (.+)",log)[1])
                require(row == meta[name+"_perf"] and row["variant"] == "drift" and row["elapsed_ms"] > 0
                        and abs(row["frames"]*1000/row["elapsed_ms"]-row["fps"]) < .1,
                        "frame report mismatch")
                samples[name].append(dict(fps=row["fps"], p95=row["frame_ms"][1],
                                          p99=row["frame_ms"][2], worst=row["frame_ms"][3],
                                          over25=round(100*row["over"][0]/row["frames"],2),
                                          draws=row["draw_calls"][0], shadows=row["shadow_calls"][0]))
        results[mode] = {name:{k:median(r[k] for r in rows) for k in rows[0]}
                         for name,rows in samples.items()}
    return results


def compare(root):
    folder = root/"session"
    summary, states, frames = recording(folder)
    summary["graphics"] = {name:graphics(folder,name,True) for name in NAMES}
    summary["medians"] = measurements(root)
    return summary, states, frames



def compose(root, output):
    from PIL import Image, ImageDraw
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    report, states, frames = compare(root)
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
            label(draw,(42,44),"RIVENFJORD     /     10.3       +       GRAPHICS COMPARISON",25,TEAL,True)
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
                    half = hw*.4
                    hh = half*192/724
                    image.paste(view.resize((724,192),Image.Resampling.LANCZOS,
                                box=(cx-half,cy-hh,cx+half,cy+hh)),(x,710))
                label(draw,(x,685),"DETAIL    /    2.5×",20,color,True)
                label(draw,(x+724,685),"CRC    "+states[tick]["crc"],20,GREY,True,"rm")
                draw.rounded_rectangle((x,922,x+724,930),4,"#25414b")
                if tick:
                    draw.rounded_rectangle((x,922,x+round(724*tick/780),930),4,color)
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
            label(draw,(42,1180),"10.2 baseline to 10.3    /    Median of three runs without capture per setting",31,WHITE,True)
            label(draw,(42,1241),"Video paired by frame arrival on the Mac. Each panel shows its latest accepted tick. Mac capped at 60 FPS.",26,GREY)
            raw = image.tobytes()
            encoder.stdin.write(raw)
        for _ in range(60):
            encoder.stdin.write(raw)
        encoder.stdin.close()
        require(encoder.wait()==0,"encoding failed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    compose(args.root,args.output)
