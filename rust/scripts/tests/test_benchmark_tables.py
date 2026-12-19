"""The README tables of a goals measurement from the trials in its archives. These tests never render."""
from contextlib import redirect_stderr, redirect_stdout
import importlib.util
import io
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch
import zipfile

script = Path(__file__).resolve().parents[1] / "benchmark_tables.py"
BENCHMARKS = script.parents[1] / "docs" / "benchmarks"
EDIT_FREE = ("edit", "smooth", 1920, 1080, 16.0, 2.0, 0)


def load_script(name):
    spec = importlib.util.spec_from_file_location(name, script.with_name(name + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


tables = load_script("benchmark_tables")


def quantiles(p50, p95=None, p99=None):
    """The five values a timing carries; past the p99 a small sample repeats its last value."""
    p95 = p50 if p95 is None else p95
    p99 = p95 if p99 is None else p99
    return {"n": 10, "p50_p95_p99_p999_max": [p50, p95, p99, p99, p99]}


def report(scenario="edit", cap=0, repeat=1, timings=None, work=None, frames=None, samples=None, **fields):
    """A report in the schema of coast_bench_metrics.gd, as the runner collects it."""
    data = {
        "scenario": scenario, "mode": "smooth", "success": True, "failure": "", "software_renderer": False,
        "adapter": "Test GPU", "godot": "4.8.stable", "viewport": "1920x1080", "vsync_mode": 0, "max_fps": cap,
        "requested_seconds": 16.0, "warmup_seconds": 2.0, "wall_seconds": 16.01, "distance_m": 0,
        "frames": 960, "drawn": 960, "gpu_samples": 960, "average_fps": 60.0,
        "one_percent_low": 59.0, "point_one_percent_low": 58.0, "lowest_rolling_1s_fps": 59,
        "frame_ms_p50_p95_p99_p999_max": frames or [16.67, 16.82, 16.85, 16.98, 17.0],
        "gpu_ms_p50_p95_p99_p999_max": [1.5, 1.8, 1.9, 2.0, 2.0],
        "timings_ms": timings or {}, "work": work or {}, "samples": samples or [],
        "run": {"label": "test", "repeat": repeat, "scenario": scenario, "godot_process_check": True,
                "extra_process_checks": 0, "library_sha256": "library", "demo_sha256": "demo"},
    }
    data.update(fields)
    return data


def scaled(data, frame, timing, rate, work=1.0):
    """The report of a trial of another build: its frame times, its timings, its rates and its
    counts of work each by their own factor."""
    other = json.loads(json.dumps(data))
    other["frame_ms_p50_p95_p99_p999_max"] = [value * frame for value in data["frame_ms_p50_p95_p99_p999_max"]]
    for entry in other["timings_ms"].values():
        entry["p50_p95_p99_p999_max"] = [value * timing for value in entry["p50_p95_p99_p999_max"]]
    for name in ("average_fps", "one_percent_low", "point_one_percent_low", "lowest_rolling_1s_fps"):
        other[name] = data[name] * rate
    other["work"] = {name: value * work for name, value in data["work"].items()}
    return other


def write_trial(root, name, data=None, check=True, outcome="validated", passed=True, library="library"):
    """Write a trial as the runner leaves it: NAME.json, and beside it NAME.log and NAME.trace.jsonl."""
    data = data if data is not None else report()
    root.mkdir(parents=True, exist_ok=True)
    (root / f"{name}.json").write_text(json.dumps(data), encoding="utf-8")
    marker = f"COAST PASS {data['scenario']}  frames=960 fps=60.0" if passed else f"COAST FAIL {data['scenario']} x"
    (root / f"{name}.log").write_text(f"Godot Engine v4.8.stable\n{marker}\n", encoding="utf-8")
    records = [{"utc": "2026-12-19T12:00:00+00:00", "event": "attempt", "scenario": data["scenario"],
                "mode": "smooth", "godot_process_check": check, "library_sha256": library, "demo_sha256": "demo"},
               {"utc": "2026-12-19T12:00:20+00:00", "event": "end", "outcome": outcome}]
    (root / f"{name}.trace.jsonl").write_text("".join(json.dumps(record) + "\n" for record in records),
                                              encoding="utf-8")
    return root / f"{name}.json"


def blocks(text):
    """The tables of a text: each the list of its lines, the header first."""
    found, current = [], []
    for line in text.splitlines():
        if line.startswith("|"):
            current.append(line)
        elif current:
            found.append(current)
            current = []
    if current:
        found.append(current)
    return found


def run(*arguments):
    output = io.StringIO()
    with patch.object(sys, "argv", ["benchmark_tables.py", *map(str, arguments)]), \
            redirect_stdout(output), redirect_stderr(io.StringIO()):
        tables.main()
    return output.getvalue()


def archive(folder, target):
    """A flat measurements.zip of the trials in a folder, as a record packs them."""
    target.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(target, "w") as packed:
        for path in sorted(folder.iterdir()):
            packed.write(path, path.name)
    return target


class ReadingTrials(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)

    def test_a_trial_is_read_with_its_log_and_its_trace(self):
        write_trial(self.root, "a", report(repeat=2))
        write_trial(self.root, "b", report(repeat=1))
        (self.root / "legacy.json").write_text(json.dumps({"saved": True, "average_fps": 60}), encoding="utf-8")
        (self.root / "c.failed.json").write_text("{", encoding="utf-8")
        found = tables.trials_of([self.root])
        self.assertEqual([trial["name"] for trial in found], ["a.json", "b.json"])
        self.assertEqual(found[0]["key"], EDIT_FREE)
        self.assertEqual([trial["repeat"] for trial in tables.collect([self.root])[EDIT_FREE]], [1, 2])

    def test_a_trial_that_cannot_show_it_ran_alone_is_refused(self):
        unchecked = {"repeat": 1, "godot_process_check": False, "library_sha256": "library", "demo_sha256": "demo"}
        other = {"repeat": 1, "godot_process_check": True, "library_sha256": "another", "demo_sha256": "demo"}
        cases = {
            "unchecked": (report(), dict(check=False), None),
            "unchecked-report": (report(run=unchecked), {}, None),
            "stopped": (report(), dict(outcome="stopped"), None),
            "lost": (report(), dict(outcome="device_lost"), None),
            "unsuccessful": (report(success=False), {}, None),
            "software": (report(software_renderer=True), {}, None),
            "failed": (report(), dict(passed=False), None),
            "other-build": (report(run=other), {}, None),
            "short-times": (report(frame_ms_p50_p95_p99_p999_max=[1.0, 2.0]), {}, None),
            "vsync": (report(vsync_mode=1), {}, None),
            "no-log": (report(), {}, lambda folder: (folder / "no-log.log").unlink()),
            "no-trace": (report(), {}, lambda folder: (folder / "no-trace.trace.jsonl").unlink()),
            "error": (report(), {}, lambda folder: (folder / "error.log").write_text(
                "COAST PASS edit  frames=960\nSCRIPT ERROR: Parse Error\n", encoding="utf-8")),
        }
        for name, (data, options, touch) in cases.items():
            folder = self.root / name
            write_trial(folder, name, data, **options)
            if touch:
                touch(folder)
            with self.assertRaises(ValueError, msg=name):
                tables.trials_of([folder])

    def test_a_flat_archive_reads_as_its_folder(self):
        for repeat, value in ((1, 6.0), (2, 8.0)):
            write_trial(self.root / "capped", f"trial-{repeat}",
                        report(cap=60, repeat=repeat, timings_ms={"edit_to_publish": quantiles(value)}))
        packed = archive(self.root / "capped", self.root / "zip" / "capped.zip")
        self.assertEqual(tables.collect([self.root / "capped"]), tables.collect([packed]))
        single = tables.trials_of([self.root / "capped" / "trial-2.json"])
        self.assertEqual([trial["data"]["timings_ms"]["edit_to_publish"]["p50_p95_p99_p999_max"][0]
                          for trial in single], [8.0])

    def test_the_trials_of_a_lane_are_joined_by_extending_its_list(self):
        # `update` on the lanes replaces the list of a lane with the later input's, and a
        # table then prints with trials missing. The capped and the uncapped trials of a
        # workload are two lanes.
        first = tables.collect([write_trial(self.root / "first", "capped-1", report(cap=60, repeat=1))])
        second = tables.collect([write_trial(self.root / "second", "capped-2", report(cap=60, repeat=2)),
                                 write_trial(self.root / "second", "free-1", report(repeat=1))])
        groups = tables.merge({}, first)
        tables.merge(groups, second)
        self.assertEqual([len(tables.lane(groups, "edit", cap)) for cap in (60, 0)], [2, 1])
        self.assertEqual([trial["repeat"] for trial in tables.lane(groups, "edit", 60)], [1, 2])
        replaced = dict(first)
        replaced.update(second)
        self.assertEqual(len(tables.lane(replaced, "edit", 60)), 1)
        self.assertEqual(tables.cap_of(first), 60)
        with self.assertRaisesRegex(ValueError, "one frame cap"):
            tables.cap_of(groups)
        out = []
        tables.frame_table(out, groups, 60)
        self.assertEqual(blocks("\n".join(out))[0][2],
                         "| Edit | 16.67 | 16.82 | 16.85 | 16.98 | 17.00 | 59.0 | 58.0 | 59 |")

    def test_lanes_and_machines_are_kept_apart(self):
        write_trial(self.root, "hd", report())
        write_trial(self.root, "uhd", report(viewport="3840x2160"))
        with self.assertRaisesRegex(ValueError, "2 lanes"):
            tables.lane(tables.collect([self.root]), "edit", 0)
        (self.root / "uhd.json").unlink()
        write_trial(self.root, "other-gpu", report(adapter="Another GPU"))
        with self.assertRaisesRegex(ValueError, "mix machines"):
            tables.collect([self.root])
        (self.root / "other-gpu.json").unlink()
        write_trial(self.root, "other-build", report(run={"repeat": 1, "godot_process_check": True,
                                                          "library_sha256": "another", "demo_sha256": "demo"}))
        (self.root / "other-build.trace.jsonl").write_text(
            '{"event": "attempt", "godot_process_check": true, "library_sha256": "another", "demo_sha256": "demo"}\n'
            '{"event": "end", "outcome": "validated"}\n', encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "more than one build"):
            tables.collect([self.root])
        self.assertEqual(tables.one_identity(tables.collect([self.root / "hd.json"])), ("Test GPU", "4.8.stable", 0))


class TablesOfTrials(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)
        write_trial(self.root / "capped", "a-1", report(
            cap=60, repeat=1, timings_ms={"edit_to_next_frame": quantiles(16.57, 16.68, 16.73),
                                          "edit_to_collider": quantiles(16.57, 16.68, 16.73),
                                          "edit_to_publish": quantiles(6.42, 7.10, 7.41)},
            work={"cuts": 133}, frames=[16.67, 16.82, 16.85, 16.98, 17.05],
            one_percent_low=59.2, point_one_percent_low=58.9))
        write_trial(self.root / "capped", "a-2", report(
            cap=60, repeat=2, timings_ms={"edit_to_next_frame": quantiles(16.55, 16.68, 16.81),
                                          "edit_to_collider": quantiles(16.55, 16.68, 16.81),
                                          "edit_to_publish": quantiles(6.48, 7.12, 7.98)},
            work={"cuts": 134}, frames=[16.67, 16.82, 16.85, 16.98, 16.91],
            one_percent_low=59.0, point_one_percent_low=58.5))
        write_trial(self.root / "before-capped", "b-1", report(
            cap=60, timings_ms={"edit_to_publish": quantiles(6.50, 7.12, 7.40)}, work={"cuts": 133},
            frames=[16.70, 16.84, 16.90, 17.30, 17.20]))
        for repeat, values in ((1, (700.0, [1.2, 3.0, 6.80, 8.0, 9.50], 140.0, 510)),
                               (2, (712.0, [1.2, 3.0, 7.00, 8.1, 10.10], 121.0, 490))):
            write_trial(self.root / "free", f"c-{repeat}", report(
                repeat=repeat, average_fps=values[0], frames=values[1], one_percent_low=values[2],
                lowest_rolling_1s_fps=values[3]))
        write_trial(self.root / "before-free", "d-1", report(
            average_fps=690.0, frames=[1.3, 3.2, 6.50, 8.5, 9.0], one_percent_low=150.0, lowest_rolling_1s_fps=520))

    def test_the_tables_take_the_median_and_the_lower_worst_second(self):
        text = run("--capped", self.root / "capped", "--uncapped", self.root / "free",
                   "--before-capped", self.root / "before-capped", "--before-uncapped", self.root / "before-free")
        found = blocks(text)
        self.assertEqual([block[0] for block in found], [
            "| Workload | p50 ms | p95 ms | p99 ms | p99.9 ms | Max ms (median) | 1% low | 0.1% low | Worst second |",
            "| Workload | Measure | p50 ms | p95 ms | p99 ms |",
            "| Measure | Before | After |",
            "| Workload | FPS | Median FPS | Worst second | 1% low | p99 ms | Max ms (median) |",
            "| Workload | FPS | 1% low | p99 ms | Max ms (median) | Worst second |"])
        self.assertEqual(found[0][1:], [
            "|---|---:|---:|---:|---:|---:|---:|---:|---:|",
            "| Edit | 16.67 | 16.82 | 16.85 | 16.98 | 16.98 | 59.1 | 58.7 | 59 |"])
        self.assertEqual(found[1][1:], [
            "|---|---|---:|---:|---:|",
            "| `edit` | Next frame | 16.57 / 16.55 | 16.68 / 16.68 | 16.73 / 16.81 |",
            "| `edit` | Collider | 16.57 / 16.55 | 16.68 / 16.68 | 16.73 / 16.81 |"])
        # Every row of the table is printed; a measure no trial carried leaves a dash.
        self.assertEqual(len(found[2]), 24)
        self.assertEqual(found[2][2:7], [
            "| Wall: cuts in 16 seconds | 133 | 133.5 |",
            "| Models cut in 16 seconds | — | — |",
            "| Wall: request to publication, p50 | 6.50 ms | 6.45 ms |",
            "| Wall: request to publication, p95 | 7.12 ms | 7.11 ms |",
            "| Wall: request to the next frame, p50 | — | 16.56 ms |"])
        self.assertEqual(found[2][10], "| Wall: request to its collider, p99 | — | 16.77 ms |")
        self.assertEqual(found[2][20], "| Wall: frame time p99 / maximum | 16.90 / 17.20 ms | 16.85 / 16.98 ms |")
        self.assertEqual(found[3][1:], [
            "|---|---:|---:|---:|---:|---:|---:|",
            "| Edit | 700.0 / 712.0 | 706.0 | 490 | 130.5 | 6.90 | 9.80 |"])
        self.assertEqual(found[4][2], "| Edit | 690.0 → 706.0 | 150.0 → 130.5 | 6.50 → 6.90 | 9.00 → 9.80 | 520 → 490 |")

    def test_a_zip_and_a_bare_report_read_as_their_folders(self):
        packed = archive(self.root / "capped", self.root / "zip" / "capped.zip")
        direct = run("--capped", self.root / "capped", "--uncapped", self.root / "free")
        self.assertEqual(run("--capped", packed, "--uncapped", self.root / "free" / "c-1.json",
                             self.root / "free" / "c-2.json"), direct)

    def test_the_lanes_run_again_are_set_against_the_first_series_and_their_host(self):
        again = self.root / "again"
        write_trial(again, "x-1", report(cap=60, repeat=1, frames=[16.67, 16.80, 16.90, 17.10, 17.10],
                                          one_percent_low=58.0))
        write_trial(again, "x-2", report(cap=60, repeat=1, frames=[16.67, 16.80, 16.92, 17.30, 17.30],
                                          one_percent_low=58.2))
        for name, fps, frames, low, worst in (("y-1", 710.0, [1.2, 3.0, 7.00, 8.0, 9.00], 141.0, 500),
                                              ("y-2", 706.0, [1.2, 3.0, 7.10, 8.2, 11.00], 139.0, 515)):
            write_trial(again, name, report(repeat=1, average_fps=fps, frames=frames, one_percent_low=low,
                                            lowest_rolling_1s_fps=worst))
        launches = again / "launches.csv"
        launches.write_text(
            "utc,trial,loadavg_before_launch,waited_s\n"
            "2026-12-19T10:00:00+00:00,x-1,1.20,0\n2026-12-19T10:05:00+00:00,x-2,1.45,60\n"
            "2026-12-19T10:10:00+00:00,y-1,1.50,5\n2026-12-19T10:15:00+00:00,y-2,0.90,0\n")
        # Inside the trials (12:00:00 to 12:00:20) and in the three seconds after them the host is
        # busy with the trial; a row past the last trial is not in the time of a lane.
        host = again / "host.csv"
        host.write_text("utc,loadavg_1m,busy_cores\n"
                        "2026-12-19T11:00:00+00:00,1.0,1.00\n2026-12-19T11:30:00+00:00,1.1,1.20\n"
                        "2026-12-19T12:00:05+00:00,1.2,6.00\n2026-12-19T12:00:22+00:00,1.2,4.00\n"
                        "2026-12-19T12:00:23+00:00,1.2,9.00\n2026-12-19T12:00:30+00:00,1.1,7.00\n")
        arguments = ("--capped", self.root / "capped", "--uncapped", self.root / "free")
        text = run(*arguments, "--again", again)
        found = blocks(text)
        self.assertEqual([block[0] for block in found[3:]], [
            "| Lane | Trials | Load average before the launch | Wait for it | Host with no trial, cores |",
            "| Workload | p99 ms | p99.9 ms | Max ms (median) | 1% low | Worst second |",
            "| Workload | Median FPS | 1% low | p99 ms | Max ms (median) | Worst second |",
            "| Workload | First series | Repeat on a quiet host |"])
        self.assertEqual(found[3][1:], [
            "|---|---:|---:|---:|---:|",
            "| At a cap of 60 | 2 | 1.20–1.45 | 0–60 s | 1.0–1.2 |",
            "| Without a cap, 16 s | 2 | 0.90–1.50 | 0–5 s | 1.0–1.2 |"])
        self.assertEqual(found[4][2], "| Edit | 16.85 → 16.91 | 16.98 → 17.20 | 16.98 → 17.20 | 59.1 → 58.1 | 59 → 59 |")
        self.assertEqual(found[5][2], "| Edit | 706.0 → 708.0 | 130.5 → 140.0 | 6.90 → 7.05 | 9.80 → 10.00 | 490 → 500 |")
        self.assertEqual(found[6][2], "| Edit | 9.50 / 10.10 ms | 9.00 / 11.00 ms |")
        # The first three tables are those of the record alone.
        self.assertTrue(text.startswith(run(*arguments)))
        # An archive of the repeat reads as its folder.
        self.assertEqual(run(*arguments, "--again", archive(again, self.root / "again.zip")), text)
        # A repeat is of the record's build, with a reading before every launch and the host beside it.
        launches.write_text("\n".join(line for line in launches.read_text().splitlines() if "y-2" not in line) + "\n")
        with self.assertRaisesRegex(ValueError, "y-2.*no reading before its launch"):
            run(*arguments, "--again", again)
        launches.write_text(launches.read_text() + "2026-12-19T10:15:00+00:00,y-2,0.90,0\n")
        host.unlink()
        with self.assertRaisesRegex(ValueError, "no host.csv"):
            run(*arguments, "--again", again)
        host.write_text("utc,loadavg_1m\n2026-12-19T11:00:00+00:00,1.0\n")
        with self.assertRaisesRegex(ValueError, "host.csv begins with"):
            run(*arguments, "--again", again)
        for report_of in sorted(again.glob("*.json")):
            other = json.loads(report_of.read_text())
            other["run"]["library_sha256"] = "another library"
            report_of.write_text(json.dumps(other))
            trace_of = report_of.with_name(report_of.stem + ".trace.jsonl")
            records = [json.loads(line) for line in trace_of.read_text().splitlines()]
            records[0]["library_sha256"] = "another library"
            trace_of.write_text("".join(json.dumps(record) + "\n" for record in records))
        host.write_text("utc,loadavg_1m,busy_cores\n2026-12-19T11:00:00+00:00,1.0,1.00\n")
        with self.assertRaisesRegex(ValueError, "another build than the record"):
            run(*arguments, "--again", again)

    def test_the_day_is_told_from_the_build_over_every_measure(self):
        first = {"capped": [json.loads((self.root / "capped" / f"a-{n}.json").read_text()) for n in (1, 2)],
                 "free": [json.loads((self.root / "free" / f"c-{n}.json").read_text()) for n in (1, 2)]}
        other = self.root / "other"
        # The other build: frame times and timings a tenth longer, frame rates a tenth lower, and
        # both of its trials alike; the third measurement is that build two days before, 2% off.
        for lane, trials, capped in (("capped", first["capped"], True), ("free", first["free"], False)):
            for n in (1, 2):
                data = scaled(trials[0], 1.10, 1.10, 0.9)
                data["run"]["library_sha256"] = "other"
                write_trial(other, f"{lane}-{n}", data, library="other")
                third = scaled(trials[0], 1.10 * 1.02, 1.10 * 1.02, 0.9 * 1.02, work=1.02)
                third["run"]["library_sha256"] = "third"
                write_trial(self.root / ("before-capped" if capped else "before-free"), f"{'b' if capped else 'd'}-1",
                            third, library="third")
        again = self.root / "again"
        for lane, trials in first.items():
            for n in (1, 2):
                write_trial(again, f"{lane}-{n}", dict(trials[n - 1], run=dict(trials[n - 1]["run"], repeat=1)))
        (again / "launches.csv").write_text("utc,trial,loadavg_before_launch,waited_s\n" + "".join(
            f"2026-12-19T10:{minute:02d}:00+00:00,{lane}-{n},1.20,0\n"
            for lane, first in (("capped", 1), ("free", 3)) for n in (1, 2) for minute in (first + n - 1,)))
        (again / "host.csv").write_text("utc,loadavg_1m,busy_cores\n2026-12-19T11:00:00+00:00,1.0,1.00\n")
        arguments = ("--capped", self.root / "capped", "--uncapped", self.root / "free",
                     "--before-capped", self.root / "before-capped", "--before-uncapped", self.root / "before-free",
                     "--again", again)
        text = run(*arguments, "--other-build", other)
        found = blocks(text)
        self.assertEqual(found[-1], [
            "| Comparison | Measures | By more than 5% | Every trial beyond the other's | By chance |",
            "|---|---:|---:|---:|---:|",
            # 25 measures of the capped lane and 9 of the other: the cuts of the wall did not move.
            "| The third measurement against its build of today | 34 | 0 | 34 | 1 in 3 |",
            "| The two builds of one day, two trials of each | 34 | 32, 7 higher on this build and 25 lower | 32 | 1 in 3 |",
            "| The two builds of one day, four of this build | 34 | 32, 7 higher on this build and 25 lower | 32 | 2 in 15 |"])
        self.assertNotIn("| Comparison |", run(*arguments))
        (again / "capped-1.json").unlink()
        with self.assertRaisesRegex(ValueError, "needs --before-capped"):
            run(*arguments[:-2], "--other-build", other)
        with self.assertRaisesRegex(ValueError, "the build of the record itself"):
            run(*arguments, "--other-build", self.root / "capped")

    def test_the_endurance_levels_are_read_at_the_point_of_each_loop(self):
        rows = []
        for step in range(2 * 150 + 1):
            loop = min(step // 60, 5)
            rows.append({"s": step / 2, "phase": "edit", "resident_blocks": 1988, "mesh_blocks": 423,
                         "rss_bytes": int((900.0 + 2 * loop) * 2 ** 20), "video_bytes": int(93.4 * 2 ** 20),
                         "objects": 5687, "orphans": 0, "physics_active": 1})
        # The first samples of the third loop are missing: its point is the latest sample before it.
        rows = [row for row in rows if not 60.0 <= row["s"] < 66.5]
        write_trial(self.root / "endurance", "e-1", report(
            scenario="endurance", requested_seconds=150.0, wall_seconds=150.0, samples=rows,
            work={"completed_circuits": 5, "cuts": 300, "repairs": 300}, distance_m=10000.0))
        text = run("--endurance", self.root / "endurance", "--endurance-loops", "3,4,9")
        found = blocks(text)
        self.assertEqual(len(found), 1)
        self.assertEqual(found[0][0], "| Loop | t s | Blocks | Meshed | RSS MiB | Video MiB | Objects | Orphan nodes | Bodies |")
        self.assertEqual(found[0][2:], ["| 3, the reference | 59.50 | 1,988 | 423 | 902.0 | 93.4 | 5,687 | 0 | 1 |",
                                        "| 4 | 90.00 | 1,988 | 423 | 906.0 | 93.4 | 5,687 | 0 | 1 |"])
        self.assertIn("cuts=300 repairs=300 circuits=5 distance=10.0 km", text)
        for loops in ("4,3", "3,4.5", "0,3"):
            with self.assertRaises(SystemExit):
                run("--endurance", self.root / "endurance", "--endurance-loops", loops)


class RecordedMeasurements(unittest.TestCase):
    """The tables of a measurement's README, from the archives beside it, line by line."""

    def tables(self, measurement, baseline, again=None, other=None):
        archive_of = lambda folder, lane: BENCHMARKS / folder / lane / "measurements.zip"
        with tempfile.TemporaryDirectory() as work:
            with zipfile.ZipFile(archive_of(measurement, "endurance")) as packed:
                names = [name for name in sorted(packed.namelist()) if name.endswith(".json")]
                longest = max(names, key=lambda name: json.loads(packed.read(name)).get("requested_seconds") or 0)
                packed.extractall(work)
            builds = []
            if other:
                # The lanes of the other build alone, as the recipe names them: the archive holds a
                # pair of this build's beside them.
                with zipfile.ZipFile(archive_of(measurement, other)) as packed:
                    for name in sorted(packed.namelist()):
                        if name.startswith(("ab-old-60-", "ab-old-uncapped-", "ab-old-travel-")):
                            Path(work, name).write_bytes(packed.read(name))
                builds = ["--other-build", *sorted(Path(work).glob("ab-old-*.json"))]
            # The longest trial is named alone, as the recipe of a README names it; its log and
            # its trace stand beside it.
            return run("--capped", archive_of(measurement, "capped"), "--uncapped", archive_of(measurement, "uncapped"),
                       "--before-capped", archive_of(baseline, "capped"),
                       "--before-uncapped", archive_of(baseline, "uncapped"), "--endurance", Path(work) / longest,
                       *(["--again", archive_of(measurement, again)] if again else []), *builds)

    def test_third_measurement(self):
        self.assert_reproduced(self.tables("teardown-3", "teardown-2"), BENCHMARKS / "teardown-3" / "README.md")

    def test_fourth_measurement(self):
        if not (BENCHMARKS / "teardown-4").is_dir():
            self.skipTest("no fourth measurement is recorded yet")
        text = self.tables("teardown-4", "teardown-3", again="quiet", other="baseline-today")
        self.assert_reproduced(text, BENCHMARKS / "teardown-4" / "README.md")
        # Every lane of the repeat began at 1.5 or less, and the host's rows between its trials are read.
        host = next(block for block in blocks(text) if block[0].startswith("| Lane |"))
        self.assertTrue(all(float(cell.split("–")[1]) <= 1.5 for cell in (row.split("|")[3] for row in host[2:])))

    def assert_reproduced(self, text, readme):
        """Every table the script prints is in the README as it prints it, in its order; a table
        of the README is left to its author only where the script prints no such header."""
        found = blocks(text)
        written = blocks(readme.read_text(encoding="utf-8"))
        headers = {block[0] for block in found}
        self.assertEqual(len(headers), len(found), "no two tables of the script share a header")
        self.assertEqual([block for block in written if block[0] in headers], found)
        for header in ("| Measure | Before | After |", "| Loop | t s | Blocks | Meshed | RSS MiB | Video MiB | Objects | Orphan nodes | Bodies |"):
            self.assertIn(header, headers)


if __name__ == "__main__":
    unittest.main()
