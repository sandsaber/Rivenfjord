"""Compare fixed-step observations without treating open bodies as closed systems."""
import argparse
from collections import defaultdict
import hashlib
import json
from math import dist, isfinite
from pathlib import Path


def require(value, message):
    if not value:
        raise ValueError(message)


def passive(rows):
    """Total kinetic energy including spin. Both balls have zero gravity."""
    require(len(rows) == 60, "incomplete passive control")
    low = float("inf")
    gain = 0.0
    momentum_error = 0.0
    energies = []
    for linear, spin, a, b in rows:
        require(all(map(isfinite, (linear, spin, a, b))) and min(linear, spin) >= 0, "invalid passive state")
        energy = linear + spin
        low = min(low, energy)
        gain = max(gain, energy-low)
        momentum_error = max(momentum_error, abs(2*a + b - 3))
        energies.append(energy)
    # A and B have masses 2 and 1 kg. Initially they approach at 6 m/s.
    require(abs(energies[0]-14.1) < .001 and rows[0][2:] == [3, -3], "wrong initial pair")
    require(rows[-1][2] < rows[-1][3], "pair never separated")
    require(gain < .001 and momentum_error < .001, "passive energy or momentum violation")
    return dict(start_j=round(energies[0], 6), end_j=round(energies[-1], 6),
                peak_gain_j=gain, momentum_error_kg_mps=momentum_error)


def energy(row, gravity, height):
    """Mechanical energy of one member relative to the reference height."""
    return row["linear_j"] + row["spin_j"] + row["mass_kg"]*gravity*(row["center"][1]-height)


def fingerprint(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True, allow_nan=False).encode()).hexdigest()


def contact_summary(hit):
    points = hit["points"]
    require(points and all(p["normal_ns"] >= 0 for p in points), "missing or invalid contact")
    groups = defaultdict(list)
    for i, p in enumerate(points):
        groups[p["target"], p["member"], p["shape"]].append(i)
    candidates = [i for i, p in enumerate(points) if p["closing_mps"] is not None]
    fastest = max(candidates, key=lambda i: points[i]["closing_mps"], default=None)
    return dict(frame=hit["after_frame"], member=points[0]["member"], points=len(points),
                fastest=fastest, closing_mps=points[0]["closing_mps"],
                normal_ns=sum(points[i]["normal_ns"] for i in next(iter(groups.values()))),
                groups=len(groups))


def analyze(data):
    require(isinstance(data["control"], bool) and data["drain"] >= 0, "invalid schedule")
    require(isfinite(data["travel"]) and data["travel"] >= 0, "invalid endpoint")
    require(data["end"] == 516 and data["workers"] in (1, 4), "wrong step or pool count")
    require(data["solver"] == "JoltPhysicsDirectSpaceState3D" and data["profile"] == "low", "wrong fixture")
    require(not data["identity_changed"], "spire replaced during observation")
    require(data["releases"] and all(e[-1] == 0 for e in data["releases"]), "lost samples")
    require([h["launch"] for h in data["hits"]] == [40, 112, 174, 234] +
            ([] if data["control"] else [302]), "wrong launch schedule")
    hits = [contact_summary(h) for h in data["hits"]]
    require(all(h["closing_mps"] is not None and h["closing_mps"] > 0 for h in hits), "missing closing speed")
    require(data["control"] or hits[-1]["frame"] == 361, "unexpected spire contact tick")
    require([h["member"] for h in hits] == ["NorthWall1", "Beacon", "NorthFoot0", "Raven"]
            + ([] if data["control"] else ["RavenSpire"]), "unexpected impact sequence")
    rows = {r["frame"]: r for r in data["poses"]}
    require(len(rows) == len(data["poses"]) and rows and min(rows) <= 360
            and list(rows) == list(range(min(rows), 516)), "missing spire samples")
    reference = rows[360]
    height = reference["center"][1]
    require(all(r["mass_kg"] == reference["mass_kg"] > 0 for r in rows.values()), "spire mass changed")
    offsets = {i: dist(rows[i]["center"], reference["center"]) for i in range(360, 516)}
    start = energy(reference, data["gravity"], height)
    changes = {i: energy(rows[i], data["gravity"], height)-start for i in offsets}
    # Keep the original pass/fail decision separate from the observed excursion.
    failures = []
    if data["invalid"]:
        failures.append("rockfall invariants")
    if not data["control"] and data["travel"] < 1:
        failures.append("final displacement under 1 m")
    return dict(contacts=hits, failures=failures, control=data["control"], workers=data["workers"],
                rendered=data["rendered"], recorded=data["recorded"],
                platform=data["platform"], godot=data["godot"], drain=data["drain"],
                passive=passive(data["passive"]), passive_hash=fingerprint(data["passive"]),
                first_release=data["releases"][0][:2], releases_hash=fingerprint(data["releases"]),
                spire_hash=fingerprint(data["poses"]), first_four_hash=fingerprint(data["hits"][:4]),
                distance_391_m=offsets[391], peak_m=max(offsets.values()), peak_frame=max(offsets, key=offsets.get),
                endpoint_m=None if data["control"] else data["travel"],
                spire_delta_j_391=changes[391], spire_peak_delta_j=max(changes.values()))


def compare(first, second):
    require(first["control"] == second["control"], "different shot patterns")
    require(first["revision"] == second["revision"], "different libraries")

    def events(data):
        by_tick = defaultdict(list)
        for t, *event in data["releases"]:
            by_tick[t].append(event)
        return {t: sorted(group) for t, group in by_tick.items()}

    a, b = events(first), events(second)
    ticks = sorted(a.keys() | b.keys())
    left, right = [{r["frame"]: r for r in data["poses"]} for data in (first, second)]
    shared = sorted(left.keys() & right.keys())
    return dict(first_release_difference=next((t for t in ticks if a.get(t) != b.get(t)), None),
                first_owner_difference=next((t for t in shared if left[t]["source"] != right[t]["source"]), None),
                first_cm_difference=next((t for t in shared if dist(left[t]["center"], right[t]["center"]) >= .01), None),
                passive_equal=first["passive"] == second["passive"],
                first_four_equal=first["hits"][:4] == second["hits"][:4])


def report(folders):
    raw = {f.name: json.loads((f/"trace.json").read_text()) for f in folders}
    require(len(raw) == len(folders), "duplicate run names")
    revisions = {v["revision"] for v in raw.values()}
    require(len(revisions) == 1, "mixed native revisions")
    runs = {name: analyze(v) for name, v in raw.items()}
    comparisons = {}
    references = {}
    rendered = {name for name, run in raw.items() if run["rendered"]}
    platforms = {}
    for name in sorted(raw):
        data = raw[name]
        key = (data["platform"], data["control"], name in rendered)
        if name in rendered:
            pair = (data["workers"], data["control"])
            other = platforms.setdefault(pair, name)
            if raw[other]["platform"] != data["platform"]:
                comparisons[other+" vs "+name] = compare(raw[other], data)
        reference = references.setdefault(key, name)
        if name != reference:
            comparisons[reference+" vs "+name] = compare(raw[reference], data)
    return dict(native_revision=revisions.pop(), runs=runs, comparisons=comparisons)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folders", type=Path, nargs="+")
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    summary = report(args.folders)
    args.out.write_text(json.dumps(summary, indent=2, allow_nan=False)+"\n")
    for name, row in summary["runs"].items():
        print(name, row["first_release"], round(row["peak_m"], 3), row["failures"])
    raise SystemExit(int(any(row["failures"] for row in summary["runs"].values())))
