"""Audit city animation traces and separate uncaptured measurements from replays."""
import argparse
import csv
import json
from math import ceil
from pathlib import Path
from statistics import median

from rockfall_report import require
from walk_lab import FILM, SHOTS, validate

NAMES = ("Mac","A16","S26")
FIELDS = ("device profile scale order mode people draws elapsed_us fps median_ms p95_ms worst_ms "
          "over_33ms host_p95_us meshes uploads").split()


def p95(values):
    return sorted(values)[ceil(.95*len(values))-1]


def summary(name, data):
    validate(data)
    require(data["platform"]==("macOS" if name=="Mac" else "Android"),"wrong platform")
    # Viewport.size on Android reports the window, including letterboxing.
    require(min(data["size"])>0 and 0<data["scale"]<=1,"invalid display settings")
    for i,run in enumerate(data["runs"]):
        frames = run["frames"]
        duration = sum(frames)
        yield [name,data["profile"],data["scale"],"forward" if i<len(data["runs"])//2 else "reverse",
               run["mode"],run["count"],len(frames),duration,round(len(frames)*1e6/duration,2),
               median(frames)/1000,p95(frames)/1000,max(frames)/1000,sum(t>33333 for t in frames),
               p95(run["host"]),run["meshes"],run["uploads"]]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root",type=Path)
    parser.add_argument("--save",type=Path)
    parser.add_argument("--movie",type=Path)
    args = parser.parse_args()
    table = []
    layouts = set()
    for name in NAMES:
        folder = args.root/name/"walk"
        data = json.loads((folder/"trace.json").read_text())
        layouts.add(data["layout"])
        if args.movie:
            require(data["film"] and len(list(folder.glob("*.jpg")))==SHOTS*len(FILM),"missing frames")
        table.extend(summary(name,data))
    require(len(layouts)==1,"different city layouts")
    print(" ".join(FIELDS))
    for row in table:
        print(*row)
    if args.save:
        with args.save.open("w",newline="") as stream:
            writer = csv.writer(stream,lineterminator="\n")
            writer.writerow(FIELDS)
            writer.writerows(table)
    if args.movie:
        from walk_movie import render
        render(args.root,args.movie,table)


if __name__=="__main__":
    main()
