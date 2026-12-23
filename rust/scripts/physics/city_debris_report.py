"""Audit local GPU effects against the authoritative city replay."""
import argparse
import csv
import json
from pathlib import Path
import re

from city_report import audit, timing, FRAMES
from drift_movie import NAMES
from rockfall_report import require

COUNTS = {"Mac":32000, "A16":6912, "S26":16384}
COVER = [[0,15],[450,11],[504,9],[564,8],[582,0]]
FIELDS = ("mode device visible setup_us intervals window_p95_us steps finished_tick splits pairs "
          "body_steps session_fps session_p95_ms town_crc final_ml world_crc").split()


def check(stats, name, enabled, breaches):
    n = COUNTS[name] if enabled else 0
    require(stats["samples"] == len(FRAMES) and stats["cover"] == COVER and
            "mismatch" not in stats, "invalid cover or missing samples")
    require(stats["breaches"] == breaches, "different flood path")
    require(stats["count"] == n and stats["start"] == 582 and stats["draws"]>0
            and stats["p95_us"]>0, "wrong local budget or launch")
    if n:
        require(stats["steps"] == 180 and 672 <= stats["end"] <= 780 and stats["invalid"] == 0
                and 0 < stats["splits"] <= n//4 and stats["pairs"]>0
                and n*162//4 <= stats["bodies"] <= n*162, "incomplete local simulation")
    else:
        require(stats["steps"]==0 and stats["end"]==-1 and stats["setup_us"]==0,
                "unexpected control work")


def inspect(folder, mode):
    states, lots, proof = audit(folder)
    breaches = []
    for tick in FRAMES:
        mask = states[tick]["mask"]
        if not breaches or breaches[-1][1]!=mask:
            breaches.append([tick,mask])
    require(len(breaches)==4, "wrong breach sequence")
    rows = []
    measured = {}
    if mode != "record":
        clients, _, _ = timing(folder,"cached")
        measured = {row[1]:row[7:9] for row in clients}
    for name in NAMES:
        log = (folder/f"{name}.log").read_text()
        entries = re.findall(r"^CASTLE DEBRIS (.+)$",log,re.M)
        require(len(entries)==1, "missing effects report")
        stats = json.loads(entries[0])
        check(stats, name, mode!="off", breaches)
        rows.append([mode,name,stats["count"],stats["setup_us"],stats["draws"],stats["p95_us"],
                     stats["steps"],stats["end"],stats.get("splits",0),stats.get("pairs",0),
                     stats.get("bodies",0), *measured.get(name,["",""]),lots[780][3],
                     states[780]["ml"],proof["final_crc32c"]])
    return rows, states, lots


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save",type=Path)
    parser.add_argument("--movie",type=Path)
    args = parser.parse_args()
    table = []
    reference = None
    baseline = None
    for mode in ("off","on","record"):
        rows, states, lots = inspect(args.root/mode,mode)
        damage = [lots[t][2:] for t in FRAMES]
        if mode=="off":
            baseline = states
        elif mode=="on":
            # A different request tick also changes water levels. Such a pair
            # cannot establish that the same input produced the same world.
            require(states == baseline, "different server states in the two timing runs")
        if reference is None:
            reference = damage
        require(damage == reference,"city damage changed between runs")
        if mode!="record":
            table.extend(rows)
    for row in table:
        print(row[0], row[1], row[2], row[5]/1000,"ms p95")
    if args.save:
        with args.save.open("w",newline="") as out:
            writer = csv.writer(out,lineterminator="\n")
            writer.writerow(FIELDS)
            writer.writerows(table)
    if args.movie:
        from city_debris_movie import render
        render(args.root/"record",args.movie,states,lots,table)


if __name__ == "__main__":
    main()
