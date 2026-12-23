"""Route local residents while the same Jolt room closes the central passage."""
import json
from math import isclose, isfinite
import os
from pathlib import Path

import gallery
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.routes"
CASES = (1,-1,-10,10,50,-50,-100,100)
SAMPLES = 100
WIDTH = 21


def install(demo):
    frames = json.loads(Path(os.environ["RIVEN_NAV_TRACE"]).read_text())
    require(len(frames)==68 and all(len(row)==3 and all(len(p)==7 and
            all(map(isfinite,p)) for p in row) for row in frames),"invalid room poses")
    require(isclose(frames[0][2][1]-frames[-1][2][1],2.55,abs_tol=.05),"wrong gate height")
    configure_scene(demo,"res://tools/nav_lab.tscn")
    path = demo/"tools/nav_lab.gd"
    token = 'const ROOM_TRACE := ""'
    source = path.read_text()
    require(source.count(token)==1,"missing pose injection point")
    path.write_text(source.replace(token,"const ROOM_TRACE := '"+json.dumps(frames,separators=(",",":"))+"'"))


def audit_path(spec, trace):
    n = abs(spec)
    require(1<len(trace)<=101 and all(len(row)==n for row in trace),"incomplete route")
    require(trace[0]==[(13+i//WIDTH)*WIDTH+(10+i*8)%WIDTH for i in range(n)],"wrong origins")
    waits = 0
    via_gate = set()
    for step,(a,b) in enumerate(zip(trace,trace[1:])):
        owners = {p:i for i,p in enumerate(a) if p>=WIDTH}
        targets = set()
        for i,(p,q) in enumerate(zip(a,b)):
            if p<WIDTH:
                require(q==-1,"departed pedestrian reappeared")
                continue
            require(0<=q<WIDTH*18 and q not in targets,"invalid or duplicate destination")
            targets.add(q)
            x,z = q%WIDTH-10,q//WIDTH-8
            require(abs(q%WIDTH-p%WIDTH)+abs(q//WIDTH-p//WIDTH)<=1,"jump or diagonal")
            if abs(z)<=3:
                require(abs(x)>6 or (abs(x)<2 and (spec>0 or step==0)),"entered water or rubble")
                if z==0 and abs(x)<2:
                    via_gate.add(i)
            # Distinct unit grid edges stay at least one cell apart unless
            # they share an endpoint. Only straight following may share one.
            if q!=p and q in owners:
                require(b[owners[q]]-q==q-p,"crossed a turning pedestrian")
            waits += p==q
    require(all(p<WIDTH for p in trace[-1]),"stranded pedestrians")
    require((0 in via_gate)==(spec>0),"lead walker missed the route change")
    return waits, via_gate


def validate(data):
    require(not data["errors"] and data["trial"]=="routes" and data["houses"]==126,"wrong scene")
    require(tuple(r["spec"] for r in data["runs"])==CASES,"incomplete cases")
    for run in data["runs"]:
        lines = run["trace"]
        require(len(lines)==len(run["planning"])+1 and min(run["planning"])>=0,"missing route costs")
        require(run["meshes"]==run["uploads"]==0,"terrain changed during timing")
        require(isclose(run["drop"],2.55 if run["spec"]<0 else 0,abs_tol=.05),"wrong building state")
        frames = run["frames"]
        require(min(frames)>0 and sum(frames[:-1])<(len(lines)-1)*500000<=sum(frames),
                "incomplete clock")
        audit_path(run["spec"],lines)
    return [len(row["trace"])-1 for row in data["runs"]]


if __name__=="__main__":
    gallery.suite(__doc__,("routes",),len(CASES)*SAMPLES*2,install,PACKAGE,["--nav-lab"],
                  "Harbour routes",validate,timeout=600,configurable_port=True,render_all=True,
                  quit_after=None)
