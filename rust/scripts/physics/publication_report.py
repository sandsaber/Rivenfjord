"""Measure the gap between accepting a cut, preparing it and entering physics."""
import argparse
from collections import defaultdict
import json
from pathlib import Path

from rockfall_report import analyze, fingerprint, require


def timeline(data):
    delay = data["delay"]
    require(0 <= delay <= 30, "invalid delay")
    previous = -1
    late = []
    cost = 0
    direct = {}
    groups = {}
    # Force callbacks happen during the integration step after the last
    # sampled frame. The district records the physics clock itself.
    expected = {h["points"][0]["member"]: h["after_frame"]+1 for h in data["hits"][:4]}
    offsets = data.get("offsets", [])
    require(not offsets or (len(offsets) == 4 and not delay and all(1 <= n <= 60 for n in offsets)),
            "invalid input plan")
    planned = {(name, t): t+lag for (name, t), lag in zip(expected.items(), offsets)}
    for row in data["publications"]:
        requests = row["requests"]
        members = row["members"]
        require(members and len(set(members)) == len(members), "empty or duplicate membership")
        require(set(requests) == set(row["roots"]) <= set(members), "invalid roots")
        ready, commit = row["ready"], row["commit"]
        require(previous < commit and max(requests.values(), default=0) <= ready < commit,
                "invalid publication order")
        target = max([previous + 1] + [n + delay for n in requests.values()]) if delay else max(
            (planned[pair] for pair in requests.items() if pair in planned), default=None)
        require(target == row["target"], "wrong target")
        if target is not None:
            require(commit >= target, "early publication")
            if commit > target:
                late.append(dict(tick=commit, missed_by=commit-target, members=members))
        require(row["catch_up_us"] >= 0 and (delay or offsets or not row["catch_up_us"]), "unexpected preparation")
        cost += row["catch_up_us"]
        for name, request in requests.items():
            if expected.get(name) == request:
                require(name not in direct, "repeated publication")
                direct[name] = dict(request=request, ready=ready, commit=commit, members=members,
                                    target=target, catch_up_us=row["catch_up_us"])
        groups[commit] = members
        previous = commit
    require(len(expected) == 4 and direct.keys() == expected.keys(), "missing direct group")
    for frame, name, *_ in data["releases"]:
        require(name in groups.get(frame+1, []), "fragment notification outside group commit")
    for name, row in direct.items():
        released = [r[1:] for r in data["releases"] if r[0]+1 == row["commit"]]
        require(any(r[0] == name for r in released), "direct hit did not release its source")
        row["transfers"] = released
    require("RavenSpire" in direct["Raven"]["members"], "detached spire missing from tower group")
    return dict(delay=delay, offsets=offsets, direct=direct, commits=len(groups), late=late, extra_us=cost,
                peak_extra_us=data["peak_catch_up_us"], timeouts=data["timeouts"],
                group_hash=fingerprint(groups))


def summarize(folders):
    results = {}
    revisions = set()
    for path in sorted(folders):
        data = json.loads((path/"trace.json").read_text())
        result = analyze(data)
        revisions.add(data["revision"])
        require(path.name not in results, "duplicate run name")
        result.update(timeline(data))
        results[path.name] = result
    require(len(revisions) == 1, "mixed native revisions")
    require(len({v["first_four_hash"] for v in results.values()}) == 1, "different input contacts")
    plans = defaultdict(list)
    for name, row in results.items():
        if row["offsets"]:
            signature = {key: (event["commit"], event["members"], event["transfers"])
                         for key, event in row["direct"].items()}
            plans[tuple(row["offsets"])].append(fingerprint(signature))
    return dict(revision=revisions.pop(), runs=results,
                plans=[dict(offsets=key, repeats=len(values), distinct=len(set(values)))
                       for key, values in plans.items()])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folders", type=Path, nargs="+")
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    report = summarize(args.folders)
    args.out.write_text(json.dumps(report, indent=2, allow_nan=False)+"\n")
    for name, item in report["runs"].items():
        print(name, [v["commit"] for v in item["direct"].values()], "late", len(item["late"]),
              "of", item["commits"], "extra_us", item["extra_us"], item["failures"])
    mismatch = any(p["distinct"] > 1 for p in report["plans"])
    raise SystemExit(int(mismatch or any(v["failures"] or v["late"] for v in report["runs"].values())))
