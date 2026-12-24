"""Audit matched routes and separate the eight-second display window from clearance."""
import argparse
import csv
import json
from pathlib import Path
from statistics import median

from repeat_lab import COUNTS, SAMPLES, audit, validate
from rockfall_report import require
from walk_report import NAMES, p95

FIELDS = ("device profile policy people red blue gold arrived last_exit_s median_exit_s "
          "reversals waits peak_waiting frames fps frame_p95_ms worst_ms pose_p95_us "
          "plan_p95_us first_closure_us second_closure_us plan_max_us meshes uploads").split()


def summarize(name,data):
    results = validate(data)
    require(data["platform"]==("macOS" if name=="Mac" else "Android"),"wrong platform")
    for run,(steps,_) in zip(data["runs"],results):
        rev,waits,peak,arrivals = audit(run)
        frames = run["frames"]
        plan = run["planning"]
        yield [name,data["profile"],"outbound" if run["outbound"] else "two-way",run["n"],
               *[run["labels"].count(i) for i in (1,2,3)],len(arrivals),steps/2,
               median(arrivals)/2,rev,waits,peak,len(frames),round(len(frames)*1e6/sum(frames),2),
               p95(frames)/1000,max(frames)/1000,p95(run["host"]),p95(plan),plan[1],plan[11],
               max(plan),run["meshes"],run["uploads"]]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root",type=Path)
    parser.add_argument("--save",type=Path)
    parser.add_argument("--movie",type=Path)
    args = parser.parse_args()
    table = []
    reference = None
    for name in NAMES:
        folder = args.root/name/"crossing"
        data = json.loads((folder/"trace.json").read_text())
        table.extend(summarize(name,data))
        paths = (data["layout"],[r["trace"] for r in data["runs"]])
        if reference is None:
            reference = paths
        require(reference==paths,"different paths across devices")
        if args.movie:
            require(data["film"] and len(list(folder.glob("*.jpg")))==SAMPLES*len(COUNTS)*2,
                    "missing frames")
    if args.save:
        with args.save.open("w",newline="") as stream:
            writer = csv.writer(stream,lineterminator="\n")
            writer.writerow(FIELDS)
            writer.writerows(table)
    print(" ".join(FIELDS))
    for row in table:
        print(*row)
    if args.movie:
        from crossing_movie import render
        render(args.root,args.movie,[dict(zip(FIELDS,r)) for r in table],data["runs"])


if __name__=="__main__":
    main()
