"""Check the eight-client live runs and summarize a continuous soak."""
import argparse
import csv
import hashlib
import json
from pathlib import Path
import re
from statistics import median

from compare_link import movie, percentiles
from condition_link import FAULTS
from record_live import PORTS
from soak_castle import ROUND


def summary(folder):
    log = (folder/"server.log").read_text()
    clients = json.loads((folder/"clients.json").read_text())
    rss = [int(line.split(",")[1]) for line in (folder/"rss.csv").read_text().splitlines()]
    steps = re.findall(r"^STEP tick=(\d+) work_us=(\d+) late_us=(\d+)", log, re.M)
    rounds = len(clients["rejoins"])
    end = rounds * ROUND
    assert [int(t) for t, _, _ in steps] == list(range(1, end+1))
    elapsed, joins, acks = re.search(rf"LIVE ticks={end} elapsed_ms=([\d.]+) joins=(\d+) acks=(\d+)", log).groups()
    assert int(joins) == 8 + rounds and log.count("SPLIT peer=") == 3*rounds
    assert log.count("REJECT peer=") == 0
    work = [int(w)/1000 for _, w, _ in steps]
    late = [int(v)/1000 for _, _, v in steps]
    rounds_data = re.findall(r"ROUND tick=(\d+) peers=(\d+) revision=(\d+) peak_bytes=(\d+) outstanding=(\d+)", log)
    assert len(rounds_data) == rounds
    for i, (tick, peers, rev, peak, outstanding) in enumerate(rounds_data, 1):
        assert int(tick) == i*ROUND and int(peers) == 8
        assert int(rev) == i*4-int(i == rounds)
        assert int(peak) <= 256*1024 and int(outstanding) <= 128
    outputs = {}
    for name, size, frames, superseded, peak, expired in re.findall(
            r'PEER peer=\d+ name="(\w+)" .*?frame_bytes=(\d+) frames=(\d+) superseded=(\d+) peak_bytes=(\d+) expired=(\d+)', log):
        row = outputs.setdefault(name, dict(bytes=0, sent=0, superseded=0, peak_bytes=0, expired=0))
        row["bytes"] += int(size)
        row["sent"] += int(frames)
        row["superseded"] += int(superseded)
        row["peak_bytes"] = max(int(peak), row["peak_bytes"])
        row["expired"] += int(expired)
    assert len(outputs) == 8
    assert outputs["Silent"]["expired"] == clients["common_reference"]-128
    for name, count in clients["frames"].items():
        if name not in ("Gap", "Return", "Stall"):
            assert count == clients["common_reference"] and not outputs[name]["superseded"]
    # Skip the first minute before comparing resident memory windows.
    n = min(30, max(1, len(rss)//3))
    assert clients["frames"]["Silent"] == rounds * 260 + 1
    assert sum(clients["frames"][name] for name in clients["frames"] if name != "Silent") == int(acks)
    return dict(rounds=rounds, ticks=end, elapsed_ms=float(elapsed), splits=3*rounds, joins=int(joins),
                acks=int(acks), frames=clients["frames"], rejoin_count=rounds,
                gap_recovery_ticks=percentiles(clients["gap_ticks"]),
                percentiles=[50, 95, 100], work_ms=percentiles(work), completion_lag_ms=percentiles(late),
                work_over_budget=sum(v > 1000/60 for v in work),
                completion_over_budget=sum(v > 1000/60 for v in late),
                slowest_completion_tick=late.index(max(late))+1,
                late_ticks=[i for i, v in enumerate(late, 1) if v > 1000/60][:20],
                rss_kib=dict(samples=len(rss), window=n, peak=max(rss),
                             after_warmup=median(rss[n:2*n]), final=median(rss[-n:])),
                outputs=outputs)


def receipts(log, name):
    return [(int(t), h, int(us)/1000) for t, h, us in re.findall(
        rf'ACK peer=\d+ name="{name}" tick=(\d+) hash=([0-9a-f]+) elapsed_us=(\d+)', log)]


def endurance(folder):
    log = (folder/"server.log").read_text()
    relay = (folder/"proxy.log").read_text()
    end, elapsed = re.search(r"LIVE ticks=(\d+) elapsed_ms=([\d.]+)", log).groups()
    end = int(end)
    rounds = end // ROUND
    reference = {t:h for t, h, _ in receipts(log, "Load0")}
    assert list(reference) == list(range(0, end+1, 3)) and "REJECT peer=" not in log
    for i in range(1, 6):
        assert [(t, h) for t, h, _ in receipts(log, f"Load{i}")] == list(reference.items())
    assert log.count("SPLIT peer=") == 3*rounds
    report = dict(rounds=rounds, elapsed_ms=float(elapsed), splits=rounds*3,
                  reference_ticks=len(reference), final_crc32c=reference[end])
    for name in PORTS:
        samples = receipts(log, name)
        ticks = [t for t, _, _ in samples]
        assert ticks == sorted(set(ticks)) and ticks[0] == 0 and ticks[-1] == end
        assert all(reference[t] == h for t, h, _ in samples if t % 3 == 0)
        visits = [int(t) for t in re.findall(rf'JOIN peer=\d+ name="{name}" tick=(\d+)', log)]
        assert len(visits) == rounds+1
        for i, t in enumerate(visits[1:]):
            loss, stall, cut = [i*ROUND+offset for offset in FAULTS[name]]
            assert cut < t < (i+1)*ROUND and t in ticks
            for event, when in zip(("DROP", "STALL", "BREAK"), (loss, stall, cut)):
                assert f"{event} {name} {when}\n" in relay
            assert not any(loss <= v < (loss//60+1)*60 for v in ticks)
            assert (loss//60+1)*60 in ticks
        report[name] = dict(acks=len(samples), reconnect_ticks=visits[1:],
                            ack_ms=percentiles([v for _, _, v in samples]))
    return report


def trial(folder):
    log = (folder/"server.log").read_text()
    relay = (folder/"proxy.log").read_text()
    profile = relay.split()[1]
    reference = [(t, h) for t, h, _ in receipts(log, "Load0")]
    assert [t for t, _ in reference] == list(range(0, ROUND+1, 3))
    for i in range(1, 6):
        assert [(t, h) for t, h, _ in receipts(log, f"Load{i}")] == reference
    assert "REJECT peer=" not in log and log.count("SPLIT peer=") == 3
    starts = []
    traces = {}
    breaks = {}
    keyframes = {}
    for name in PORTS:
        wires = sorted(folder.glob(f"{name}-*.wire"))
        assert len(wires) == (2 if profile == "storm" else 1)
        traces[name] = {}
        keyframes[name] = []
        for path in wires:
            for row in path.read_bytes().splitlines():
                ts, raw = row.split(b" ", 1)
                msg = json.loads(raw)
                if msg["tick"] == 0:
                    starts.append(int(ts))
                traces[name][msg["tick"]] = msg["hash"]
                if msg["base"] == -1:
                    keyframes[name].append(len(raw)+1)
                if msg["tick"] == FAULTS[name][2]:
                    breaks[name] = int(ts)
    assert len(starts) == 2
    data = dict(profile=profile, reference_ticks=len(reference), splits=[
        int(t) for t in re.findall(r"SPLIT peer=\d+ tick=(\d+)", log)])
    frames = {}
    for name in PORTS:
        samples = receipts(log, name)
        ticks = [t for t, _, _ in samples]
        assert ticks == sorted(set(ticks)) and ticks[0] == 0 and ticks[-1] == ROUND
        for t, h, _ in samples:
            assert h == traces[name][t]
            if t % 3 == 0:
                assert reference[t//3] == (t, h)
        reconnect = [int(t) for t in re.findall(rf'JOIN peer=\d+ name="{name}" tick=(\d+)', log)]
        if profile == "storm":
            loss, stall, cut = FAULTS[name]
            for what, at in zip(("DROP", "STALL", "BREAK"), (loss, stall, cut)):
                assert f"{what} {name} {at}" in relay
            assert len(reconnect) == 2 and reconnect[1] > cut and reconnect[1] in ticks
            resume = (loss//60+1)*60
            assert not any(loss <= t < resume for t in ticks) and resume in ticks
            assert ticks[ticks.index(reconnect[1]):] == [reconnect[1], *range((reconnect[1]//3+1)*3, ROUND+1, 3)]
        else:
            assert ticks == [t for t, _ in reference] and reconnect == [0]
        with (folder/name/"times.csv").open() as f:
            frames[name] = [(int(t)-min(starts), int(tick), int(i)) for t, tick, i in csv.reader(f)]
        rows = frames[name]
        assert rows[0][1] <= 9 and rows[-1][1] == ROUND
        assert all(t1 < t2 and a <= b for (t1, a, _), (t2, b, _) in zip(rows, rows[1:]))
        age = [t/1e6-tick*1000/60 for t, tick, _ in rows if tick < ROUND]
        traffic = re.findall(rf'PEER peer=\d+ name="{name}" .*?frame_bytes=(\d+)', log)
        data[name] = dict(acks=len(samples), joins=reconnect, frame_bytes=sum(map(int, traffic)),
                          keyframes=len(keyframes[name]), keyframe_bytes=sum(keyframes[name]),
                          ack_ms=percentiles([v for _, _, v in samples]),
                          age_ms=percentiles(age), captures=len(age),
                          gaps=[[a,b] for a,b in zip(ticks, ticks[1:]) if b-a>3])
        if profile == "storm":
            first = next(t for t, tick, _ in rows if tick >= reconnect[1])
            data[name]["recovery_ms"] = round((first + min(starts) - breaks[name])/1e6, 1)
    data["hash_stream"] = hashlib.sha256(json.dumps(reference).encode()).hexdigest()
    data["final_crc32c"] = reference[-1][1]
    return data, frames


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folders", type=Path, nargs="+")
    parser.add_argument("--soak", type=Path)
    parser.add_argument("--devices", type=Path)
    parser.add_argument("--report", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    pair, trials = {}, []
    for folder in args.folders:
        data, frames = trial(folder)
        print(folder.name, data, flush=True)
        pair.setdefault(data["profile"], (folder, frames, data["hash_stream"]))
        trials.append(data)
    if args.movie and pair["clean"][2] != pair["storm"][2]:
        raise ValueError("Check physics agreement before comparing the two recordings")
    report = dict(percentiles=[50, 95, 100], trials=trials)
    if args.devices:
        report["devices"] = endurance(args.devices)
    if args.soak:
        report["soak"] = summary(args.soak)
    args.report.write_text(json.dumps(report, indent=2)+"\n")
    if args.movie:
        movie([pair["clean"][:2], pair["storm"][:2]], args.movie)
