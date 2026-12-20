#!/usr/bin/env python3
"""Run the mixed-world integration gate on Android (one fresh app per invocation).

From rust/:
  python3 scripts/check-android-world.py --serial SERIAL --profile low \
      --keystore /path/to/debug.keystore --library /path/to/libvoxel_gdext.so \
      --output /path/to/new-results

Uses a temporary export of the selected demo and the desktop gate's route.
Keep the device unlocked and on its home screen. Only the newly installed
check package and its own temporary log capture are removed after the run.
"""
import argparse
import base64
import binascii
import datetime as dt
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import time
import uuid


# Reuse the Android build, signing and export conventions without running the
# benchmark-specific CLI or trial loop.
_SPEC = importlib.util.spec_from_file_location("benchmark_android", Path(__file__).with_name("benchmark-android.py"))
android = importlib.util.module_from_spec(_SPEC)
_SPEC.loader.exec_module(android)

CHUNK_BYTES = 700
PACKAGE_PREFIX = "org.rivenfjord.worldcheck.t"
LOG_PREFIX = "/data/local/tmp/rivenfjord-world."
PART = re.compile(r"^WORLD_INTERACTION_PART ([1-9]\d*)/([1-9]\d*) ([A-Za-z0-9+/=]+)$")
END = re.compile(r"^WORLD_INTERACTION_END ([1-9]\d*) ([1-9]\d*) ([1-9]\d*) ([a-f0-9]{64})$")
FAILURE = re.compile(r"^(?:ERROR:|SCRIPT ERROR:|WORLD INTERACTION FAIL\b)|panicked at|leaked at exit", re.M)
ENTRY = "__world_interaction.tscn"
ROUTE = "tools/world_interaction_route.gd"
WRAPPER = "tools/world_interaction_check.gd"
SCENE = f'''[gd_scene load_steps=2 format=3]

[ext_resource type="Script" path="res://{ROUTE}" id="1"]

[node name="WorldInteraction" type="Node"]
script=ExtResource("1")
'''


def options(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--demo", type=Path, default=android.ROOT / "demo")
    parser.add_argument("--library", type=Path, help="Arm64 library (builds it when omitted)")
    parser.add_argument("--godot", default=os.environ.get("GODOT", "godot"))
    parser.add_argument("--template", type=Path, help="Absolute path of an Android release APK template")
    parser.add_argument("--adb", type=Path)
    parser.add_argument("--serial", help="Device serial (one attached device when omitted)")
    parser.add_argument("--keystore", type=Path, default=os.environ.get("RV_ANDROID_KEYSTORE"))
    parser.add_argument("--keystore-alias", default=os.environ.get("RV_ANDROID_KEYSTORE_ALIAS", "androiddebugkey"))
    parser.add_argument("--profile", choices=("auto", "low", "medium", "high"), default="auto")
    parser.add_argument("--output", type=Path, help="Directory for the run, report and raw logs")
    parser.add_argument("--timeout", type=int, default=225, help="Maximum seconds for launch and workload (default: %(default)s)")
    parser.add_argument("--check-host", action="store_true", help="Check the export and device prerequisites without installing")
    args = parser.parse_args(argv)
    if args.output is None and not args.check_host:
        parser.error("--output is required for a world check")
    if args.keystore is None:
        parser.error("--keystore is required, or RV_ANDROID_KEYSTORE in the environment")
    args.keystore = args.keystore.resolve()
    if args.template is not None and (not args.template.is_absolute() or not args.template.is_file()):
        parser.error("--template must be the absolute path of an existing Android release APK template")
    if not 1 <= args.timeout <= 900:
        parser.error("--timeout must be 1..900 seconds")
    args.password = os.environ.get("RV_ANDROID_KEYSTORE_PASSWORD", "android")
    args.package = PACKAGE_PREFIX + uuid.uuid4().hex
    return args


def prepare_entry(demo):
    """Use exactly the tracked test scripts, even when --demo is an older snapshot."""
    sources = android.ROOT / "demo"
    for relative in (ROUTE, WRAPPER):
        target = demo / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(sources / relative, target)
    (demo / ENTRY).write_text(SCENE, encoding="utf-8")
    project = demo / "project.godot"
    project.write_text(android.setting(project.read_text(encoding="utf-8"), "run/main_scene", f"res://{ENTRY}",
                                       section="application"), encoding="utf-8")
    return {"route_sha256": hashlib.sha256((demo / ROUTE).read_bytes()).hexdigest(),
            "entry_sha256": hashlib.sha256((demo / ENTRY).read_bytes()).hexdigest()}


def decode_report(log):
    """Reject dropped, duplicated, reordered, truncated and corrupted log pieces."""
    pieces = []
    announcement = None
    total = None
    for line in log.splitlines():
        if line.startswith("WORLD_INTERACTION_PART"):
            match = PART.fullmatch(line)
            if not match or announcement is not None:
                raise ValueError("Malformed or late report piece")
            index, count = map(int, match.groups()[:2])
            if total is None:
                total = count
            if count != total or index != len(pieces) + 1 or index > count:
                raise ValueError("Report piece indices or totals do not agree")
            piece = match[3]
            if len(piece) > CHUNK_BYTES or (index < total and len(piece) != CHUNK_BYTES):
                raise ValueError(f"Wrong length for report piece {index}")
            pieces.append(piece)
        elif line.startswith("WORLD_INTERACTION_END"):
            match = END.fullmatch(line)
            if not match or announcement is not None:
                raise ValueError("Malformed or duplicate report end marker")
            announcement = match
    if not pieces or announcement is None:
        raise ValueError("Incomplete chunked world report")
    count, encoded_bytes, decoded_bytes = map(int, announcement.groups()[:3])
    if count != total or count != len(pieces):
        raise ValueError(f"Report piece count: received {len(pieces)}, announced {count}")
    encoded = "".join(pieces)
    if len(encoded) != encoded_bytes:
        raise ValueError("The encoded report length differs from its end marker")
    try:
        payload = base64.b64decode(encoded, validate=True)
    except binascii.Error as exc:
        raise ValueError("Invalid report Base64") from exc
    if len(payload) != decoded_bytes or hashlib.sha256(payload).hexdigest() != announcement[4]:
        raise ValueError("The report byte length or SHA256 differs from its end marker")
    data = json.loads(payload.decode("utf-8"))
    if not isinstance(data, dict):
        raise ValueError("Expected a JSON report object")
    return data


def validate(data, log, requested_profile, outcome):
    """Check that the Android run passed and completed its normal shutdown."""
    if outcome not in {"finished", "exited"}:
        raise ValueError(f"World check ended with {outcome}")
    lines = log.splitlines()
    markers = [line for line in lines if line in {"WORLD INTERACTION PASS", "WORLD INTERACTION FAIL"}]
    if markers != ["WORLD INTERACTION PASS"] or FAILURE.search(log) or data.get("passed") is not True or data.get("errors") != []:
        raise ValueError("The integration gate failed or logged errors")
    end = next(i for i, line in enumerate(lines) if line.startswith("WORLD_INTERACTION_END "))
    marker = lines.index("WORLD INTERACTION PASS")
    if not end < marker or "Leaving scene" not in lines[marker + 1:] or "Shutdown requested 0" not in lines[marker + 1:]:
        raise ValueError("The world check did not report and shut down normally")
    if data.get("display") != "Android" or data.get("profile") not in {"low", "medium", "high"}:
        raise ValueError("Report did not come from an Android demo profile")
    if requested_profile != "auto" and data["profile"] != requested_profile:
        raise ValueError("The reported profile differs from the requested one")
    for label in ("castle_busy", "debris_moving", "busy_and_moving", "after_repair_publication", "after_castle_publication"):
        bucket = data["metrics"][label]
        if bucket["frames"] < 1 or bucket["ray_hits"] < 1 or bucket["flight_metres"] <= .01:
            raise ValueError(f"Missing confirmed world interaction during {label}")
    if data["saved_bodies"] < 1 or data["matched_saved_bodies"] != data["saved_bodies"] or data["serial"] < 1:
        raise ValueError("Missing checkpoint or restored debris")


def own_package(package):
    if not re.fullmatch(re.escape(PACKAGE_PREFIX) + r"[a-f0-9]{32}", package):
        raise ValueError("Expected the unique world-check package")
    return package


def trial(device, package, timeout, log_path):
    """Capture only the test process's log, even when the route times out or crashes."""
    own_package(package)
    directory = device.checked_shell(f"mktemp -d {LOG_PREFIX}XXXXXX", timeout=10)
    if not re.fullmatch(re.escape(LOG_PREFIX) + r"[A-Za-z0-9]+", directory):
        raise ValueError("The device did not create its world-check log directory")
    remote_log = directory + "/engine.log"
    capture_error = directory + "/capture.err"
    capture_pid = directory + "/capture.pid"
    started = time.monotonic()
    deadline = started + timeout
    outcome = "deadline"
    launch = ""
    capture_started = False
    try:
        since = device.checked_shell("date '+%m-%d %H:%M:%S.%N'", timeout=10)
        if not re.fullmatch(r"\d{2}-\d{2} \d{2}:\d{2}:\d{2}\.\d+", since):
            since = device.checked_shell("date '+%m-%d %H:%M:%S.000'", timeout=10)
        if not re.fullmatch(r"\d{2}-\d{2} \d{2}:\d{2}:\d{2}\.\d{3,9}", since):
            raise ValueError("The device did not supply a logcat timestamp")
        launch = device.checked_shell(f"am start -W -n {package}/{android.LAUNCHER}", timeout=min(timeout, 90))
        if not re.search(r"^Status:\s*ok\s*$", launch, re.M) or re.search(r"Error:|Exception", launch):
            raise ValueError(f"Could not launch the world check: {launch[:300]}")
        pid = device.checked_shell(f"pidof -s {package}", timeout=10)
        if not re.fullmatch(r"[1-9]\d*", pid):
            raise ValueError("The application exited before log capture")
        device.checked_shell(f"nohup logcat -T {shlex.quote(since[:18])} --pid={pid} -v raw -s {android.LOG_TAG}:V "
                             f"> {remote_log} 2> {capture_error} < /dev/null & echo $! > {capture_pid}", timeout=10)
        capture_started = True
        while time.monotonic() < deadline:
            android.check_cancelled()
            status = device.checked_shell(
                f"if grep -q '^Leaving scene$' {remote_log}; then echo finished; "
                f"elif grep -q '^WORLD INTERACTION FAIL timeout$' {remote_log}; then echo script_timeout; "
                f"elif ! kill -0 $(cat {capture_pid}) 2>/dev/null; then echo capture_lost; "
                f"elif [ \"$(pidof -s {package})\" != {pid} ]; then echo exited; else echo running; fi", timeout=10)
            if status in {"finished", "script_timeout", "capture_lost", "exited"}:
                outcome = status
                break
            if status != "running":
                raise ValueError(f"Unexpected device status: {status[:150]}")
            time.sleep(min(1.0, max(0.0, deadline - time.monotonic())))
        # Allow the final engine diagnostics to reach the detached capture.
        time.sleep(2)
    finally:
        try:
            if capture_started:
                log = device.checked_shell(f"cat {remote_log}", timeout=30)
                log_path.write_text(log + "\n", encoding="utf-8")
        finally:
            # This removes neither external apps nor any global log or setting.
            device.shell(f"if test -f {capture_pid}; then kill $(cat {capture_pid}) 2>/dev/null; fi; "
                         f"am force-stop {package}; rm -f {remote_log} {capture_error} {capture_pid}; rmdir {directory}", timeout=10)
    return {"outcome": outcome, "elapsed_seconds": time.monotonic() - started, "launch": launch}


def _write_json(path, data):
    with path.open("x", encoding="utf-8") as output:
        json.dump(data, output, ensure_ascii=False, indent=2, allow_nan=False)
        output.write("\n")


def run(args, device, host):
    args.output.mkdir(parents=True, exist_ok=True)
    for name in ("import.log", "export.log", "world.log", "world.json", "world.failed.json"):
        if (args.output / name).exists():
            raise FileExistsError(f"Refusing to overwrite {args.output / name}")
    with tempfile.TemporaryDirectory(prefix="rivenfjord-world-android-") as temporary:
        demo, metadata = android.materialize(args, Path(temporary))
        metadata.update(host)
        metadata.update(prepare_entry(demo))
        extra = [f"--profile={args.profile}", "--log-report"]
        with (args.output / "import.log").open("x", encoding="utf-8") as log:
            subprocess.run([args.godot, "--headless", "--path", str(demo), "--import"], stdin=subprocess.DEVNULL,
                           stdout=log, stderr=subprocess.STDOUT, timeout=1800, check=True)
        android.export(args, demo, args.output / "export.log", extra)
        android.check_cancelled()
        package = own_package(args.package)
        # A fresh generated package must not replace any installed application.
        _, existing = device.call("shell", "pm path " + package, timeout=10)
        if re.search(r"^package:", existing, re.M):
            raise ValueError(f"Package already installed: {package}")
        code, result = device.call("install", "-t", str(Path(temporary) / "rivenfjord.apk"), timeout=300)
        if code or "Success" not in result:
            raise ValueError(f"Could not install fresh world-check APK: {result.strip()[:300]}")
        data = None
        metadata.update(package=package, args=extra, started_utc=dt.datetime.now(dt.timezone.utc).isoformat())
        try:
            metadata.update(trial(device, package, args.timeout, args.output / "world.log"))
            log = (args.output / "world.log").read_text(encoding="utf-8")
            data = decode_report(log)
            validate(data, log, args.profile, metadata["outcome"])
        except (OSError, ValueError, KeyError, TypeError, android.DeviceLost) as exc:
            _write_json(args.output / "world.failed.json", {"run": metadata, "reason": str(exc), "report": data})
            raise
        finally:
            code, result = device.call("uninstall", package, timeout=30)
            if code or "Success" not in result:
                raise ValueError(f"Could not remove own world-check package {package}: {result[:300]}")
        data["run"] = metadata
        _write_json(args.output / "world.json", data)
        print(f"WORLD INTERACTION PASS — {args.output / 'world.json'}", flush=True)


def main(argv=None):
    args = options(argv)
    try:
        device = android.Device(android.find_adb(args), args.serial)
        host = android.check_host(args, device)
        if args.check_host:
            print(json.dumps(host, indent=2))
        else:
            run(args, device, host)
        return 0
    except (OSError, ValueError, KeyError, TypeError, android.DeviceLost, subprocess.SubprocessError) as exc:
        print(f"WORLD INTERACTION FAIL {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    android.install_handlers()
    sys.exit(main())
