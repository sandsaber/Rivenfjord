#!/usr/bin/env python3
"""Verdict for the sixth product goal, "Nothing accumulates" (COAST_BENCH.md).

Usage:
    python3 endurance-growth.py [--allow-software] [--allow-unchecked]
        [--window S] [--rel-pct P] [--rss-floor-mib M] [--video-floor-mib M]
        REPORT [REPORT ...]

REPORT is one or more JSON reports the demo's coast_bench.gd wrote for the
`endurance` scenario (`coast-endurance.json`, as collected by
scripts/benchmark-coast.py, whose "run" object is required by default).
For each report it prints one row per completed circuit and a verdict for
the goal: "resident memory and object counts at one point of successive
loops", target "no rise after the first three loops".

Exit codes:
    0  every report passes: no judged metric rises after the third loop
    1  at least one judged report shows a rise beyond tolerance
    2  a report cannot be judged; the reasons are printed. Judging needs:
       an endurance report that passed its trial (success true, empty
       failure), a real GPU viewport (unless --allow-software), runner
       metadata with the competing-process check (unless --allow-unchecked),
       drawn frames with GPU samples, at least four completed circuits and
       matching-point samples for the third loop and at least one later one.

Matching point (the definition this script implements):
    coast_bench.gd splits the endurance workload into 30 s circuits. Circuit
    k (0-based) begins on the trial clock at t = 30*k seconds; t starts after
    warm-up, when coast_bench_metrics.gd takes begin_us. Every circuit must
    contain an edit phase (t mod 30 < 6) and a flight across the streaming
    boundary, and _check_lap fails the trial unless the cumulative loads,
    unloads, meshes, cuts and repairs all increase over the previous
    circuit. The matching point of circuit k is the sampler row (a member
    of the report's "samples", written by coast_bench_metrics.gd) whose "s"
    falls in [30k, 30k + 6): the earliest such row, so the start of the
    circuit's edit phase; circuit 0 lands on the "start" row at s ~= 0. If
    no row lies in that window, the latest row within [30k - 6, 30k) is
    used; if that is empty too, the circuit has no matching point (a >6 s
    sampling gap) and is skipped with a warning. Samples are taken every
    0.5 s, so a healthy point sits well inside the window.

Levels, queues and work:
    Levels at the point: resident_blocks, mesh_blocks, rss_bytes (RSS MiB),
    video_bytes (video MiB, when the renderer reports it), objects, orphans,
    physics_active and fortress.active_bodies (bodies). A report of a build
    with the memory probes also divides RSS at the point, and the table shows
    it: static_bytes, what Godot's allocator accounts (objects, arrays,
    resources); meter_bytes, the storage the measurement keeps for itself, the
    timing arrays and the sampler rows; threads, the threads of the process.
    meter_bytes is part of static_bytes. What is of neither is outside Godot's
    accounting: the Rust heap, the C libraries, the stacks, and what the C
    allocator holds after a free. The terrain runner
    (tasks, workers) and the destruction queues (queued, running, pending
    mesh bytes) are printed for investigation but are not part of the
    goal's verdict. peak_queued, peak_running, peak_pending_mesh_bytes and
    peak_rss_bytes are process-lifetime high-water marks: they only ratchet
    upward, so they are context, never evidence of growth. Work per circuit
    is the change in the cumulative loads/unloads/meshes counters between
    consecutive matching points (the last circuit runs to the final
    sample); per-circuit cut and repair counts are not carried in the
    report, only totals in "work" — every circuit must have added at least
    one of each, which this script checks in aggregate.

Verdict:
    Reference = circuit 3 (the third loop). A metric rises when any later
    circuit (4..N) exceeds reference + tolerance, with
    tolerance = floor + rel% * reference. Defaults: 16 MiB floors for RSS
    and video memory, 2 blocks / 4 objects / 2 orphans / 2 bodies for the
    counters, 1% relative (5% for orphans). The floors cover half-second
    sampling jitter and allocator arena retention between matching points;
    the relative part scales with the scene. The spread among the later
    circuits is printed so the tolerance can be read against the trial's
    own noise band. The meter's storage is known and is no object of the
    goal: where every judged matching point carries meter_bytes, RSS is
    judged without it; a report without the probes is judged on its RSS as
    it is. After the table the slopes say where a rise is: the least-squares
    rise a loop over loops 3..N of RSS, of the meter's storage, of what Godot
    accounts, and of each without the meter.

With several reports the exit code is 1 if any judged report rises, else 2
if any report cannot be judged, else 0. Standard library only, Python 3.10+.
"""
import argparse
import json
import math
import sys
from pathlib import Path

CIRCUIT_SECONDS = 30.0
# The first three loops plus at least one later loop to compare against.
MIN_CIRCUITS = 4

# key in a sample row, label, absolute floor, relative share of the reference
GOAL_METRICS = (
    ("resident_blocks", "resident blocks", 2.0, 0.01),
    ("mesh_blocks", "meshed blocks", 2.0, 0.01),
    ("rss_bytes", "RSS", 16.0 * 2**20, 0.01),
    ("video_bytes", "video memory", 16.0 * 2**20, 0.01),
    ("objects", "objects", 4.0, 0.01),
    ("orphans", "orphan nodes", 2.0, 0.05),
    ("physics_active", "physics bodies", 2.0, 0.0),
)


def number(value):
    return value if isinstance(value, (int, float)) and not isinstance(value, bool) \
        and math.isfinite(value) else None


def nested(row, group, key):
    value = row.get(group)
    return number(value.get(key)) if isinstance(value, dict) else None


def mib(value):
    return value / 2**20 if value is not None else None


def show(value, decimals=0):
    if value is None:
        return "—"
    return f"{value:,.{decimals}f}"


def load(path):
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError, json.JSONDecodeError) as exc:
        return None, f"unreadable or not JSON: {exc}"
    if not isinstance(data, dict):
        return None, "the file is not a JSON object"
    return data, None


def blocking_reasons(data, args):
    """Conditions a trial must satisfy before its growth can be judged."""
    reasons = []
    if data.get("scenario") != "endurance":
        reasons.append(f"scenario is {data.get('scenario')!r}, not 'endurance'")
    if data.get("success") is not True or data.get("failure"):
        reasons.append(f"the trial did not pass: success={data.get('success')!r} "
                       f"failure={data.get('failure')!r}")
    if data.get("software_renderer"):
        if not args.allow_software:
            reasons.append("a software viewport cannot establish the goal on the "
                           "reference GPU (pass --allow-software to inspect it anyway)")
        else:
            print("  note: software viewport; video memory does not mean VRAM here")
    run = data.get("run")
    if not isinstance(run, dict) or run.get("godot_process_check") is not True:
        if not args.allow_unchecked:
            reasons.append("no runner metadata with the competing Godot process check "
                           "(pass --allow-unchecked to inspect a direct run anyway)")
        else:
            print("  note: unchecked run; the process check cannot be verified")
    frames, drawn = number(data.get("frames")), number(data.get("drawn"))
    gpu = number(data.get("gpu_samples"))
    if frames is None or frames < 2 or drawn is None or drawn < frames - 1 \
            or gpu is None or gpu < frames * 0.9:
        reasons.append(f"unusable rendered frames: frames={data.get('frames')} "
                       f"drawn={data.get('drawn')} gpu_samples={data.get('gpu_samples')}")
    wall, requested = number(data.get("wall_seconds")), number(data.get("requested_seconds"))
    if wall is None or requested is None or wall + 0.05 < requested:
        reasons.append(f"the trial ended early: wall={wall} requested={requested}")
    work = data.get("work")
    circuits = number(work.get("completed_circuits")) if isinstance(work, dict) else None
    if circuits is None or circuits != int(circuits) or circuits < MIN_CIRCUITS:
        reasons.append(f"only {work.get('completed_circuits') if isinstance(work, dict) else '?'} "
                       f"completed circuits; the goal needs at least {MIN_CIRCUITS} "
                       "(the first three loops plus a later one)")
    return reasons


def matching_points(samples, circuits, window):
    """Map circuit index k (0-based) to its sampler row, per the docstring."""
    rows = sorted((row for row in samples
                   if isinstance(row, dict) and number(row.get("s")) is not None),
                  key=lambda row: row["s"])
    points = {}
    for k in range(circuits):
        boundary = CIRCUIT_SECONDS * k
        after = [row for row in rows if boundary <= row["s"] <= boundary + window]
        if after:
            points[k] = after[0]
            continue
        before = [row for row in rows if boundary - window <= row["s"] < boundary]
        points[k] = before[-1] if before else None
    return points


def assess(path, args):
    """Print one report's table and verdict. Returns 0 (pass), 1 (rise), 2 (unjudgeable)."""
    data, reason = load(path)
    print(f"\n=== {path.name} " + "=" * max(8, 70 - len(path.name)))
    if data is None:
        print(f"  CANNOT JUDGE: {reason}")
        return 2
    adapter = data.get("adapter")
    mode = data.get("mode")
    print(f"  adapter={adapter!r} mode={mode!r} requested={show(data.get('requested_seconds'), 1)} s "
          f"+ {show(data.get('warmup_seconds'), 1)} s warm-up wall={show(data.get('wall_seconds'), 1)} s")
    run = data.get("run") or {}
    if run:
        print(f"  run: process_check={run.get('godot_process_check')} watch_amdgpu={run.get('watch_amdgpu')} "
              f"label={run.get('label')!r} batch={str(run.get('batch_id'))[:8]} "
              f"planned_trials={run.get('planned_trials')}")
    reasons = blocking_reasons(data, args)
    work = data.get("work") or {}
    circuits = int(number(work.get("completed_circuits")) or 0)
    samples = data.get("samples")
    if not isinstance(samples, list) or not samples:
        reasons.append("the report carries no samples")
        samples = []
    points = matching_points(samples, circuits, args.window)
    missing = [k for k, row in points.items() if row is None]
    for k in missing:
        print(f"  note: no matching-point sample for circuit {k + 1} (boundary "
              f"t={CIRCUIT_SECONDS * k:g} s ±{args.window:g}); it is skipped")
    if points.get(2) is None:
        reasons.append("no matching-point sample for the third loop, the verdict's reference")
    if circuits >= MIN_CIRCUITS and all(points.get(k) is None for k in range(3, circuits)):
        reasons.append("no matching-point sample after the first three loops")
    if not reasons and circuits:
        # What one circuit must contain: strictly more streaming work than the
        # previous circuit (the in-engine _check_lap rule), from the rows.
        for k in range(1, circuits):
            previous, current = points.get(k - 1), points.get(k)
            if previous is None or current is None:
                continue
            for key, label in (("loads", "loads"), ("unloads", "unloads"), ("meshes", "mesh builds")):
                if number(current.get(key)) is not None and current[key] <= previous[key]:
                    reasons.append(f"circuit {k + 1} shows no new {label} since circuit {k}'s "
                                   "matching point; the trial should have failed")
        cuts, repairs = number(work.get("cuts")), number(work.get("repairs"))
        if cuts is None or repairs is None or cuts < circuits or repairs < circuits:
            reasons.append(f"work holds cuts={work.get('cuts')} repairs={work.get('repairs')}; "
                           f"each of {circuits} circuits must add at least one of each")
    table(path, data, circuits, points, samples)
    if reasons:
        print("  CANNOT JUDGE:")
        for reason in reasons:
            print(f"    - {reason}")
        return 2
    return verdict(data, circuits, points, args)


def level(row, key):
    return number(row.get(key)) if row is not None else None


def without_meter(row, key):
    """A level less the meter's storage, where the row carries both."""
    value, meter = level(row, key), level(row, "meter_bytes")
    return value - meter if value is not None and meter is not None else None


def has_meter(row):
    return row is not None and level(row, "meter_bytes") is not None


def slope(points, read):
    """Least-squares rise a loop, in MiB, of a level over the given matching points."""
    xs, ys = [], []
    for k, row in points.items():
        y = read(row)
        if y is not None:
            xs.append(CIRCUIT_SECONDS * k)
            ys.append(y / 2**20)
    if len(xs) < 2:
        return None
    mx, my = sum(xs) / len(xs), sum(ys) / len(ys)
    spread = sum((x - mx) ** 2 for x in xs)
    return sum((x - mx) * (y - my) for x, y in zip(xs, ys)) / spread * CIRCUIT_SECONDS if spread else None


def table(path, data, circuits, points, samples):
    if not circuits or not points:
        print("  no circuits to tabulate")
        return
    tail = samples[-1] if samples else None
    print("  t is the trial clock (starts after warm-up); circuit k (0-based) spans [30k, 30k+30) s.")
    print("  Levels sit at the circuit's matching point. dLoads/dUnload/dMesh are what the circuit")
    print("  streamed, between its point and the next one (the last circuit runs to the final sample).")
    print("  objQ/objR/pend are the destruction queue; objPk* and peak_rss are lifetime highs (ratchet).")
    print("  statMiB is what Godot's allocator accounts, mtrMiB the storage the measurement keeps (part of it), thr the threads.")
    header = (f"  {'loop':>4} {'t_s':>8} {'phase':>7} {'blocks':>8} {'meshed':>8} {'rssMiB':>9} "
              f"{'statMiB':>8} {'mtrMiB':>7} {'thr':>4} {'vidMiB':>8} {'objs':>7} {'orph':>5} {'bod':>4} {'fBod':>5} {'tasks':>6} {'wrk':>4} "
              f"{'objQ':>5} {'objR':>5} {'pendMiB':>8} {'objQpk':>7} {'objRpk':>7} {'pendPkMiB':>10} "
              f"{'fQpk':>6} {'dLoads':>7} {'dUnl':>6} {'dMesh':>6}")
    print(header)
    for k in range(circuits):
        row = points.get(k)
        if row is None:
            print(f"  {k + 1:>4} {'—':>8} {'—':>7}  (no matching point)")
            continue
        end = points.get(k + 1, tail) if k + 1 < circuits else tail
        deltas = []
        for key in ("loads", "unloads", "meshes"):
            here, there = level(row, key), level(end, key)
            deltas.append(show(there - here) if here is not None and there is not None else "—")
        cells = [
            f"{k + 1:>4}", f"{row.get('s'):>8.2f}", f"{str(row.get('phase', '—'))[:7]:>7}",
            show(level(row, "resident_blocks")), show(level(row, "mesh_blocks")),
            show(mib(level(row, "rss_bytes")), 1), show(mib(level(row, "static_bytes")), 1),
            show(mib(level(row, "meter_bytes")), 2), show(level(row, "threads")),
            show(mib(level(row, "video_bytes")), 1),
            show(level(row, "objects")), show(level(row, "orphans")),
            show(level(row, "physics_active")), show(nested(row, "fortress", "active_bodies")),
            show(level(row, "tasks")), show(level(row, "workers")),
            show(nested(row, "destruction", "queued")), show(nested(row, "destruction", "running")),
            show(mib(nested(row, "destruction", "pending_mesh_bytes")), 2),
            show(nested(row, "destruction", "peak_queued")),
            show(nested(row, "destruction", "peak_running")),
            show(mib(nested(row, "destruction", "peak_pending_mesh_bytes")), 2),
            show(nested(row, "fortress", "peak_queued")),
            *deltas,
        ]
        widths = [4, 8, 7, 8, 8, 9, 8, 7, 4, 8, 7, 5, 4, 5, 6, 4, 5, 5, 8, 7, 7, 10, 6, 7, 6, 6]
        print("  " + " ".join(f"{cell:>{width}}" for cell, width in zip(cells, widths)))
    totals = data.get("work") or {}
    print(f"  work totals: cuts={totals.get('cuts')} repairs={totals.get('repairs')} "
          f"circuits={circuits} distance={show(data.get('distance_m'), 1)} m  "
          "(per-circuit cut and repair counts are not in the report)")


def verdict(data, circuits, points, args):
    reference_row = points[2]
    later = {k: points[k] for k in range(3, circuits) if points.get(k) is not None}
    print(f"  Verdict — goal: no rise after the first three loops. Reference: circuit 3, "
          f"t={reference_row.get('s'):.2f} s. {len(later)} later circuits: 4..{circuits}.")
    floors = {"rss_bytes": args.rss_floor_mib * 2**20, "video_bytes": args.video_floor_mib * 2**20}
    rising = []
    byte_metrics = {"rss_bytes", "video_bytes"}
    # The meter's storage is known and is no object of the goal: RSS goes without it
    # wherever every judged point carries it; a report without the probes goes as it is.
    metered = has_meter(reference_row) and all(has_meter(row) for row in later.values())

    def value(row, key):
        return without_meter(row, key) if metered and key == "rss_bytes" else level(row, key)

    judged = {2: reference_row, **later}
    slopes = [("RSS", lambda row: level(row, "rss_bytes")),
              ("the meter's storage", lambda row: level(row, "meter_bytes")),
              ("what Godot accounts", lambda row: level(row, "static_bytes")),
              ("what Godot accounts without the meter", lambda row: without_meter(row, "static_bytes"))]
    if metered:
        slopes.append(("RSS without the meter, the judged one", lambda row: without_meter(row, "rss_bytes")))
    print(f"  Slope is the least-squares rise a loop over loops 3..{circuits}:")
    for label, read in slopes:
        print(f"  {label:>38}: {show(slope(judged, read), 2)} MiB")
    threads = [t for t in (level(row, "threads") for row in judged.values()) if t is not None]
    if threads:
        print(f"  {'threads, least and most':>38}: {show(min(threads))}..{show(max(threads))}")
    if metered:
        last = max(later.values(), key=lambda row: row["s"]) if later else reference_row
        print(f"  RSS is judged without the meter's storage: "
              f"{show(mib(level(reference_row, 'meter_bytes')), 2)} MiB at the reference, "
              f"{show(mib(level(last, 'meter_bytes')), 2)} MiB at the last circuit.")
    else:
        print("  RSS is judged as it is: a matching point carries no meter_bytes.")

    def cell(value, key):
        return show(mib(value), 1) if key in byte_metrics else show(value)

    print(f"  {'metric':>16} {'reference':>12} {'later max':>12} {'spread':>12} "
          f"{'tolerance':>12} {'exceed':>14}")
    for key, label, floor, rel in GOAL_METRICS:
        floor = floors.get(key, floor)
        rel = args.rel_pct / 100.0 if args.rel_pct is not None else rel
        ref = value(reference_row, key)
        values = {k: value(row, key) for k, row in later.items() if value(row, key) is not None}
        if ref is None or not values:
            print(f"  {label:>16} {'—':>12}  (not carried by every matching point; skipped)")
            continue
        tolerance = floor + rel * abs(ref)
        over = {k: value - ref for k, value in values.items() if value - ref > tolerance}
        spread = max(values.values()) - min(values.values())
        note = f"{len(over)}/{len(values)} circuits" if over else "none"
        print(f"  {label:>16} {cell(ref, key):>12} {cell(max(values.values()), key):>12} "
              f"{cell(spread, key):>12} {cell(tolerance, key):>12} {note:>14}")
        if over:
            worst = max(over.items(), key=lambda item: item[1])
            rising.append((label, worst))
    if rising:
        print("  RISE: the goal is not met. Beyond tolerance after the third loop:")
        for label, (circuit, excess) in rising:
            amount = f"{mib(excess):,.1f} MiB" if label in {"RSS", "video memory"} else show(excess)
            print(f"    - {label}: circuit {circuit + 1} is {amount} above the reference")
        print("  Compare against the spread column: an excess far above the later circuits' own "
              "noise band is growth, not jitter.")
        return 1
    print(f"  PASS: no metric rises above tolerance in circuits 4..{circuits}. One trial is one "
          "observation, not a verdict: every repeat of the workload must meet the goal.")
    return 0


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("reports", nargs="+", type=Path, help="endurance JSON report paths")
    parser.add_argument("--window", type=float, default=6.0,
                        help="matching-point search half-window in seconds (default 6)")
    parser.add_argument("--rel-pct", type=float, default=None,
                        help="relative tolerance in percent for every metric (default: 1, 5 for orphans)")
    parser.add_argument("--rss-floor-mib", type=float, default=16.0)
    parser.add_argument("--video-floor-mib", type=float, default=16.0)
    parser.add_argument("--allow-software", action="store_true",
                        help="judge a software-viewport report anyway (context only)")
    parser.add_argument("--allow-unchecked", action="store_true",
                        help="judge a report without runner metadata or process check")
    args = parser.parse_args()
    codes = [assess(path, args) for path in args.reports]
    if 1 in codes:
        return 1
    if 2 in codes:
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
