"""Linux process and log regressions. These tests never launch a renderer."""
from contextlib import redirect_stderr, redirect_stdout
import importlib.util
import io
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch


script = Path(__file__).resolve().parents[1] / "benchmark-coast.py"
spec = importlib.util.spec_from_file_location("benchmark", script)
bench = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bench)


class BenchmarkGuard(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)
        self.log = self.root / "probe.log"

    def test_device_messages(self):
        for line in (
                "AMDGPU error since the start of this batch. Stopping.",
                "radv/amdgpu: The CS has been cancelled because the context is lost.",
                "ERROR: Vulkan device was lost.",
                "VK_ERROR_DEVICE_LOST",
                "amdgpu: ring gfx_0.1.0 timeout",
                "amdgpu: GPU reset(3) succeeded!",
                "amdgpu: [gfxhub] page fault"):
            with self.subTest(line=line), self.assertRaises(bench.DeviceLost):
                bench.check_device(line)
        bench.check_device("Vulkan 1.4.363 - Forward Mobile - Using Device #0: AMD\nCOAST BEGIN endurance")

    def test_journal_requires_access_and_no_fault(self):
        empty = subprocess.CompletedProcess([], 1, b"", b"")
        readable = subprocess.CompletedProcess([], 0, b"kernel message", b"")
        with patch.object(bench.subprocess, "run", side_effect=[empty, readable]) as query:
            bench.check_journal(123)
            self.assertIn("--since=@123", query.call_args_list[0].args[0])
        for responses in ([empty, empty], [FileNotFoundError()], [subprocess.TimeoutExpired("journalctl", 5)]):
            with patch.object(bench.subprocess, "run", side_effect=responses), self.assertRaises(bench.BatchStopped):
                bench.check_journal(123)
        fault = subprocess.CompletedProcess([], 0, b"amdgpu: GPU reset begin!", b"")
        with patch.object(bench.subprocess, "run", return_value=fault), self.assertRaises(bench.DeviceLost):
            bench.run_process(["false"], os.environ, self.log, 3, 123)
        self.assertEqual(self.log.read_text(), "")

    def test_timeout_stops_wrapper_and_child(self):
        # Waiting for the child in the trap requires the group signal to reach it.
        cmd = ["bash", "-c", 'trap "wait; echo cleaned; exit" TERM; sleep 15 & echo $!; wait']
        with self.assertRaises(subprocess.TimeoutExpired):
            bench.run_process(cmd, os.environ, self.log, .5, None)
        pid, marker = self.log.read_text().splitlines()
        self.assertEqual(marker, "cleaned")
        self.assertFalse(Path(f"/proc/{int(pid)}").exists())

    def test_device_loss_interrupts_a_running_process(self):
        cmd = ["bash", "-c", "echo VK_ERROR_DEVICE_LOST; exec sleep 15"]
        with self.assertRaises(bench.DeviceLost):
            bench.run_process(cmd, os.environ, self.log, 5, None)

    def test_journal_is_checked_again_after_the_process_exits(self):
        with (patch.object(bench, "check_journal", side_effect=[None, bench.DeviceLost()]),
              self.assertRaises(bench.DeviceLost)):
            bench.run_process(["echo", "finished"], os.environ, self.log, 3, 123)
        self.assertEqual(self.log.read_text(), "finished\n")

    def test_signals_precede_reap_and_target_only_the_trial(self):
        send = os.killpg
        groups = []

        def verify_group(pid, sig):
            self.assertNotEqual(pid, os.getpgrp())
            self.assertTrue(bench.exited(pid))
            groups.append(pid)
            send(pid, sig)

        with patch.object(bench.os, "killpg", side_effect=verify_group):
            status, log = bench.run_process(["true"], os.environ, self.log, 3, None)
        self.assertEqual((status, log), (0, ""))
        self.assertEqual(len(set(groups)), 1)
        with self.assertRaises(ChildProcessError):
            bench.exited(groups[0])

    def test_cancellation_during_launch_and_cleanup(self):
        spawn = subprocess.Popen

        def cancel_after_spawn(*args, **kwargs):
            child = spawn(*args, **kwargs)
            bench.request_stop(signal.SIGTERM, None)
            return child

        def cancel_again(pid, sig):
            bench.request_stop(signal.SIGTERM, None)
            os.kill(-pid, sig)

        with (patch.object(bench, "stop_signal", None),
              patch.object(bench.subprocess, "Popen", side_effect=cancel_after_spawn),
              patch.object(bench.os, "killpg", side_effect=cancel_again) as terminate,
              self.assertRaises(SystemExit) as stopped):
            bench.run_process(["sleep", "15"], os.environ, self.log, 3, None)
        self.assertEqual(stopped.exception.code, 128 + signal.SIGTERM)
        with self.assertRaises(ChildProcessError):
            bench.exited(terminate.call_args.args[0])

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
