"""Audit four timing runs and one capture without copying logs into the report."""
import argparse
import json
from pathlib import Path
import re

from record_live import receipts
from rockfall_report import require

NAMES = ("Mac", "A16")


def verify(folder, radius, record):
    data = json.loads((folder/"frames.json").read_text())
    proof = receipts(folder, NAMES)
    require(proof == data["receipts"] and proof["pairs"] == 261, "incomplete receipts")
    require(data["record"] == record and data["A16_town"]["near"] == radius,
            "wrong profile or capture included in timings")
    server = (folder/"server.log").read_text()
    require(server.count("CHAIN tick=450 source=109 panel=7 target=108 ") == 1
            and server.count("CUT tick=555 lot=108 ") == 1, "different impact")
    hits = re.findall(r"^BREAK tick=(\d+) lot=(\d+)", server, re.M)
    require(len(hits) == len(set(lot for _,lot in hits)) == 4, "unexpected affected lots")
    for name in NAMES:
        client = (folder/f"{name}.log").read_text()
        seen = re.findall(r"CASTLE BREAK lot=(\d+) tick=(\d+)",client)
        require(sorted((tick,lot) for lot,tick in seen) == sorted(hits), "different rendered lots")
    town = re.findall(r"^TOWN tick=(\d+) hot=(\d+) active=(\d+) broken=\d+ crc=(\w+)",server,re.M)
    require([int(t[0]) for t in town] == list(range(0,781,3)), "incomplete town log")
    peaks = [max(int(row[i]) for row in town) for i in (1,2)]
    require(peaks[0] <= 24 and peaks[1] <= 8, "body budget exceeded")
    frames = re.findall(r"^PEER .*?codec=packed9 .*?frame_bytes=(\d+) frames=261 superseded=0 ",server,re.M)
    require(len(frames) == 2 and frames[0] == frames[1], "incomplete traffic")
    step = re.search(r"STEPS count=780 p50_us=(\d+) p95_us=(\d+) p99_us=(\d+) max_us=(\d+)",server)
    require(step, "missing step timings")
    return data, town, int(frames[0]), [int(v) for v in step.groups()], peaks


def compare(runs, capture):
    require(len(runs) == 4 and len(set(p.resolve() for p in [*runs,capture])) == 5,
            "expected four distinct trials and a separate capture")
    reference = None
    for i, (folder,radius) in enumerate(zip([*runs,capture], (43,33,33,43,33))):
        data, town, size, steps, peaks = verify(folder,radius,i==4)
        if reference is None:
            reference = town
        require(reference == town, "different district trajectory")
        if i == 4:
            print("Capture memory (KiB)",data.get("memory"))
            continue
        print(i+1, "radius", radius, "bytes", size, "step us", steps, "peak lots", peaks)
        for name in NAMES:
            row = data[name+"_perf"]
            print(name, row["fps"], row["frame_ms"], row["over"], row["frames"],
                  [row["phases"][key]["frame_ms"][1] for key in ("first_motion","impact","return")],
                  row["phases"]["impact"]["draws"], row["phases"]["impact"]["shadows"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", type=Path, nargs=4, help="Reference, tuned, tuned, reference")
    parser.add_argument("capture", type=Path)
    args = parser.parse_args()
    compare(args.runs,args.capture)
