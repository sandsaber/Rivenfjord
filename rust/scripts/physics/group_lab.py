"""Compare independent contacts, breakable groups and ballistic distant dust."""
import csv
from functools import partial
from pathlib import Path
import sys

import gallery
from compute_lab import compile_shader
from debris_lab import oracle
from endurance_lab import receive
from realtime_lab import sample
from realtime_report import timing
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.group22"
CASES = ("loose", "split", "dust", "medium")
PLAN = CASES + CASES[::-1]
FIELDS = "device run mode visible setup_us flight_us draws p95_us worst_us body_steps group_steps launch_groups splits contacts clamps start_j_kg end_j_kg max_rise_j_kg".split()


def install(demo):
    configure_scene(demo, "res://tools/group_lab.tscn")
    compile_shader(demo, "debris.comp", "debris_gpu.gd", "BYTECODE", "-O0",
                   defines=("RIVEN_ENERGY", "RIVEN_GROUPS"))


def audit(ticks, mode, n):
    require(len(ticks) == 1800 and min(ticks)>=0, "missing samples")
    groups = bodies = splits = merges = contacts = clamps = previous = peak = 0
    for step in range(180):
        active, pairs, broken, _, clipped, invalid, limited, joined, before, after = ticks[step*10:step*10+10]
        launched = n//2 if step in (0, 36) else 0
        added = launched//4 if mode != "loose" else 0
        merges += added
        require(joined == merges-splits and 0 <= broken <= joined, "group lifecycle mismatch")
        require(active+3*joined == (n//2 if step<36 else n), "lost or duplicated wedges")
        require(clipped == invalid == 0 and min(before, after)>0, "invalid GPU work")
        if not launched:
            require(previous == before, "energy boundary mismatch")
        if mode == "dust":
            require(pairs == broken == 0, "dust had a contact or split")
        previous = after
        peak = max(peak, (after-before)/(64*(active+3*joined)))
        bodies += active
        groups += joined
        contacts += pairs
        splits += broken
        clamps += limited
    if mode in ("medium", "split"):
        require(splits > 0 and contacts > 0, "missing break-up")
    return [bodies, groups, merges, splits, contacts, clamps,
            round((ticks[8]+ticks[368]-ticks[359])/(64*n),6), round(previous/(64*n),6), round(peak,6)]


def rows(device, data):
    require(not data["errors"] and data["sensors"] and data["trial"]=="groups", "trial failed")
    oracle(data["oracle"])
    require(tuple(r["action"] for r in data["runs"])==PLAN, "missing treatment")
    initial = None
    for i, row in enumerate(data["runs"]):
        mode = row["action"]
        n = 6912 if mode=="medium" else 16384
        require(row["fragments"]==n and row["coverage"]>=100, "missing coverage")
        require(row["mode"] == {"loose":2,"split":3,"dust":4,"medium":3}[mode], "wrong mode")
        ticks = row["result"]["ticks"]
        if mode != "medium":
            launch = (ticks[8], ticks[368]-ticks[359])
            initial = launch if initial is None else initial
            require(launch==initial,"unequal launch energy")
        wall, p95, worst, _, _ = timing(row["frames"], False)
        require(p95==row["p95"], "percentile mismatch")
        if data["film"]:
            audit(row["replay"], mode, n)
            require(row["film_coverage"]>=100, "blank film")
        yield [device,i,mode,n,row["setup_us"],wall,len(row["frames"]),p95,worst,
               *audit(row["result"]["ticks"],mode,n)]


def validate(data):
    return [row[7] for row in rows("local",data)]


if __name__ == "__main__":
    if sys.argv[1:2] == ["--report"]:
        import json
        root = Path(sys.argv[2])
        writer = csv.writer(sys.stdout,lineterminator="\n")
        writer.writerow(FIELDS)
        for label in ("Mac","A16","S26"):
            trace = json.loads((root/label/"groups/trace.json").read_text())
            require(trace["platform"]==("macOS" if label=="Mac" else "Android"),"wrong platform")
            writer.writerows(rows(label,trace))
    else:
        gallery.suite(__doc__, ("groups",), 60*len(PLAN), install, PACKAGE, ["--group-lab"],
                      "Group motion", validate, timeout=240, configurable_port=True, render_all=True,
                      quit_after=None, receiver=partial(receive, sampler=sample))
