"""Independently replay wall-clock admission and audit GPU energy at step boundaries."""
import argparse
import csv
import json
from math import ceil, isclose
from pathlib import Path

from realtime_lab import PLAN, validate
from rockfall_report import require
from support_report import DEVICES

FIELDS = ("device burst action fragments pitch_mm bytes limit pressure setup_us draws flight_us "
          "p95_us worst_us steps max_batch peak_pending catchup_draws peak_pairs clamps "
          "start_j_kg end_j_kg max_rise_j_kg").split()


def timing(frames, legacy):
    completed = last = peak = 0
    lagged = 0
    catchup = 0
    spans = []
    for elapsed, steps, pending, end in frames:
        require(last <= elapsed <= end and end > last, "invalid clock")
        due = completed+1 if legacy else min(elapsed*120//1_000_000,180)
        require(steps == min(6,due-completed) and pending == due-completed-steps,
                "incorrect step count or debt")
        completed += steps
        if pending:
            lagged += 1
        elif lagged:
            catchup = max(catchup, lagged)
            lagged = 0
        peak = max(peak,pending)
        spans.append(end-last)
        last = end
    require(completed == 180 and not lagged, "incomplete simulation")
    return last, sorted(spans)[ceil(.95*len(spans))-1], max(spans), peak, catchup


def energy(metrics, n):
    require(len(metrics) == 1800, "missing GPU step")
    before, after = metrics[8::10], metrics[9::10]
    require(after[:-1] == before[1:] and min(after+before)>0, "energy boundary mismatch")
    for moving,pairs,hit,floor,clipped,invalid,limited,air,_,_ in zip(*[iter(metrics)]*10):
        require(clipped == invalid == 0 and 0 <= hit <= pairs and
                all(0 <= v <= n for v in (moving, floor, limited, air)), "invalid GPU work")
    require(metrics[0] == n and max(metrics[2::10])>0, "missing impulse")
    scale = 64*n
    rise = max(0,max(b-a for a,b in zip(before,after)))
    return [round(v/scale,6) for v in (before[0], after[-1], rise)]


def choose(capacity, pixel, speed, limit, pressure):
    bound = min(capacity, [131072,16384,2048][pressure])
    minimum = min(128,max(2*pixel,ceil(speed/120)))
    for mm in [16,32,64,128]:
        n = 32*(512//mm)**3
        grid = 512 if n>262144 else (256 if n>32768 else 128)
        size = n*132+64*grid**2+7200
        if n <= bound and mm >= minimum and size <= limit:
            return mm, n, size
    return None


def feedback(capacity, n, p95, peak):
    if p95>33333 or peak>1:
        return max(n//8,2048)
    if p95<=14000 and not peak and n*8>capacity:
        return min(capacity*8,131072)
    return capacity


def audit(device, data):
    validate(data)
    require(data["platform"] == ("macOS" if device=="Mac" else "Android"), "wrong platform")
    capacity = 16384
    rows = []
    for i,row in enumerate(data["runs"]):
        action = row["action"]
        limit, pressure = row["limit"],row["pressure"]
        require(0 < limit <= 32*2**20 and 0<=pressure<=2 and row["coverage"]>=100,
                "missing admission or draw")
        if "sensor" in row:
            status,saver,_,available = data["sensors"][row["sensor"]]
            require(pressure == (2 if saver or action=="saver" else min(status,2)), "thermal mismatch")
            if available:
                expected = min(32*2**20,available*1024//16)
                require(limit == (min(expected,2*2**20) if action=="memory" else expected), "memory mismatch")
        if action=="memory":
            require(limit <= 2*2**20, "memory clamp ignored")
        expected = choose(capacity,row["pixel"],row["speed"],limit,pressure)
        mm,n,size = row["pitch_mm"],row["fragments"],row["buffer_bytes"]
        require(expected == (mm,n,size), "incorrect pre-allocation decision")
        frames = row["frames"]
        wall,p95,worst,peak,catchup = timing(frames,action=="legacy")
        require(p95 == row["p95"], "frame percentile mismatch")
        if action=="stall":
            require(peak>=6 and worst>=100000 and catchup, "injected stall did not recover")
        result = row["result"]
        require(all(isclose(result["state"][k], result["draw"][k*4+3], abs_tol=2e-5)
                    for k in range(3)), "stale GPU transform")
        metrics = result["ticks"]
        energies = energy(metrics,n)
        if data["film"]:
            energy(row["replay"],n)
            require(row["film_coverage"]>=100, "blank film")
        rows.append([device,i,action,n,mm,size,limit,pressure,row["setup_us"],len(frames),wall,
                     p95,worst,180,max(f[1] for f in frames),peak,catchup,max(metrics[1::10]),
                     sum(metrics[6::10]),*energies])
        if i>=2:
            capacity = feedback(capacity,n,p95,peak)
    require(rows[0][3:5] == rows[1][3:5], "unmatched control inputs")
    return rows


def replay(table):
    require(len(table)==len(PLAN)*len(DEVICES), "missing rows")
    profiles = {}
    for i,entry in enumerate(table):
        require(len(entry)==len(FIELDS), "bad columns")
        r = {k:v if k in ("action","device") else float(v) for k,v in zip(FIELDS,entry)}
        d, j = list(DEVICES)[i//len(PLAN)],i%len(PLAN)
        require((r["device"],r["burst"],r["action"])==(d,j,PLAN[j]), "wrong sequence")
        require(r["steps"]==180 and 1<=r["max_batch"]<=6 and r["bytes"]<=r["limit"]
                and r["fragments"]*r["pitch_mm"]**3 == 32*512**3
                and 0 < r["p95_us"] <= r["worst_us"] <= r["flight_us"], "inconsistent run")
        profiles[d,j] = r
        print(f"{d:4} {j} {PLAN[j]:7} {int(r['fragments']):6} {r['flight_us']/1e6:.4f} s "
              f"{r['draws']*1e6/r['flight_us']:5.1f} fps {r['p95_us']/1000:6.2f} ms p95 "
              f"{int(r['peak_pending'])} queued")
    return profiles


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source",type=Path)
    parser.add_argument("--save",type=Path)
    parser.add_argument("--movie",type=Path)
    args = parser.parse_args()
    traces = {}
    if args.source.is_file():
        if args.save or args.movie:
            parser.error("Export requires raw device runs")
        with args.source.open() as stream:
            reader = csv.reader(stream)
            require(next(reader)==FIELDS,"bad header")
            table = list(reader)
    else:
        table = []
        for name in DEVICES:
            folder = args.source/name/"realtime"
            data = json.loads((folder/"trace.json").read_text())
            traces[name] = data
            table.extend(audit(name,data))
            if args.movie:
                require(data["film"] and len(list(folder.glob("*.jpg")))==30*len(PLAN),"missing capture")
    profiles = replay(table)
    if args.save:
        args.save.parent.mkdir(exist_ok=True,parents=True)
        with args.save.open("w",newline="") as stream:
            writer = csv.writer(stream,lineterminator="\n")
            writer.writerow(FIELDS)
            writer.writerows(table)
    if args.movie:
        from realtime_movie import render
        render(args.source,args.movie,profiles,traces)


if __name__ == "__main__":
    main()
