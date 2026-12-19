#!/usr/bin/env python3
"""Print the README tables of a goals measurement from the trials in its archives.

Usage:
    python3 scripts/benchmark_tables.py --capped PATH [PATH ...] --uncapped PATH [PATH ...]
        [--before-capped PATH ...] [--before-uncapped PATH ...]
        [--endurance PATH ...] [--endurance-loops 3,9,14,20] [--again PATH ...]

A PATH is the output folder of scripts/benchmark-coast.py, the flat
measurements.zip of one (JSON, log, host.csv and trace of every trial) or a
single report. A trial is read with the console log and the trace beside it
(NAME.json, NAME.log, NAME.trace.jsonl), and refused unless its log says the
workload passed, its trace says the check for a competing Godot process was on
and its outcome is `validated`: a trial that ran beside another Godot is no
observation. The capped and the uncapped trials of a workload are two lanes,
each with a list of its own.

The tables are those of the README of a measurement (rust/docs/benchmarks/):
the frame time and the latency at the cap, one workload to a row, with the
medians of the trials and the lower worst second; a workload at the cap and
without one against the same workload of a baseline; and the levels of the
endurance trial at the point of the loops named. A latency row gives the p50,
p95 and p99 of each trial, the others the median over the trials. A loop is
numbered as endurance-growth.py numbers a circuit: the third is the reference
of the sixth goal.

`--again` names the trials of the same build run a second time, each after the
host had calmed. Its tables give what each of those launches ran against (the
load average and the wait before it, read from `launches.csv` of the input,
and the busy cores of the host between the trials, from its `host.csv`, as
scripts/coast_host_sample.py writes them) and the first series against that
repeat. With `--before-*` and `--other-build`, the trials of another build run
the same day, a table tells the day from the build over every measure of the
lanes all three hold. Standard library only, Python 3.10+.
"""
import argparse
import csv
import datetime as dt
import json
import math
from pathlib import Path, PurePosixPath
import re
from statistics import median
import sys
import zipfile

CAP_ORDER = ("edit", "save", "voxelize", "collapse", "debris")
FREE_ORDER = ("explore", "stream", "edit", "collapse", "debris", "save", "voxelize")
TITLES = {"explore": "Explore", "stream": "Stream", "edit": "Edit", "save": "Save",
          "voxelize": "Voxelize", "collapse": "Collapse", "debris": "Debris"}
QUANTILES = "p50_p95_p99_p999_max"
FRAME = "frame_ms_p50_p95_p99_p999_max"
FAILED = re.compile(r"ERROR:|panicked at|leaked at exit|COAST FAIL|SCRIPT ERROR")
CIRCUIT_SECONDS = 30.0
REFERENCE_LOOP = 3
DEFAULT_LOOPS = "3,9,14,20"
# Workload, measure, timing: the rows of the latency table, a workload's in this order.
LATENCY = (
    ("edit", "Next frame", "edit_to_next_frame"),
    ("edit", "Collider", "edit_to_collider"),
    ("save", "Next frame", "edit_to_next_frame"),
    ("save", "Collider", "edit_to_collider"),
    ("save", "Fortress reload", "load"),
    ("save", "One save", "save"),
    ("voxelize", "Next frame, all models", "edit_to_next_frame"),
    ("voxelize", "Next frame, prepared model", "cached_next_frame"),
    ("voxelize", "Next frame, first bake", "uncached_next_frame"),
    ("voxelize", "Collider, all models", "edit_to_collider"),
    ("voxelize", "Bake on the CPU workers", "uncached_prepare"),
    ("voxelize", "Template from the cache", "cached_prepare"),
    ("voxelize", "Installation of one model", "apply"),
    ("voxelize", "Colliders of one model", "collider"),
    ("collapse", "Ten cuts to idle", "collapse_to_idle"),
    ("debris", "To idle", "collapse_to_idle"),
)


def publish(index):
    return lambda trial: timing(trial, "edit_to_publish", index)


def seen(index):
    return lambda trial: timing(trial, "edit_to_next_frame", index)


def collider(index):
    return lambda trial: timing(trial, "edit_to_collider", index)


def cached(index):
    return lambda trial: timing(trial, "cached_next_frame", index)


def baked(index):
    return lambda trial: timing(trial, "uncached_next_frame", index)


def frame_time(index):
    return lambda trial: frame(trial, index)


# Label, the medians a cell joins, and how a cell is written: the rows of the
# table of a measurement against its baseline, at the cap.
COMPARE = (
    ("Wall: cuts in {seconds} seconds", (("edit", lambda trial: work(trial, "cuts")),), "count"),
    ("Models cut in {seconds} seconds", (("voxelize", lambda trial: work(trial, "models")),), "count"),
    ("Wall: request to publication, p50", (("edit", publish(0)),), "ms"),
    ("Wall: request to publication, p95", (("edit", publish(1)),), "ms"),
    ("Wall: request to the next frame, p50", (("edit", seen(0)),), "ms"),
    ("Wall: request to the next frame, p95", (("edit", seen(1)),), "ms"),
    ("Wall: request to its collider, p50", (("edit", collider(0)),), "ms"),
    ("Wall: request to its collider, p95", (("edit", collider(1)),), "ms"),
    ("Wall: request to its collider, p99", (("edit", collider(2)),), "ms"),
    ("Model: request to its collider, p50", (("voxelize", collider(0)),), "ms"),
    ("Model: request to its collider, p95", (("voxelize", collider(1)),), "ms"),
    ("Prepared model: request to the next frame, p50", (("voxelize", cached(0)),), "ms"),
    ("Prepared model: request to the next frame, p95", (("voxelize", cached(1)),), "ms"),
    ("First bake: request to the next frame, p50", (("voxelize", baked(0)),), "ms"),
    ("First bake: request to the next frame, p95", (("voxelize", baked(1)),), "ms"),
    ("`save`: request to its collider, p99", (("save", collider(2)),), "ms"),
    ("Collapse: ten cuts to idle, p50", (("collapse", lambda trial: timing(trial, "collapse_to_idle", 0)),),
     "grouped ms"),
    ("Debris: to idle, p50", (("debris", lambda trial: timing(trial, "collapse_to_idle", 0)),), "grouped ms"),
    *[(f"{'Wall' if name == 'edit' else TITLES[name]}: frame time p99 / maximum",
       tuple((name, frame_time(index)) for index in (2, 4)), "ms")
      for name in ("edit", "voxelize", "collapse", "debris")],
)


def number(value):
    return value if isinstance(value, (int, float)) and not isinstance(value, bool) \
        and math.isfinite(value) else None


def utc(value):
    return dt.datetime.fromisoformat(value)


def launches(files):
    """The reading before each launch of an input, by trial: the load average, the seconds waited and the moment.

    None where the input keeps no `launches.csv`.
    """
    text = files.get("launches.csv")
    if text is None:
        return None
    rows = list(csv.reader(text.decode("utf-8").splitlines()))
    if not rows or rows[0] != ["utc", "trial", "loadavg_before_launch", "waited_s"]:
        raise ValueError("launches.csv begins with utc,trial,loadavg_before_launch,waited_s")
    return {row[1]: (float(row[2]), float(row[3]), utc(row[0])) for row in rows[1:] if row}


def host_rows(files):
    """The rows of the host sampler of an input: the moment, the load average and the busy cores."""
    text = files.get("host.csv")
    if text is None:
        return []
    rows = list(csv.reader(text.decode("utf-8").splitlines()))
    if not rows or rows[0] != ["utc", "loadavg_1m", "busy_cores"]:
        raise ValueError("host.csv begins with utc,loadavg_1m,busy_cores")
    return [(utc(row[0]), float(row[1]), float(row[2])) for row in rows[1:] if row]


def files_of(path):
    """The files a path holds, by name: a folder, a flat archive or the files of one trial.

    A report named alone brings the files of its trial beside it, its log and
    its trace among them.
    """
    path = Path(path)
    if path.is_dir():
        return {entry.name: entry.read_bytes() for entry in sorted(path.iterdir()) if entry.is_file()}
    if zipfile.is_zipfile(path):
        with zipfile.ZipFile(path) as archive:
            return {PurePosixPath(name).name: archive.read(name)
                    for name in archive.namelist() if not name.endswith("/")}
    return {entry.name: entry.read_bytes() for entry in sorted(path.parent.iterdir())
            if entry.is_file() and entry.name.startswith(path.stem + ".")}


def read_trial(name, files, origin):
    """One trial of a workload from its report, its log and its trace.

    None for a report of another route (it has no scenario). A trial that did
    not pass, that lacks its log or its trace, or that cannot show that it ran
    alone is an error: its numbers would pass for an observation.
    """
    where = f"{origin}:{name}"
    data = json.loads(files[name])
    if not isinstance(data, dict) or "average_fps" not in data or "scenario" not in data:
        return None
    scenario = data["scenario"]
    if data.get("success") is not True or data.get("software_renderer"):
        raise ValueError(f"{where} is not a passed trial on the GPU")
    log, trace = files.get(name[:-5] + ".log"), files.get(name[:-5] + ".trace.jsonl")
    if log is None or trace is None:
        raise ValueError(f"{where} lacks its log or its trace")
    log = log.decode("utf-8", errors="replace")
    if f"COAST PASS {scenario} " not in log or FAILED.search(log):
        raise ValueError(f"{where} did not pass, as its log says")
    records = [json.loads(line) for line in trace.decode("utf-8").splitlines() if line.strip()]
    run = data.get("run") if isinstance(data.get("run"), dict) else {}
    first = records[0] if records else {}
    last = records[-1] if records else {}
    # The runner writes the attempt before it checks for another Godot and launches,
    # and `validated` after the checks during the trial and after its exit.
    if (first.get("event") != "attempt" or first.get("godot_process_check") is not True
            or last.get("event") != "end" or last.get("outcome") != "validated"
            or run.get("godot_process_check") is not True):
        raise ValueError(f"{where} did not start with the check for a competing Godot process, "
                         "or did not end validated")
    if any(run.get(key) != first.get(key) for key in ("library_sha256", "demo_sha256")):
        raise ValueError(f"{where} was not built from what its trace says")
    cap = data.get("max_fps", 0)
    if type(cap) is not int or cap < 0:
        raise ValueError(f"{where} has no whole-number frame cap")
    for field in (FRAME, "gpu_ms_p50_p95_p99_p999_max"):
        values = data.get(field)
        if (not isinstance(values, list) or len(values) != 5
                or any(number(value) is None or value < 0 for value in values)):
            raise ValueError(f"{where} lacks five finite frame or GPU times")
    if (number(data.get("frames")) is None or data["frames"] < 2 or data["drawn"] < data["frames"] - 1
            or data["gpu_samples"] < data["frames"] * .9 or data.get("vsync_mode") != 0
            or number(data.get("lowest_rolling_1s_fps")) is None):
        raise ValueError(f"{where} lacks a rendered trial with measured GPU times")
    width, height = map(int, re.findall(r"\d+", data["viewport"]))
    readings = launches(files)
    return dict(key=(scenario, data.get("mode", "route"), width, height, data.get("requested_seconds"),
                     data.get("warmup_seconds"), cap),
                repeat=run.get("repeat", 0), name=name, data=data,
                launch=None if readings is None else readings.get(name[:-5]),
                window=(utc(first["utc"]), utc(last["utc"])) if "utc" in first and "utc" in last else None,
                identity=(data["adapter"], data["godot"], run.get("extra_process_checks", 0)),
                build=(run["library_sha256"], run["demo_sha256"]))


def trials_of(paths, scenario=None):
    """The trials of every path, in the order they ran; of one workload where one is named.

    Every trial is read with its log and its trace. A path holds reports of
    other routes too: those are left out. A path without one trial of a
    workload is an error: a pattern that matched nothing would print nothing.
    """
    trials = []
    for path in paths:
        files = files_of(path)
        found = []
        for name in sorted(files):
            if not name.endswith(".json") or name.endswith(".failed.json"):
                continue
            trial = read_trial(name, files, path)
            if trial is not None and (scenario is None or trial["key"][0] == scenario):
                found.append(trial)
        if not found:
            raise ValueError(f"{path} holds no {'endurance ' if scenario else ''}trial with its report, "
                             "its log and its trace")
        trials += found
    return trials


def merge(groups, more):
    """Add the lanes of one input to another's, by extending the list of a lane.

    `update` would put the trials without a cap where the capped ones of the
    lane were and leave the table at the cap with nothing to print.
    """
    for key, trials in more.items():
        groups.setdefault(key, []).extend(trials)
    return groups


def every(groups):
    """Every trial of the lanes."""
    return [trial for lane in groups.values() for trial in lane]


def one_identity(*sources):
    """The machine the trials of every input ran on: one GPU, Godot version and process check."""
    identities = {trial["identity"] for source in sources for trial in every(source)}
    if len(identities) > 1:
        raise ValueError("The trials mix machines: keep one GPU, Godot version, process check "
                         "setting and process filter count")
    return next(iter(identities), None)


def one_build(*sources):
    """The demo and library every trial was built from, where there is a trial."""
    builds = {trial["build"] for source in sources for trial in every(source)}
    if len(builds) > 1:
        raise ValueError("The trials come from more than one build; keep a measurement to one")
    return next(iter(builds), None)


def collect(paths):
    """The trials of the paths by lane, in the order they ran.

    A lane is a workload, a mode, a resolution, a duration, a warm-up and a frame
    cap. The capped and the uncapped trials of a workload fall in two lanes.
    """
    groups = {}
    for trial in trials_of(paths):
        merge(groups, {trial["key"]: [trial]})
    one_identity(groups)
    one_build(groups)
    for lane in groups.values():
        lane.sort(key=lambda trial: trial["repeat"])
    return groups


def lane(groups, scenario, cap):
    """The trials of a workload at a cap: without one where the cap is 0."""
    keys = [key for key in groups if key[0] == scenario and key[6] == cap]
    if len(keys) > 1:
        raise ValueError(f"{scenario} ran in {len(keys)} lanes at a cap of {cap}: keep one mode, "
                         "resolution, duration and warm-up")
    return groups.get(keys[0], []) if keys else []


def cap_of(groups):
    """The one frame cap above zero that the trials of a capped input ran at."""
    caps = {key[6] for key in groups}
    if len(caps) != 1 or 0 in caps:
        raise ValueError(f"A capped input runs at one frame cap above zero, not {sorted(caps)}")
    return caps.pop()


def timing(trial, name, index):
    """One of the p50, p95, p99, p99.9 and max of a timing; none where the report lacks it."""
    entry = trial["data"].get("timings_ms", {}).get(name)
    values = entry.get(QUANTILES) if isinstance(entry, dict) else None
    if not isinstance(values, list) or len(values) != 5:
        return None
    return values[index]


def work(trial, name):
    """One count of the work a trial did; none where the report lacks it."""
    return trial["data"].get("work", {}).get(name)


def frame(trial, index):
    return trial["data"][FRAME][index]


def middle(trials, read):
    """The median of what the trials carry; none where none does."""
    values = [value for value in (read(trial) for trial in trials) if value is not None]
    return median(values) if values else None


def lowest(trials, read):
    """The least of what the trials carry; none where none does."""
    values = [value for value in (read(trial) for trial in trials) if value is not None]
    return min(values) if values else None


def ms(value, thousands=False):
    """Milliseconds to two decimals, the thousands separated where asked."""
    if value is None:
        return "—"
    return f"{value:,.2f}" if thousands else f"{value:.2f}"


def fps(value):
    return "—" if value is None else f"{value:.1f}"


def whole(value):
    return "—" if value is None else f"{round(value):,}"


def count(value):
    """A count as the README writes it: whole without decimals, else to one."""
    if value is None:
        return "—"
    return f"{value:,.0f}" if float(value).is_integer() else f"{value:,.1f}"


def compare_cell(values, kind):
    """A cell of the table against a baseline: a count, or one or two medians in ms with the unit."""
    if kind == "count":
        return count(values[0])
    text = " / ".join(ms(value, thousands=kind == "grouped ms") for value in values)
    return text if "—" in text else f"{text} ms"


def table(out, caption, header, rows, left=1):
    """Append a table as the README writes it: `left` columns to the left, the rest to the right."""
    out += ["", f"## {caption}", "", "| " + " | ".join(header) + " |",
            "|" + "---|" * left + "---:|" * (len(header) - left)]
    out += ["| " + " | ".join(row) + " |" for row in rows]


def frame_table(out, groups, cap):
    """The frame time at the cap: the medians of the trials, the lower worst second."""
    rows = []
    for scenario in CAP_ORDER:
        trials = lane(groups, scenario, cap)
        if trials:
            rows.append([TITLES[scenario], *(ms(middle(trials, lambda t, i=i: frame(t, i))) for i in range(5)),
                         fps(middle(trials, lambda t: t["data"].get("one_percent_low"))),
                         fps(middle(trials, lambda t: t["data"].get("point_one_percent_low"))),
                         whole(lowest(trials, lambda t: t["data"]["lowest_rolling_1s_fps"]))])
    if rows:
        table(out, f"Frame time at a cap of {cap}",
              ["Workload", "p50 ms", "p95 ms", "p99 ms", "p99.9 ms", "Max ms (median)", "1% low",
               "0.1% low", "Worst second"], rows)


def latency_table(out, groups, cap):
    """The latency at the cap: the p50, p95 and p99 of each trial of a workload."""
    rows = []
    for scenario, label, name in LATENCY:
        trials = lane(groups, scenario, cap)
        if trials:
            rows.append([f"`{scenario}`", label,
                         *(" / ".join(ms(timing(trial, name, index)) for trial in trials) for index in range(3))])
    if rows:
        table(out, f"Latency at a cap of {cap}", ["Workload", "Measure", "p50 ms", "p95 ms", "p99 ms"],
              rows, left=2)


def compare_table(out, after, before, cap, seconds):
    """The workloads at the cap against the baseline's, which ran at the same cap:
    the medians of the trials."""
    rows = []
    for label, reads, kind in COMPARE:
        row = [label.format(seconds=seconds)]
        for source in (before, after):
            row.append(compare_cell([middle(lane(source, scenario, cap), read) for scenario, read in reads], kind))
        rows.append(row)
    table(out, "Before and after", ["Measure", "Before", "After"], rows)


def free_table(out, groups):
    """The workloads without a cap: each trial's FPS, then the medians and the lower worst second."""
    rows = []
    for scenario in FREE_ORDER:
        trials = lane(groups, scenario, 0)
        if trials:
            rows.append([TITLES[scenario], " / ".join(fps(trial["data"]["average_fps"]) for trial in trials),
                         fps(median(trial["data"]["average_fps"] for trial in trials)),
                         whole(lowest(trials, lambda t: t["data"]["lowest_rolling_1s_fps"])),
                         fps(middle(trials, lambda t: t["data"].get("one_percent_low"))),
                         ms(middle(trials, lambda t: frame(t, 2))), ms(middle(trials, lambda t: frame(t, 4)))])
    if rows:
        table(out, "Uncapped", ["Workload", "FPS", "Median FPS", "Worst second", "1% low", "p99 ms",
                                "Max ms (median)"], rows)


def against_table(out, after, before):
    """The workloads without a cap against the baseline's: the medians of the trials."""
    rows = []
    columns = FREE_COLUMNS
    for scenario in FREE_ORDER:
        trials, base = lane(after, scenario, 0), lane(before, scenario, 0)
        if not trials:
            continue
        cells = [" → ".join(show(middle(part, read)) for part in (base, trials)) for read, show in columns]
        cells.append(" → ".join(whole(lowest(part, lambda t: t["data"]["lowest_rolling_1s_fps"]))
                                for part in (base, trials)))
        rows.append([TITLES[scenario], *cells])
    table(out, "Against the baseline, medians of the trials",
          ["Workload", "FPS", "1% low", "p99 ms", "Max ms (median)", "Worst second"], rows)


QUANTILE_NAMES = ("p50", "p95", "p99", "p999", "max")


def measures(trial):
    """Every number of a report that the protocol reads, by name: the five frame times, the frame
    rates and the worst second, the five values of each timing and the counts of work."""
    data = trial["data"]
    found = {name: data[name] for name in ("average_fps", "one_percent_low", "point_one_percent_low",
                                            "lowest_rolling_1s_fps") if number(data.get(name)) is not None}
    for index, quantile in enumerate(QUANTILE_NAMES):
        found[f"frame.{quantile}"] = frame(trial, index)
    for name in data.get("timings_ms", {}):
        for index, quantile in enumerate(QUANTILE_NAMES):
            value = timing(trial, name, index)
            if value is not None:
                found[f"{name}.{quantile}"] = value
    for name, value in data.get("work", {}).items():
        if number(value) is not None:
            found[f"work.{name}"] = value
    return found


def spread_table(out, first, again, other, before):
    """The day against the build, over every measure of the lanes all hold: how many differ by more
    than 5% between the medians, and in how many every trial of one side lies beyond every trial of
    the other. Two trials against two do that by chance in one measure in three, four against two
    in two of fifteen. A measure counts where both medians are above zero."""
    rows = []
    for label, left, right, chance in (
            ("The third measurement against its build of today", before, other, "1 in 3"),
            ("The two builds of one day, two trials of each", first, other, "1 in 3"),
            ("The two builds of one day, four of this build", merge(merge({}, first), again), other, "2 in 15")):
        count = differ = beyond = higher = lower = 0
        for key, trials in left.items():
            base = right.get(key, [])
            if not base:
                continue
            here = [measures(trial) for trial in trials]
            there = [measures(trial) for trial in base]
            names = set(here[0])
            for values in (*here[1:], *there):
                names &= set(values)
            for name in names:
                mine = median(values[name] for values in here)
                theirs = median(values[name] for values in there)
                if mine <= 0 or theirs <= 0:
                    continue
                count += 1
                if abs(mine - theirs) / mine > 0.05:
                    differ += 1
                    higher += mine > theirs
                    lower += mine < theirs
                if max(values[name] for values in here) < min(values[name] for values in there) or \
                        min(values[name] for values in here) > max(values[name] for values in there):
                    beyond += 1
        moved = f"{differ}" if left is before else f"{differ}, {higher} higher on this build and {lower} lower"
        rows.append([label, f"{count:,}", moved, f"{beyond:,}", chance])
    table(out, "The day against the build",
          ["Comparison", "Measures", "By more than 5%", "Every trial beyond the other's", "By chance"], rows)


FREE_COLUMNS = ((lambda t: t["data"]["average_fps"], fps), (lambda t: t["data"].get("one_percent_low"), fps),
                (lambda t: frame(t, 2), ms), (lambda t: frame(t, 4), ms))
WORST = (lambda t: t["data"]["lowest_rolling_1s_fps"], whole)
CAP_COLUMNS = ((lambda t: frame(t, 2), ms), (lambda t: frame(t, 3), ms), (lambda t: frame(t, 4), ms),
               (lambda t: t["data"].get("one_percent_low"), fps))
QUIET_EDGE = dt.timedelta(seconds=3)


def again_table(out, caption, scenarios, first, again, cap, columns, names):
    """The first series of the lanes and their repeat against each other: the medians of the trials
    and the lower worst second, `first → again` in a cell."""
    rows = []
    for scenario in scenarios:
        base, trials = lane(first, scenario, cap), lane(again, scenario, cap)
        if base and trials:
            cells = [" → ".join(show(middle(part, read)) for part in (base, trials)) for read, show in columns]
            rows.append([TITLES[scenario], *cells,
                         " → ".join(WORST[1](lowest(part, WORST[0])) for part in (base, trials))])
    if rows:
        table(out, caption, ["Workload", *names, "Worst second"], rows)


def longest_table(out, first, again):
    """The longest frame of each trial without a cap, the first series and the repeat."""
    rows = []
    for scenario in FREE_ORDER:
        base, trials = lane(first, scenario, 0), lane(again, scenario, 0)
        if base and trials:
            rows.append([TITLES[scenario], *(" / ".join(ms(frame(trial, 4)) for trial in part) + " ms"
                                           for part in (base, trials))])
    if rows:
        table(out, "Longest frame of each trial, without a cap",
              ["Workload", "First series", "Repeat on a quiet host"], rows)


def host_table(out, groups, rows):
    """What the launches of the repeat ran against: the load average before each and the wait for it,
    and the busy cores of the host in the time of a lane while no trial ran."""
    lanes = {}
    for key, trials in groups.items():
        lanes.setdefault((key[6], key[4]), []).extend(trials)
    windows = [trial["window"] for trial in every(groups)]
    if any(window is None for window in windows):
        raise ValueError("A trial of the lanes run again has a trace without its times")
    table_rows = []
    for (cap, seconds), trials in sorted(lanes.items(), key=lambda item: (item[0][0] == 0, item[0][1])):
        unread = [trial["name"] for trial in trials if trial["launch"] is None]
        if unread:
            raise ValueError(f"{unread[0]} of the lanes run again has no reading before its launch")
        averages = [trial["launch"][0] for trial in trials]
        waits = [trial["launch"][1] for trial in trials]
        start = min(trial["launch"][2] for trial in trials) - QUIET_EDGE
        end = max(trial["window"][1] for trial in trials) + QUIET_EDGE
        quiet = sorted(busy for moment, _, busy in rows if start <= moment <= end
                       and all(not before - QUIET_EDGE <= moment <= after + QUIET_EDGE
                               for before, after in windows))
        if not quiet:
            raise ValueError("host.csv has no row between the trials of a lane run again")
        tenth, nine_tenths = len(quiet) // 10, len(quiet) * 9 // 10
        name = f"At a cap of {cap}" if cap else f"Without a cap, {seconds:g} s"
        table_rows.append([name, str(len(trials)), f"{min(averages):.2f}–{max(averages):.2f}",
                           f"{min(waits):g}–{max(waits):g} s", f"{quiet[tenth]:.1f}–{quiet[nine_tenths]:.1f}"])
    table(out, "The repeat against its host",
          ["Lane", "Trials", "Load average before the launch", "Wait for it", "Host with no trial, cores"],
          table_rows)


def matching_points(samples, circuits, window=6.0):
    """The sampler row of each circuit, as endurance-growth.py takes it: the earliest row
    in the first `window` seconds of the circuit, else the latest one before it."""
    rows = sorted((row for row in samples if isinstance(row, dict) and number(row.get("s")) is not None),
                  key=lambda row: row["s"])
    points = {}
    for circuit in range(circuits):
        boundary = CIRCUIT_SECONDS * circuit
        after = [row for row in rows if boundary <= row["s"] <= boundary + window]
        if after:
            points[circuit] = after[0]
            continue
        earlier = [row for row in rows if boundary - window <= row["s"] < boundary]
        points[circuit] = earlier[-1] if earlier else None
    return points


def endurance_table(out, trial, loops):
    """The levels of the endurance trial at the point of the loops named, the reference first among them."""
    data = trial["data"]
    circuits = int(number(data.get("work", {}).get("completed_circuits")) or 0)
    points = matching_points(data.get("samples") or [], circuits)
    rows = []
    for loop in loops:
        if loop > circuits:
            break
        row = points.get(loop - 1)
        if row is None:
            raise ValueError(f"{trial['name']} has no sample at loop {loop}")
        label = f"{loop}, the reference" if loop == REFERENCE_LOOP else str(loop)
        mib = lambda key: "—" if number(row.get(key)) is None else f"{row[key] / 2 ** 20:,.1f}"
        rows.append([label, f"{row['s']:.2f}", count(row.get("resident_blocks")), count(row.get("mesh_blocks")),
                     mib("rss_bytes"), mib("video_bytes"), count(row.get("objects")), count(row.get("orphans")),
                     count(row.get("physics_active"))])
    if not rows:
        return
    seconds = f"{data['requested_seconds']:g}"
    table(out, "Nothing accumulates" + (f", {seconds} seconds" if loops[-1] > circuits else ""),
          ["Loop", "t s", "Blocks", "Meshed", "RSS MiB", "Video MiB", "Objects", "Orphan nodes", "Bodies"], rows)
    totals = data["work"]
    print(f"Endurance, {seconds} s: cuts={totals.get('cuts')} repairs={totals.get('repairs')} "
          f"circuits={circuits} distance={data.get('distance_m', 0) / 1000:,.1f} km "
          f"{fps(data['average_fps'])} FPS on average")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--capped", nargs="+", type=Path, default=[], help="Trials at the frame cap")
    parser.add_argument("--uncapped", nargs="+", type=Path, default=[], help="Trials without a cap")
    parser.add_argument("--before-capped", nargs="+", type=Path, default=[],
                        help="The same workloads at the cap, of the baseline")
    parser.add_argument("--before-uncapped", nargs="+", type=Path, default=[],
                        help="The same workloads without a cap, of the baseline")
    parser.add_argument("--endurance", nargs="+", type=Path, default=[], help="Endurance trials")
    parser.add_argument("--endurance-loops", default=DEFAULT_LOOPS,
                        help=f"Comma-separated loops of the endurance table (default {DEFAULT_LOOPS})")
    parser.add_argument("--again", nargs="+", type=Path, default=[],
                        help="The lanes of the record run again on the same build, each trial after the host "
                             "calmed, with launches.csv and host.csv among their files")
    parser.add_argument("--other-build", nargs="+", type=Path, default=[],
                        help="The lanes of another build run the same day as the record, with --before-* and "
                             "--again: the table that tells the day from the build")
    args = parser.parse_args()
    try:
        loops = tuple(int(item) for item in args.endurance_loops.split(","))
    except ValueError:
        parser.error("--endurance-loops takes whole numbers of loops")
    if not loops or list(loops) != sorted(set(loops)) or loops[0] < 1:
        parser.error("--endurance-loops takes loops in rising order, from the first")
    capped, free = collect(args.capped), collect(args.uncapped)
    after = merge(merge({}, capped), free)
    before = merge(collect(args.before_capped), collect(args.before_uncapped))
    one_identity(after, before)
    for source in (after, before):
        one_build(source)
    out = []
    if capped:
        cap = cap_of(capped)
        frame_table(out, capped, cap)
        latency_table(out, capped, cap)
        if args.before_capped:
            compare_table(out, capped, collect(args.before_capped), cap, f"{next(iter(capped))[4]:g}")
    if free:
        free_table(out, free)
        if args.before_uncapped:
            against_table(out, free, collect(args.before_uncapped))
    if args.again:
        again = collect(args.again)
        one_identity(again, after)
        if one_build(again) != one_build(after):
            raise ValueError("The lanes run again come from another build than the record: a repeat is of one build")
        rows = [row for path in args.again for row in host_rows(files_of(path))]
        if not rows:
            raise ValueError("The lanes run again carry no host.csv, the rows of the host sampler")
        host_table(out, again, rows)
        capped_again = {key: trials for key, trials in again.items() if key[6]}
        if capped_again:
            cap = cap_of(capped_again)
            again_table(out, f"At a cap of {cap}: the first series and its repeat", CAP_ORDER, capped, capped_again,
                        cap, CAP_COLUMNS, ("p99 ms", "p99.9 ms", "Max ms (median)", "1% low"))
        free_again = {key: trials for key, trials in again.items() if not key[6]}
        if free_again:
            again_table(out, "Without a cap: the first series and its repeat", FREE_ORDER, free, free_again, 0,
                        FREE_COLUMNS, ("Median FPS", "1% low", "p99 ms", "Max ms (median)"))
            longest_table(out, free, free_again)
    if args.other_build:
        if not (args.again and (args.before_capped or args.before_uncapped)):
            raise ValueError("--other-build needs --before-capped or --before-uncapped, and --again")
        other = collect(args.other_build)
        one_identity(other, after)
        if one_build(other) == one_build(after):
            raise ValueError("--other-build names the build of the record itself: name another build")
        one_build(other)
        spread_table(out, after, again, other, before)
    endurance = trials_of(args.endurance, "endurance")
    one_identity({(): endurance})
    one_build({(): endurance})
    for trial in sorted(endurance, key=lambda trial: trial["data"].get("requested_seconds") or 0):
        endurance_table(out, trial, loops)
    if not out:
        raise ValueError("No table to print: no workload of the protocol is among the trials")
    for line in out:
        print(line)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, TypeError, zipfile.BadZipFile) as exc:
        sys.exit(f"{Path(sys.argv[0]).name}: {exc}")
