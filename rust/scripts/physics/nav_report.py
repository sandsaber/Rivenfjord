"""Verify every reservation and report throughput separately from evacuation time."""
import argparse
import csv
import json
from pathlib import Path
from statistics import median

from nav_lab import audit_path, validate, SAMPLES, CASES, WIDTH
from rockfall_report import require
from walk_report import NAMES, p95

FIELDS = ("device profile count passage arrived via_gate diverted waits last_exit_s frames fps "
          "p95_ms worst_ms initial_us replan_us regular_p95_us terrain_meshes uploads median_exit_s peak_waiting").split()


def summarize(name,data):
    validate(data)
    require(data["platform"]==("macOS" if name=="Mac" else "Android"),"wrong platform")
    gates = {r["spec"]:audit_path(r["spec"],r["trace"])[1] for r in data["runs"]}
    for row in data["runs"]:
        spec = row["spec"]
        times = row["frames"]
        path = row["trace"]
        waits,via = audit_path(spec,path)
        planning = row["planning"]
        arrivals = [next(i for i,cell in enumerate(person) if cell<WIDTH)/2 for person in zip(*path)]
        peak = max(sum(p==q and p>=WIDTH for p,q in zip(a,b)) for a,b in zip(path,path[1:]))
        yield [name,data["profile"],abs(spec),"closed" if spec<0 else "open",
               sum(1 for i in path[-1] if i<WIDTH),len(via),len(gates[abs(spec)]-via),waits,
               (len(path)-1)/2,len(times),round(len(times)*1e6/sum(times),2),
               p95(times)/1000,max(times)/1000,planning[0],planning[1] if spec<0 else 0,
               p95(planning[2:]),row["meshes"],row["uploads"],median(arrivals),peak]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root",type=Path)
    parser.add_argument("--save",type=Path)
    parser.add_argument("--movie",type=Path)
    args = parser.parse_args()
    table = []
    baseline = None
    for name in NAMES:
        folder = args.root/name/"routes"
        data = json.loads((folder/"trace.json").read_text())
        table.extend(summarize(name,data))
        paths = (data["layout"],[r["trace"] for r in data["runs"]])
        if baseline is None:
            baseline = paths
        require(baseline==paths,"different paths on devices")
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
        from nav_movie import render
        render(args.root,args.movie,table)


if __name__=="__main__":
    main()
