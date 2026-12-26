#!/usr/bin/env python3
"""Run the Shattered Coast workloads on an Android device.

The runner builds the arm64 GDExtension (or takes one), copies the demo, exports the
release APK of the demo's Android preset once per trial (a device gets no command
line: the arguments of a workload are baked into the APK), installs it under a
dedicated benchmark package and starts it on an empty save. The device keeps the
log of the engine while the trial runs, so a
host connection that drops costs nothing. The report comes back through that log in
pieces (`--log-report` of the bench). Device readings are taken before and after
each trial and the app's memory once during it.
"""
import argparse
import datetime as dt
import hashlib
import json
import math
import os
from pathlib import Path
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import time

from coast_process import check_cancelled, install_handlers, run_to_end

ROOT = Path(__file__).resolve().parents[1]
SCENARIOS = ("explore", "stream", "voxelize", "edit", "collapse", "debris", "save", "endurance")
LIBRARY = "libvoxel_gdext.so"
HOST_LIBRARY = {"darwin": "libvoxel_gdext.dylib", "win32": "voxel_gdext.dll"}.get(sys.platform, LIBRARY)
TARGET = "aarch64-linux-android"
PRESET = "Android"
DEMO_PACKAGE = "org.rivenfjord.demo"
BENCH_PACKAGE = "org.rivenfjord.benchmark"
LAUNCHER = "com.godot.game.GodotAppLauncher"
LOG_TAG = "godot"
ERRORS = r"ERROR:|panicked at|leaked at exit|COAST FAIL|SCRIPT ERROR"
MARKER = r"^COAST (PASS|FAIL|SOFTWARE)"   # an extended regular expression, on the device
PIECE = re.compile(r"^COAST JSON (\d+)/(\d+) (.*)$", re.S)
DEVICE_LOG_PREFIX = "/data/local/tmp/rivenfjord-bench."


class DeviceLost(RuntimeError):
    """The device went away: no further trial can run."""


def quote(text):
    """A string of a Godot configuration file."""
    return '"' + text.replace("\\", "\\\\").replace('"', '\\"') + '"'


def setting(text, key, value, section="preset.0.options"):
    """The preset text with `key` set to `value`.

    The key is rewritten or added within the requested section of the first preset.
    """
    line = f"{key}={quote(value) if isinstance(value, str) else value}"
    head = re.search(rf"^\[{re.escape(section)}\]$", text, re.M)
    if not head:
        raise ValueError(f"The preset has no [{section}] section")
    start = head.end() + 1
    next_section = re.search(r"^\[.*\]$", text[start:], re.M)
    end = start + next_section.start() if next_section else len(text)
    body = text[start:end]
    pattern = re.compile(rf"^{re.escape(key)}=.*$", re.M)
    if pattern.search(body):
        body = pattern.sub(lambda _: line, body)
    else:
        body = body.rstrip("\n") + f"\n{line}\n"
        if next_section:
            body += "\n"
    return text[:start] + body + text[end:]


def benchmark_package(value):
    """A literal application ID, distinct from the demo's installed package."""
    if not re.fullmatch(r"[a-zA-Z][a-zA-Z0-9_]*(?:\.[a-zA-Z][a-zA-Z0-9_]*)+", value):
        raise ValueError("Use a valid Android package ID with at least two segments")
    if value == DEMO_PACKAGE:
        raise ValueError(f"Choose an isolated benchmark package; {DEMO_PACKAGE} holds demo saves")
    return value


def package_of(text):
    found = re.search(r'^package/unique_name="([^"]+)"$', text, re.M)
    if not found:
        raise ValueError("The Android preset names no package")
    return found[1]


def user_args(args, scenario):
    """The arguments of a workload, as a desktop run gives them after `--`."""
    extra = ["--coast-bench", f"--scenario={scenario}", f"--seconds={duration(args, scenario)}",
             f"--warmup={args.warmup}", f"--mode={args.mode}", "--log-report"]
    if args.profile != "auto":
        extra.append(f"--profile={args.profile}")
    if getattr(args, "warm_templates", False):
        extra.append("--warm-templates")
    if args.frame_cap:
        extra.append(f"--fps-cap={args.frame_cap}")
    return extra


def duration(args, scenario):
    return args.endurance_seconds if scenario == "endurance" else args.seconds


def pieces(log):
    """The report a trial printed in pieces, or None where it printed none.

    Raises ValueError when a piece is missing, comes twice, or the pieces do not add
    up to the length the trial announced.
    """
    rows = {}
    counts = set()
    announced = None
    for line in log.splitlines():
        found = PIECE.match(line)
        if found:
            index = int(found[1])
            if index in rows:
                raise ValueError(f"Report piece {index} comes twice")
            rows[index] = found[3]
            counts.add(int(found[2]))
        elif line.startswith("COAST JSON END"):
            announced = int(line.split()[3])
    if not rows:
        return None
    if len(counts) != 1 or sorted(rows) != list(range(1, len(rows) + 1)) or counts.pop() != len(rows):
        raise ValueError(f"Report pieces are missing: have {sorted(rows)}")
    report = "".join(rows[index] for index in sorted(rows))
    if announced is not None and len(report) != announced:
        raise ValueError(f"The report has {len(report)} characters; the trial announced {announced}")
    return report


def validate(args, data, log, scenario):
    """A report that can be compared with the others of its series.

    The display of a device keeps its VSync on whatever the run asked for: the report
    says what the viewport settled on, and the frame times are read with that in mind.
    """
    if not isinstance(data, dict):
        raise ValueError("Expected a JSON report object")
    if bool(data.get("template_warmup")) != getattr(args, "warm_templates", False):
        raise ValueError("Unexpected template warmup mode")
    if data.get("software_renderer") or "COAST SOFTWARE " in log:
        raise ValueError("A software viewport cannot establish GPU performance")
    if f"COAST PASS {scenario} " not in log or re.search(ERRORS, log):
        raise ValueError("The app failed or logged errors")
    if (data.get("success") is not True or data.get("scenario") != scenario or data.get("mode") != args.mode
            or data.get("max_fps") != args.frame_cap):
        raise ValueError("Unexpected scenario, run status, mesh mode or frame limiter")
    if data.get("vsync_mode") != data.get("vsync_settled") or data.get("vsync_requested") != 0:
        raise ValueError("The VSync mode changed under way or was not asked off")
    frames = data["frames"]
    times = data["frame_ms_p50_p95_p99_p999_max"]
    if (not isinstance(times, list) or len(times) != 5
            or any(type(v) not in (int, float) or not math.isfinite(v) or v < 0 for v in times)
            or times != sorted(times)):
        raise ValueError("Invalid frame time percentiles")
    if (frames < 2 or data["drawn"] < frames - 1
            or type(data.get("average_fps")) not in (float, int) or data["average_fps"] <= 0
            or not math.isfinite(data["average_fps"]) or data["wall_seconds"] + .05 < duration(args, scenario)):
        raise ValueError("Insufficient drawn frames or measurement duration")
    if args.frame_cap and not args.frame_cap * .9 <= data["average_fps"] <= args.frame_cap * 1.02 + 1:
        raise ValueError("The game did not keep the requested frame cap")


def options():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--demo", type=Path, default=ROOT / "demo", help="Checkout demo directory")
    parser.add_argument("--library", type=Path,
                        help=f"Arm64 {LIBRARY} for {TARGET}; scripts/android-build.sh builds it when left out")
    parser.add_argument("--godot", default=os.environ.get("GODOT", "godot"))
    parser.add_argument("--template", type=Path,
                        help="Absolute path of an existing Android release APK template; exports scripts as source")
    parser.add_argument("--package", default=BENCH_PACKAGE,
                        help="Dedicated test package to install and clear for every trial (default: %(default)s)")
    parser.add_argument("--adb", type=Path, help="Path of adb; the SDK's, or the one on the PATH")
    parser.add_argument("--serial", help="Device serial; the one device attached when left out")
    parser.add_argument("--keystore", type=Path, default=os.environ.get("RV_ANDROID_KEYSTORE"),
                        help="Keystore signing the APK; a debug keystore serves a measurement")
    parser.add_argument("--keystore-alias", default=os.environ.get("RV_ANDROID_KEYSTORE_ALIAS", "androiddebugkey"))
    parser.add_argument("--output", type=Path)
    parser.add_argument("--label", default="android")
    parser.add_argument("--scenarios", default=",".join(SCENARIOS), help="Comma-separated workload names")
    parser.add_argument("--repeats", type=int, default=2)
    parser.add_argument("--mode", choices=("smooth", "blocky"), default="smooth")
    parser.add_argument("--profile", choices=("auto", "low", "medium", "high"), default="auto",
                        help="What the demo asks of the device; auto is what it picks for itself")
    parser.add_argument("--seconds", type=float, default=30)
    parser.add_argument("--warmup", type=float, default=2)
    parser.add_argument("--warm-templates", action="store_true", help="Prepare district templates during initial loading")
    parser.add_argument("--endurance-seconds", type=float, default=600)
    parser.add_argument("--cooldown", type=float, default=45,
                        help="Seconds to wait between trials, for the device to cool; never before the first")
    parser.add_argument("--keep-going", action="store_true", help="Continue after ordinary validation failures")
    parser.add_argument("--frame-cap", type=int, default=0,
                        help="Cap the game at this many frames per second; 0 leaves it to the display. "
                             "The frame rate is then the cap: read the latencies.")
    parser.add_argument("--check-host", action="store_true",
                        help="Check adb, the device, Godot, the export templates and the keystore, then exit")
    args = parser.parse_args()
    if args.output is None and not args.check_host:
        parser.error("--output is required for a measurement")
    if args.keystore is None:
        parser.error("--keystore is required, or RV_ANDROID_KEYSTORE in the environment")
    args.keystore = args.keystore.resolve()
    try:
        benchmark_package(args.package)
    except ValueError as exc:
        parser.error(str(exc))
    if args.template is not None and (not args.template.is_absolute() or not args.template.is_file()):
        parser.error("--template must be the absolute path of an existing Android release APK template")
    args.scenarios = args.scenarios.split(",")
    if len(set(args.scenarios)) != len(args.scenarios) or set(args.scenarios) - {*SCENARIOS, "debris5"}:
        parser.error(f"Choose unique scenarios from {SCENARIOS + ('debris5',)}")
    if not (args.repeats > 0 and 1 <= args.warmup <= 60 and 3 <= args.seconds <= 7200
            and 8 <= args.endurance_seconds <= 7200):
        parser.error("Invalid repeats, warm-up (1..60) or duration (3..7200, endurance 8..7200)")
    if not 0 <= args.cooldown <= 3600:
        parser.error("--cooldown is a number of seconds from 0 to 3600")
    if not 0 <= args.frame_cap <= 1000:
        parser.error("--frame-cap is a whole number of frames per second from 0 to 1000")
    if not re.fullmatch("[a-zA-Z0-9_-]+", args.label):
        parser.error("Use letters, digits, underscores and hyphens for the label")
    # The password belongs in the environment, where no process list shows it.
    args.password = os.environ.get("RV_ANDROID_KEYSTORE_PASSWORD", "android")
    return args


def find_adb(args):
    if args.adb:
        return args.adb.resolve()
    for home in (os.environ.get("ANDROID_HOME"), os.environ.get("ANDROID_SDK_ROOT"),
                 Path.home() / "Library" / "Android" / "sdk", Path.home() / "Android" / "Sdk"):
        if home and (Path(home) / "platform-tools" / "adb").is_file():
            return Path(home) / "platform-tools" / "adb"
    found = shutil.which("adb")
    if not found:
        raise ValueError("adb not found: install the SDK platform-tools or pass --adb")
    return Path(found)


def pairs(text):
    """`key=value` lines as a dictionary; anything else in the text is left out."""
    return {head: tail for head, _, tail in (line.partition("=") for line in text.splitlines()) if tail}


class Device:
    """The device of a batch: one connection per command, none held between them."""

    def __init__(self, adb, serial):
        self.adb = str(adb)
        self.serial = serial

    def call(self, *arguments, timeout=60):
        command = [self.adb] + (["-s", self.serial] if self.serial else []) + list(arguments)
        try:
            done = subprocess.run(command, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                                  stderr=subprocess.PIPE, timeout=timeout)
        except (OSError, subprocess.TimeoutExpired) as exc:
            raise DeviceLost(f"adb {arguments[0]} failed: {exc}") from exc
        error = done.stderr.decode(errors="replace")
        if done.returncode and re.search(r"\b(?:device .*?(?:offline|unauthorized|not found)|"
                                         r"no devices/emulators found|more than one device/emulator|"
                                         r"connection closed|error: closed)\b", error, re.I):
            raise DeviceLost("The device is gone: " + error.strip())
        # What a failing command says of itself is its stderr.
        output = done.stdout.decode(errors="replace") + (error if done.returncode else "")
        return done.returncode, output

    def shell(self, script, timeout=60):
        """The output of a shell script on the device."""
        return self.call("shell", script, timeout=timeout)[1].strip()

    def checked_shell(self, script, timeout=60):
        """A shell operation whose failure invalidates the trial."""
        code, output = self.call("shell", script, timeout=timeout)
        if code:
            raise ValueError(f"Device shell failed (exit {code}): {output.strip()[:300]}")
        return output.strip()

    def readings(self):
        """What a trial changes: the clock, the battery, the frequencies, the temperatures."""
        return pairs(self.shell(r"""
echo "time=$(date +%H:%M:%S)"
echo "low_power=$(settings get global low_power)"
echo "battery_saver=$(dumpsys power | sed -n 's/^ *Battery Saver is currently: *//p' | head -n 1)"
echo "battery=$(dumpsys battery | grep -E '^  (level|temperature)' | tr -s ' \n' ' ')"
for p in /sys/devices/system/cpu/cpufreq/policy*; do echo "$(basename $p)_khz=$(cat $p/scaling_cur_freq)"; done
echo "thermal=$(dumpsys thermalservice 2>/dev/null | grep -o 'mValue=[0-9.-]*, mType=[0-9]*, mName=[A-Za-z_]*' | sort -u | sed -E 's/mValue=([0-9.-]*), mType=[0-9]*, mName=([A-Za-z_]*)/\2=\1/' | tr '\n' ' ')"
"""))

    def facts(self):
        """What a device is; read once."""
        return pairs(self.shell(r"""
echo "model=$(getprop ro.product.model)"
echo "soc=$(getprop ro.soc.model) $(getprop ro.board.platform)"
echo "android=$(getprop ro.build.version.release) sdk=$(getprop ro.build.version.sdk)"
echo "abis=$(getprop ro.product.cpu.abilist) cpus=$(cat /sys/devices/system/cpu/present)"
echo "memory_kb=$(grep MemTotal /proc/meminfo | tr -s ' ' | cut -d' ' -f2)"
for p in /sys/devices/system/cpu/cpufreq/policy*; do echo "$(basename $p)=$(cat $p/related_cpus | sed 's/ /,/g')@$(cat $p/cpuinfo_max_freq)kHz"; done
echo "display=$(wm size | tr -d '\n') $(wm density | tr -d '\n')"
echo "refresh_hz=$(dumpsys display | grep -o 'renderFrameRate [0-9.]*' | sed -n '1p' | cut -d' ' -f2)"
echo "vulkan=$(getprop ro.hardware.vulkan) features=$(pm list features 2>/dev/null | grep -c vulkan.level)"
"""))

    def awake(self):
        # Consume complete dumpsys output. grep -m1 can make the producer log
        # Broken pipe into the shell output on Samsung's Android.
        state = self.shell("dumpsys power | grep -o 'mWakefulness=[A-Za-z]*'; "
                           "dumpsys window | grep -Eo '(isKeyguardShowing|mKeyguardShowing)=[a-z]*'")
        return "mWakefulness=Awake" in state and not re.search(r"(?:is|m)KeyguardShowing=true", state)


def godot_version(args):
    try:
        done = subprocess.run([args.godot, "--version"], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                              stderr=subprocess.DEVNULL, timeout=60)
    except (OSError, subprocess.TimeoutExpired) as exc:
        raise ValueError(f"{args.godot} does not run: {exc}") from exc
    if done.returncode:
        raise ValueError(f"{args.godot} does not run")
    return done.stdout.decode(errors="replace").strip()


def export_template(args, version):
    """Resolve the editor's Android template or a deliberate override."""
    override = args.template is not None
    if override:
        template = args.template
        if not template.is_absolute():
            raise ValueError("--template must be an absolute path")
    else:
        # A patch release includes a numeric third component, before its status.
        recognized = re.match(r"^\d+\.\d+(?:\.\d+)?\.[^.]+", version)
        if not recognized:
            raise ValueError(f"Unrecognized Godot version: {version}")
        if sys.platform == "darwin":
            data = Path.home() / "Library" / "Application Support" / "Godot"
        else:
            data = Path(os.environ.get("XDG_DATA_HOME") or Path.home() / ".local" / "share") / "godot"
        template = data / "export_templates" / recognized[0] / "android_release.apk"
    if not template.is_file():
        raise ValueError(f"No export template at {template}: install the templates of {version} from Godot's editor "
                         "or pass --template")
    metadata = {"path": str(template), "override": override,
                "sha256": hashlib.sha256(template.read_bytes()).hexdigest()}
    if override:
        metadata["script_export_mode"] = 0
    return metadata


def check_host(args, device):
    """Everything a batch needs before the first export; what the device is."""
    version = godot_version(args)
    template = export_template(args, version)
    if not args.keystore.is_file():
        raise ValueError(f"No keystore at {args.keystore}")
    if not device.awake():
        raise ValueError("The device is asleep or locked: unlock it and leave its screen on")
    # Another app in front would share the device with the trial.
    front = device.shell("dumpsys window | grep -o 'mCurrentFocus=.*' | sed -n '1p'")
    if not re.search(r"\b[\w.]*launcher[\w.]*/", front, re.I):
        raise ValueError(f"Another app is in front of the device ({front.strip()[:80]}): go to its home screen")
    facts = device.facts()
    if "arm64-v8a" not in facts.get("abis", ""):
        raise ValueError(f"{facts.get('model', 'The device')} has no arm64-v8a")
    return {"godot": version, "device": facts, "template": template, "package": args.package}


def materialize(args, work):
    """A copy of the demo with the arm64 library and the signing of the batch in it."""
    demo = work / "Rivenfjord"
    library = args.library
    if library is None:
        run_to_end(["bash", str(ROOT / "scripts" / "android-build.sh"), "--strip"], cwd=ROOT,
                   env=dict(os.environ, ANDROID_API="24"))
        library = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / TARGET / "release" / LIBRARY
    if not library.is_file():
        raise ValueError(f"No arm64 library at {library}")
    shutil.copytree(args.demo.resolve(), demo, ignore=shutil.ignore_patterns(".godot", "*.uid", "*.import"))
    # The editor loads the extension of its own platform to export the project; a checkout
    # that has not built it gets it built.
    if not (demo / "bin" / HOST_LIBRARY).is_file():
        run_to_end(["cargo", "build", "--locked", "--release", "-p", "voxel-gdext"], cwd=ROOT)
        built = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / "release" / HOST_LIBRARY
        (demo / "bin").mkdir(exist_ok=True)
        shutil.copyfile(built, demo / "bin" / HOST_LIBRARY)
    target = demo / "bin" / "android" / "arm64-v8a" / LIBRARY
    target.parent.mkdir(parents=True)
    shutil.copyfile(library.resolve(), target)
    preset = demo / "export_presets.cfg"
    if not preset.is_file() or not (demo / "start.sh").is_file():
        raise ValueError(f"{args.demo} is not the demo: no export_presets.cfg or no start.sh")
    text = setting(preset.read_text(encoding="utf-8"), "export_path", str(work / "rivenfjord.apk"),
                   section="preset.0")
    text = setting(text, "package/unique_name", benchmark_package(args.package))
    text = setting(text, "custom_template/release", str(args.template) if args.template is not None else "")
    if args.template is not None:
        # Source scripts avoid the tokenized bytecode format of another editor build.
        text = setting(text, "script_export_mode", 0, section="preset.0")
    for key, value in (("keystore/release", str(args.keystore)), ("keystore/release_user", args.keystore_alias),
                       ("keystore/release_password", args.password)):
        text = setting(text, key, value)
    preset.write_text(text, encoding="utf-8")
    digest = hashlib.sha256()
    for path in sorted(demo.rglob("*")):
        if path.is_file() and path.suffix in {".ttf", ".gd", ".godot", ".tscn", ".gdshader", ".gdextension"}:
            digest.update(path.relative_to(demo).as_posix().encode() + b"\0")
            digest.update(hashlib.sha256(path.read_bytes()).digest())
    return demo, {"demo_sha256": digest.hexdigest(), "library_sha256": hashlib.sha256(target.read_bytes()).hexdigest(),
                  "package": package_of(text)}


def export(args, demo, log_path, extra, *, engine_args=()):
    """The release APK of the preset, with the arguments `extra` baked in after `--`."""
    preset = demo / "export_presets.cfg"
    arguments = " ".join([*engine_args, "--", *extra])
    preset.write_text(setting(preset.read_text(encoding="utf-8"), "command_line/extra_args", arguments),
                      encoding="utf-8")
    command = [args.godot, "--headless", "--path", str(demo), "--export-release", PRESET,
               str(demo.parent / "rivenfjord.apk")]
    with log_path.open("x", encoding="utf-8") as log:
        done = subprocess.run(command, stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT, timeout=900)
    check_cancelled()
    # The demo sets no icon; the editor says so of every export.
    trouble = [line.strip() for line in log_path.read_text(encoding="utf-8", errors="replace").splitlines()
               if "ERROR" in line and "No project icon" not in line]
    if done.returncode or trouble:
        raise ValueError(f"Godot could not export (exit {done.returncode}): " + " | ".join(trouble[:3]))


def trial(device, package, seconds, sample_at):
    """The app on an empty save from its start to the end of its workload.

    Returns the log of the engine, the readings before and after, one reading of the
    app's memory taken `sample_at` seconds after COAST BEGIN (None where there was
    none), and whether the end of the workload was seen in the log.
    """
    benchmark_package(package)
    cleared = device.checked_shell(f"am force-stop {package} && pm clear {package}")
    if cleared != "Success":
        raise ValueError(f"Could not clear the benchmark package {package}: {cleared}")
    before = device.readings()
    directory = device.checked_shell(f"mktemp -d {DEVICE_LOG_PREFIX}XXXXXX")
    if not re.fullmatch(re.escape(DEVICE_LOG_PREFIX) + r"[A-Za-z0-9]+", directory):
        raise ValueError("The device did not create a benchmark log directory")
    log_path = f"{directory}/engine.log"
    capture_error = f"{directory}/capture.err"
    capture_pid = f"{directory}/capture.pid"
    memory = None
    begin = None
    try:
        # Use the device's clock so clock skew against the host does not omit
        # early startup messages. Older date implementations need only seconds.
        since = device.checked_shell("date '+%m-%d %H:%M:%S.%N'")
        if not re.fullmatch(r"\d{2}-\d{2} \d{2}:\d{2}:\d{2}\.\d+", since):
            since = device.checked_shell("date '+%m-%d %H:%M:%S.000'")
        if not re.fullmatch(r"\d{2}-\d{2} \d{2}:\d{2}:\d{2}\.\d{3,9}", since):
            raise ValueError("The device did not supply a logcat timestamp")
        # Use milliseconds, supported by logcat even on older devices.
        since = since[:18]
        launch = device.checked_shell(f"am start -W -n {package}/{LAUNCHER}", timeout=90)
        if not re.search(r"^Status:\s*ok\s*$", launch, re.M) or re.search(r"Error:|Exception", launch):
            raise ValueError(f"Could not launch the benchmark package: {launch[:300]}")
        pid = device.checked_shell(f"pidof -s {package}")
        if not re.fullmatch(r"[1-9]\d*", pid):
            raise ValueError("The benchmark app exited before log capture")
        # Read only this process's Godot messages, including its initial
        # messages since launch. A detached capture keeps the device's own log.
        device.checked_shell(f"nohup logcat -T {shlex.quote(since)} --pid={pid} -v raw -s {LOG_TAG}:V "
                             f"> {log_path} 2> {capture_error} < /dev/null & echo $! > {capture_pid}")
        started = time.monotonic()
        while time.monotonic() - started < seconds:
            check_cancelled()
            status = device.checked_shell(
                f"if grep -q -E '{MARKER}' {log_path}; then echo ended; "
                f"elif ! kill -0 $(cat {capture_pid}) 2>/dev/null; "
                f"then cat {capture_error} >&2; exit 1; "
                f"elif grep -q '^COAST BEGIN ' {log_path}; then echo begun; fi")
            if status == "ended":
                break
            if device.shell(f"pidof -s {package}") != pid:
                break
            if begin is None and status == "begun":
                begin = time.monotonic()
            if memory is None and begin is not None and time.monotonic() - begin >= sample_at:
                counters = device.shell(
                    f"dumpsys meminfo {pid} | grep -E 'TOTAL|Native Heap|Graphics|EGL mtrack|GL mtrack'")
                if "TOTAL" in counters:
                    memory = counters
            time.sleep(1)
        time.sleep(3)  # The last lines and the shutdown.
        log = device.checked_shell(f"cat {log_path}", timeout=120)
        found = bool(re.search(MARKER, log, re.M))
    finally:
        device.shell(f"if test -f {capture_pid}; then kill $(cat {capture_pid}) 2>/dev/null; fi; "
                     f"am force-stop {package}; rm -f {log_path} {capture_error} {capture_pid}; rmdir {directory}")
    return log, before, device.readings(), memory, found, launch


def run_case(args, device, demo, metadata, scenario, repeat):
    check_cancelled()
    slug = f"{args.label}-{scenario}-{args.mode}-{repeat}"
    print(f"Running {slug}", flush=True)
    if any((args.output / f"{slug}{suffix}").exists()
           for suffix in (".json", ".failed.json", ".log", ".export.log")):
        raise FileExistsError(f"Refusing to overwrite {slug}")
    extra = user_args(args, scenario)
    apk = Path(demo).parent / "rivenfjord.apk"
    seconds = duration(args, scenario) + args.warmup + 120
    # COAST BEGIN is emitted as the warm-up begins, regardless of load time.
    sample_at = args.warmup + duration(args, scenario) * .5
    package = benchmark_package(metadata["package"])
    export(args, demo, args.output / f"{slug}.export.log", extra)
    code, output = device.call("install", "-r", "-t", str(apk), timeout=300)
    if code or "Success" not in output:
        raise ValueError(f"The device did not install the APK: {output.strip()}")
    started = dt.datetime.now(dt.timezone.utc)
    log, before, after, memory, found, launch = trial(device, package, seconds, sample_at)
    (args.output / f"{slug}.log").write_text(log, encoding="utf-8")
    run = dict(metadata, label=args.label, repeat=repeat, scenario=scenario, started_utc=started.isoformat(),
               platform=metadata["device"].get("model", "Android"), args=extra, before=before, after=after,
               memory=memory, launch=launch, workload_ended=found)
    data, payload = read_report(args, log, scenario, slug, run)
    # Publish only a fully written report, and never replace a concurrent result.
    with tempfile.NamedTemporaryFile(dir=args.output, mode="w", encoding="utf-8", delete=False) as output_:
        output_.write(payload)
        output_.flush()
    os.link(output_.name, args.output / f"{slug}.json")
    os.unlink(output_.name)
    print(f"  {data['average_fps']:.1f} FPS, p99 {data['frame_ms_p50_p95_p99_p999_max'][2]:.2f} ms", flush=True)


def read_report(args, log, scenario, slug, run):
    report = pieces(log)
    if report is None:
        raise ValueError(f"No report in the log of {slug}" + ("" if run["workload_ended"] else ", which ended before the workload did"))
    try:
        data = json.loads(report)
        validate(args, data, log, scenario)
        data["run"] = run
        payload = json.dumps(data, ensure_ascii=False, indent=2, allow_nan=False)
    except (ValueError, KeyError, TypeError, OverflowError) as exc:
        (args.output / f"{slug}.failed.json").write_text(report, encoding="utf-8")
        if isinstance(exc, OverflowError):
            raise ValueError("Out-of-range report number") from exc
        raise
    return data, payload


def main():
    args = options()
    try:
        device = Device(find_adb(args), args.serial)
        host = check_host(args, device)
        if args.check_host:
            print(json.dumps(host, indent=2))
            print("No application launched.")
            return 0
    except (OSError, ValueError, DeviceLost, subprocess.SubprocessError) as exc:
        print(f"STOP {exc}", file=sys.stderr)
        return 1
    args.output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="coast-android-") as directory:
        try:
            demo, metadata = materialize(args, Path(directory))
            metadata["device"] = host["device"]
            metadata["godot"] = host["godot"]
            metadata["template"] = host["template"]
            with (args.output / f"{args.label}-import.log").open("x", encoding="utf-8") as log:
                subprocess.run([args.godot, "--headless", "--path", str(demo), "--import"], stdin=subprocess.DEVNULL,
                               stdout=log, stderr=subprocess.STDOUT, timeout=1800, check=True)
        except (OSError, ValueError, subprocess.SubprocessError) as exc:
            print(f"FAIL build: {exc}. See {args.output}", file=sys.stderr)
            return 1
        # The screen stays on, and unlocked, from the first trial to the last.
        try:
            stay = device.checked_shell("settings get global stay_on_while_plugged_in")
            if stay != "null" and not re.fullmatch(r"\d+", stay):
                raise ValueError("Could not read the previous device stay-awake setting")
            try:
                device.checked_shell("svc power stayon true")
                failures = run_batch(args, device, demo, metadata)
            finally:
                device.checked_shell("settings delete global stay_on_while_plugged_in" if stay == "null"
                                     else f"settings put global stay_on_while_plugged_in {stay}")
        except (DeviceLost, ValueError) as exc:
            print(f"STOP {exc}. See {args.output}", file=sys.stderr)
            return 1
    check_cancelled()
    return failures


def run_batch(args, device, demo, metadata):
    """Every trial of the batch. The cool-down between two trials never comes before the first."""
    failures = 0
    first = True
    for repeat in range(1, args.repeats + 1):
        for scenario in args.scenarios:
            if not first and args.cooldown:
                print(f"Cooling {args.cooldown:g} s", flush=True)
                time.sleep(args.cooldown)
            first = False
            try:
                run_case(args, device, demo, metadata, scenario, repeat)
            except DeviceLost as exc:
                print(f"STOP {exc}. See {args.output}", file=sys.stderr)
                return 1
            except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as exc:
                reason = "Trial timed out" if isinstance(exc, subprocess.TimeoutExpired) else str(exc)
                print(f"FAIL {scenario} trial {repeat}: {reason}. See {args.output}", file=sys.stderr)
                failures += 1
                if not args.keep_going or not isinstance(exc, (ValueError, KeyError, TypeError)):
                    return 1
    check_cancelled()
    return int(bool(failures))


if __name__ == "__main__":
    install_handlers()
    sys.exit(main())
