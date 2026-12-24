"""Show both crossing policies with common simulation time and the recorded actors."""
from math import ceil, hypot, radians, tan

from PIL import Image, ImageDraw

from nav_movie import FPS, PANEL, TITLES, encode
from repeat_lab import COUNTS, GATES, SAMPLES, WIDTH
from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label
from walk_report import NAMES

MODES = ("two-way","outbound")
COLOURS = ("#ff735f","#56bdeb","#ffca56")
TONES = (GOLD,TEAL)


def single_crop(path,seconds):
    # Project the walker with the replay camera to keep the single-person
    # pass legible at one sixth of the movie frame.
    def smooth(a,b):
        t = min(1,max(0,(seconds-a)/(b-a)))
        return t*t*(3-2*t)

    def mix(a,b,t):
        return [x+t*(y-x) for x,y in zip(a,b)]

    def unit(v):
        length = hypot(*v)
        return [x/length for x in v]

    def position(cell):
        return [(cell%WIDTH-22)*1.1,1,(cell//WIDTH-26)*1.1]

    i = min(len(path)-2,int(2*seconds))
    p = mix(position(path[i][0]),position(path[i+1][0]),min(1,2*seconds-i))
    a,b = smooth(.5,5),smooth(7,14)
    eye = mix(mix([12,21,30],[6,63,18],a),[-7,60,8],b)
    aim = mix(mix([0,1.4,10],[0,0,1],a),[0,0,-3],b)
    x,y,z = unit([s-t for s,t in zip(aim,eye)])
    u,_,v = unit([-z,0,x])
    dx,dy,dz = [s-t for s,t in zip(p,eye)]
    scale = 360/tan(radians(26))/(x*dx+y*dy+z*dz)
    cx = 640+scale*(dx*u+dz*v)
    cy = 360-scale*(-dx*v*y+dy*(v*x-u*z)+dz*u*y)
    left,top = round(min(768,max(0,cx-256))),round(min(432,max(0,cy-174)))
    return left,top,left+512,top+288


def overview(pair):
    duration = max(len(run["trace"])-1 for run in pair)/2
    for frame in range(ceil(duration*FPS/8)+1):
        seconds = min(duration,frame*8/FPS)
        canvas = Image.new("RGB",(1920,1080),BACKGROUND)
        draw = ImageDraw.Draw(canvas)
        label(draw,(74,66),"1,000 residents   /   three destinations",44,WHITE,True)
        label(draw,(1840,66),f"{seconds:.1f} s     •     8× playback",32,GREY,True,"rm")
        for col,row in enumerate(pair):
            x = 170+col*935
            path = row["trace"]
            step = min(len(path)-1,int(seconds*2))
            t = seconds*2-step
            current = path[step]
            following = path[min(step+1,len(path)-1)]
            arrived = [0]*3
            label(draw,(x,151),MODES[col].upper(),32,TONES[col],True)
            draw.rectangle((x,202,x+630,958),PANEL)
            for i,c in enumerate(COLOURS):
                draw.rectangle((x+210*i,202,x+210*i+209,215),c)
            for gx,gy,at in GATES:
                for dx in (-6,2):
                    draw.rectangle((x+(gx+dx)*14,202+(gy-3)*14,x+(gx+dx+5)*14-1,202+(gy+4)*14-1),"#28516a")
                if seconds>=at/2:
                    draw.rectangle((x+(gx-1)*14,202+(gy-3)*14,x+(gx+2)*14-1,202+(gy+4)*14-1),"#c9b9a2")
            for p,q,zone in zip(current,following,row["labels"]):
                if p<WIDTH:
                    arrived[zone-1]+=1
                    continue
                px = x+7+14*((1-t)*(p%WIDTH)+t*(q%WIDTH))
                py = 209+14*((1-t)*(p//WIDTH)+t*(q//WIDTH))
                draw.ellipse((px-5,py-5,px+5,py+5),COLOURS[zone-1],
                             outline=WHITE if p==q else None,width=1)
            label(draw,(x+630,151),f"{sum(arrived):,} arrived",32,WHITE,True,"rm")
            for j,total in enumerate(arrived):
                label(draw,(x+105+210*j,997),f"{total} / {row['labels'].count(j+1)}",27,COLOURS[j],True,"mm")
        yield canvas,1


def gallery(root,table,runs):
    rows = {(r["device"],r["people"],r["policy"]):r for r in table}
    paths = {(r["n"],r["outbound"]):r for r in runs}
    for index,count in enumerate(COUNTS):
        duration = max(rows["Mac",count,m]["last_exit_s"] for m in MODES)
        canvas = Image.new("RGB",(1920,1080),BACKGROUND)
        draw = ImageDraw.Draw(canvas)
        label(draw,(42,40),"RIVENFJORD     /     MARKET ROUTES",24,TEAL,True)
        label(draw,(42,103),f"{count:,} resident"+("s" if count>1 else ""),48,WHITE,True)
        for col,title in enumerate(TITLES):
            label(draw,(42+620*col,163),title,29,WHITE,True)
        for sample in range(SAMPLES):
            seconds = sample*.125 if sample<60 else 7.5+(duration-7.5)*(sample-60)/29
            draw.rectangle((545,16,1919,134),BACKGROUND)
            event = "Three market exits" if seconds<.5 else ("First passage closes" if seconds<5.5 else
                     ("Second passage closes" if seconds<7.5 else "Route replay to the last arrival"))
            label(draw,(1874,42),f"{event}    /    {seconds:.1f} s",29,WHITE,True,"rm")
            for line,mode in enumerate(MODES):
                y = 198+407*line
                path = paths[count,bool(line)]["trace"]
                step = min(int(seconds*2),len(path)-1)
                done = sum(p<WIDTH for p in path[step])
                label(draw,(755+604*line,106),f"{mode.upper()}    {done:,} arrived",29,TONES[line],True)
                for col,name in enumerate(NAMES):
                    x = 42+620*col
                    row = rows[name,count,mode]
                    folder = root/name/"crossing"
                    frame_id = (index*2+line)*SAMPLES+sample
                    with Image.open(folder/f"{frame_id:04d}.jpg") as frame:
                        if frame.size!=(1280,720):
                            raise ValueError(f"{name} capture size changed")
                        crop = single_crop(path,seconds) if count==1 else None
                        canvas.paste(frame.resize((596,335),Image.Resampling.LANCZOS,box=crop),(x,y))
                    draw.rectangle((x,y+335,x+595,y+389),PANEL)
                    draw.rectangle((x,y+335,x+595*done/count,y+338),TONES[line])
                    label(draw,(x+13,y+364),mode.upper(),20,TONES[line],True)
                    label(draw,(x+302,y+364),f"{row['reversals']} U-turns",23,WHITE,True,"mm")
                    label(draw,(x+580,y+364),f"{row['fps']:.1f} FPS",22,GREY,True,"rm")
            label(draw,(960,1037),"Accelerated replay   /   coats match assigned exits   /   FPS from eight seconds of live play",24,GREY,anchor="mm")
            yield canvas,2 if count==1000 and sample<60 else 1
        yield canvas,FPS//2
    yield from overview([paths[1000,b] for b in (False,True)])
    canvas = Image.new("RGB",(1920,1080),BACKGROUND)
    draw = ImageDraw.Draw(canvas)
    label(draw,(74,84),"RIVENFJORD     /     MARKET ROUTES",31,TEAL,True)
    label(draw,(72,174),"Fewer turns can cost time",61,WHITE,True)
    label(draw,(74,250),"Last arrival in seconds    /    the same two closures on three devices",32,GREY)
    for i,desc in enumerate(("PEOPLE","TWO-WAY","OUTBOUND","TURNS BEFORE","TURNS AFTER")):
        label(draw,(94+358*i,357),desc,26,GREY,True)
    for j,count in enumerate(COUNTS):
        a,b = [rows["Mac",count,m] for m in MODES]
        for i,value in enumerate((f"{count:,}",f"{a['last_exit_s']:.1f} s",f"{b['last_exit_s']:.1f} s",
                                  str(a["reversals"]),str(b["reversals"]))):
            label(draw,(94+358*i,445+92*j),value,44,[WHITE,GOLD,TEAL,GOLD,TEAL][i],True)
    label(draw,(960,964),"Every resident reached their assigned market exit.",33,GREY,anchor="mm")
    yield canvas,5*FPS


def render(root,movie,table,runs):
    encode(movie,gallery(root,table,runs))
