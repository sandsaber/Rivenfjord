"""Linux process and log regressions. These tests never launch a renderer."""
from contextlib import redirect_stderr, redirect_stdout
import importlib.util
import io
import json
import os
from pathlib import Path
import signal
import stat
import subprocess
import sys
import tempfile
import threading
import time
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
        display = patch.object(guard, "mac_display_awake", return_value=True)
        display.start()
        self.addCleanup(display.stop)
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
        # Bash may add a line of its own about the child it no longer waits for.
        lines = [line for line in self.log.read_text().splitlines() if not line.startswith("bash:")]
        pid, marker = lines
        self.assertEqual(marker, "cleaned")
        self.assertFalse(Path(f"/proc/{int(pid)}").exists())

    def test_stop_request_interrupts_a_build_step(self):
        # A build has no deadline of its own: a stop request must still end it.
        spawn = subprocess.Popen
        children = []
        outcome = []

        def record(*args, **kwargs):
            children.append(spawn(*args, **kwargs))
            return children[-1]

        def build():
            try:
                guard.run_to_end(["sleep", "30"])
            except SystemExit as exc:
                outcome.append(exc.code)

        with patch.object(guard.subprocess, "Popen", side_effect=record):
            thread = threading.Thread(target=build)
            thread.start()
            deadline = time.monotonic() + 5
            while not children and time.monotonic() < deadline:
                time.sleep(.01)
            guard.stop_signal = signal.SIGTERM
            try:
                thread.join(5)
            finally:
                guard.stop_signal = None
        self.assertFalse(thread.is_alive())
        self.assertEqual(outcome, [128 + signal.SIGTERM])
        self.assertFalse(Path(f"/proc/{children[0].pid}").exists())
        guard.run_to_end(["true"])
        with self.assertRaises(subprocess.CalledProcessError):
            guard.run_to_end(["false"])

    def test_rendered_run_rejects_display_sleep_even_when_sharing(self):
        with (patch.object(guard.sys, "platform", "darwin"),
              patch.object(guard, "mac_display_awake", side_effect=[True, False]),
              self.assertRaisesRegex(guard.BatchStopped, "display is asleep")):
            guard.run_process(["true"], os.environ, self.log, 3, None, exclusive=False, rendered=True)

    def test_darwin_preflight_excludes_own_group_and_zombies(self):
        rows = f"{os.getpid()} 5 R python3\n1 23 S Godot\n2 34 Z Godot\n3 45 S runner with spaces\n".encode()
        with (patch.object(guard.sys, "platform", "darwin"),
              patch.object(guard, "PROC", Path("/proc")),
              patch.object(guard.subprocess, "check_output", return_value=rows)):
            guard.check_godot(23)
            with self.assertRaises(guard.BatchStopped):
                guard.check_godot(7)
            with self.assertRaises(guard.BatchStopped):
                guard.check_godot(23, (b"runner",))

    def test_darwin_group_permission_error_only_tolerated_after_exit(self):
        import errno
        with (patch.object(guard.sys, "platform", "darwin"),
              patch.object(guard.os, "killpg", side_effect=PermissionError(errno.EPERM, "denied")),
              patch.object(guard, "exited", side_effect=[True, False])):
            guard.signal_group(123, signal.SIGKILL)
            with self.assertRaises(PermissionError):
                guard.signal_group(123, signal.SIGKILL)

    def test_stop_group_survives_a_stuck_wait_and_signals_the_whole_group(self):
        class Stuck:
            pid = 987654
            killed = False

            def kill(self):
                self.killed = True

            def wait(self, timeout):
                raise subprocess.TimeoutExpired("bash", timeout)

        stuck = Stuck()
        with patch.object(guard.os, "killpg", side_effect=[PermissionError(), None]) as killpg:
            with self.assertRaisesRegex(guard.BatchStopped, "display process group"):
                guard.stop_group(stuck)
        self.assertEqual([call.args for call in killpg.call_args_list],
                         [(987654, signal.SIGTERM), (987654, signal.SIGKILL)])
        self.assertTrue(stuck.killed)
        # On the normal path an unkillable group stays its own stop reason.
        with (patch.object(guard.os, "killpg", return_value=None),
              patch.object(guard, "exited", return_value=True),
              self.assertRaises(subprocess.TimeoutExpired)):
            guard.stop_group(stuck)

    def valid_report(self, scenario):
        return {
            "success": True, "scenario": scenario, "mode": "smooth", "vsync_mode": 0,
            "max_fps": 0, "adapter": "Test GPU", "godot": "4.7.1", "viewport": "1920x1080",
            "frames": 100, "drawn": 100, "gpu_samples": 100, "average_fps": 60.0,
            "wall_seconds": 30.0, "startup_ms": 480.0, "lowest_rolling_1s_fps": 55.0,
            "frame_ms_p50_p95_p99_p999_max": [10.0, 11.0, 12.0, 13.0, 14.0],
            "gpu_ms_p50_p95_p99_p999_max": [8.0, 9.0, 10.0, 11.0, 12.0],
        }

    def test_trials_record_the_planned_batch_size(self):
        wrapper = self.root / "runner.sh"
        wrapper.write_text("exit 0")
        logs = []
        for scenario in ("edit", "save"):
            report = self.root / f"coast-{scenario}.json"
            report.write_text(json.dumps(self.valid_report(scenario)))
            logs.append(f"COAST PASS {scenario} \nCOAST REPORT {report}\n")
        args = [str(script), "--runner", str(wrapper), "--scenarios", "edit,save", "--repeats", "1",
                "--resolutions", "1920x1080", "--output", str(self.root)]
        with (patch.object(guard, "stop_signal", None),
              patch.object(sys, "argv", args),
              patch.object(bench, "materialize", return_value=(self.root, {})),
              patch.object(bench, "run_process", side_effect=[(0, logs[0]), (0, logs[1])]),
              redirect_stdout(io.StringIO()), redirect_stderr(io.StringIO())):
            self.assertEqual(bench.main(), 0)
        trials = [json.loads(p.read_text()) for p in sorted(self.root.glob("candidate-*.json"))]
        self.assertEqual([trial["run"]["scenario"] for trial in trials], ["edit", "save"])
        self.assertEqual({trial["run"]["planned_trials"] for trial in trials}, {2})
        self.assertEqual(len({trial["run"]["batch_id"] for trial in trials}), 1)
        # The plotter accepts the complete batch and refuses a partial one.
        groups, _ = plotter.read(sorted(self.root.glob("candidate-*.json")))
        self.assertEqual(len(groups), 2)
        with self.assertRaisesRegex(ValueError, "incomplete"):
            plotter.read([self.root / "candidate-edit-smooth-1920x1080-1.json"])

    def test_template_warmup_must_be_requested_and_recorded(self):
        with patch.object(sys, "argv", [str(script), "--warm-templates", "--output", str(self.root)]):
            args = bench.options()
        self.assertIn("--warm-templates", bench.command(args, "edit", "1920x1080", self.root))
        report = self.valid_report("edit")
        with self.assertRaisesRegex(ValueError, "template warmup"):
            bench.validate(args, report, "COAST PASS edit ", "edit", "1920x1080", 0)
        report["template_warmup"] = {"attempted": 175, "ready": 175, "outstanding": 0}
        bench.validate(args, report, "COAST PASS edit ", "edit", "1920x1080", 0)

    def test_a_frame_cap_reaches_the_game_and_is_checked(self):
        argv = [str(script), "--frame-cap", "60", "--output", str(self.root)]
        with patch.object(sys, "argv", argv):
            args = bench.options()
        cmd = bench.command(args, "edit", "1920x1080", self.root)
        self.assertEqual(cmd[cmd.index("--") + 1:], ["--coast-bench", "--scenario=edit", "--seconds=30",
                                                    "--warmup=2", "--mode=smooth", "--fps-cap=60"])
        kept = dict(self.valid_report("edit"), max_fps=60, average_fps=60.0)
        bench.validate(args, kept, "COAST PASS edit ", "edit", "1920x1080", 0)
        with self.assertRaisesRegex(ValueError, "frame cap"):
            bench.validate(args, dict(kept, average_fps=240.0), "COAST PASS edit ", "edit", "1920x1080", 0)
        with self.assertRaisesRegex(ValueError, "frame cap"):
            bench.validate(args, dict(kept, average_fps=50.0), "COAST PASS edit ", "edit", "1920x1080", 0)
        with self.assertRaisesRegex(ValueError, "frame limiter"):
            bench.validate(args, self.valid_report("edit"), "COAST PASS edit ", "edit", "1920x1080", 0)
        with self.assertRaisesRegex(ValueError, "frame limiter"):
            bench.validate(args, dict(kept, max_fps=0), "COAST PASS edit ", "edit", "1920x1080", 0)
        # A report without the rate fails the shared check with its sentence.
        mute = dict(kept)
        del mute["average_fps"]
        with self.assertRaisesRegex(ValueError, "Insufficient drawn frames"):
            bench.validate(args, mute, "COAST PASS edit ", "edit", "1920x1080", 0)
        with (patch.object(sys, "argv", [str(script), "--frame-cap", "5000", "--output", str(self.root)]),
              redirect_stderr(io.StringIO()), self.assertRaises(SystemExit)):
            bench.options()
        # No cap, asked for or left out, sends no frame cap to the game.
        for extra in ([], ["--frame-cap", "0"]):
            with patch.object(sys, "argv", [str(script), "--output", str(self.root), *extra]):
                plain = bench.options()
            uncapped = bench.command(plain, "edit", "1920x1080", self.root)
            self.assertFalse(any(arg.startswith("--fps-cap") for arg in uncapped))
        errors = io.StringIO()
        with (patch.object(sys, "argv", [str(script), "--frame-cap", "60", "--scenarios", "edit,legacy",
                                         "--output", str(self.root)]),
              redirect_stderr(errors), self.assertRaises(SystemExit)):
            bench.options()
        self.assertIn("legacy route takes no --frame-cap", errors.getvalue())

    def test_env_reaches_the_trial_process_and_its_report(self):
        wrapper = self.root / "runner.sh"
        wrapper.write_text("exit 0")
        report = self.root / "coast-edit.json"
        report.write_text(json.dumps(self.valid_report("edit")))
        seen = []

        def launch(cmd, env, *rest, **options):
            seen.append(env)
            return 0, f"COAST PASS edit \nCOAST REPORT {report}\n"

        for extra in ([], ["--env", "MALLOC_ARENA_MAX=2", "--env", "TOKEN=a=b", "--env", "EMPTY="]):
            output = self.root / f"out{len(seen)}"
            output.mkdir()
            args = [str(script), "--runner", str(wrapper), "--scenarios", "edit", "--repeats", "1",
                    "--resolutions", "1920x1080", "--output", str(output), *extra]
            with (patch.object(guard, "stop_signal", None),
                  patch.object(bench.os, "environ", {"PATH": os.environ["PATH"], "MALLOC_ARENA_MAX": "8"}),
                  patch.object(sys, "argv", args),
                  patch.object(bench, "materialize", return_value=(self.root, {})),
                  patch.object(bench, "run_process", side_effect=launch),
                  redirect_stdout(io.StringIO()), redirect_stderr(io.StringIO())):
                self.assertEqual(bench.main(), 0)
            trial = json.loads((output / "candidate-edit-smooth-1920x1080-1.json").read_text())
            env = seen[-1]
            # The shell's value gives way to the asked one; the folder of the trial stays its own.
            self.assertEqual(env["MALLOC_ARENA_MAX"], "2" if extra else "8")
            self.assertNotEqual(env["XDG_DATA_HOME"], os.environ.get("XDG_DATA_HOME"))
            self.assertEqual(env["GODOT"], "godot")
            if extra:
                self.assertEqual(trial["run"]["env"], {"MALLOC_ARENA_MAX": "2", "TOKEN": "a=b", "EMPTY": ""})
                self.assertEqual([env[name] for name in ("TOKEN", "EMPTY")], ["a=b", ""])
            else:
                self.assertEqual(trial["run"]["env"], {})

    def test_env_takes_a_named_variable_once_and_leaves_the_runner_its_own(self):
        for item, message in (("MALLOC_ARENA_MAX", "NAME=VALUE"), ("=2", "NAME=VALUE"), ("2NAME=x", "NAME=VALUE"),
                              ("A-B=x", "NAME=VALUE"), ("A B=x", "NAME=VALUE"),
                              ("XDG_DATA_HOME=/tmp/shared", "cannot set XDG_DATA_HOME"),
                              ("GODOT=/bin/false", "cannot set GODOT")):
            with (patch.object(sys, "argv", [str(script), "--output", str(self.root), "--env", item]),
                  redirect_stderr(io.StringIO()) as errors, self.assertRaises(SystemExit)):
                bench.options()
            self.assertIn(message, errors.getvalue())
        # A name given twice would hide which value a report ran with.
        with (patch.object(sys, "argv", [str(script), "--output", str(self.root), "--env", "A=1", "--env", "A=2"]),
              redirect_stderr(io.StringIO()) as errors, self.assertRaises(SystemExit)):
            bench.options()
        self.assertIn("names A twice", errors.getvalue())

    def test_extraction_keeps_every_member_inside_the_destination(self):
        outside = self.root / "outside"
        outside.mkdir()
        target = outside / "package"
        archive = self.root / "demo.zip"
        with zipfile.ZipFile(archive, "w") as package:
            package.writestr(zipfile.ZipInfo("Rivenfjord/start.sh"), "exit 0")
        with zipfile.ZipFile(archive) as package:
            guard.extract(package, target)
        self.assertEqual((target / "Rivenfjord/start.sh").read_text(), "exit 0")
        link = zipfile.ZipInfo("Rivenfjord/link")
        link.external_attr = (stat.S_IFLNK | 0o777) << 16
        for index, member in enumerate(("../escaped.txt", "/tmp/coast-escaped.txt",
                                        "Rivenfjord/../../escaped.txt")):
            bad = self.root / f"bad{index}.zip"
            with zipfile.ZipFile(bad, "w") as package:
                package.writestr(member, "x")
            with zipfile.ZipFile(bad) as package, self.assertRaises(zipfile.BadZipFile):
                guard.extract(package, target)
        with zipfile.ZipFile(self.root / "link.zip", "w") as package:
            package.writestr(link, "../../etc")
        with zipfile.ZipFile(self.root / "link.zip") as package, self.assertRaises(zipfile.BadZipFile):
            guard.extract(package, target)
        self.assertEqual(sorted(part.name for part in outside.iterdir()), ["package"])
        self.assertEqual([part.name for part in (target / "Rivenfjord").iterdir()], ["start.sh"])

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


class VolumeEditChecks(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)

    def remesh_report(self, modes=None, operations=False):
        steps = compare.SCENARIOS["remesh"][1]
        rows = []
        for index in range(10):
            row = {"cycle": index // 2, "mode": (index % 2) if modes is None else modes,
                   "tiles": 2, "vertices": 24, "mesh_sha256": "a" * 64,
                   "rebuild_us": 2.0, "drain_us": 3.0}
            if operations:
                row["operation"] = steps[index % 2]
            rows.append(row)
        case = {"grid": [4, 4, 4], "samples": 64, "rows": rows}
        return {"scenario": "remesh", "headless": True, "cycles": 5, "cases": [case, dict(case)]}

    def test_remesh_mode_is_validated_before_use(self):
        _, timings = compare.observations(self.remesh_report(), "remesh")
        self.assertEqual({key[2] for key in timings}, {"smooth", "cubes"})
        # An out-of-range mode must fail as an invalid workload, not as IndexError.
        with self.assertRaisesRegex(ValueError, "mode"):
            compare.observations(self.remesh_report(modes=2, operations=True), "remesh")
        with self.assertRaisesRegex(ValueError, "operation"):
            compare.observations(self.remesh_report(modes=2), "remesh")

    def test_failure_paths_exit_as_a_one_line_message(self):
        probe = script.with_name("compare-volume-edits.py")
        result = subprocess.run(
            [sys.executable, str(probe), "--before", "missing.zip", "--after", "missing.zip",
             "--output", str(self.root / "out"), "--allow-shared-godot"],
            cwd=self.root, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, timeout=60)
        self.assertEqual(result.returncode, 1)
        self.assertIn("FAIL", result.stderr)
        self.assertNotIn("Traceback", result.stderr)
        self.assertNotIn("Traceback", result.stdout)


if __name__ == "__main__":
    unittest.main()
