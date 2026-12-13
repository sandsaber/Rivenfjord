#!/usr/bin/env python3
"""Run the Shattered Coast workload matrix against a release checkout or package."""
import argparse
import datetime as dt
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import zipfile


ROOT = Path(__file__).resolve().parents[1]
SCENARIOS = ("explore", "stream", "voxelize", "edit", "collapse", "debris", "save", "endurance")
LIBRARY = "libvoxel_gdext.so"
AMDGPU_FAULT = (r"amdgpu.*(?:ring .*timeout|GPU reset|(?:queue|job).*timed out|(?:VM|page) fault|"
                r"MES failed to respond to msg=RESET|failed to reset legacy queue)")
stop_signal = None


def request_stop(signum, _frame):
    # Never interrupt child creation or group cleanup, even on a second signal.
    global stop_signal
    stop_signal = signum


def check_cancelled():
    if stop_signal is not None:
        raise SystemExit(128 + stop_signal)


class BatchStopped(RuntimeError):
    """Do not start another process, even with --keep-going."""


class DeviceLost(BatchStopped):
    """Further trials may disrupt the host desktop."""


def check_device(log):
    if re.search(r"VK_ERROR_DEVICE_LOST|device (?:was )?lost|radv/amdgpu: .*context is lost", log, re.I):
        raise DeviceLost("GPU device lost, stopping all trials")
    if re.search(AMDGPU_FAULT, log, re.I) or "AMDGPU error since the start of this batch" in log:
        raise DeviceLost("AMDGPU fault reported, stopping all trials")


def check_journal(since):
    """Check only the current boot. Keep unrelated kernel messages out of trial logs."""
    try:
        result = subprocess.run(
            ["journalctl", "--dmesg", "--quiet", "--no-pager", "--output=cat",
             f"--since=@{since}", "--grep", "(?i)" + AMDGPU_FAULT],
            stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=5)
        if result.stdout:
            raise DeviceLost("AMDGPU fault in kernel journal, stopping all trials")
        # A grep with no matches returns 1, including on some hosts without journal access.
        if result.returncode == 1 and not result.stderr:
            access = subprocess.run(
                ["journalctl", "--dmesg", "--quiet", "--no-pager", "--output=cat", "-n", "1"],
                stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=5)
            if access.returncode == 0 and access.stdout:
                return
    except (OSError, subprocess.TimeoutExpired) as exc:
        raise BatchStopped("AMDGPU journal monitor unavailable") from exc
    raise BatchStopped("Cannot verify the kernel journal for AMDGPU faults")


def exited(pid):
    # Keep the group leader's PID reserved until the last signal to its group.
    return os.waitid(os.P_PID, pid, os.WEXITED | os.WNOHANG | os.WNOWAIT) is not None


def stop_group(process):
    """Reap the launcher only after stopping any renderer left by the wrapper."""
    try:
        os.killpg(process.pid, signal.SIGTERM)
        deadline = time.monotonic() + 2
        while not exited(process.pid) and time.monotonic() < deadline:
            time.sleep(.05)
        os.killpg(process.pid, signal.SIGKILL)
    except ProcessLookupError:
        pass
    except OSError as exc:
        process.kill()
        raise BatchStopped("Failed to stop the display process group") from exc
    finally:
        process.wait(timeout=5)


def run_process(cmd, env, log_path, timeout, watch_since):
    with log_path.open("x", encoding="utf-8") as output, log_path.open(encoding="utf-8", errors="replace") as log:
        check_cancelled()
        if watch_since is not None:
            check_journal(watch_since)
        check_cancelled()
        process = subprocess.Popen(cmd, env=env, stdout=output, stderr=subprocess.STDOUT, start_new_session=True)
        try:
            deadline = time.monotonic() + timeout
            next_check = time.monotonic() + 2
            tail = ""
            while not exited(process.pid):
                check_cancelled()
                now = time.monotonic()
                if now >= deadline:
                    raise subprocess.TimeoutExpired(cmd, timeout)
                if now >= next_check:
                    chunk = tail + log.read()
                    check_device(chunk)
                    tail = chunk[-256:]  # A driver message may span two reads.
                    if watch_since is not None:
                        check_journal(watch_since)
                    next_check = time.monotonic() + 2
                time.sleep(min(.1, deadline - now))
        finally:
            stop_group(process)
        check_cancelled()
        log.seek(0)
        text = log.read()
        check_device(text)
        if watch_since is not None:
            check_journal(watch_since)
        if process.returncode == 75:
            raise BatchStopped("Display runner requested a batch stop (exit 75)")
        if process.returncode < 0 or 128 < process.returncode < 128 + signal.NSIG:
            raise BatchStopped(f"Process interrupted (exit {process.returncode})")
        return process.returncode, text


def options():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--demo", type=Path, default=ROOT / "demo",
                        help="Checkout demo directory, extracted Rivenfjord folder or Linux demo ZIP")
    parser.add_argument("--library", type=Path, help="Override the packaged binary and skip Cargo")
    parser.add_argument("--godot", default=os.environ.get("GODOT", "godot"))
    parser.add_argument("--runner", type=Path, help="Bash display wrapper accepting WIDTH HEIGHT DEMO [Godot args]")
    parser.add_argument("--display-driver", choices=("x11", "wayland"))
    parser.add_argument("--audio-driver", help="For example Dummy for an isolated desktop")
    parser.add_argument("--adapter-contains", help="Require a substring of the renderer's GPU name")
    parser.add_argument("--gpu-card", help="Linux DRM node name when more than one device exposes gpu_busy_percent")
    parser.add_argument("--watch-amdgpu", action="store_true", help="Stop on new AMDGPU faults in the kernel journal")
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--label", default="candidate")
    parser.add_argument("--scenarios", default=",".join(SCENARIOS),
                        help="Comma-separated workload names, optionally including legacy for --stress")
    parser.add_argument("--resolutions", default="1920x1080,2560x1440,3840x2160")
    parser.add_argument("--repeats", type=int, default=2)
    parser.add_argument("--mode", choices=("smooth", "blocky"), default="smooth")
    parser.add_argument("--seconds", type=float, default=30)
    parser.add_argument("--warmup", type=float, default=2)
    parser.add_argument("--endurance-seconds", type=float, default=600)
    parser.add_argument("--legacy-seconds", type=float, default=60)
    parser.add_argument("--keep-going", action="store_true", help="Continue after ordinary validation failures")
    args = parser.parse_args()
    args.scenarios = args.scenarios.split(",")
    args.resolutions = args.resolutions.split(",")
    if len(set(args.scenarios)) != len(args.scenarios) or set(args.scenarios) - {*SCENARIOS, "legacy"}:
        parser.error(f"Choose unique scenarios from {SCENARIOS + ('legacy',)}")
    if len(set(args.resolutions)) != len(args.resolutions) or not all(
            re.fullmatch(r"[1-9]\d{2,4}x[1-9]\d{2,4}", size) for size in args.resolutions):
        parser.error("Use unique WIDTHxHEIGHT resolutions")
    if not (args.repeats > 0 and 1 <= args.warmup <= 60 and 3 <= args.seconds <= 7200
            and 8 <= args.endurance_seconds <= 7200 and 45 <= args.legacy_seconds <= 600):
        parser.error("Invalid repeats, warm-up (1..60) or duration (3..7200, endurance 8..7200, legacy 45..600)")
    if args.gpu_card and not re.fullmatch(r"card\d+", args.gpu_card):
        parser.error("--gpu-card requires a DRM node such as card1")
    if not re.fullmatch("[a-zA-Z0-9_-]+", args.label):
        parser.error("Use letters, digits, underscores and hyphens for the label")
    args.watch_since = int(time.time()) if args.watch_amdgpu else None
    return args


def materialize(args, work):
    demo = work / "Rivenfjord"
    src = args.demo.resolve()
    library = args.library
    if src.is_file():
        with zipfile.ZipFile(src) as archive:
            archive.extractall(work)
    else:
        if not library and (src.parent / "voxel-gdext" / "Cargo.toml").is_file():
            subprocess.run(["cargo", "build", "--locked", "--release", "-p", "voxel-gdext"],
                           cwd=src.parent, check=True)
            library = src.parent / os.environ.get("CARGO_TARGET_DIR", "target") / "release" / LIBRARY
        shutil.copytree(src, demo, ignore=shutil.ignore_patterns(".godot", "*.uid", "*.import"))
    target = demo / "bin" / LIBRARY
    if library:
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(library, target)
    if not (demo / "start.sh").is_file() or not target.is_file():
        raise ValueError(f"{src} is missing the Linux demo launcher or GDExtension")
    digest = hashlib.sha256()
    for path in sorted(demo.rglob("*")):
        if path.suffix in {".gd", ".godot", ".tscn", ".gdshader", ".gdextension", ".sh"}:
            digest.update(path.relative_to(demo).as_posix().encode() + b"\0")
            digest.update(hashlib.sha256(path.read_bytes()).digest())
    return demo, {"demo_sha256": digest.hexdigest(), "library_sha256": hashlib.sha256(target.read_bytes()).hexdigest()}


def duration(args, scenario):
    return {"legacy": args.legacy_seconds, "endurance": args.endurance_seconds}.get(scenario, args.seconds)


def command(args, scenario, size, demo):
    if args.runner:
        cmd = ["bash", str(args.runner.resolve()), *size.split("x"), str(demo)]
    else:
        cmd = ["bash", str(demo / "start.sh")]
    cmd += ["--resolution", size, "--disable-vsync", "--max-fps", "0"]
    if args.display_driver:
        cmd += ["--display-driver", args.display_driver]
    if args.audio_driver:
        cmd += ["--audio-driver", args.audio_driver]
    if scenario == "legacy":
        return cmd + ["--", "--stress", f"--seconds={args.legacy_seconds}"]
    cmd += ["--", "--coast-bench", f"--scenario={scenario}", f"--seconds={duration(args, scenario)}",
            f"--warmup={args.warmup}", f"--mode={args.mode}"]
    if args.gpu_card:
        cmd += [f"--gpu-card={args.gpu_card}"]
    return cmd


def validate(args, data, log, scenario, size, code):
    if data.get("software_renderer"):
        raise ValueError("A software viewport cannot establish GPU performance")
    legacy = scenario == "legacy"
    marker = "PASS rendering measured" if legacy else f"COAST PASS {scenario} "
    if code != 0 or marker not in log or re.search(r"ERROR:|panicked at|leaked at exit|COAST FAIL|SCRIPT ERROR", log):
        raise ValueError(f"Godot failed (exit {code}) or logged errors")
    if not legacy and (data.get("success") is not True or data.get("scenario") != scenario
                       or data.get("mode") != args.mode or data.get("vsync_mode") != 0 or data.get("max_fps") != 0):
        raise ValueError("Unexpected scenario, run status, mesh mode or frame limiter")
    if legacy and not data.get("saved"):
        raise ValueError("No save recorded by the legacy route")
    if args.adapter_contains and args.adapter_contains.casefold() not in data["adapter"].casefold():
        raise ValueError(f"Wrong GPU: {data['adapter']}")
    if re.findall(r"\d+", data["viewport"]) != size.split("x"):
        raise ValueError(f"Wrong render resolution: {data['viewport']}")
    frames = data["frames"]
    if (frames < 2 or data["drawn"] < frames - 1 or data["gpu_samples"] < frames * .9
            or not math.isfinite(data["average_fps"]) or data["wall_seconds"] + .05 < duration(args, scenario)):
        raise ValueError("Insufficient drawn frames, GPU timings or measurement duration")


def run_case(args, demo, metadata, scenario, size, repeat):
    slug = f"{args.label}-{scenario}-{'route' if scenario == 'legacy' else args.mode}-{size}-{repeat}"
    print(f"Running {slug}", flush=True)
    target = args.output / f"{slug}.json"
    log_path = args.output / f"{slug}.log"
    if any((args.output / f"{slug}{suffix}").exists() for suffix in (".json", ".log", ".failed.json")):
        raise FileExistsError(f"Refusing to overwrite {slug}")
    cmd = command(args, scenario, size, demo)
    started = dt.datetime.now(dt.timezone.utc)
    with tempfile.TemporaryDirectory(prefix="coast-user-") as home:
        env = dict(os.environ, XDG_DATA_HOME=home, GODOT=args.godot)
        timeout = duration(args, scenario) + args.warmup + 120
        try:
            code, log = run_process(cmd, env, log_path, timeout, args.watch_since)
        except (BatchStopped, subprocess.TimeoutExpired) as exc:
            reason = "Trial timed out" if isinstance(exc, subprocess.TimeoutExpired) else str(exc)
            with log_path.open("a", encoding="utf-8") as output:
                print(f"\nCOAST STOP {reason}", file=output)
            raise
        legacy = scenario == "legacy"
        prefix = "Report " if legacy else "COAST REPORT "
        reports = [line[len(prefix):].strip() for line in log.splitlines() if line.startswith(prefix)]
        expected = "stress.json" if legacy else f"coast-{scenario}.json"
        if "COAST SOFTWARE " in log:
            raise ValueError("A software viewport cannot establish GPU performance")
        if len(reports) != 1 or Path(reports[0]).name != expected:
            raise ValueError(f"Missing or ambiguous {expected} report")
        path = Path(reports[0])
        if path.stat().st_mtime + 1 < started.timestamp():
            raise ValueError("Stale report")
        data = json.loads(path.read_text(encoding="utf-8"))
        try:
            validate(args, data, log, scenario, size, code)
        except (ValueError, KeyError, TypeError):
            shutil.copyfile(path, args.output / f"{slug}.failed.json")
            raise
        data["run"] = dict(metadata, label=args.label, repeat=repeat, scenario=scenario, watch_amdgpu=args.watch_amdgpu,
                           started_utc=started.isoformat(), platform=platform.platform(), args=cmd[cmd.index("--resolution"):])
        with target.open("x", encoding="utf-8") as output:
            json.dump(data, output, ensure_ascii=False, indent=2, allow_nan=False)
        print(f"  {data['average_fps']:.1f} FPS, p99 {data['frame_ms_p50_p95_p99_p999_max'][2]:.2f} ms",
              flush=True)


def main():
    args = options()
    args.output.mkdir(parents=True, exist_ok=True)
    failures = 0
    with tempfile.TemporaryDirectory(prefix="coast-demo-") as directory:
        demo, metadata = materialize(args, Path(directory))
        for repeat in range(1, args.repeats + 1):
            for size in args.resolutions:
                for scenario in args.scenarios:
                    try:
                        run_case(args, demo, metadata, scenario, size, repeat)
                    except (OSError, ValueError, KeyError, TypeError, BatchStopped, subprocess.TimeoutExpired) as exc:
                        print(f"FAIL {scenario} {size} trial {repeat}: {exc}. See {args.output}", file=sys.stderr)
                        failures += 1
                        if not args.keep_going or not isinstance(exc, (ValueError, KeyError, TypeError)):
                            return 1
    return int(bool(failures))


if __name__ == "__main__":
    for sig in (signal.SIGTERM, signal.SIGHUP, signal.SIGINT):
        signal.signal(sig, request_stop)
    sys.exit(main())
