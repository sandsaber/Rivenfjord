"""Audit one authoritative city session, including a cold restart at tick 600."""
import argparse
import base64
import csv
import json
from math import dist, isfinite
from pathlib import Path
import re
from statistics import median

from android_client import CITY_MODES
from drift_movie import HEADER, NAMES
from graphics_movie import graphics
from record_live import receipts
from rockfall_report import require

END = 780
SAVE = 600
FRAMES = range(0, END+1, 3)


def acknowledgements(log, name):
    pairs = re.findall(r'ACK peer=\d+ name="' + name + r'" tick=(\d+) hash=([0-9a-f]{8}) ', log)
    return [(int(t), h) for t, h in pairs]


def checkpoint(log):
    line = re.findall(r"^WORLD (.+? tick=600 .+)$", log, re.M)
    require(len(line) == 1, "missing or ambiguous checkpoint")
    fields = dict(pair.split("=") for pair in line[0].split())
    require(fields["revision"] == "2" and fields["bodies"] == "27" and int(fields["strikes"]) > 0,
            "incomplete checkpoint")
    return fields.pop("pid"), fields


def recovery(folder):
    before, after = [(folder/f"{stem}.log").read_text() for stem in ("server", "restored")]
    pid, original = checkpoint(before)
    other, restored = checkpoint(after)
    require(pid != other and original == restored and "RESTORE tick=600 " in after and
            "COMMIT tick=600 " in before and "LIVE ticks=" not in before and "LIVE ticks=780 " in after,
            "incorrect restart")
    epochs = [re.search(r"LISTENING port=\d+ epoch=(\d+)", log)[1] for log in (before, after)]
    require(epochs[0] != epochs[1], "reused epoch")
    hashes = {}
    resumed = {}
    for name in NAMES:
        log = (folder/f"{name}.log").read_text()
        joins = re.findall(r"CASTLE JOIN id=\d+ epoch=(\d+) tick=(\d+)", log)
        require([e for e, _ in joins] == epochs and log.count("CASTLE LOST ") == 1
                and log.count("CASTLE RESUMED ") == 1, f"{name} did not reconnect")
        left, right = [acknowledgements(part, name) for part in (before, after)]
        first = int(joins[1][1])
        require(left and right and SAVE <= left[-1][0] < 750 and SAVE <= first < 750
                and [t for t, _ in left] == list(range(0, left[-1][0]+1, 3))
                and [t for t, _ in right] == [first, *range((first//3+1)*3, END+1, 3)],
                f"{name} incomplete receipt stream")
        resumed[name] = first
        for pairs, restored_phase in ((left, False), (right, True)):
            for tick, digest in pairs:
                if not restored_phase and tick > SAVE:
                    continue
                require(hashes.setdefault(tick, digest) == digest, "disagreement across clients or recovery")
    require(all(t == SAVE for t in resumed.values()) and set(FRAMES) == hashes.keys(),
            "missing restored frame")
    return dict(pairs=len(FRAMES), resumed=resumed, restored_crc32c=hashes[SAVE], final_crc32c=hashes[END])


def flood_states(log):
    states = {}
    for tick, digest, text in re.findall(r"^FLOOD tick=(\d+) revision=\d+ hash=(\w+) header=(\S+)", log, re.M):
        t, low, tank, ml, flow, lift, mask, upper, middle, displaced, *poses = HEADER.unpack(
            base64.b64decode(text, validate=True))
        require(t == int(tick) and t not in states and tank+ml == 81600000 and flow <= ml
                and 0 <= displaced <= 2600000 and all(map(isfinite, poses)), "invalid flood state")
        require(abs(poses[1]*1e6-lift) < 1.1 and low == (439 if t >= 439 else 0), "invalid breach or cargo")
        states[t] = dict(digest=digest, ml=ml, mask=mask, upper=upper, middle=middle, low=low,
                         depth=(ml+displaced)/24e6, heights=poses[1::7])
    return states


def audit(folder, restart=False):
    first = (folder/"server.log").read_text()
    second = (folder/"restored.log").read_text() if restart else ""
    combined = first + "\n" + second
    proof = recovery(folder) if restart else receipts(folder, NAMES)
    require("REJECT" not in combined and proof["pairs"] == 261
            and combined.count("COLLAPSE peer=") == 1, "rejected command or partial session")
    peers = dict(re.findall(r'JOIN peer=(\d+) name="(Mac|A16|S26)"', first))
    cuts = re.findall(r"^WALL_REQUEST peer=(\d+) tick=\d+ lot=117 wall=(\d+) at=(\d+)", combined, re.M)
    require(sorted((int(t), int(w), peers[p]) for p,w,t in cuts) ==
            [(450,2,"A16"), (504,1,"S26"), (564,0,"Mac"), (582,3,"Mac")], "different wall requests")
    releases = re.findall(r"^WALL tick=(\d+) lot=117 wall=\d+ remaining=(\d+) rigid=true", combined, re.M)
    require(releases == [("450","11"), ("504","9"), ("564","8"), ("582","0")], "wrong wall sequence")
    require("CHAIN tick=450 source=109 panel=7 target=108 " in combined and
            "CUT tick=555 lot=108 " in combined, "missing secondary collapse")
    states = {}
    lots = {}
    for phase, part in enumerate((first, second)):
        water = flood_states(part)
        for t,h,a,b,c in re.findall(r"^TOWN tick=(\d+) hot=(\d+) active=(\d+) broken=(\d+) crc=(\w+)",part,re.M):
            tick = int(t)
            require(0 <= int(a) <= min(8,int(h)) and int(h) <= 24, "town budget exceeded")
            if phase == 0 and restart and tick > SAVE:
                continue
            lots[tick] = (int(h),int(a),int(b),c)
        for name in NAMES:
            for t, h in acknowledgements(part, name):
                if t in water:
                    require(water[t]["digest"] == h, "wrong world hash")
        states.update({t:v for t,v in water.items() if not (phase == 0 and restart and t > SAVE)})
    require(sorted(states) == sorted(lots) == list(FRAMES), "incomplete world history")
    require(all(states[t]["ml"] <= states[t+3]["ml"] for t in range(0, END, 3)),
            "lost cellar water")
    end = states[END]
    require(0 < end["upper"] < end["middle"] < end["low"] and end["ml"] > states[SAVE]["ml"] > 0
            and len({v["mask"] for v in states.values()}) == 4, "incomplete flooding")
    require(all(abs(h-end["depth"]) < .4 for h in end["heights"][:4])
            and all(h < .45 and h+.3 < end["depth"] for h in end["heights"][4:]), "wrong buoyancy")
    require(lots[END][2] == 5 and "COMMIT tick=780 " in combined, "incomplete town or final save")
    for name in NAMES:
        text = (folder/f"{name}.log").read_text()
        require(f"CASTLE SYNC peer={name} tick=780 hash={end['digest']}" in text and "rejected=0" in text
                and "SCRIPT ERROR" not in text and "CASTLE FAIL" not in text, "client failure")
        seen = re.findall(r"CASTLE ROOM tick=(\d+) lot=117 remaining=(\d+)",text)
        require(len(seen) >= 4 and all(0 <= int(at)-int(t) <= 9 and value == mask
                for (at,value),(t,mask) in zip(seen,releases)), "incorrect visible room")
        require({int(i) for i in re.findall(r"CASTLE BREAK lot=(\d+)",text)} == {108,109,110,113,117},
                "wrong damaged houses")
    return states, lots, proof


COLUMNS = ("mode device profile width height scale frames fps p95_ms p99_ms worst_ms over50 "
           "cpu upload resident kept probes switches host_us").split()
SERVER_FIELDS = ("mode houses peak_hot peak_active broken saves step_p95_us step_p99_us "
                 "final_ml town_crc world_crc").split()


def timing(folder, mode):
    states, lots, proof = audit(folder)
    data = json.loads((folder/"frames.json").read_text())
    require(not data["record"] and proof == data["receipts"], "mixed timing and capture")
    rows = []
    for name in NAMES:
        profile = graphics(folder, name, True)
        perf, pane = data[name+"_perf"], data[name+"_pane"]
        require(data[name+"_town"]["houses"] == 126 and pane["mode"] == mode and
                pane["revisions"] == 4 and not pane["errors"], "incorrect surface inputs")
        builds = sum(pane[k] for k in ("cpu","upload","resident"))
        require(abs(builds+pane["kept"]-perf["frames"]) <= 2 and perf["elapsed_ms"] > 12000,
                "incomplete frame sample")
        if mode == "cached":
            require(builds == 4 and pane["kept"] > 0, "rebuilt unchanged pane")
        else:
            require(not pane["kept"] and pane["cpu"] and pane["upload"], "missing publisher")
        require(mode != "disabled" or not pane["probes"], "disabled probe")
        rows.append([mode, name, *[profile[k] for k in ("profile","width","height","scale")],
                     perf["frames"], perf["fps"], *perf["frame_ms"][1:], perf["over"][2],
                     *[pane[k] for k in COLUMNS[-7:]]])
    log = (folder/"server.log").read_text()
    steps = re.search(r"STEPS count=780 p50_us=\d+ p95_us=(\d+) p99_us=(\d+)", log)
    require(steps and "acks=783 " in log, "incomplete physics sample")
    server = [mode, 126, max(v[0] for v in lots.values()), max(v[1] for v in lots.values()),
              lots[END][2], log.count("COMMIT tick="), *steps.groups(), states[END]["ml"],
              lots[END][3], proof["final_crc32c"]]
    return rows, server, lots


def final_pieces(folder):
    for slot in (folder/"world").glob("?.rvj"):
        checkpoint_data = json.loads(slot.read_bytes()[12:])
        if checkpoint_data["tick"] == END:
            ruins = checkpoint_data["district"]["town"]["ruins"]
            return {(int(lot), i): p["position"] for lot, house in ruins.items()
                    for i,p in enumerate(house["pieces"])}
    raise ValueError("missing final checkpoint")


def compare(root, save=None):
    rows, server = [], []
    reference = None
    for mode in CITY_MODES:
        clients, summary, lots = timing(root/mode, mode)
        require(reference is None or reference == lots, "different town trajectory")
        reference = lots
        rows.extend(clients)
        server.append(summary)
    capture = root/"record"
    states, lots, proof = audit(capture, True)
    require(all(lots[t] == reference[t] for t in range(0, SAVE+1, 3)), "different pre-crash town")
    data = json.loads((capture/"frames.json").read_text())
    require(data["record"] and proof == data["receipts"], "wrong capture receipts")
    for name in NAMES:
        graphics(capture, name, True)
        pane = data[name+"_pane"]
        require(pane["mode"] == "cached" and pane["revisions"] == 4 and not pane["errors"],
                "unexpected rebuild on reconnect")
    memory = data["memory"]
    keys = ["Mac_rss_kib","server_rss_kib","A16_pss_kib","S26_pss_kib"]
    require(all(memory.get(k, 0) > 0 for k in keys), "missing memory samples")
    baseline = final_pieces(root/"cached")
    restored = final_pieces(capture)
    require(baseline.keys() == restored.keys() and (117,4) in restored, "different final pieces")
    offsets = {key: dist(pos,restored[key]) for key,pos in baseline.items()}
    require(all(map(isfinite, offsets.values())), "invalid final position")
    print("Final offsets (m)", len(offsets), "median", median(offsets.values()),
          "maximum", max(offsets.values()), "above 10 cm", sum(v > .1 for v in offsets.values()),
          "room", offsets[117,4])
    print(*COLUMNS)
    for row in rows:
        print(*row)
    print(*SERVER_FIELDS)
    for row in server:
        print(*row)
    print("Recovery", proof, memory, "ml", states[END]["ml"])
    if save:
        save.mkdir(exist_ok=True, parents=True)
        for file, header, values in [
            ("clients.csv", COLUMNS, rows), ("servers.csv", SERVER_FIELDS, server),
            ("offsets.csv", ["lot","piece","distance_m"],
             [[*key,round(offsets[key],6)] for key in sorted(offsets)]),
            ("recovery.csv", ["tick","hot","active","broken","town_crc","world_crc","cellar_ml"],
             [[t,*lots[t],states[t]["digest"],states[t]["ml"]] for t in FRAMES])]:
            with (save/file).open("w", newline="") as stream:
                writer = csv.writer(stream, lineterminator="\n")
                writer.writerow(header)
                writer.writerows(values)
    return states, lots, rows


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    result = compare(args.root, args.save)
    if args.movie:
        from city_movie import render
        render(args.root/"record", args.movie, *result)
