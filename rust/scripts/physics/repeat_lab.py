"""Paired tests of directed pedestrian lanes and two Jolt room drops."""
from math import isclose

import gallery
from nav_lab import install as install_motion
from rockfall_report import require

PACKAGE = "org.rivenfjord.crossing"
COUNTS = (1,10,50,100,1000)
SAMPLES = 90
WIDTH = 45
HEIGHT = 54
GATES = ((22,25,1),(15,12,11))


def install(demo):
    install_motion(demo)
    project = demo/"project.godot"
    project.write_text(project.read_text().replace("tools/nav_lab.tscn","tools/repeat_lab.tscn"))


def blocked(cell,step):
    x,z = cell%WIDTH,cell//WIDTH
    return any(abs(z-y)<=3 and abs(x-c)<=6 and (abs(x-c)>=2 or step>=cut)
               for c,y,cut in GATES)


def audit(row):
    n = row["n"]
    path = row["trace"]
    start = [(30+i//WIDTH)*WIDTH+(22+i*17)%WIDTH for i in range(n)]
    labels = [1+max(0,min(WIDTH-1,cell%WIDTH+(i*11)%13-6))//15 for i,cell in enumerate(start)]
    require(12<len(path)<=321 and path[0]==start and labels==row["labels"],"wrong residents")
    require(len(row["planning"])==len(path)-1 and min(row["planning"])>=0,"missing decision")
    frames = row["frames"]
    require(len(frames)==len(row["host"]) and min(frames)>0 and min(row["host"])>=0 and
            sum(frames[:-1])<8_000_000<=sum(frames),"incomplete live window")
    require(row["meshes"]==row["uploads"]==0,"terrain changed")
    prev = start.copy()
    turns = waiting = peak = 0
    arrivals = [0]*n
    for step,(a,b) in enumerate(zip(path,path[1:])):
        require(len(b)==n,"missing walker")
        origins = {p:i for i,p in enumerate(a) if p>=WIDTH}
        targets = set()
        queue = 0
        for i,(p,q) in enumerate(zip(a,b)):
            if p<WIDTH:
                require(q==-1,"departed pedestrian reappeared")
                continue
            require(0<=q<WIDTH*HEIGHT and q not in targets,"duplicate or invalid destination")
            targets.add(q)
            require(not blocked(p,step) and not blocked(q,step),"occupied closure or water")
            dx,dz = q%WIDTH-p%WIDTH,q//WIDTH-p//WIDTH
            require(abs(dx)+abs(dz)<=1,"jump")
            require(not dx or dx==(1 if (p//WIDTH)%2==0 else -1),"wrong lateral direction")
            require(not row["outbound"] or dz<=0,"outbound reversal")
            if p==q:
                queue += 1
            else:
                if q in origins:
                    require(b[origins[q]]-q==q-p,"turn conflict")
                turns += q==prev[i]
                prev[i]=p
            if q<WIDTH:
                require(1+q//15==labels[i],"wrong individual destination")
                arrivals[i]=step+1
        waiting += queue
        peak=max(peak,queue)
    require(min(arrivals)>0 and max(arrivals)==len(path)-1,"incomplete arrivals")
    return turns,waiting,peak,arrivals


def validate(data):
    require(data["trial"]=="crossing" and not data["errors"] and data["houses"]==126
            and isclose(data["drop"],2.55,abs_tol=.05),"wrong town or collapse")
    require([(r["n"],r["outbound"]) for r in data["runs"]]==
            [(n,p) for j,n in enumerate(COUNTS) for p in (bool(j%2),not bool(j%2))],"wrong order")
    return [(len(r["trace"])-1,audit(r)[0]) for r in data["runs"]]


if __name__=="__main__":
    gallery.suite(__doc__,("crossing",),4*len(COUNTS)*SAMPLES,install,PACKAGE,["--repeat-lab"],
                  "Harbour evacuation",validate,timeout=600,configurable_port=True,render_all=True,
                  quit_after=None)
