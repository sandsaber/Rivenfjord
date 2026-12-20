"""Android route transport and app lifecycle, with no adb or Godot process."""
import base64
import hashlib
import importlib.util
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

script = Path(__file__).resolve().parents[1] / "check-android-world.py"
spec = importlib.util.spec_from_file_location("check_android_world", script)
world = importlib.util.module_from_spec(spec)
with patch.object(sys, "path", [str(script.parent), *sys.path]):
    spec.loader.exec_module(world)

PACKAGE = world.PACKAGE_PREFIX + "a" * 32
STAGES = ("castle_busy", "debris_moving", "busy_and_moving", "after_repair_publication", "after_castle_publication")
REPORT = {"passed": True, "errors": [], "profile": "low", "display": "Android", "serial": 2,
          "saved_bodies": 16, "matched_saved_bodies": 16,
          "metrics": {stage: {"frames": 10, "ray_hits": 8, "flight_metres": .5} for stage in STAGES},
          "note": "õ雪" * 1000}


def encoded_log(data=REPORT):
    raw = json.dumps(data, ensure_ascii=False).encode()
    encoded = base64.b64encode(raw).decode()
    pieces = [encoded[i:i + world.CHUNK_BYTES] for i in range(0, len(encoded), world.CHUNK_BYTES)]
    count = len(pieces)
    lines = [f"WORLD_INTERACTION_PART {index}/{count} {piece}" for index, piece in enumerate(pieces, 1)]
    lines += [f"WORLD_INTERACTION_END {count} {len(encoded)} {len(raw)} {hashlib.sha256(raw).hexdigest()}",
              "WORLD INTERACTION PASS", "Shutdown requested 0", "Leaving scene"]
    return lines


class Transport(unittest.TestCase):
    def test_roundtrip_preserves_unicode_and_every_record(self):
        rows = encoded_log()
        self.assertTrue(all(len(line.encode()) < 1023 for line in rows))
        log = "\n".join(rows)
        self.assertEqual(world.decode_report(log), REPORT)
        world.validate(REPORT, log, "low", "finished")

    def test_corrupt_packets_and_end_markers_are_rejected(self):
        rows = encoded_log()
        end = len(rows) - 4
        count, encoded_bytes, bytes_, digest = rows[end].split()[1:]
        tests = [rows[1:], rows[:2] + [rows[1]] + rows[2:], [rows[1], rows[0], *rows[2:]],
                 [rows[0][:-1], *rows[1:]], rows[:end] + rows[end + 1:],
                 [*rows[:end], rows[end], *rows[end:]]]
        altered = "A" if rows[0][-1] != "A" else "B"
        tests.append([rows[0][:-1] + altered, *rows[1:]])
        for changed in (f"WORLD_INTERACTION_END {int(count)+1} {encoded_bytes} {bytes_} {digest}",
                        f"WORLD_INTERACTION_END {count} {int(encoded_bytes)+1} {bytes_} {digest}",
                        f"WORLD_INTERACTION_END {count} {encoded_bytes} {int(bytes_)+1} {digest}"):
            tests.append([*rows[:end], changed, *rows[end+1:]])
        for test in tests:
            with self.subTest(case=len(test)), self.assertRaises(ValueError):
                world.decode_report("\n".join(test))

    def test_failed_or_unfinished_world_never_validates(self):
        log = "\n".join(encoded_log())
        for changed, profile, outcome in ((log, "medium", "finished"), (log, "low", "deadline"),
                                          (log + "\nERROR: panic", "low", "finished"),
                                          (log.replace("WORLD INTERACTION PASS", "WORLD INTERACTION FAIL"), "low", "finished"),
                                          (log.replace("Leaving scene", ""), "low", "exited")):
            with self.subTest(outcome=outcome), self.assertRaises(ValueError):
                world.validate(REPORT, changed, profile, outcome)
        with self.assertRaises(ValueError):
            world.validate(dict(REPORT, passed=False), log, "low", "finished")


class FakeDevice:
    def __init__(self, status="finished", existing=False):
        self.status = status
        self.existing = existing
        self.commands = []

    def checked_shell(self, command, timeout):
        self.commands.append(command)
        if command.startswith("mktemp"):
            return world.LOG_PREFIX + "XYZ123"
        if command.startswith("date"):
            return "12-20 14:32:15.123456789"
        if command.startswith("am start"):
            return "Status: ok\nTotalTime: 123"
        if command.startswith("pidof"):
            return "42"
        if command.startswith("nohup"):
            return ""
        if command.startswith("if grep"):
            return self.status
        if command.startswith("cat"):
            return "\n".join(encoded_log())
        raise AssertionError(command)

    def shell(self, command, timeout):
        self.commands.append(command)
        return ""

    def call(self, *command, timeout):
        self.commands.append(command)
        if command[0] == "shell":
            return (0, "package:/existing.apk") if self.existing else (1, "")
        if command[0] in {"install", "uninstall"}:
            return 0, "Success"
        raise AssertionError(command)


class Trial(unittest.TestCase):
    def check_trial(self, status, expected, timeout=30, clock=None):
        device = FakeDevice(status)
        with tempfile.TemporaryDirectory() as folder, patch.object(world.time, "sleep"):
            path = Path(folder) / "world.log"
            if clock:
                with patch.object(world.time, "monotonic", side_effect=clock):
                    result = world.trial(device, PACKAGE, timeout, path)
            else:
                result = world.trial(device, PACKAGE, timeout, path)
            self.assertEqual(result["outcome"], expected)
            self.assertEqual(world.decode_report(path.read_text()), REPORT)
        self.assertTrue(any("--pid=42" in command for command in device.commands))
        self.assertTrue(any(f"am force-stop {PACKAGE}" in command for command in device.commands))
        self.assertFalse(any("pm clear" in command or "settings " in command or "svc power" in command
                             for command in device.commands))

    def test_completion_and_early_exit_keep_log(self):
        for status in ("finished", "exited", "capture_lost", "script_timeout"):
            with self.subTest(status=status):
                self.check_trial(status, status)

    def test_deadline_is_bounded_even_if_app_stays_alive(self):
        self.check_trial("running", "deadline", timeout=1, clock=[0, 2, 2])

    def test_existing_player_package_cannot_be_targeted(self):
        for package in (world.android.DEMO_PACKAGE, world.android.BENCH_PACKAGE, "org.other.app"):
            with self.subTest(package=package), self.assertRaises(ValueError):
                world.own_package(package)


class Runner(unittest.TestCase):
    def test_fresh_entry_is_a_copy_and_package_is_unique(self):
        first = world.options(["--check-host", "--keystore", "/tmp/key"])
        second = world.options(["--check-host", "--keystore", "/tmp/key"])
        self.assertNotEqual(first.package, second.package)
        self.assertEqual(world.own_package(first.package), first.package)
        with tempfile.TemporaryDirectory() as folder:
            demo = Path(folder)
            project = demo / "project.godot"
            project.write_text('[application]\nrun/main_scene="res://world.tscn"\n')
            result = world.prepare_entry(demo)
            self.assertIn(f'run/main_scene="res://{world.ENTRY}"', project.read_text())
            self.assertIn(f'res://{world.ROUTE}', (demo / world.ENTRY).read_text())
            self.assertEqual(result["route_sha256"], hashlib.sha256((demo / world.ROUTE).read_bytes()).hexdigest())
            self.assertEqual((demo / world.ROUTE).read_bytes(), (world.android.ROOT / "demo" / world.ROUTE).read_bytes())

    def check_run(self, existing=False, damaged=False):
        device = FakeDevice(existing=existing)
        with tempfile.TemporaryDirectory() as folder:
            args = world.options(["--keystore", "/tmp/key", "--profile", "low", "--output", folder])
            args.package = PACKAGE
            demo = Path(folder) / "copy"
            demo.mkdir()

            def trial(device_, package, timeout, path):
                self.assertEqual(package, PACKAGE)
                rows = encoded_log()
                path.write_text("\n".join(rows[1:] if damaged else rows))
                return {"outcome": "finished"}

            with patch.object(world.android, "materialize", return_value=(demo, {})), \
                    patch.object(world, "prepare_entry", return_value={}), \
                    patch.object(world.subprocess, "run"), patch.object(world.android, "export"), \
                    patch.object(world, "trial", side_effect=trial):
                if existing or damaged:
                    with self.assertRaises(ValueError):
                        world.run(args, device, {})
                    self.assertFalse((args.output / "world.json").exists())
                    if damaged:
                        self.assertTrue((args.output / "world.failed.json").exists())
                else:
                    world.run(args, device, {})
                    self.assertTrue(json.loads((args.output / "world.json").read_text())["passed"])
        if existing:
            self.assertFalse(any(c[0] in {"install", "uninstall"} for c in device.commands))
        else:
            self.assertEqual(device.commands[-1], ("uninstall", PACKAGE))
            install = next(c for c in device.commands if c[0] == "install")
            self.assertNotIn("-r", install)

    def test_install_and_cleanup_own_package(self):
        self.check_run()
        self.check_run(existing=True)
        self.check_run(damaged=True)


if __name__ == "__main__":
    unittest.main()
