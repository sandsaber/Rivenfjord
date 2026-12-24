"""Compare crowd outcomes and the cost of the same initial five seconds on each device."""
import argparse
from collections import Counter
import csv
import json
from pathlib import Path

from flow_lab import CASES, SAMPLES, subset, validate
from nav_lab import WIDTH
from nav_report import FIELDS as ROUTE_FIELDS, summarize
from rockfall_report import require
from walk_report import NAMES, p95

FIELDS = ["policy",*ROUTE_FIELDS,*("moves lanes busiest_lane earlier later largest_delay_s "
                                   "first_five_fps first_five_p95_ms planning_p95_us reversals").split()]


def arrivals(path):
    return [next(i for i,cell in enumerate(person) if cell<WIDTH)/2 for person in zip(*path)]


def movement(path):
    crossings = Counter()
    moves = 0
    for a,b in zip(path,path[1:]):
        for i,j in zip(a,b):
            if i>=WIDTH and i!=j:
                moves += 1
                if i//WIDTH==9 and j//WIDTH==8:
                    crossings[j%WIDTH] += 1
    # Charge all crossings, including any repeated visits to a lane.
    require(sum(crossings.values())>=len(path[0]),"missing crossing")
    return [moves,len(crossings),max(crossings.values())]


def reversals(path):
    count = 0
    for person in zip(*path):
        cells = [p for i,p in enumerate(person) if p>=0 and (not i or p!=person[i-1])]
        count += sum(a==c for a,c in zip(cells,cells[2:]))
    return count


def first_five(frames):
    elapsed = 0
    for i,us in enumerate(frames,1):
        elapsed += us
        if elapsed>=5_000_000:
            return [round(i*1e6/elapsed,2),p95(frames[:i])/1000]
    raise ValueError("short timing window")


def compare(name,data):
    validate(data)
    baseline = subset(data,False)
    for policy in (False,True):
        views = subset(data,policy)
        for ref,run,row in zip(baseline["runs"],views["runs"],summarize(name,views)):
            path = run["trace"]
            require(ref["trace"][0]==path[0],"unequal initial conditions")
            delta = [t-b for t,b in zip(arrivals(path),arrivals(ref["trace"]))]
            yield ["forecast" if policy else "direct",*row,*movement(path),
                   sum(t<0 for t in delta),sum(t>0 for t in delta),max(0,max(delta)),
                   *first_five(run["frames"]),p95(run["planning"]),reversals(path)]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root",type=Path)
    parser.add_argument("--save",type=Path)
    parser.add_argument("--movie",type=Path)
    args = parser.parse_args()
    table = []
    reference = None
    for name in NAMES:
        folder = args.root/name/"flow"
        data = json.loads((folder/"trace.json").read_text())
        table.extend(compare(name,data))
        paths = (data["layout"],[r["trace"] for r in data["runs"]])
        if reference is None:
            reference = paths
        require(reference==paths,"different paths across devices")
        if args.movie:
            require(data["film"] and len(list(folder.glob("*.jpg")))==SAMPLES*len(CASES),"missing frames")
    if args.save:
        with args.save.open("w",newline="") as stream:
            writer = csv.writer(stream,lineterminator="\n")
            writer.writerow(FIELDS)
            writer.writerows(table)
    print(" ".join(FIELDS))
    for row in table:
        print(*row)
    if args.movie:
        from flow_movie import render
        render(args.root,args.movie,[dict(zip(FIELDS,row)) for row in table],reference[1])


if __name__=="__main__":
    main()
