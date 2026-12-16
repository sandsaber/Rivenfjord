#!/usr/bin/env python3
"""Compare GPU benchmark JSON files. Generate Markdown, CSV and accessible SVG."""
import argparse
import csv
import json
import math
from collections import defaultdict
from html import escape
from pathlib import Path
import re
from statistics import median

from coast_workers import COLUMNS, worker_columns


def files(paths):
    for path in paths:
        if path.is_dir():
            yield from sorted(path.glob("*.json"))
        else:
            yield path


def launch_seconds(run, flag):
    for arg in run.get("args") or []:
        if arg.startswith(flag):
            try:
                return float(arg[len(flag):])
            except ValueError:
                return None
    return None


def percentiles(data, name, path):
    values = data.get(name)
    if (not isinstance(values, list) or len(values) != 5
            or not all(isinstance(x, (int, float)) and math.isfinite(x) and x >= 0 for x in values)):
        raise ValueError(f"{path} lacks five finite {name} values")
    return values


def required(data, name, path):
    if name not in data:
        raise ValueError(f"{path} lacks {name}")
    return data[name]


def timing_percentiles(timing, name, path):
    """Five finite, non-negative values of one timing; none when the report lacks the timing."""
    entry = timing.get(name)
    values = entry.get("p50_p95_p99_p999_max") if isinstance(entry, dict) else None
    if values is None:
        return []
    if (not isinstance(values, list) or len(values) != 5
            or not all(isinstance(x, (int, float)) and math.isfinite(x) and x >= 0 for x in values)):
        raise ValueError(f"{path} lacks five finite {name} values")
    return values


def read(paths, require_process_check=False):
    groups = defaultdict(list)
    identities = set()
    caps = set()
    binaries = set()
    batches = {}
    timings = defaultdict(list)
    for path in dict.fromkeys(map(Path.resolve, files(paths))):
        data = json.loads(path.read_text(encoding="utf-8"))
        if not isinstance(data, dict) or "average_fps" not in data:
            continue
        legacy = "scenario" not in data
        passed = data.get("saved") if legacy else data.get("success")
        cap = data.get("max_fps", 0)
        if type(cap) is not int or cap < 0:
            raise ValueError(f"{path} has no whole-number frame cap")
        if (path.name.endswith(".failed.json") or data.get("software_renderer") or not passed or data["frames"] < 2
                or data["gpu_samples"] < data["frames"] * .9 or data["drawn"] < data["frames"] - 1
                or data.get("vsync_mode", 0) != 0):
            raise ValueError(f"{path} lacks a successful {'capped' if cap else 'uncapped'} render with measured GPU times")
        run = data.get("run", {})
        checked = run.get("godot_process_check") is True
        if require_process_check and not checked:
            raise ValueError(f"{path} lacks the competing Godot process check")
        if run.get("library_sha256"):
            binaries.add((run["library_sha256"], run["demo_sha256"]))
        identities.add((data["adapter"], data["godot"], checked, run.get("extra_process_checks", 0)))
        caps.add(cap)
        planned = run.get("planned_trials")
        if planned is not None and run.get("batch_id"):
            recorded = batches.setdefault(run["batch_id"], [run.get("label") or run["batch_id"], planned, 0])
            recorded[2] += 1
        width, height = map(int, re.findall(r"\d+", data["viewport"]))
        seconds = data.get("requested_seconds")
        warmup = data.get("warmup_seconds")
        # Fall back to the recorded launch arguments (legacy reports carry neither
        # requested field), then to the measured wall time.
        if seconds is None:
            seconds = launch_seconds(run, "--seconds=")
        if seconds is None:
            seconds = round(data["wall_seconds"], 1)
        if warmup is None:
            warmup = launch_seconds(run, "--warmup=")
        key = (data.get("scenario", "legacy"), data.get("mode", "route"), width, height,
               seconds, 1 if warmup is None else warmup, cap)
        frame = percentiles(data, "frame_ms_p50_p95_p99_p999_max", path)
        gpu = percentiles(data, "gpu_ms_p50_p95_p99_p999_max", path)
        if not all(math.isfinite(x) and x >= 0 for x in [*frame, *gpu, data["average_fps"]]):
            raise ValueError(f"Bad timings in {path}")
        samples = data.get("sample_p50_p95_p99_p999_max", {})
        timing = data.get("timings_ms", {})
        work = data.get("work", {})
        phases = data.get("phases", [])
        impacts = [p for p in phases if p["phase"] == "impact"]
        # From an accepted brush request to the changed signal, to the next
        # frame after publication, to the actor at rest with the collider of
        # the cut, and from a wave of cuts to bodies at rest.
        publish = timing_percentiles(timing, "edit_to_publish", path)
        following = timing_percentiles(timing, "edit_to_next_frame", path)
        colliding = timing_percentiles(timing, "edit_to_collider", path)
        settling = timing_percentiles(timing, "collapse_to_idle", path)
        # The actor is at rest no earlier than the update after its publication.
        if any(rest < seen for rest, seen in zip(colliding, following)):
            raise ValueError(f"{path} has edit_to_collider before edit_to_next_frame")
        timings[key].append({name for name, values in (("edit_to_publish", publish),
                                                        ("edit_to_next_frame", following),
                                                        ("edit_to_collider", colliding),
                                                        ("collapse_to_idle", settling)) if values})
        groups[key].append({
            **worker_columns(data),
            "slow_frames": data.get("over_16_67ms"),
            "loads_s": data.get("loads_per_second"), "meshes_s": data.get("meshes_per_second"),
            "queue_peak": data.get("fortress", {}).get("peak_queued"),
            "source": path.name, "fps": data["average_fps"], "low1": data.get("one_percent_low"),
            "low01": data.get("point_one_percent_low"), "min_1s": required(data, "lowest_rolling_1s_fps", path),
            "p50": frame[0], "p95": frame[1], "p99": frame[2], "p999": frame[3], "max": frame[4],
            "gpu_p50": gpu[0], "gpu_p99": gpu[2], "startup_ms": required(data, "startup_ms", path),
            "render_cpu_p50": (data.get("render_cpu_ms_p50_p95_p99_p999_max") or [None])[0],
            "gpu_pct": (samples.get("gpu_pct") or [None])[0], "cpu_pct": (samples.get("cpu_pct") or [None])[0],
            "process_core_pct": (samples.get("process_core_pct") or [None])[0],
            "rss_mib": mib(data.get("peak_rss_bytes") or (samples.get("rss_bytes") or [None])[-1]),
            "video_mib": mib(data.get("peak_video_bytes") or (samples.get("video_bytes") or [None])[-1]),
            "draw_calls": (samples.get("draw_calls") or [None])[0],
            "visible_primitives": (samples.get("visible_primitives") or [None])[0],
            "blocks": data.get("peak_resident_blocks") or (samples.get("resident_blocks") or [None])[-1],
            "tasks": (samples.get("tasks") or [None])[-1],
            "publish_p95": publish[1] if len(publish) == 5 else None,
            "next_p50": following[0] if len(following) == 5 else None,
            "next_p95": following[1] if len(following) == 5 else None,
            "collide_p50": colliding[0] if len(colliding) == 5 else None,
            "collide_p95": colliding[1] if len(colliding) == 5 else None,
            "settle_p50": settling[0] if len(settling) == 5 else None,
            "first_impact_fps": impacts[0]["average_fps"] if impacts else None,
            "worst_impact_fps": min((item["average_fps"] for item in impacts), default=None),
            "wall_seconds": data["wall_seconds"], "frames": data["frames"],
            "loaded": data.get("blocks_loaded"), "unloaded": data.get("blocks_unloaded"),
            **{name: work.get(name) for name in ("cuts", "repairs", "support_cuts", "models", "cache_hits", "cache_misses",
                                                "waves", "peak_bodies", "peak_moving", "peak_collapsed",
                                                "debris_hits", "saves", "loads")},
        })
    if not groups:
        raise ValueError(f"No measured reports in {paths}")
    for label, planned, count in batches.values():
        if count != planned:
            raise ValueError(f"The {label} batch is incomplete: {count} of {planned} trials present. "
                             "Plot only completed batches")
    for key, measured in timings.items():
        # A median of the trials that carry a timing would pass for the lane's value.
        uneven = set.union(*measured) - set.intersection(*measured)
        if uneven:
            raise ValueError(f"{title(key)} carries {', '.join(sorted(uneven))} in some trials only")
    if len(identities) != 1 or len(binaries) > 1:
        raise ValueError("Keep each input set to one GPU, Godot version, build, process check "
                         "setting and process filter count")
    if len(caps) != 1:
        raise ValueError("Keep each input set to one frame cap: capped trials measure latency, "
                         "uncapped ones throughput")
    return groups, identities.pop()


def mib(value):
    return value / 1048576 if value is not None else None


def aggregate(records):
    out = {}
    for key in records[0]:
        if key == "source":
            continue
        values = [record[key] for record in records if record[key] is not None]
        reducer = min if key in {"min_1s", "worst_impact_fps"} else median
        if key in {"max", "rss_mib", "video_mib", "blocks", "peak_bodies", "peak_moving", "queue_peak",
                   "object_queue_peak", "object_running_peak", "object_input_mib", "object_pending_mib"}:
            reducer = max
        elif key == "slow_frames":
            reducer = sum
        out[key] = reducer(values) if values else None
    fps = [record["fps"] for record in records]
    return dict(out, n=len(fps), minimum=min(fps), maximum=max(fps))


def title(key):
    scenario, mode, width, height, seconds, warmup, cap = key
    label = scenario if mode == "route" else f"{scenario} / {mode}"
    return f"{label} · {width}×{height} · {seconds:g}s + {warmup:g}s warm-up" + (f" · {cap} FPS cap" if cap else "")


def fmt(value, decimals=1):
    return f"{value:,.{decimals}f}" if value is not None else "—"


def chart(output, adapter, rows, timing):
    name = "Frame time distribution" if timing else "Frame rate and slow frames"
    legend = ("Median, p95, p99, p99.9 and maximum · log scale in ms" if timing else
              "Average FPS · whisker shows repeat range · circles show 1% and 0.1% lows")
    colors = {"After": "#128574", "Before": "#667b97", "Measured": "#128574"}
    width, height = 1250, 152 + len(rows) * 44
    left, span = 473, 645
    fonts = "system-ui,sans-serif"
    svg = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" '
        f'viewBox="0 0 {width} {height}" role="img" aria-labelledby="title description">',
        f'<title id="title">{name}</title><desc id="description">{escape(adapter)}. {legend}.</desc>',
        '<rect width="100%" height="100%" fill="#f7fafb"/>',
        f'<g font-family="{fonts}" font-size="13" fill="#20354b">',
        f'<text x="25" y="34" font-size="23" font-weight="bold">{name}</text>',
        f'<text x="25" y="61" fill="#48657c">{escape(adapter)}  ·  {legend}</text>',
    ]
    if timing:
        low = math.floor(math.log2(max(.001, min(r["p50"] for _, _, r in rows))))
        high = max(low + 1, math.ceil(math.log2(max(r["max"] for _, _, r in rows))))
        ticks = [2 ** i for i in range(low, high + 1)]
        def xpos(x):
            return left + span * (math.log2(max(x, 2 ** low)) - low) / (high - low)
    else:
        peak = max(r["maximum"] for _, _, r in rows)
        interval = max(10, math.ceil(peak / 60) * 10)
        ticks = [interval * i for i in range(7)]
        def xpos(x):
            return left + span * x / ticks[-1]
    for tick in ticks:
        x = xpos(tick)
        svg.append(f'<path d="M{x:.1f} 101 V{height-30}" stroke="#d7e2e8"/>')
        svg.append(f'<text x="{x:.1f}" y="91" text-anchor="middle">{tick:g}</text>')
    for i, (key, role, row) in enumerate(rows):
        y = 124 + i * 44
        color = colors[role]
        svg.append(f'<text x="25" y="{y+4}" fill="{color}" font-weight="bold">{role}</text>')
        svg.append(f'<text x="112" y="{y+4}">{escape(title(key))}</text>')
        if timing:
            xvals = list(map(xpos, [row[k] for k in ("p50", "p95", "p99", "p999", "max")]))
            svg.append(f'<path d="M{xvals[0]:.1f} {y} H{xvals[-1]:.1f}" stroke="{color}" stroke-width="2"/>')
            for x, r, label in zip(xvals, [7, 5, 5, 4, 3], ("p50", "p95", "p99", "p999", "max")):
                svg.append(f'<circle cx="{x:.1f}" cy="{y}" r="{r}" fill="{color}" stroke="white">'
                           f'<title>{label} {row[label]:.3f} ms</title></circle>')
            text = f'p99 {row["p99"]:.2f} ms'
        else:
            svg.append(f'<rect x="{left}" y="{y-9}" width="{xpos(row["fps"])-left:.1f}" height="18" '
                       f'rx="4" fill="{color}" fill-opacity=".72"/>')
            for stat, tint in [("low1", "#132d41"), ("low01", "#ac5212")]:
                if row[stat] is not None:
                    svg.append(f'<circle cx="{xpos(row[stat]):.1f}" cy="{y}" r="5" fill="{tint}" '
                               f'stroke="white"><title>{stat} {row[stat]:.1f} FPS</title></circle>')
            if row["n"] > 1:
                svg.append(f'<path d="M{xpos(row["minimum"]):.1f} {y} H{xpos(row["maximum"]):.1f}" '
                           'stroke="#21394b" stroke-width="3"/>')
            text = f'{row["fps"]:.1f} FPS'
        svg.append(f'<text x="{left+span+17}" y="{y+4}" font-weight="bold">{text}</text>')
    svg.append("</g></svg>")
    output.write_text("\n".join(svg), encoding="utf-8")


def table(lines, caption, keys, rows):
    lines += ["", f"## {caption}", "", "| Route | Build | " + " | ".join(keys.values()) + " |",
              "|---|---|" + "---:|" * len(keys)]
    milliseconds = {"p50", "p95", "p99", "p999", "max", "gpu_p50", "gpu_p99", "render_cpu_p50", "publish_p95",
                    "next_p50", "next_p95", "collide_p50", "collide_p95", "settle_p50"}
    counts = {"draw_calls", "visible_primitives", "blocks", "cuts", "repairs", "support_cuts",
              "waves", "peak_bodies", "saves", "loads", "models", "debris_hits"}
    for key, role, row in rows:
        values = []
        for name in keys:
            decimals = 2 if name in milliseconds else 1
            if name in counts and row[name] is not None and float(row[name]).is_integer():
                decimals = 0
            values.append(fmt(row[name], decimals))
        lines.append(f"| {title(key)} | {role} | " + " | ".join(values) + " |")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--after", nargs="+", required=True, type=Path, help="Reports or directories")
    parser.add_argument("--before", nargs="+", type=Path, help="Optional matching baseline")
    parser.add_argument("--require-process-check", action="store_true",
                        help="Reject historical or shared runs without competing Godot checks")
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    after, identity = read(args.after, args.require_process_check)
    before = {}
    if args.before:
        before, other = read(args.before, args.require_process_check)
        if other != identity:
            raise ValueError("GPU, Godot version, process check setting or process filter count "
                             "changed between builds")
        if not set(before).intersection(after):
            raise ValueError("No matching workloads, modes, resolutions, durations, warm-ups and frame caps")
    trials = [record for group in (before, after) for records in group.values() for record in records]
    has_workers = any("object_jobs_s" in record for record in trials)
    if has_workers:
        for record in trials:
            for name in COLUMNS:
                record.setdefault(name, None)
    out = args.output
    out.mkdir(parents=True, exist_ok=True)
    isolation = ("The runner checked for competing Godot processes. Other GPU clients and short overlaps can go undetected."
                 if identity[2] else
                 "**Uncontrolled desktop load.** These trials did not check for competing Godot processes.")
    lines = ["# Shattered Coast benchmark", "", f"{identity[0]} · Godot {identity[1]}", "", isolation, "",
             "Rows show the median of repeat measurements. The worst second and worst impact "
             "show the lowest value across all trials. Maxima and peaks are the largest observed. "
             "Slow frames count intervals above 16.67 ms across all repeats. Missing counters appear as a dash. "
             "Frame times include stalls. Low FPS values use the mean duration of the slowest frames.", "",
             "![FPS by route](throughput.svg)", "", "![Frame timings](latency.svg)", "",
             "## Repeat range", "", "| Route | Build | Runs | FPS | Min–max | Change |",
             "|---|---|---:|---:|---:|---:|"]
    rows = []
    with (out / "runs.csv").open("w", newline="", encoding="utf-8") as file:
        writer = None
        for key in sorted(before.keys() | after.keys()):
            for role, inputs in (("Before", before), ("After" if before else "Measured", after)):
                if key not in inputs:
                    continue
                row = aggregate(inputs[key])
                rows.append((key, role, row))
                change = "—"
                if role == "After" and key in before:
                    change = f'{(row["fps"]/aggregate(before[key])["fps"] - 1)*100:+.1f}%'
                lines.append(f'| {title(key)} | {role} | {row["n"]} | {row["fps"]:.1f} | '
                             f'{row["minimum"]:.1f}–{row["maximum"]:.1f} | {change} |')
                for trial in inputs[key]:
                    record = dict(build=role, scenario=key[0], mode=key[1], width=key[2], height=key[3],
                                  duration=key[4], warmup=key[5], frame_cap=key[6], **trial)
                    if writer is None:
                        writer = csv.DictWriter(file, fieldnames=record, lineterminator="\n")
                        writer.writeheader()
                    writer.writerow(record)
    table(lines, "Frame rate", {"low1": "1% low", "low01": "0.1% low", "min_1s": "Worst second",
                               "worst_impact_fps": "Worst impact FPS"}, rows)
    table(lines, "Frame time in milliseconds", {"p50": "p50", "p95": "p95", "p99": "p99",
                                              "p999": "p99.9", "max": "Max", "gpu_p50": "GPU p50",
                                              "gpu_p99": "GPU p99", "render_cpu_p50": "Render CPU p50"}, rows)
    table(lines, "Streaming and stalls", {"loads_s": "Blocks/s", "meshes_s": "Meshes/s",
                                           "queue_peak": "Peak district queue", "slow_frames": "Slow frames"}, rows)
    if has_workers:
        table(lines, "Destruction workers and pending geometry", COLUMNS, rows)
        lines += ["", "Worker peaks include startup. Rates and mean job timings use the measured window. "
                  "Geometry volume covers vertex and UV2 payload before Godot conversion."]
    table(lines, "Sampled resources", {"cpu_pct": "CPU %", "gpu_pct": "GPU %", "rss_mib": "Peak RSS MiB",
                                     "video_mib": "Peak video MiB", "draw_calls": "Draws",
                                     "visible_primitives": "Visible primitives", "blocks": "Peak blocks"}, rows)
    table(lines, "Work completed", {"cuts": "Cuts", "repairs": "Repairs", "publish_p95": "Publish p95 ms",
                                    "next_p50": "Next frame p50 ms", "next_p95": "Next frame p95 ms",
                                    "collide_p50": "To collider p50 ms", "collide_p95": "To collider p95 ms",
                                    "settle_p50": "Settle p50 ms",
                                    "support_cuts": "Support cuts", "waves": "Waves", "peak_bodies": "Peak bodies",
                                    "debris_hits": "Debris cuts", "saves": "Saves", "loads": "Reloads",
                                    "models": "Models"}, rows)
    lines += ["", "\"Publish\" counts from the request to the changed signal, \"Next frame\" to the first "
              "update after the publication and \"To collider\" to the first update with the actor at rest, "
              "the collider of the cut built. \"Settle\" counts from a wave of cuts to bodies at rest.",
              "Sampled CPU, GPU and draw values use the per-run median. Peak memory, blocks and bodies "
              "use per-run maxima. Raw trial values are available in [runs.csv](runs.csv)."]
    (out / "report.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    chart(out / "throughput.svg", identity[0], rows, False)
    chart(out / "latency.svg", identity[0], rows, True)
    print(out / "report.md")


if __name__ == "__main__":
    main()
