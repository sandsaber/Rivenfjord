"""Pair the excavation and cellar recordings by simulation tick."""
import argparse
import json
from pathlib import Path
import subprocess

from PIL import Image, ImageDraw

from landing_movie import DEVICES
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from rockfall_report import require
from sluice import FRAMES, TRIALS, validate


def caption(rock, tick):
    if rock:
        if tick < 36:
            return "Embedded stone", "The boulder touches the rock bed on both sides of a terrain block boundary."
        if tick < 96:
            return "Partial excavation", "The first cut leaves enough ground contact to hold the stone."
        if tick < 242:
            return "Last support removed", "The rock becomes one rigid body once the terrain collider catches up."
        return "Terrain and rock reloaded", "A ray now passes through the original position and hits the stone below."
    if tick < 44:
        return "Sealed cellar", "A light impact leaves the pane intact. The reservoir holds 81.6 cubic metres."
    if tick < 100:
        return "Above the waterline", "The first hole is open to air. The cellar stays dry."
    if tick < 206:
        return "Below the waterline", "The lower breach admits water. Rising water lifts the wooden crate."
    return "Save reloaded during flow", "Both basins keep the same total volume. The remaining 154 transfers match the uninterrupted run."


def render(folder, records, mode, tick, rate):
    image = Image.new("RGB", (1920,1080), BACKGROUND)
    draw = ImageDraw.Draw(image)
    rock = mode == "rock"
    title, summary = caption(rock, tick)
    name = "EXCAVATION" if rock else "THE FLOODED CELLAR"
    label(draw, (40,41), "RIVENFJORD    /    09.6     +     "+name, 23, TEAL, True)
    label(draw, (40,99), title, 47, WHITE, True)
    label(draw, (1880,46), f"Jolt    /    60 Hz    /    {rate}", 25, GREY, anchor="rm")
    label(draw, (1880,99), f"TICK   {tick:03}     {tick/60:.2f} s", 32, WHITE, True, "rm")
    for col, (device, title) in enumerate(DEVICES.items()):
        x = 40+col*932
        data = records[device,mode]
        row = data["track"][tick]
        label(draw, (x,170), title, 30, WHITE, True)
        if rock:
            state = "Released" if tick >= data["release"] else "Anchored"
        else:
            count = 0 if tick < 44 else len(data["strikes"][int(tick >= 100)]["pieces"])
            state = f"{count} glass fragments"
        label(draw,(x+908,170), state,26,GOLD,True,"rm")
        with Image.open(folder/device/mode/f"{tick//2:04d}.jpg") as frame:
            require(frame.size == (1280,720), "wrong capture resolution")
            image.paste(frame.resize((908,511), Image.Resampling.LANCZOS), (x,202))
        if rock:
            anchors = next(count for t,count in reversed(data["anchors"]) if t <= tick)
            stats = [("CONTACT CELLS",str(anchors)),("HEIGHT",f"{row[1]:.2f} m"),("ROCK VOXELS",f'{data["initial"]:,}')]
            fraction = anchors/data["anchors"][0][1]
        else:
            stats = [("CELLAR DEPTH",f"{row[1]/24e6:.2f} m"),("WATER IN",f"{row[1]/1e6:.2f} m³"),
                     ("CRATE LIFT",f"{max(0,row[3]-data['track'][30][3]):.2f} m")]
            fraction = row[1]/24e6/1.1
        for i,(tag,value) in enumerate(stats):
            label(draw,(x+i*306,766),tag,22,GREY,True)
            label(draw,(x+i*306,825),value,42,TEAL if not i else WHITE,True)
        draw.rounded_rectangle((x,880,x+908,900),8,"#23434b")
        if fraction > 0:
            draw.rounded_rectangle((x,880,x+round(908*fraction),900),8,TEAL)
    label(draw,(40,991),summary,30,WHITE)
    return image.tobytes()


def compose(folder, output):
    records = {}
    for device in DEVICES:
        for mode in TRIALS:
            data = json.loads((folder/device/mode/"trace.json").read_text())
            validate(data)
            require(data["film"] and data["trial"] == mode and data["platform"] ==
                    ("macOS" if device == "Mac" else "Android"), "incorrect recording")
            records[device,mode] = data
    require(len({record["revision"] for record in records.values()}) == 1, "different builds")
    cmd = ["ffmpeg", "-v", "error", "-n", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", "1920x1080",
           "-framerate", "30", "-i", "-", "-c:v", "libx264", "-crf", "17", "-pix_fmt", "yuv420p",
           "-movflags", "+faststart", str(output)]
    with subprocess.Popen(cmd, stdin=subprocess.PIPE) as encoder:
        for mode in TRIALS:
            for tick in range(0, FRAMES, 2):
                slow = (96 <= tick < 180) if mode == "rock" else (42 <= tick < 82 or 98 <= tick < 164)
                raw = render(folder, records, mode, tick, "0.5×" if slow else "1×")
                encoder.stdin.write(raw)
                if slow:
                    encoder.stdin.write(raw)
                if tick in ((26, 76) if mode == "rock" else (30, 82, 202, 358)):
                    still = render(folder, records, mode, tick, "Hold")
                    for _ in range(32):
                        encoder.stdin.write(still)
        encoder.stdin.close()
        require(encoder.wait() == 0, "movie encoding failed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    compose(args.folder, args.output)
