"""Linux process and log regressions. These tests never launch a renderer."""
from contextlib import redirect_stderr, redirect_stdout
import importlib.util
import io
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch
import zipfile


script = Path(__file__).resolve().parents[1] / "benchmark-coast.py"


def load_script(name):
    spec = importlib.util.spec_from_file_location(name, script.with_name(name + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


with patch.object(sys, "path", [str(script.parent), *sys.path]):
    import coast_process as guard

    bench = load_script("benchmark-coast")
    compare = load_script("compare-volume-edits")
    plotter = load_script("plot-coast")


class BenchmarkGuard(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)
        self.log = self.root / "probe.log"
        self.proc = self.root / "proc"
        proc = patch.object(guard, "PROC", self.proc)
        proc.start()
        self.addCleanup(proc.stop)
        self.process(os.getpid(), "test", os.getpgrp())

    def process(self, pid, name, group, state="R"):
        folder = self.proc / str(pid)
        folder.mkdir(parents=True, exist_ok=True)
        (folder / "stat").write_text(f"{pid} ({name}) {state} 1 {group} 0 0 0\n")

    def test_only_live_godot_outside_the_trial_group_blocks(self):
        for name in ("godot", "Godot_v4.8-stab", "godot4", "godot-mono", "Godot.x86_64"):
            with self.subTest(name=name):
                self.process(987654, name, 240)
                guard.check_godot(240)
                with self.assertRaises(guard.BatchStopped):
                    guard.check_godot(123)
        self.process(987654, "godot", 240, "Z")
        self.process(987655, "unrelated (job)", 240)
        self.process(987656, "godotext", 240)
        guard.check_godot()

    def test_no_visible_process_table_is_not_a_clean_host(self):
        (self.proc / str(os.getpid()) / "stat").unlink()
        with self.assertRaises(guard.BatchStopped):
            guard.check_godot()

    def test_preflight_never_builds_or_launches(self):
        for busy in [False, True]:
            if busy:
                self.process(987654, "godot", 240)
            with (patch.object(sys, "argv", [str(script), "--check-host"]),
                  patch.object(bench, "materialize") as build, patch.object(bench, "run_process") as launch,
                  redirect_stdout(io.StringIO()), redirect_stderr(io.StringIO())):
                self.assertEqual(bench.main(), int(busy))
                build.assert_not_called()
                launch.assert_not_called()

    def test_renamed_game_can_block_an_unrelated_group_without_logging_names(self):
        self.process(987654, "ExportedGame.x8", 240)
        guard.check_godot()
        guard.check_godot(240, [b"exportedgame"])
        args = [str(script), "--check-host", "--exclude-process", "other", "--exclude-process", "ExportedGame"]
        log = io.StringIO()
        with patch.object(sys, "argv", args), redirect_stderr(log):
            self.assertEqual(bench.main(), 1)
        self.assertIn("Concurrent excluded process", log.getvalue())
        self.assertNotIn("ExportedGame", log.getvalue())

    def test_process_prefix_cannot_be_empty_or_silently_disabled(self):
        for options in ([""], ["a" * 16], ["game", "--allow-shared-godot"]):
            args = [str(script), "--output", str(self.root), "--exclude-process", *options]
            with patch.object(sys, "argv", args), redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                bench.options()

    def test_concurrent_editor_blocks_both_runners_before_launch(self):
        self.process(987654, "Godot_v4.7", 240)
        with (patch.object(bench, "materialize") as materialize,
              patch.object(sys, "argv", [str(script), "--output", str(self.root), "--keep-going"]),
              redirect_stderr(io.StringIO())):
            self.assertEqual(bench.main(), 1)
            materialize.assert_not_called()
        with self.assertRaises(guard.BatchStopped):
            compare.compare([], self.root / "unstarted", 1, True)
        self.assertFalse((self.root / "unstarted").exists())

    def test_concurrent_process_stops_only_the_current_trial(self):
        spawn = subprocess.Popen
        other = spawn(["sleep", "15"], start_new_session=True)
        try:
            def concurrent(*args, **kwargs):
                child = spawn(*args, **kwargs)
                self.process(other.pid, "Godot", other.pid)
                return child

            with patch.object(guard.subprocess, "Popen", side_effect=concurrent):
                logs = self.matrix("exec sleep 15")
            self.assertEqual(len(logs), 1)
            self.assertIn("COAST STOP Concurrent Godot", logs[0])
            self.assertIsNone(other.poll())
        finally:
            other.terminate()
            other.wait(timeout=3)

    def test_last_check_rejects_overlap_during_a_short_trial(self):
        with (patch.object(guard, "check_godot", side_effect=[None, guard.BatchStopped("busy")]),
              self.assertRaisesRegex(guard.BatchStopped, "busy")):
            guard.run_process(["true"], os.environ, self.log, 3, None)

    def test_explicitly_shared_processes_still_check_for_gpu_loss(self):
        self.process(987654, "Godot", 240)
        with self.assertRaises(guard.DeviceLost):
            guard.run_process(["echo", "VK_ERROR_DEVICE_LOST"], os.environ, self.log, 3, None, exclusive=False)

    def test_plotter_preserves_the_process_check_boundary(self):
        # Verify the historical report remains readable and cannot enter
        # a checked comparison. Only vary the metadata in the private copy.
        with zipfile.ZipFile(script.parents[1] / "docs/benchmarks/gpu-runs.zip") as archive:
            name = next(n for n in archive.namelist() if n.startswith("final/final-collapse-") and n.endswith(".json"))
            original = self.root / "original.json"
            original.write_bytes(archive.read(name))
        _, identity = plotter.read([original])
        self.assertFalse(identity[2])
        with self.assertRaisesRegex(ValueError, "lacks the competing"):
            plotter.read([original], require_process_check=True)
        metadata = json.loads(original.read_text())
        metadata["run"]["godot_process_check"] = True
        checked = self.root / "copy.json"
        checked.write_text(json.dumps(metadata))
        with self.assertRaisesRegex(ValueError, "process check setting"):
            plotter.read([original, checked])
        args = ["plot-coast", "--after", str(checked), "--before", str(original), "--output", str(self.root)]
        with patch.object(sys, "argv", args), self.assertRaisesRegex(ValueError, "process check setting"):
            plotter.main()
        self.assertFalse((self.root / "runs.csv").exists())


    def test_device_messages(self):
        for line in (
                "AMDGPU error since the start of this batch. Stopping.",
                "radv/amdgpu: The CS has been cancelled because the context is lost.",
                "ERROR: Vulkan device was lost.",
                "VK_ERROR_DEVICE_LOST",
                "amdgpu: ring gfx_0.1.0 timeout",
                "amdgpu: GPU reset(3) succeeded!",
                "amdgpu: [gfxhub] page fault"):
            with self.subTest(line=line), self.assertRaises(guard.DeviceLost):
                guard.check_device(line)
        guard.check_device("Vulkan 1.4.363 - Forward Mobile - Using Device #0: AMD\nCOAST BEGIN endurance")

    def test_journal_requires_access_and_no_fault(self):
        empty = subprocess.CompletedProcess([], 1, b"", b"")
        readable = subprocess.CompletedProcess([], 0, b"kernel message", b"")
        with patch.object(guard.subprocess, "run", side_effect=[empty, readable]) as query:
            guard.check_journal(123)
            self.assertIn("--since=@123", query.call_args_list[0].args[0])
        for responses in ([empty, empty], [FileNotFoundError()], [subprocess.TimeoutExpired("journalctl", 5)]):
            with patch.object(guard.subprocess, "run", side_effect=responses), self.assertRaises(guard.BatchStopped):
                guard.check_journal(123)
        fault = subprocess.CompletedProcess([], 0, b"amdgpu: GPU reset begin!", b"")
        with patch.object(guard.subprocess, "run", return_value=fault), self.assertRaises(guard.DeviceLost):
            guard.run_process(["false"], os.environ, self.log, 3, 123)
        self.assertEqual(self.log.read_text(), "")

    def test_timeout_stops_wrapper_and_child(self):
        # Waiting for the child in the trap requires the group signal to reach it.
        cmd = ["bash", "-c", 'trap "wait; echo cleaned; exit" TERM; sleep 15 & echo $!; wait']
        with self.assertRaises(subprocess.TimeoutExpired):
            guard.run_process(cmd, os.environ, self.log, .5, None)
        pid, marker = self.log.read_text().splitlines()
        self.assertEqual(marker, "cleaned")
        self.assertFalse(Path(f"/proc/{int(pid)}").exists())

    def test_device_loss_interrupts_a_running_process(self):
        cmd = ["bash", "-c", "echo VK_ERROR_DEVICE_LOST; exec sleep 15"]
        with self.assertRaises(guard.DeviceLost):
            guard.run_process(cmd, os.environ, self.log, 5, None)

    def test_journal_is_checked_again_after_the_process_exits(self):
        with (patch.object(guard, "check_journal", side_effect=[None, guard.DeviceLost()]),
              self.assertRaises(guard.DeviceLost)):
            guard.run_process(["echo", "finished"], os.environ, self.log, 3, 123)
        self.assertEqual(self.log.read_text(), "finished\n")

    def test_signals_precede_reap_and_target_only_the_trial(self):
        send = os.killpg
        groups = []

        def verify_group(pid, sig):
            self.assertNotEqual(pid, os.getpgrp())
            self.assertTrue(guard.exited(pid))
            groups.append(pid)
            send(pid, sig)

        with patch.object(guard.os, "killpg", side_effect=verify_group):
            status, log = guard.run_process(["true"], os.environ, self.log, 3, None)
        self.assertEqual((status, log), (0, ""))
        self.assertEqual(len(set(groups)), 1)
        with self.assertRaises(ChildProcessError):
            guard.exited(groups[0])

    def test_cancellation_during_launch_and_cleanup(self):
        spawn = subprocess.Popen

        def cancel_after_spawn(*args, **kwargs):
            child = spawn(*args, **kwargs)
            guard.request_stop(signal.SIGTERM, None)
            return child

        def cancel_again(pid, sig):
            guard.request_stop(signal.SIGTERM, None)
            os.kill(-pid, sig)

        with (patch.object(guard, "stop_signal", None),
              patch.object(guard.subprocess, "Popen", side_effect=cancel_after_spawn),
              patch.object(guard.os, "killpg", side_effect=cancel_again) as terminate,
              self.assertRaises(SystemExit) as stopped):
            guard.run_process(["sleep", "15"], os.environ, self.log, 3, None)
        self.assertEqual(stopped.exception.code, 128 + signal.SIGTERM)
        with self.assertRaises(ChildProcessError):
            guard.exited(terminate.call_args.args[0])

    def matrix(self, shell):
        wrapper = self.root / "runner.sh"
        wrapper.write_text(shell)
        args = [str(script), "--runner", str(wrapper), "--godot", "/bin/false",
                "--keep-going", "--scenarios", "edit,save", "--repeats", "1",
                "--resolutions", "1920x1080", "--output", str(self.root)]
        with (patch.object(sys, "argv", args), patch.object(bench, "materialize", return_value=(self.root, {})),
              redirect_stdout(io.StringIO()), redirect_stderr(io.StringIO())):
            self.assertEqual(bench.main(), 1)
        self.assertFalse(list(self.root.glob("*.json")))
        return [p.read_text() for p in self.root.glob("*.log")]

    def test_monitor_stop_beats_missing_report(self):
        logs = self.matrix('echo "AMDGPU error since the start of this batch. Stopping."; exit 75')
        self.assertEqual(len(logs), 1)
        self.assertIn("COAST STOP AMDGPU", logs[0])

    def test_wrapper_stop_without_a_message(self):
        logs = self.matrix("exit 75")
        self.assertEqual(len(logs), 1)
        self.assertIn("exit 75", logs[0])

    def test_abnormal_exit_stops_all_trials(self):
        self.assertEqual(len(self.matrix("kill -TERM $$")), 1)

    def test_cleanup_error_stops_all_trials(self):
        with patch.object(bench.os, "killpg", side_effect=PermissionError()):
            self.assertEqual(len(self.matrix("exit 75")), 1)

    def test_ordinary_validation_error_can_continue(self):
        self.assertEqual(len(self.matrix("exit 1")), 2)


if __name__ == "__main__":
    unittest.main()
