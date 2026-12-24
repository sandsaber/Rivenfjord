"""Aligned device captures and a common-clock map from verified reservations."""
from PIL import Image, ImageDraw

from flow_lab import ORDER, SAMPLES
from nav_movie import FPS, PANEL, TITLES, encode, maps, status
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from walk_report import NAMES

POLICIES = ("direct","forecast")
HEADINGS = ("Shortest path","Queue forecast")
TONES = (GOLD,TEAL)


def gallery(root,table,traces):
    rows = {(r["device"],r["count"],r["policy"]):r for r in table if r["passage"]=="closed"}
    for index,count in enumerate((1,10,50,100)):
        pair = [traces[ORDER.index((-count,policy))] for policy in (False,True)]
        duration = max(len(path)-1 for path in pair)/2
        canvas = Image.new("RGB",(1920,1080),BACKGROUND)
        draw = ImageDraw.Draw(canvas)
        label(draw,(42,40),"RIVENFJORD     /     HARBOUR CROSSING",24,TEAL,True)
        label(draw,(42,100),f"{count} resident"+("s" if count>1 else ""),48,WHITE,True)
        for col,title in enumerate(TITLES):
            label(draw,(42+620*col,163),title,29,WHITE,True)
        for sample in range(SAMPLES):
            seconds = sample*.05 if sample<40 else 2+(duration-2)*(sample-40)/59
            speed = "real time" if sample<40 else "accelerated"
            draw.rectangle((530,16,1919,134),BACKGROUND)
            label(draw,(1874,48),f"Shared clock    /    {seconds:.1f} s    /    {speed}",28,GREY,anchor="rm")
            for line,policy in enumerate(POLICIES):
                done,waiting,_ = status(pair[line],seconds)
                label(draw,(730+620*line,107),f"{done} arrived    •    {waiting} waiting",31,TONES[line],True)
                y = 198+407*line
                for col,name in enumerate(NAMES):
                    x = 42+620*col
                    row = rows[name,count,policy]
                    folder = root/name/"flow"
                    frame_id = (index*2+line)*SAMPLES+sample
                    with Image.open(folder/f"{frame_id:04d}.jpg") as frame:
                        if frame.size!=(1280,720):
                            raise ValueError(f"{name} capture size changed")
                        canvas.paste(frame.resize((596,335),Image.Resampling.LANCZOS),(x,y))
                    draw.rectangle((x,y+335,x+595,y+389),PANEL)
                    draw.rectangle((x,y+335,x+595*done/count,y+338),TONES[line])
                    label(draw,(x+13,y+364),HEADINGS[line].upper(),20,TONES[line],True)
                    label(draw,(x+310,y+364),f"Finish   {row['last_exit_s']:.1f} s",23,WHITE,True,"mm")
                    label(draw,(x+580,y+364),f"{row['first_five_fps']:.1f} FPS",22,GREY,True,"rm")
            label(draw,(960,1037),"One Jolt collapse    /    FPS from the first five seconds before capture",25,GREY,anchor="mm")
            yield canvas,1
        yield canvas,FPS
    yield from maps(pair,HEADINGS,TONES,(True,True))
    canvas = Image.new("RGB",(1920,1080),BACKGROUND)
    draw = ImageDraw.Draw(canvas)
    label(draw,(74,84),"RIVENFJORD     /     HARBOUR CROSSING",31,TEAL,True)
    label(draw,(72,176),"Last arrival after the passage closes",58,WHITE,True)
    label(draw,(74,258),"Same routes on Mac, A16 and S26 Ultra    /    total waiting in person-seconds",32,GREY)
    for i,desc in enumerate(("PEOPLE","SHORTEST","FORECAST","WAIT BEFORE","WAIT AFTER")):
        label(draw,(108+356*i,383),desc,26,GREY,True)
    for j,count in enumerate((1,10,50,100)):
        a,b = [rows["Mac",count,m] for m in POLICIES]
        y = 480+110*j
        for i,value in enumerate((str(count),f"{a['last_exit_s']:.1f} s",f"{b['last_exit_s']:.1f} s",
                                  f"{a['waits']/2:.1f}",f"{b['waits']/2:.1f}")):
            label(draw,(108+356*i,y),value,44,[WHITE,GOLD,TEAL,GOLD,TEAL][i],True)
    label(draw,(960,963),"Every resident reached the market. No conflicting cell reservations.",30,GREY,anchor="mm")
    yield canvas,5*FPS


def render(root,movie,table,traces):
    encode(movie,gallery(root,table,traces))
