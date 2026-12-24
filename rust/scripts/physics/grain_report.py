"""Compare exact dry grain traces and measure the deposited flank outside the solver."""
import argparse
import csv
import json
from math import atan, atan2, ceil, degrees, floor, hypot, pi
from pathlib import Path
from statistics import mean, median

from grain_lab import MODES, SIDE, initial, validate
from mine_report import DEVICES
from rockfall_report import require


def read(root, device, material, film):
    folder = root/(device if film else device+"Timing")/material
    data = json.loads((folder/"trace.json").read_text())
    require(data["film"] == film and data["trial"] == material and
            data["platform"] == ("macOS" if device == "Mac" else "Android"), "wrong device or mode")
    validate(data)
    return data


def shape(profile):
    # Cell centres, one-cell annuli, and eight equally spaced 45-degree sectors.
    rings = [[] for _ in range(SIDE)]
    sectors = [[] for _ in range(8)]
    mass = []
    for i, h in enumerate(profile):
        x, z = i%SIDE+.5-SIDE/2, i//SIDE+.5-SIDE/2
        r = hypot(x, z)
        rings[floor(r)].append(h)
        sector = floor(atan2(z, x)*4/pi+.5)%8
        sectors[sector].extend([r]*h)
        mass.extend([r]*h)

    def r99(values):
        return sorted(values)[ceil(.99*len(values))-1]

    radii = [r99(s) for s in sectors]
    axial, diagonal = mean(radii[::2]), mean(radii[1::2])
    bias = 100*(axial-diagonal)/mean(radii)
    radial = [mean(values) for values in rings if values]
    return radial, radii, r99(mass), max(mass), bias


def angle(radial):
    # Fit height against radial distance on the middle half of the flank.
    # Interpolate endpoints so low piles still have two distinct observations.
    def crossing(level):
        for i, (a, b) in enumerate(zip(radial, radial[1:])):
            if a >= level > b:
                return i+(a-level)/(a-b)
        raise ValueError("profile does not reach the toe")

    peak = max(radial)
    high, low = .75*peak, .25*peak
    left, right = crossing(high), crossing(low)
    points = [(left, high), (right, low)]
    points.extend((i, h) for i, h in enumerate(radial) if left < i < right)
    centre = mean(x for x, _ in points)
    slope = sum((x-centre)*y for x, y in points)/sum((x-centre)**2 for x, _ in points)
    return degrees(atan(-slope))


def deposit(material, row):
    r, h = row["radius"], row["height"]
    radial, radii, reach, limit, bias = shape(row["profile"])
    baseline = shape(initial(r, h))[-1]
    return dict(material=material, radius=r, height=h, grains=sum(row["profile"]),
                rest_tick=row["ticks"], moves=row["moves"], conflicts=row["conflicts"],
                dense_visits=row["checks"], active_visits=row["visits"],
                awake_blocks=row["wake"][2], wake_moves=row["wake"][0],
                second_rest=row["restored"], angle_deg=angle(radial), r99=reach,
                runout=(reach-r)/r, max_radius=limit, initial_bias_pct=baseline, bias_pct=bias,
                **{f"r{i*45}": value for i, value in enumerate(radii)})


def timings(device, material, pairs):
    rows = []
    for i, pair in enumerate(pairs):
        row = dict(device=device, material=material, group=i+1, order="AD" if i%2 else "DA")
        for arm, (release, idle, wake) in zip(("dense", "active"), pair):
            row.update({arm+"_release_us": release, arm+"_idle_us": idle, arm+"_wake_us": wake})
        rows.append(row)
    result = dict(device=device, material=material)
    for phase in ("release", "idle", "wake"):
        d, a = (f"{arm}_{phase}_us" for arm in ("dense", "active"))
        result[d] = median(row[d] for row in rows)
        result[a] = median(row[a] for row in rows)
        result[phase+"_wins"] = sum(row[a] < row[d] for row in rows)
        result[phase+"_gain_pct"] = median(100*(row[d]-row[a])/row[d] for row in rows)
    # Estimate how many additional quiet steps repay the release premium.
    # Both modes stay allocated. This estimate excludes any mode conversion.
    crossing = [120*max(0, r["active_release_us"]-r["dense_release_us"]) /
                (r["dense_idle_us"]-r["active_idle_us"]) for r in rows
                if r["dense_idle_us"] > r["active_idle_us"]]
    result["payback_pairs"] = len(crossing)
    result["quiet_ticks_to_payback"] = median(crossing) if crossing else None
    return rows, result


def collect(root):
    reference, pairs, stats, deposits, profiles = {}, [], [], [], []
    for device in DEVICES:
        for material in MODES:
            data = read(root, device, material, False)
            rows, summary = timings(device, material, data["pairs"])
            pairs.extend(rows)
            stats.append(summary)
            if device == DEVICES[0]:
                reference[material] = data["cases"]
                for case in data["cases"]:
                    deposits.append(deposit(material, case))
                    for z in range(SIDE):
                        line = case["profile"][z*SIDE:(z+1)*SIDE]
                        if any(line):
                            start = next(i for i, h in enumerate(line) if h)
                            end = max(i for i, h in enumerate(line) if h)+1
                            profiles.append(dict(material=material, radius=case["radius"], height=case["height"],
                                                 z=z, x=start, levels=" ".join(map(str, line[start:end]))))
            else:
                require(data["cases"] == reference[material], "different deposit or wake trace on "+device)
    return {"deposits": deposits, "profiles": profiles, "pairs": pairs, "summary": stats}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    tables = collect(args.root)
    args.save.mkdir(exist_ok=True, parents=True)
    for name, rows in tables.items():
        with (args.save/(name+".csv")).open("w", newline="") as stream:
            writer = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
            writer.writeheader()
            for row in rows:
                writer.writerow({k: round(v, 4) if isinstance(v, float) else v for k, v in row.items()})
    if args.movie:
        from grain_movie import render
        frames = {(d, m): read(args.root, d, m, True)["frames"] for d in DEVICES for m in MODES}
        for m in MODES:
            require(all(frames[d, m] == frames["Mac", m] for d in DEVICES), "different film trace")
        args.movie.parent.mkdir(exist_ok=True, parents=True)
        render(args.root, args.movie, frames, tables)


if __name__ == "__main__":
    main()
