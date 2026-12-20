"""The series of the benches in two builds of the same sources. These tests build and run nothing."""
from contextlib import redirect_stderr, redirect_stdout
import importlib.util
import io
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

script = Path(__file__).resolve().parents[1] / "bench_align_series.py"


def load_script(name):
    spec = importlib.util.spec_from_file_location(name, script.with_name(name + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


series = load_script("bench_align_series")

FLAG = series.BUILDS["aligned"]
GREEN, FAINT, BOLD = "\x1b[32m", "\x1b[2m", "\x1b[1m"


def output(sphere="100.00", tiny="1.000", colour=False):
    """What criterion prints for a run of two ids: one whose id stands on the line before its
    time, being longer than 23 characters, and one whose id shares the line of its time. With
    colour, as a terminal gets it."""
    def paint(mark, text):
        return f"{mark}{text}\x1b[0m" if colour else text

    indented = " " * 24
    return (
        "Benchmarking k/sphere_16: Warming up for 500.00 ms\n"
        + paint(GREEN, "k/sphere_16") + "\n"
        + indented + "time:   [" + paint(FAINT, "99.80 µs ") + paint(BOLD, sphere + " µs ")
        + paint(FAINT, "100.21 µs") + "]\n"
        + indented + "change: [-0.1234% +0.0000% +0.1234%] (p = 0.9 > 0.05)\n"
        + indented + "No change in performance detected.\n"
        + "Found 5 outliers among 100 measurements (5.00%)\n"
        + "  2 (2.00%) high mild\n"
        + paint(GREEN, "k/tiny") + " " * 18 + "time:   [" + paint(FAINT, "0.980 ns ")
        + paint(BOLD, tiny + " ns ") + paint(FAINT, "1.020 ns") + "]\n"
        + indented + "thrpt:  [1.000 Melem/s 1.000 Melem/s 1.000 Melem/s]\n"
    )


# What cargo prints for a build of the crate's benches: a build script, the library the benches
# link (no executable of its own), two bench targets, and the end.
CARGO = "".join(json.dumps(message) + "\n" for message in (
    {"reason": "build-script-executed", "package_id": "voxel-core"},
    {"reason": "compiler-artifact", "target": {"kind": ["lib"], "name": "voxel_core"}, "executable": None},
    {"reason": "compiler-artifact", "target": {"kind": ["bench"], "name": "graph_bench"},
     "executable": "/out/release/deps/graph_bench-abc"},
    {"reason": "compiler-artifact", "target": {"kind": ["bench"], "name": "transvoxel_bench"},
     "executable": "/out/release/deps/transvoxel_bench-def"},
    {"reason": "build-finished", "success": True},
))


class ReadingTheRuns(unittest.TestCase):
    def test_the_time_line_is_read_in_both_of_its_forms(self):
        self.assertEqual(series.read_runs(output()), {"k/sphere_16": 100.0, "k/tiny": 0.001})

    def test_the_colour_of_a_terminal_is_not_in_the_way(self):
        self.assertEqual(series.read_runs(output(colour=True)), {"k/sphere_16": 100.0, "k/tiny": 0.001})

    def test_every_unit_becomes_microseconds(self):
        text = f"{'a':<24}time:   [1.0 ms 1.500 ms 2.0 ms]\n" + f"{'b':<24}time:   [1.0 s 2.5 s 3.0 s]\n"
        self.assertEqual(series.read_runs(text), {"a": 1500.0, "b": 2500000.0})

    def test_an_id_run_twice_keeps_its_last_measurement(self):
        first = f"{'k/tiny':<24}time:   [1.0 ns 2.0 ns 3.0 ns]\n"
        self.assertEqual(series.read_runs(first + output().splitlines(keepends=True)[7]), {"k/tiny": 0.001})


class TheBuilds(unittest.TestCase):
    def build(self, code=0, dry_run=False, environment=None, benches=()):
        """One aligned build as `build` makes it: what it returns, what it was given, what it printed."""
        seen = {}

        def fake_run(command, **kwargs):
            seen.update(kwargs)
            seen["command"] = command
            return subprocess.CompletedProcess(command, code, stdout=CARGO if code == 0 else "")

        printed, errors = io.StringIO(), io.StringIO()
        with patch.dict(os.environ, environment or {}, clear=True), patch.object(series.subprocess, "run", fake_run):
            with redirect_stdout(printed), redirect_stderr(errors):
                built = series.build("aligned", Path("/out/aligned"), 8, benches, dry_run)
        return built, seen, printed.getvalue(), errors.getvalue()

    def test_the_executable_of_every_bench_target_is_taken(self):
        built, seen, _, _ = self.build()
        self.assertEqual(built, {"graph_bench": "/out/release/deps/graph_bench-abc",
                                 "transvoxel_bench": "/out/release/deps/transvoxel_bench-def"})
        self.assertEqual(seen["command"], ["cargo", "bench", "--locked", "-p", "voxel-core", "--no-run",
                                           "--message-format=json-render-diagnostics", "-j", "8"])
        self.assertEqual(seen["cwd"], series.RUST)

    def test_only_the_benches_asked_for_are_built(self):
        _, seen, _, _ = self.build(benches=("graph_bench",))
        self.assertEqual(seen["command"][7:], ["--bench", "graph_bench", "-j", "8"])

    def test_the_flag_comes_after_what_the_environment_already_has(self):
        for environment, flags in (({}, FLAG), ({"RUSTFLAGS": "-C target-cpu=native"}, f"-C target-cpu=native {FLAG}")):
            _, seen, _, _ = self.build(environment=environment)
            self.assertEqual((seen["env"]["RUSTFLAGS"], seen["env"]["CARGO_TARGET_DIR"]), (flags, "/out/aligned"))

    def test_the_plain_build_leaves_the_flags_of_the_environment_alone(self):
        seen = {}

        def fake_run(command, **kwargs):
            seen.update(kwargs)
            seen["command"] = command
            return subprocess.CompletedProcess(command, 0, stdout=CARGO)

        with patch.dict(os.environ, {"RUSTFLAGS": "-C target-cpu=native"}, clear=True):
            with patch.object(series.subprocess, "run", fake_run):
                series.build("plain", Path("/out/plain"), 0)
        self.assertEqual((seen["env"]["RUSTFLAGS"], seen["env"]["CARGO_TARGET_DIR"]),
                         ("-C target-cpu=native", "/out/plain"))
        self.assertNotIn("-j", seen["command"])

    def test_a_failed_build_is_none_and_says_which(self):
        built, _, _, errors = self.build(code=101)
        self.assertEqual((built, errors), (None, "the aligned build failed with exit 101\n"))

    def test_a_dry_run_prints_the_build_and_runs_none(self):
        built, seen, printed, _ = self.build(dry_run=True)
        self.assertEqual((built, seen), ({}, {}))
        self.assertIn(f"RUSTFLAGS={FLAG!r} CARGO_TARGET_DIR=/out/aligned cargo bench --locked -p voxel-core --no-run",
                      printed)


class OneRun(unittest.TestCase):
    def measure(self, code):
        """One run as `measure` makes it: its exit code, the files left, what the binary was given."""
        seen = {}

        def fake_run(command, **kwargs):
            seen.update(kwargs)
            seen["command"] = command
            return subprocess.CompletedProcess(command, code, stdout=output())

        with tempfile.TemporaryDirectory() as folder, patch.object(series.subprocess, "run", fake_run):
            root = Path(folder)
            path = root / "runs" / "plain" / "k_bench.r1.txt"
            got = series.measure("/out/k_bench-1", ["--noplot"], path, root / "criterion")
            files = sorted(str(file.relative_to(root)) for file in root.rglob("*") if file.is_file())
            home = seen["env"]["CRITERION_HOME"]
        return got, files, seen["command"], home, root / "criterion"

    def test_the_output_is_kept_when_the_binary_exited_with_zero(self):
        code, files, command, home, wanted = self.measure(0)
        self.assertEqual((code, files), (0, ["runs/plain/k_bench.r1.txt"]))
        self.assertEqual((command, home), (["/out/k_bench-1", "--bench", "--noplot"], str(wanted)))

    def test_the_output_stays_part_when_the_binary_failed(self):
        code, files, _, _, _ = self.measure(3)
        self.assertEqual((code, files), (3, ["runs/plain/k_bench.r1.txt.part"]))


class TheSummary(unittest.TestCase):
    def runs(self):
        """One bench, three rounds: `k/sphere_16` 3 per cent quicker, `k/tiny` 5 per cent slower,
        and an id the plain side alone measured."""
        runs = {"plain": {"k_bench": {}}, "aligned": {"k_bench": {}}}
        for number in (1, 2, 3):
            runs["plain"]["k_bench"][number] = {"k/sphere_16": 100.0, "k/tiny": 1.0, "k/only_plain": 50.0}
            runs["aligned"]["k_bench"][number] = {"k/sphere_16": 97.0, "k/tiny": 1.05}
        return runs

    def test_by_time_by_id_and_the_counts(self):
        lines = series.summary(self.runs())
        self.assertEqual([line.split()[0] for line in lines[:3]], ["bench", "k_bench", "all"])
        # by time: (97 + 1.05) against (100 + 1); by id: the mean of -3 and of +5 per cent; each
        # of the two ids is off by more than 2 per cent, in its own direction; the rounds agree.
        self.assertEqual(lines[2].split()[1:], ["2", "-2.9%", "+1.0%", "1", "1", "1:-2.9%", "2:-2.9%", "3:-2.9%"])
        self.assertEqual(lines[1].split()[1:], lines[2].split()[1:])

    def test_the_small_id_is_listed_for_its_ratio_and_the_big_for_its_time(self):
        text = "\n".join(series.summary(self.runs()))
        self.assertRegex(text, r"k_bench/k/sphere_16 +plain +100\.000 aligned +97\.000 +-3\.0%")
        self.assertRegex(text, r"k_bench/k/tiny +plain +1\.000 aligned +1\.050 +\+5\.0%")
        self.assertNotIn("only_plain", text)

    def test_an_id_within_two_per_cent_under_20_microseconds_is_counted_and_not_listed(self):
        # by time: (97 + 1.05 + 5) against (100 + 1 + 5); by id: the mean of -3, of +5 and of 0 per
        # cent; the small id is within 2 per cent and under 20 µs: counted among the three, not listed.
        runs = self.runs()
        for number in (1, 2, 3):
            runs["plain"]["k_bench"][number]["k/small"] = runs["aligned"]["k_bench"][number]["k/small"] = 5.0
        lines = series.summary(runs)
        self.assertEqual(lines[2].split()[1:7], ["3", "-2.8%", "+0.7%", "1", "1", "1:-2.8%"])
        self.assertNotIn("k/small", "\n".join(lines[3:]))

    def test_the_ids_of_one_side_alone_are_found(self):
        self.assertEqual(series.ids(self.runs())["plain"] ^ series.ids(self.runs())["aligned"], {("k_bench", "k/only_plain")})
        self.assertEqual(set(series.compared(self.runs())["k_bench"]), {"k/sphere_16", "k/tiny"})

    def test_the_runs_kept_under_a_directory_are_read_by_build_bench_and_round(self):
        with tempfile.TemporaryDirectory() as folder:
            for which, number in (("plain", 1), ("aligned", 1), ("plain", 2)):
                path = Path(folder) / which / f"k_bench.r{number}.txt"
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(output())
            runs = series.load_runs(Path(folder))
        self.assertEqual(sorted(runs), ["aligned", "plain"])
        self.assertEqual(runs["plain"]["k_bench"][2], {"k/sphere_16": 100.0, "k/tiny": 0.001})
        self.assertEqual(sorted(runs["aligned"]["k_bench"]), [1])


class TheSeries(unittest.TestCase):
    """`main` with the builds and the runs faked: what runs, in which order, and what is kept."""

    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)
        self.output = Path(self.folder.name) / "series"
        self.calls = []
        self.fails = False
        for patcher in (
            patch.object(series, "start_record", lambda: {"started": "t", "commit": "abc", "loadavg_at_start": "0.50"}),
            patch.object(series, "build",
                         lambda which, target_dir, jobs, benches=(), dry_run=False: {"k_bench": "/out/%s/k_bench-1" % which}),
            patch.object(series, "measure", self.measure),
            patch.object(series, "loadavg", lambda: "0.50"),
            patch.object(series, "now", lambda: "t"),
        ):
            patcher.start()
            self.addCleanup(patcher.stop)

    def measure(self, executable, arguments, path, home):
        self.calls.append((path.parent.name, int(path.stem.rsplit(".r", 1)[1])))
        if self.fails and "aligned" in executable:
            return 2
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(output(sphere="97.00" if "aligned" in executable else "100.00"))
        return 0

    def main(self, *arguments):
        out, err = io.StringIO(), io.StringIO()
        with patch("sys.argv", ["bench_align_series.py", "--output", str(self.output), *arguments]):
            with redirect_stdout(out), redirect_stderr(err):
                code = series.main()
        return code, out.getvalue(), err.getvalue()

    def test_the_first_build_of_a_round_alternates(self):
        code, printed, err = self.main("--rounds", "2")
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(self.calls, [("plain", 1), ("aligned", 1), ("aligned", 2), ("plain", 2)])
        self.assertIn("1 bench, 2 rounds, of abc; the load average at the start 0.50", printed)
        record = json.loads((self.output / "series.json").read_text())
        self.assertEqual((record["rounds"], record["benches"], record["commit"]), (2, ["k_bench"], "abc"))
        self.assertEqual(sorted(json.loads((self.output / "builds.json").read_text())), ["aligned", "plain"])
        self.assertIn("all", (self.output / "summary.txt").read_text())

    def test_resume_keeps_the_runs_that_ended(self):
        self.main()
        self.calls.clear()
        code, printed, _ = self.main("--resume")
        self.assertEqual((code, self.calls), (0, []))
        self.assertEqual(printed.count("kept, 2 ids"), 6)

    def test_a_bench_binary_that_fails_fails_the_series(self):
        self.fails = True
        code, printed, err = self.main("--rounds", "1")
        self.assertEqual(code, 1)
        self.assertIn("round 1 aligned k_bench: exit 2", printed)
        self.assertEqual(err.splitlines(), ["missing on one side: k_bench/k/sphere_16", "missing on one side: k_bench/k/tiny"])

    def test_a_bench_that_is_not_built_is_refused(self):
        code, _, err = self.main("--bench", "nope_bench")
        self.assertEqual((code, err), (1, "nope_bench is not a bench target of voxel-core, or was not built under %s, "
                                        "where the builds name: k_bench\n" % self.output.resolve()))

    def test_run_only_needs_the_builds_of_an_earlier_run(self):
        code, _, err = self.main("--run-only")
        self.assertEqual((code, err.startswith("no ")), (1, True))
        self.main("--build-only")
        code, _, _ = self.main("--run-only", "--rounds", "1")
        self.assertEqual((code, self.calls), (0, [("plain", 1), ("aligned", 1)]))

    def test_a_series_of_another_commit_is_not_continued(self):
        self.main("--rounds", "1")
        with patch.object(series, "start_record", lambda: {"commit": "def"}):
            code, _, err = self.main()
        self.assertEqual(code, 1)
        self.assertIn("was made at abc, not at def", err)

    def test_summarize_prints_what_ran_and_runs_nothing(self):
        self.main("--rounds", "1")
        self.calls.clear()
        out = io.StringIO()
        with patch("sys.argv", ["bench_align_series.py", "--summarize", str(self.output)]):
            with redirect_stdout(out):
                code = series.main()
        self.assertEqual((code, self.calls), (0, []))
        self.assertRegex(out.getvalue(), r"k_bench/k/sphere_16 +plain +100\.000 aligned +97\.000 +-3\.0%")


if __name__ == "__main__":
    unittest.main()
