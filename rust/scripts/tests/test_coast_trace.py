"""Sensor, journal and lifecycle regressions without launching a renderer."""
from contextlib import redirect_stderr, redirect_stdout
import csv
import importlib.util
import io
import json
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import threading
import unittest
from unittest.mock import patch
import zipfile


SCRIPTS = Path(__file__).resolve().parents[1]
with patch.object(sys, "path", [str(SCRIPTS), *sys.path]):
    import coast_process as guard
    import coast_trace as trace

    spec = importlib.util.spec_from_file_location("benchmark", SCRIPTS / "benchmark-coast.py")
    bench = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(bench)


class TrialDiagnostics(unittest.TestCase):
    def setUp(self):
        display = patch.object(guard, "mac_display_awake", return_value=True)
        display.start()
        self.addCleanup(display.stop)
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)
        self.drm = self.root / "drm"
        self.base = self.root / "candidate-collapse-smooth-1920x1080-1"
        for mock in (patch.object(trace, "DRM", self.drm), patch.object(guard, "stop_signal", None)):
            mock.start()
            self.addCleanup(mock.stop)

    def card(self, name="card1"):
        path = self.drm / name / "device"
        sensors = path / "hwmon/hwmon3"
        sensors.mkdir(parents=True)
        (path / "driver").symlink_to(self.root / "drivers/amdgpu")
        (path / "gpu_busy_percent").write_text("83\n")
        (path / "mem_info_vram_used").write_text("6400000000")
        (path / "mem_info_gtt_used").write_text("1294769")
        (sensors / "temp1_label").write_text("junction")
        (sensors / "temp1_input").write_text("97000")
        (sensors / "temp2_label").write_text("edge")
        (sensors / "temp2_input").write_text("56000\n")
        return path

    def records(self):
        return [json.loads(line) for line in self.base.with_suffix(".trace.jsonl").read_text().splitlines()]

    def options(self):
        with patch.object(sys, "argv", ["benchmark", "--watch-amdgpu", "--output", str(self.root),
                                       "--exclude-process", "private-game", "--runner", str(self.root / "private.sh")]):
            return bench.options()

    def run_case(self, args):
        with redirect_stdout(io.StringIO()):
            bench.run_case(args, self.root, {"library_sha256": "a" * 64}, "collapse", "1920x1080", 1)

    def test_device_selection_no_guessing_or_zero_substitution(self):
        path = self.card()
        self.card("card1-DP-1")
        name, fields = trace.device_paths(None)
        self.assertEqual(name, "card1")
        self.assertEqual(trace.sample(fields), dict(gpu_busy_pct=83, vram_used_bytes=6400000000,
                                                   gtt_used_bytes=1294769, edge_millicelsius=56000))
        (path / "gpu_busy_percent").write_text("101")
        (path / "mem_info_vram_used").unlink()
        (path / "mem_info_gtt_used").write_text("unavailable")
        self.assertEqual(trace.sample(fields), {"edge_millicelsius": 56000})
        self.card("card2")
        self.assertEqual(trace.device_paths(None), (None, {}))
        self.assertEqual(trace.device_paths("card2")[0], "card2")
        self.assertEqual(trace.device_paths("card9"), (None, {}))

    def test_real_supervisor_stops_before_a_stalled_sensor_can_block_it(self):
        self.card()
        release = threading.Event()
        entered = threading.Event()

        def stalled(_):
            entered.set()
            release.wait(10)
            return {}

        args = self.options()
        args.runner.write_text("echo VK_ERROR_DEVICE_LOST; exec sleep 15")
        try:
            with (patch.object(guard, "check_host"), patch.object(trace, "sample", stalled),
                  patch.object(guard, "_journal", side_effect=OSError),
                  self.assertRaises(guard.DeviceLost)):
                self.run_case(args)
            self.assertTrue(entered.is_set())
            start, end = self.records()
            self.assertEqual(start["event"], "attempt")
            self.assertEqual(end["outcome"], "device_lost")
            self.assertEqual(end["sensors"], "stalled")
            self.assertFalse(self.base.with_suffix(".json").exists())
        finally:
            release.set()

    def test_console_loss_also_records_kernel_event_after_reap(self):
        args = self.options()
        args.runner.write_text("echo VK_ERROR_DEVICE_LOST")
        raw = json.dumps({"MESSAGE": "amdgpu: GPU reset begin!", "__REALTIME_TIMESTAMP": "1797197381209393"})
        with (patch.object(guard, "check_host"), patch.object(guard, "stop_group", wraps=guard.stop_group) as stop,
              patch.object(guard, "_journal", return_value=subprocess.CompletedProcess([], 0, raw.encode(), b"")),
              self.assertRaisesRegex(guard.DeviceLost, "GPU device lost")):
            self.run_case(args)
        self.assertIsNotNone(stop.call_args.args[0].returncode)
        self.assertEqual(self.records()[-1]["kernel_event"]["kind"], "gpu_reset")

    def test_journal_fault_retains_only_safe_fields(self):
        self.card()
        args = self.options()
        raw = json.dumps({"MESSAGE": "amdgpu: ring gfx_0.1.0 timeout, private-game pid 42",
                          "__REALTIME_TIMESTAMP": "1797197381209393", "_HOSTNAME": "private-host"}).encode()
        response = subprocess.CompletedProcess([], 0, raw, b"")
        seen = threading.Event()
        original = trace.sample

        def take(paths):
            values = original(paths)
            seen.set()
            return values

        def abort(*_args, **kwargs):
            kwargs["on_launch"]()
            self.assertTrue(seen.wait(3))
            with patch.object(guard.subprocess, "run", return_value=response):
                guard.check_journal(123)

        with (patch.object(bench, "run_process", side_effect=abort),
              patch.object(trace, "sample", take), self.assertRaises(guard.DeviceLost)):
            self.run_case(args)
        start, end = self.records()
        self.assertEqual(start["extra_process_checks"], 1)
        self.assertEqual(start["library_sha256"], "a" * 64)
        self.assertTrue(start["godot_process_check"])
        self.assertEqual(end["kernel_event"], {"kind": "ring_timeout", "ring": "gfx_0.1.0",
                                                "utc": "2026-12-13T21:29:41.209393+00:00"})
        self.assertNotIn("private", self.base.with_suffix(".trace.jsonl").read_text())
        self.assertEqual(end["outcome"], "device_lost")
        self.assertFalse(self.base.with_suffix(".json").exists())

    def test_unreadable_temperature_label_keeps_other_counters(self):
        path = self.card()
        (path / "hwmon/hwmon3/temp2_label").write_bytes(b"\xff")
        self.assertEqual(trace.sample(trace.device_paths(None)[1]),
                         dict(gpu_busy_pct=83, vram_used_bytes=6400000000, gtt_used_bytes=1294769))

    def test_last_host_check_can_cancel_before_validation(self):
        args = self.options()
        args.runner.write_text("exit 0")
        with (patch.object(guard, "check_host") as host,
              self.assertRaises(SystemExit) as exc):
            def cancel_on_exit(*_args):
                if host.call_count == 2:
                    guard.request_stop(signal.SIGTERM, None)

            host.side_effect = cancel_on_exit
            self.run_case(args)
        self.assertEqual(exc.exception.code, 143)
        self.assertEqual(self.records()[-1]["outcome"], "cancelled")
        self.assertFalse(self.base.with_suffix(".json").exists())

    def test_cancellation_during_sampler_shutdown(self):
        join = threading.Thread.join

        def cancel_on_join(thread, **kwargs):
            guard.request_stop(signal.SIGINT, None)
            join(thread, **kwargs)

        with (patch.object(threading.Thread, "join", cancel_on_join), self.assertRaises(SystemExit) as exc,
              trace.TrialTrace(self.base, None, {}) as sensor):
            sensor.launch()
        self.assertEqual(exc.exception.code, 130)
        self.assertEqual(self.records()[-1]["outcome"], "cancelled")

    def test_csv_write_failure_stops_the_batch(self):
        self.card()
        self.base.with_suffix(".host.csv").mkdir()
        with self.assertRaises(guard.BatchStopped), trace.TrialTrace(self.base, None, {}) as sensor:
            sensor.launch()
        self.assertEqual(self.records()[-1]["outcome"], "write_failed")

    def replay(self, modify):
        args = self.options()
        args.seconds = 16
        path = self.root / "coast-collapse.json"
        with zipfile.ZipFile(SCRIPTS.parent / "docs/benchmarks/gpu-runs.zip") as archive:
            data = json.loads(archive.read("final/final-collapse-smooth-1920x1080-1.json"))
        path.write_text(json.dumps(modify(data)))
        with patch.object(bench, "run_process", return_value=(0, f"COAST REPORT {path}\nCOAST PASS collapse ")):
            self.run_case(args)

    def test_archived_report_validates_before_publication(self):
        self.replay(lambda data: data)
        self.assertEqual(self.records()[-1]["outcome"], "validated")
        self.assertTrue(json.loads(self.base.with_suffix(".json").read_text())["success"])

    def test_bad_reports_do_not_enter_comparisons(self):
        for modify in (lambda d: [], lambda d: dict(d, average_fps=0),
                       lambda d: dict(d, frame_ms_p50_p95_p99_p999_max=[1, 2]),
                       lambda d: dict(d, nested=[float("nan")])):
            with self.subTest(modify=modify), self.assertRaises(ValueError):
                self.replay(modify)
            self.assertEqual(self.records()[-1]["outcome"], "invalid_report")
            self.assertFalse(self.base.with_suffix(".json").exists())
            self.base.with_suffix(".failed.json").unlink()
            self.base.with_suffix(".trace.jsonl").unlink()

    def test_samples_are_visible_before_trial_completion(self):
        self.card()
        path = self.base.with_suffix(".host.csv")
        with trace.TrialTrace(self.base, None, {}) as sensor:
            sensor.launch()
            for _ in range(100):
                if path.exists() and len(path.read_text().splitlines()) > 1:
                    break
                threading.Event().wait(.01)
            rows = list(csv.DictReader(path.read_text().splitlines()))
            self.assertEqual(rows[0]["edge_millicelsius"], "56000")
            self.assertEqual(self.records()[0]["event"], "attempt")
        self.assertEqual(self.records()[-1]["sensors"], "recorded")

    def test_cancellation_keeps_exit_code_and_does_not_log_command(self):
        args = self.options()
        args.runner.write_text("exec sleep 15")
        spawn = subprocess.Popen

        def cancel(*a, **kw):
            child = spawn(*a, **kw)
            guard.request_stop(signal.SIGTERM, None)
            return child

        with (patch.object(guard, "check_host"), patch.object(guard.subprocess, "Popen", side_effect=cancel),
              self.assertRaises(SystemExit) as exc):
            self.run_case(args)
        self.assertEqual(exc.exception.code, 143)
        self.assertEqual(self.records()[-1]["exit_code"], 143)
        self.assertIn("COAST STOP Trial cancelled", self.base.with_suffix(".log").read_text())
        self.assertNotIn("private", self.base.with_suffix(".trace.jsonl").read_text())

    def test_timeout_redaction_and_no_retry(self):
        args = self.options()
        args.keep_going = True
        err = io.StringIO()
        with (patch.object(bench, "options", return_value=args), patch.object(bench, "check_host"),
              patch.object(bench, "materialize", return_value=(self.root, {})),
              patch.object(bench, "run_process", side_effect=subprocess.TimeoutExpired(["secret-command"], 10)) as run,
              redirect_stderr(err), redirect_stdout(io.StringIO())):
            self.assertEqual(bench.main(), 1)
        run.assert_called_once()
        self.assertIn("Trial timed out", err.getvalue())
        self.assertNotIn("secret-command", err.getvalue())
        self.assertNotIn("secret-command", next(self.root.glob("*.trace.jsonl")).read_text())

    def test_stalled_sampler_on_normal_exit_stops_next_trial(self):
        self.card()
        started = threading.Event()
        release = threading.Event()

        def slow(_):
            started.set()
            release.wait(5)
            return {}

        try:
            with (patch.object(trace, "sample", slow), self.assertRaises(guard.BatchStopped),
                  trace.TrialTrace(self.base, None, {}) as sensor):
                sensor.launch()
                self.assertTrue(started.wait(3))
            self.assertEqual(self.records()[-1]["outcome"], "sampler_stalled")
        finally:
            release.set()

    def test_no_overwrite_even_when_monitor_disabled(self):
        for suffix in [".trace.jsonl", ".host.csv"]:
            path = self.base.with_suffix(suffix)
            path.write_text("existing")
            args = self.options()
            args.watch_amdgpu = False
            with patch.object(bench, "run_process") as run, self.assertRaises(FileExistsError):
                self.run_case(args)
            run.assert_not_called()
            self.assertEqual(path.read_text(), "existing")
            path.unlink()

    def test_boot_history_warning_does_not_launch_or_write(self):
        raw = json.dumps({"MESSAGE": "amdgpu: ring gfx_0.1.0 timeout, private-game",
                          "__REALTIME_TIMESTAMP": "1797197381209393"}).encode()
        log = io.StringIO()
        with (patch.object(sys, "argv", ["benchmark", "--watch-amdgpu", "--check-host",
                                         "--output", str(self.root)]),
              patch.object(guard, "_journal", return_value=subprocess.CompletedProcess([], 0, raw, b"")),
              patch.object(bench, "check_host"), patch.object(bench, "materialize") as build,
              patch.object(bench, "run_process") as run, redirect_stderr(log), redirect_stdout(log)):
            self.assertEqual(bench.main(), 0)
        self.assertIn("1 ring timeout,", log.getvalue())
        self.assertNotIn("private-game", log.getvalue())
        build.assert_not_called()
        run.assert_not_called()
        self.assertEqual(list(self.root.iterdir()), [])
