"""Preset, report and device-log regressions of the Android runner. These tests never run
adb, Godot or a device."""
import argparse
import importlib.util
from contextlib import redirect_stderr, redirect_stdout
import io
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

script = Path(__file__).resolve().parents[1] / "benchmark-android.py"
spec = importlib.util.spec_from_file_location("benchmark-android", script)
android = importlib.util.module_from_spec(spec)
with patch.object(sys, "path", [str(script.parent), *sys.path]):
    spec.loader.exec_module(android)

PRESET = """[preset.0]
name="Android"
platform="Android"
export_path=""
script_export_mode=2

[preset.0.options]
command_line/extra_args=""
keystore/release=""
keystore/release_user="androiddebugkey"
keystore/release_password=""
package/unique_name="org.rivenfjord.demo"
"""
REPORT = {"success": True, "scenario": "explore", "mode": "smooth", "max_fps": 0, "vsync_mode": 1,
          "vsync_settled": 1, "vsync_requested": 0, "frames": 100, "drawn": 100, "average_fps": 30.0,
          "wall_seconds": 30.0, "frame_ms_p50_p95_p99_p999_max": [10, 12, 14, 20, 20]}
TEXT = json.dumps(REPORT, separators=(",", ":"))
PIECES = [TEXT[start:start + 30] for start in range(0, len(TEXT), 30)]
COUNT = len(PIECES)
ARGS = argparse.Namespace(mode="smooth", frame_cap=0, seconds=30, warmup=2, endurance_seconds=600,
                          profile="auto")


def piece(index, text=None):
    """The log line of report piece `index`, from one."""
    return f"COAST JSON {index}/{COUNT} {PIECES[index - 1] if text is None else text}\n"


LOG = "COAST BEGIN explore\n" + "".join(piece(index) for index in range(1, COUNT + 1)) \
    + f"COAST JSON END {len(TEXT)}\nCOAST PASS explore  frames=10\n"


def report(**changes):
    return dict(REPORT, **changes)


class Preset(unittest.TestCase):
    def test_a_setting_is_rewritten_where_it_stands_and_added_when_missing(self):
        text = android.setting(PRESET, "command_line/extra_args", "-- --coast-bench --scenario=edit")
        text = android.setting(text, "keystore/release", "/home/me/debug.keystore")
        text = android.setting(text, "screen/immersive_mode", "true")
        lines = text.splitlines()
        self.assertEqual(lines.count('command_line/extra_args="-- --coast-bench --scenario=edit"'), 1)
        where = lines.index('keystore/release="/home/me/debug.keystore"')
        self.assertEqual(lines[where + 1], 'keystore/release_user="androiddebugkey"')
        self.assertEqual(lines[-1], 'screen/immersive_mode="true"')
        self.assertEqual(lines.count('keystore/release_password=""'), 1)

    def test_quotes_and_backslashes_are_escaped(self):
        text = android.setting(PRESET, "keystore/release_password", 'a"b\\c')
        self.assertIn('keystore/release_password="a\\"b\\\\c"\n', text)

    def test_a_preset_without_options_is_refused(self):
        with self.assertRaises(ValueError):
            android.setting('[preset.0]\nname="Android"\n', "export_path", "out.apk")

    def test_the_package_is_read_from_the_preset(self):
        self.assertEqual(android.package_of(PRESET), "org.rivenfjord.demo")
        with self.assertRaises(ValueError):
            android.package_of("[preset.0]\n")

    def test_an_override_is_local_to_the_temporary_first_preset(self):
        extra = '[preset.1]\nscript_export_mode=2\n[preset.1.options]\npackage/unique_name="org.other.app"\n'
        text = android.setting(PRESET + "\n" + extra, "script_export_mode", 0, section="preset.0")
        text = android.setting(text, "package/unique_name", android.BENCH_PACKAGE)
        text = android.setting(text, "custom_template/release", "/tmp/android_release.apk")
        self.assertIn("script_export_mode=0\n", text)
        self.assertIn('package/unique_name="org.rivenfjord.benchmark"\n', text)
        self.assertIn('custom_template/release="/tmp/android_release.apk"\n', text)
        self.assertTrue(text.endswith(extra))

    def test_materialize_keeps_the_checkout_preset_and_writes_the_override_to_the_copy(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            source = root / "source"
            source.mkdir()
            (source / "start.sh").touch()
            (source / "export_presets.cfg").write_text(PRESET)
            (source / "bin").mkdir()
            (source / "bin" / android.HOST_LIBRARY).write_bytes(b"host")
            library = root / "library.so"
            library.write_bytes(b"arm64")
            template = root / "android_release.apk"
            template.touch()
            args = argparse.Namespace(demo=source, library=library, template=template, package=android.BENCH_PACKAGE,
                                      keystore=root / "debug.keystore", keystore_alias="debug", password="debug")
            work = root / "work"
            work.mkdir()
            with patch.object(android, "run_to_end") as build:
                demo, metadata = android.materialize(args, work)
                build.assert_not_called()
            self.assertEqual((source / "export_presets.cfg").read_text(), PRESET)
            copied = (demo / "export_presets.cfg").read_text()
            self.assertIn(f'custom_template/release="{template}"', copied)
            self.assertIn("script_export_mode=0", copied)
            self.assertEqual(metadata["package"], android.BENCH_PACKAGE)
            self.assertEqual((demo / "bin" / "android" / "arm64-v8a" / android.LIBRARY).read_bytes(), b"arm64")

    def test_a_clean_checkout_gets_the_library_of_the_editor_built(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            source = root / "source"
            source.mkdir()
            (source / "start.sh").touch()
            (source / "export_presets.cfg").write_text(PRESET)
            library = root / "library.so"
            library.write_bytes(b"arm64")
            built = root / "target" / "release"
            built.mkdir(parents=True)
            (built / android.HOST_LIBRARY).write_bytes(b"host")
            args = argparse.Namespace(demo=source, library=library, template=None, package=android.BENCH_PACKAGE,
                                      keystore=root / "debug.keystore", keystore_alias="debug", password="debug")
            work = root / "work"
            work.mkdir()
            with patch.object(android, "run_to_end") as build, \
                    patch.dict(os.environ, CARGO_TARGET_DIR=str(root / "target")):
                demo, _ = android.materialize(args, work)
                build.assert_called_once()
            self.assertEqual((demo / "bin" / android.HOST_LIBRARY).read_bytes(), b"host")


class Arguments(unittest.TestCase):
    def test_template_warmup_has_to_match_the_request(self):
        args = argparse.Namespace(**dict(vars(ARGS), warm_templates=True))
        self.assertIn("--warm-templates", android.user_args(args, "explore"))
        with self.assertRaisesRegex(ValueError, "template warmup"):
            android.validate(args, report(), LOG, "explore")
        warm = report(template_warmup={"attempted": 175, "ready": 175, "outstanding": 0})
        android.validate(args, warm, LOG, "explore")
        with self.assertRaisesRegex(ValueError, "template warmup"):
            android.validate(ARGS, warm, LOG, "explore")

    def test_a_workload_is_asked_as_on_the_desktop_and_its_report_logged(self):
        self.assertEqual(android.user_args(ARGS, "edit"),
                         ["--coast-bench", "--scenario=edit", "--seconds=30", "--warmup=2",
                          "--mode=smooth", "--log-report"])

    def test_the_profile_and_a_cap_follow_and_endurance_takes_its_own_duration(self):
        args = argparse.Namespace(**dict(vars(ARGS), profile="low", frame_cap=60))
        self.assertEqual(android.user_args(args, "endurance"),
                         ["--coast-bench", "--scenario=endurance", "--seconds=600", "--warmup=2",
                          "--mode=smooth", "--log-report", "--profile=low", "--fps-cap=60"])

    def test_the_default_isolated_package_and_explicit_valid_id(self):
        with patch.object(sys, "argv", [str(script), "--check-host", "--keystore", "/tmp/debug.keystore"]):
            self.assertEqual(android.options().package, "org.rivenfjord.benchmark")
        with patch.object(sys, "argv", [str(script), "--check-host", "--keystore", "/tmp/debug.keystore",
                                        "--package", "org.rivenfjord.benchmark_stage2"]):
            self.assertEqual(android.options().package, "org.rivenfjord.benchmark_stage2")

    def test_the_demo_and_invalid_packages_are_refused(self):
        for value in (android.DEMO_PACKAGE, "invalid", "org.rivenfjord.bench; id", "org.42app", "org..app"):
            with self.subTest(value=value), patch.object(sys, "argv",
                    [str(script), "--check-host", "--keystore", "/tmp/debug.keystore", "--package", value]), \
                    redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                android.options()

    def test_the_template_must_be_absolute_and_present(self):
        for template in ("android_release.apk", "/missing/android_release.apk"):
            with self.subTest(template=template), patch.object(sys, "argv",
                    [str(script), "--check-host", "--keystore", "/tmp/debug.keystore", "--template", template]), \
                    redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                android.options()


class Report(unittest.TestCase):
    def test_pieces_come_together(self):
        self.assertEqual(android.pieces(LOG), TEXT)

    def test_without_pieces_there_is_no_report(self):
        self.assertIsNone(android.pieces("COAST BEGIN explore\nShutdown requested 1\n"))

    def test_a_missing_or_doubled_piece_is_an_error(self):
        with self.assertRaisesRegex(ValueError, "missing"):
            android.pieces(LOG.replace(piece(2), piece(COUNT + 1, PIECES[1])))
        with self.assertRaisesRegex(ValueError, "twice"):
            android.pieces(LOG.replace(piece(2), piece(1)))

    def test_the_length_is_the_one_the_trial_announced(self):
        shorter = LOG.replace(piece(COUNT), piece(COUNT, PIECES[COUNT - 1][:-5]))
        with self.assertRaisesRegex(ValueError, f"announced {len(TEXT)}"):
            android.pieces(shorter)

    def test_a_display_that_keeps_its_vsync_passes(self):
        android.validate(ARGS, report(), LOG, "explore")

    def test_a_vsync_that_changed_underway_or_was_never_asked_off_fails(self):
        for changes in ({"vsync_settled": 0}, {"vsync_requested": 1}, {"vsync_mode": 0}):
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                android.validate(ARGS, report(**changes), LOG, "explore")

    def test_errors_in_the_log_and_another_workload_fail(self):
        other = LOG.replace("COAST PASS explore", "COAST PASS edit")
        for log in ("ERROR: something\n" + LOG, "COAST FAIL explore \n", LOG + "SCRIPT ERROR: x\n", other,
                    "COAST SOFTWARE FAIL explore \n"):
            with self.subTest(log=log[:24]), self.assertRaises(ValueError):
                android.validate(ARGS, report(), log, "explore")

    def test_the_frame_cap_must_be_kept(self):
        args = argparse.Namespace(**dict(vars(ARGS), frame_cap=60))
        android.validate(args, report(max_fps=60, average_fps=59.0), LOG, "explore")
        with self.assertRaises(ValueError):
            android.validate(args, report(max_fps=60, average_fps=30.0), LOG, "explore")

    def test_read_report_keeps_what_failed_and_names_a_workload_that_never_ended(self):
        with tempfile.TemporaryDirectory() as folder:
            args = argparse.Namespace(**dict(vars(ARGS), output=Path(folder)))
            with self.assertRaises(ValueError):
                android.read_report(args, LOG.replace("COAST PASS explore", "COAST FAIL explore"), "explore",
                                    "trial", {"workload_ended": True})
            self.assertEqual((Path(folder) / "trial.failed.json").read_text(encoding="utf-8"), TEXT)
            with self.assertRaisesRegex(ValueError, "ended before the workload"):
                android.read_report(args, "Shutdown requested 1\n", "explore", "trial", {"workload_ended": False})
            data, payload = android.read_report(args, LOG, "explore", "trial", {"workload_ended": True})
        self.assertEqual(json.loads(payload)["run"], {"workload_ended": True})
        self.assertNotIn("run", json.loads(android.pieces(LOG)))


class Device(unittest.TestCase):
    def test_power_policy_and_switch_are_separate_readings(self):
        device = android.Device("/usr/bin/adb", "SERIAL")
        with patch.object(device, "shell", return_value="low_power=1\nbattery_saver=OFF\n") as shell:
            self.assertEqual(device.readings(), {"low_power": "1", "battery_saver": "OFF"})
            query = shell.call_args.args[0]
            self.assertIn("settings get global low_power", query)
            self.assertIn("dumpsys power", query)
            self.assertNotIn("set-mode", query)

    def test_key_value_lines_are_read_and_other_lines_left(self):
        self.assertEqual(android.pairs("time=13:00:01\nbattery= level: 80;\n# a comment\n"),
                         {"time": "13:00:01", "battery": " level: 80;"})

    def test_a_device_that_is_gone_stops_the_batch(self):
        device = android.Device("/usr/bin/adb", "SERIAL")
        gone = subprocess.CompletedProcess([], 1, stdout=b"", stderr=b"adb: device offline\n")
        with patch.object(android.subprocess, "run", return_value=gone), self.assertRaises(android.DeviceLost):
            device.shell("echo hi")

    def test_the_device_is_awake_when_its_keyguard_is_not_showing(self):
        device = android.Device("/usr/bin/adb", "SERIAL")
        for power, keyguard, awake in ((b"mWakefulness=Awake", b"isKeyguardShowing=false", True),
                                       (b"mWakefulness=Awake", b"isKeyguardShowing=true", False),
                                       (b"mWakefulness=Dozing", b"isKeyguardShowing=false", False)):
            with self.subTest(power=power, keyguard=keyguard):
                state = subprocess.CompletedProcess([], 0, stdout=power + b"\n" + keyguard + b"\n", stderr=b"")
                with patch.object(android.subprocess, "run", return_value=state):
                    self.assertEqual(device.awake(), awake)
        with patch.object(device, "shell", return_value="mWakefulness=Awake\nmKeyguardShowing=true") as shell:
            self.assertFalse(device.awake())
            self.assertNotIn("-m1", shell.call_args.args[0])


class TrialDevice:
    """Scripted shell replies, with no adb process behind them."""
    directory = android.DEVICE_LOG_PREFIX + "A1B2C3"

    def __init__(self):
        self.commands = []
        self.status = iter(("begun", "begun", "ended"))
        self.launch = "Starting: Intent {}\nStatus: ok\nTotalTime: 123"
        self.clear = "Success"
        self.capture_failed = False

    def checked_shell(self, command, timeout=60):
        self.commands.append(command)
        if command.startswith("am force-stop"):
            return self.clear
        if command.startswith("mktemp"):
            return self.directory
        if command.startswith("date"):
            return "12-20 11:22:33.123456789"
        if command.startswith("am start"):
            return self.launch
        if command.startswith("pidof"):
            return "1234"
        if command.startswith("nohup logcat"):
            return ""
        if command.startswith("if grep"):
            if self.capture_failed:
                raise ValueError("logcat failed")
            return next(self.status)
        if command == f"cat {self.directory}/engine.log":
            return LOG
        raise AssertionError(f"Unexpected shell command {command}")

    def shell(self, command, timeout=60):
        self.commands.append(command)
        if command.startswith("pidof"):
            return "1234"
        if command.startswith("dumpsys meminfo"):
            return "Native Heap 100\nGraphics 200\nTOTAL PSS: 500 TOTAL RSS: 600"
        if command.startswith("if test -f"):
            return ""
        raise AssertionError(f"Unexpected shell command {command}")

    def readings(self):
        return {"battery": "level: 100"}


class Trial(unittest.TestCase):
    def setUp(self):
        self.device = TrialDevice()
        self.now = 0.0
        for patcher in (patch.object(android.time, "monotonic", lambda: self.now),
                        patch.object(android.time, "sleep", self.advance)):
            patcher.start()
            self.addCleanup(patcher.stop)

    def advance(self, seconds):
        self.now += seconds

    def run_trial(self, package=android.BENCH_PACKAGE):
        return android.trial(self.device, package, 10, 1)

    def test_isolated_trial_with_pid_and_time_filtered_log_and_live_memory(self):
        log, before, after, memory, found, launch = self.run_trial()
        self.assertEqual(log, LOG)
        self.assertTrue(found)
        self.assertEqual(before, after)
        self.assertIn("TOTAL PSS: 500 TOTAL RSS: 600", memory)
        self.assertIn("TotalTime: 123", launch)
        commands = "\n".join(self.device.commands)
        self.assertIn("pm clear org.rivenfjord.benchmark", commands)
        self.assertIn("logcat -T '12-20 11:22:33.123' --pid=1234 -v raw -s godot:V", commands)
        self.assertIn("dumpsys meminfo 1234", commands)
        self.assertIn(f"rmdir {self.device.directory}", commands)
        self.assertNotIn("logcat -c", commands)
        self.assertNotIn(android.DEMO_PACKAGE, commands)

    def test_demo_cannot_be_reset_even_if_the_trial_is_called_directly(self):
        with self.assertRaisesRegex(ValueError, "demo saves"):
            self.run_trial(android.DEMO_PACKAGE)
        self.assertEqual(self.device.commands, [])

    def test_a_failed_clear_cannot_launch(self):
        self.device.clear = "Failed"
        with self.assertRaisesRegex(ValueError, "Could not clear"):
            self.run_trial()
        self.assertEqual(len(self.device.commands), 1)

    def test_a_failed_launch_or_capture_still_cleans_its_own_directory(self):
        for launch, capture_failed in (("Error: Activity class does not exist.", False), (self.device.launch, True)):
            with self.subTest(launch=launch, capture_failed=capture_failed):
                self.device.commands.clear()
                self.device.launch = launch
                self.device.capture_failed = capture_failed
                with self.assertRaises(ValueError):
                    self.run_trial()
                self.assertIn(f"rmdir {self.device.directory}", self.device.commands[-1])
                self.assertIn(f"am force-stop {android.BENCH_PACKAGE}", self.device.commands[-1])


class Host(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.home = Path(folder.name)
        self.keystore = self.home / "debug.keystore"
        self.keystore.write_bytes(b"")
        self.device = android.Device("/usr/bin/adb", "SERIAL")
        for patcher in (patch.dict(android.os.environ, {"XDG_DATA_HOME": str(self.home)}),
                        patch.object(android.sys, "platform", "linux"),
                        patch.object(self.device, "awake", return_value=True),
                        patch.object(self.device, "shell", return_value="mCurrentFocus=Window{1 u0 com.example.launcher/.Home}")):
            patcher.start()
            self.addCleanup(patcher.stop)

    def templates(self):
        folder = self.home / "godot" / "export_templates" / "4.8.stable"
        folder.mkdir(parents=True)
        (folder / "android_release.apk").write_bytes(b"")

    def check(self, template=None):
        return android.check_host(argparse.Namespace(godot="godot", keystore=self.keystore,
                                                      template=template, package=android.BENCH_PACKAGE), self.device)

    def test_the_templates_are_looked_up_without_the_hash_of_the_build(self):
        facts = {"model": "Pixel", "abis": "arm64-v8a"}
        version = "4.8.stable.arch_linux.6b1d9928d"
        with patch.object(android, "godot_version", return_value=version), \
                patch.object(self.device, "facts", return_value=facts):
            with self.assertRaisesRegex(ValueError, re.escape("4.8.stable/android_release.apk")):
                self.check()
            self.templates()
            host = self.check()
            self.assertEqual(host["godot"], version)
            self.assertEqual(host["device"], facts)
            self.assertEqual(host["package"], android.BENCH_PACKAGE)
            self.assertFalse(host["template"]["override"])
            self.assertTrue(host["template"]["path"].endswith("4.8.stable/android_release.apk"))

    def test_macos_looks_under_application_support_with_the_full_version(self):
        template = self.home / "Library" / "Application Support" / "Godot" / "export_templates" / "4.7.1.stable" / "android_release.apk"
        template.parent.mkdir(parents=True)
        template.write_bytes(b"mac")
        with patch.object(android.sys, "platform", "darwin"), patch.object(Path, "home", return_value=self.home), \
                patch.object(android, "godot_version", return_value="4.7.1.stable.official.hash"), \
                patch.object(self.device, "facts", return_value={"abis": "arm64-v8a"}):
            self.assertEqual(self.check()["template"]["path"], str(template))

    def test_an_explicit_template_allows_an_editor_with_no_matching_template(self):
        template = self.home / "android_release.apk"
        template.write_bytes(b"override")
        with patch.object(android, "godot_version", return_value="4.7.dev7.custom.1234"), \
                patch.object(self.device, "facts", return_value={"abis": "arm64-v8a"}):
            host = self.check(template)
        self.assertEqual(host["template"]["path"], str(template))
        self.assertTrue(host["template"]["override"])
        self.assertEqual(host["template"]["script_export_mode"], 0)
        self.assertEqual(host["template"]["sha256"], android.hashlib.sha256(b"override").hexdigest())

    def test_a_device_without_arm64_is_refused(self):
        self.templates()
        facts = {"model": "Emulator", "abis": "x86_64"}
        with patch.object(android, "godot_version", return_value="4.8.stable"), \
                patch.object(self.device, "facts", return_value=facts):
            with self.assertRaisesRegex(ValueError, "arm64-v8a"):
                self.check()

    def test_a_locked_device_is_refused(self):
        self.templates()
        with patch.object(self.device, "awake", return_value=False), self.assertRaisesRegex(ValueError, "locked"):
            self.check()

    def test_another_app_in_front_is_refused(self):
        self.templates()
        with patch.object(self.device, "shell", return_value="mCurrentFocus=Window{1 u0 com.example.game/.Play}"), \
                patch.object(android, "godot_version", return_value="4.8.stable"), \
                self.assertRaisesRegex(ValueError, "in front of the device"):
            self.check()

    def test_preflight_never_exports_or_launches(self):
        with patch.object(sys, "argv", [str(script), "--check-host", "--keystore", str(self.keystore)]), \
                patch.object(android, "find_adb", return_value=Path("/usr/bin/adb")), \
                patch.object(android, "check_host", return_value={"godot": "4.8", "device": {"model": "m"}}), \
                patch.object(android, "materialize") as build, patch.object(android, "export") as export, \
                patch.object(android, "trial") as trial, redirect_stdout(io.StringIO()), redirect_stderr(io.StringIO()):
            self.assertEqual(android.main(), 0)
            build.assert_not_called()
            export.assert_not_called()
            trial.assert_not_called()

    def test_the_previous_screen_setting_is_restored_even_on_batch_failure(self):
        for stay, restore in (("3", "settings put global stay_on_while_plugged_in 3"),
                              ("null", "settings delete global stay_on_while_plugged_in")):
            args = argparse.Namespace(check_host=False, output=self.home / stay, label="benchmark", godot="godot",
                                      serial=None)
            host = {"godot": "4.7", "device": {}, "template": {}}
            with self.subTest(stay=stay), patch.object(android, "options", return_value=args), \
                    patch.object(android, "Device", return_value=self.device), \
                    patch.object(android, "find_adb", return_value="/usr/bin/adb"), \
                    patch.object(android, "check_host", return_value=host), \
                    patch.object(android, "materialize", return_value=(self.home, {})), \
                    patch.object(android.subprocess, "run"), \
                    patch.object(self.device, "checked_shell", side_effect=[stay, "", ""]) as shell, \
                    patch.object(android, "run_batch", side_effect=ValueError("trial failed")), \
                    redirect_stderr(io.StringIO()):
                self.assertEqual(android.main(), 1)
                self.assertEqual([call.args[0] for call in shell.call_args_list],
                                 ["settings get global stay_on_while_plugged_in", "svc power stayon true", restore])

    def test_the_keystore_is_required(self):
        environment = {key: value for key, value in android.os.environ.items() if key != "RV_ANDROID_KEYSTORE"}
        with patch.object(sys, "argv", [str(script), "--check-host"]), patch.dict(android.os.environ, environment), \
                redirect_stderr(io.StringIO()):
            with self.assertRaises(SystemExit):
                android.options()


if __name__ == "__main__":
    unittest.main()
