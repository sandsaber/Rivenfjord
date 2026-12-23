"""Compare six-step replay samples. The frame statistics come from the timed passes."""
import json
from pathlib import Path
import subprocess
import sys

from PIL import Image, ImageDraw

from group_lab import rows
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

NAMES = {"Mac":"Mac M5 Pro", "A16":"Galaxy A16", "S26":"Galaxy S26 Ultra"}
MODES = ["Independent contacts","Split on impact","Distant dust"]


def frames(root):
    views = {}
    for key in NAMES:
        folder = root/key/"groups"
        data = json.loads((folder/"trace.json").read_text())
        stats = list(rows(key,data))
        views[key] = (folder, data["runs"], stats)
    for device in [*NAMES, None]:
        for sample in range(30):
            image = Image.new("RGB",(1600,900),BACKGROUND)
            draw = ImageDraw.Draw(image)
            label(draw,(32,46),"RIVENFJORD     /     R&D 2.2     +     GPU DEBRIS",22,TEAL,True)
            label(draw,(1568,46),"1/3 speed     •     step %03d / 180" % ((sample+1)*6),22,GREY,anchor="rm")
            title = NAMES[device]+"    /    16,384 wedges" if device else "Intermediate detail    /    6,912 wedges"
            label(draw,(30,108),title,44,WHITE,True)
            for column,key in enumerate(NAMES):
                folder,runs,stats = views[device or key]
                group = column if device else 3
                x = 30+516*column
                label(draw,(x,186),MODES[column] if device else NAMES[key],28,WHITE,True)
                with Image.open(folder/f"{30*group+sample:04d}.jpg") as frame:
                    image.paste(frame.resize((508,286),Image.Resampling.LANCZOS),(x,222))
                draw.rectangle((x,510,x+507,763),fill="#102933")
                draw.rectangle((x,510,x+507*(sample+1)/30,515),fill=TEAL)
                row = stats[group]
                tick = (sample+1)*6-1
                bodies = runs[group]["replay"][tick*10]
                label(draw,(x+18,552),"CONTACT BODIES" if group!=2 else "BALLISTIC GROUPS",17,GREY,True)
                label(draw,(x+18,600),f"{bodies:,}",40,TEAL,True)
                label(draw,(x+18,664),"FRAME P95    /    FORWARD  +  REVERSE",17,GREY,True)
                label(draw,(x+18,714),f"{row[7]/1000:.2f}   /   {stats[-1-group][7]/1000:.2f} ms",32,GOLD,True)
            label(draw,(32,812),"Two waves, 300 ms apart. Dust skips contacts between pieces." if device
                  else "The middle tier uses split-on-impact groups on all three devices.",24,WHITE)
            label(draw,(32,859),"Viewport replays aligned by simulation step    /    timing excludes setup and capture",20,GREY)
            yield image


def render(root, movie):
    cmd = ["ffmpeg","-v","error","-n","-f","rawvideo","-pix_fmt","rgb24","-s","1600x900",
           "-framerate","20","-i","-","-c:v","libx264","-crf","17","-pix_fmt","yuv420p",
           "-movflags","+faststart",str(movie)]
    with subprocess.Popen(cmd,stdin=subprocess.PIPE) as encoder:
        for image in frames(root):
            encoder.stdin.write(image.tobytes()*3)
        encoder.stdin.close()
        if encoder.wait():
            raise RuntimeError("video encoding failed")


if __name__ == "__main__":
    render(Path(sys.argv[1]), Path(sys.argv[2]))
