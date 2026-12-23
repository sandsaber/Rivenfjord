"""Replay each device at the same simulation step. Timing comes from separate runs."""
from functools import lru_cache
import subprocess

from PIL import Image, ImageDraw, ImageOps

from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from support_report import DEVICES

PANEL = "#102933"
TRACK = "#29404a"
NAMES = {"Mac": "Mac M5 Pro", "A16": "Galaxy A16", "S26": "Galaxy S26 Ultra"}
CHAPTERS = [
    ("Four stone pillars", "64 mm", 4096),
    ("Same volume, eight times as many shards", "32 mm", 32768),
    ("Fine fragments", "16 mm", 262144),
    ("Sixteen simultaneous bursts", "Stress test", 1048576),
    ("Same scene, different budgets", "Profile replay", 0),
]


@lru_cache(maxsize=12)
def picture(path):
    with Image.open(path) as image:
        return ImageOps.fit(image.convert("RGB"), (596, 365), method=Image.Resampling.LANCZOS)


def slide(table):
    image = Image.new("RGB",(1920,1080),BACKGROUND)
    draw = ImageDraw.Draw(image)
    label(draw,(60,67),"RIVENFJORD     /     R&D 2     +     GPU DEBRIS",28,TEAL,True)
    label(draw,(60,149),"How many fragments fit in a frame?",55,WHITE,True)
    label(draw,(60,228),"Measured draws per second    /    180 fixed steps per run    /    capture off",30,GREY)
    for i, (device, title) in enumerate(NAMES.items()):
        x = 42+i*620
        draw.rounded_rectangle((x,300,x+596,867),18,PANEL)
        label(draw,(x+26,358),title,35,WHITE,True)
        for dx, name in [(26,"PILLARS"),(326,"FRAGMENTS"),(562,"FPS")]:
            label(draw,(x+dx,426),name,22,GREY,True,"lm" if dx==26 else "rm")
        for j, count in enumerate([4096,32768,262144,16384,131072,1048576]):
            row = table.get((device,count))
            y = 486+j*62
            if j == 3:
                draw.line((x+25,y-31,x+564,y-31),TRACK,2)
            label(draw,(x+26,y),"4" if j<3 else "16",27,GREY)
            label(draw,(x+326,y),f"{count:,}",29,WHITE,True,"rm")
            rate = f"{row['fps']:.1f}" if row else "Vulkan stopped"
            label(draw,(x+562,y),rate,29 if row else 23,TEAL if row else GOLD,True,"rm")
    label(draw,(960,936),"One 1/120 s physics step per draw. Below 120 FPS the simulation runs in slow motion.",
          30,WHITE,anchor="mm")
    label(draw,(960,1010),"Local visual effects only    /    Jolt retains gameplay authority",26,GREY,anchor="mm")
    return image


def render(movie, rows, shots, decisions):
    table = {(r["device"],r["fragments"]):r for r in rows if r["trial"]!="detail"}
    choices = {d:n for d,scenario,_,n in decisions if scenario=="near"}
    command = ["ffmpeg", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24",
               "-s", "1920x1080", "-r", "30", "-i", "-", "-an", "-c:v", "libx264",
               "-crf", "17", "-pix_fmt", "yuv420p", "-movflags", "+faststart", str(movie)]
    with subprocess.Popen(command, stdin=subprocess.PIPE) as encoder:
        for chapter,(title,description,target) in enumerate(CHAPTERS):
            for frame in range(90):
                image = Image.new("RGB",(1920,1080),BACKGROUND)
                draw = ImageDraw.Draw(image)
                label(draw,(42,41),"RIVENFJORD     /     R&D 2     +     GPU DEBRIS",25,TEAL,True)
                label(draw,(42,104),title,46,WHITE,True)
                label(draw,(1878,44),f"{description}     /     0.25×",27,GREY,True,"rm")
                label(draw,(1878,102),f"Step   {frame*2+1:03d} / 180",29,WHITE,True,"rm")
                for j in range(len(CHAPTERS)):
                    x = 42+j*369
                    draw.rectangle((x,148,x+360,155),TRACK)
                    if j<=chapter:
                        draw.rectangle((x,148,x+360*(1 if j<chapter else (frame+1)/90),155),TEAL)
                for i, device in enumerate(DEVICES):
                    x = 42+620*i
                    count = target or choices[device]
                    failed = (device,count) not in table
                    if failed:
                        count = 131072
                    row = table[device,count]
                    folder, offset, metrics = shots[device,count]
                    tint = GOLD if failed else TEAL
                    label(draw,(x,210),NAMES[device],32,WHITE,True)
                    label(draw,(x+596,210),f"{count:,}    /    {row['pitch_mm']} mm",25,tint,True,"rm")
                    image.paste(picture(folder/f"{frame+offset:04d}.jpg"),(x,248))
                    if failed:
                        draw.rectangle((x,565,x+596,613),PANEL)
                        label(draw,(x+298,590),"1M run failed   /   showing 131,072",25,GOLD,True,"mm")
                    draw.rounded_rectangle((x,634,x+596,885),12,PANEL)
                    for dx, name, value in [(20,"FPS",f"{row['fps']:.1f}"),
                                            (174,"P95",f"{row['p95_us']/1000:.1f} ms"),
                                            (376,"CONTACT PAIRS",f"{metrics[frame*16+1]:,}")]:
                        label(draw,(x+dx,678),name,22,GREY,True)
                        label(draw,(x+dx,731),value,32,WHITE,True)
                    draw.line((x+20,851,x+575,851),TRACK,3)
                    profile = metrics[1::8]
                    peak = max(profile)
                    points = [(x+20+k*555/179,851-72*v/peak) for k,v in enumerate(profile)]
                    draw.line(points,TRACK,4)
                    draw.line(points[:frame*2+1],tint,4)
                    px,py = points[frame*2]
                    draw.ellipse((px-6,py-6,px+6,py+6),fill=tint)
                caption = "Each device shows the same simulation step. FPS and p95 come from uncaptured runs."
                if chapter == 3:
                    caption = "Galaxy A16 lost its Vulkan device at 1,048,576 fragments. Its view uses coarser pieces."
                if not target:
                    caption = "Finest measured pitch fitting a 33.3 ms p95 budget for each device. Offline selection."
                label(draw,(960,944),caption,29,WHITE,True,"mm")
                label(draw,(960,1014),"Contact pairs per step    /    each graph uses its own peak    /    one fixed 1/120 s step per draw",
                      25,GREY,anchor="mm")
                pixels = image.tobytes()
                for _ in range(2):
                    encoder.stdin.write(pixels)
        pixels = slide(table).tobytes()
        for _ in range(180):
            encoder.stdin.write(pixels)
    if encoder.returncode:
        raise subprocess.CalledProcessError(encoder.returncode, command)
