#!/usr/bin/env python3
"""Run the Shattered Coast workload matrix against a release checkout or package."""
import argparse
from contextlib import nullcontext
import datetime as dt
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import time
import uuid
import zipfile

from coast_trace import TrialTrace
from coast_workers import worker_columns
from coast_process import (BatchStopped, boot_warning, check_cancelled, check_host, extract,
                           install_handlers, process_options, run_process, run_to_end)


ROOT = Path(__file__).resolve().parents[1]
SCENARIOS = ("explore", "stream", "voxelize", "edit", "collapse", "debris", "save", "endurance")
LIBRARY = "libvoxel_gdext.dylib" if sys.platform == "darwin" else "libvoxel_gdext.so"


def options():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--demo", type=Path, default=ROOT / "demo",
                        help="Checkout demo directory, extracted Rivenfjord folder or native demo ZIP")
    parser.add_argument("--library", type=Path, help="Override the packaged binary and skip Cargo")
    parser.add_argument("--godot", default=os.environ.get("GODOT", "godot"))
    parser.add_argument("--runner", type=Path, help="Bash display wrapper accepting WIDTH HEIGHT DEMO [Godot args]")
    parser.add_argument("--display-driver", choices=("x11", "wayland"))
    parser.add_argument("--audio-driver", help="For example Dummy for an isolated desktop")
    parser.add_argument("--adapter-contains", help="Require a substring of the renderer's GPU name")
    parser.add_argument("--gpu-card", help="Linux DRM node name when more than one device exposes gpu_busy_percent")
    parser.add_argument("--watch-amdgpu", action="store_true", help="Stop on new AMDGPU faults and retain per-trial diagnostics")
    process_options(parser)
    parser.add_argument("--check-host", action="store_true", help="Check process and optional AMDGPU monitor access, then exit without launching Godot")
    parser.add_argument("--output", type=Path)
    parser.add_argument("--label", default="candidate")
    parser.add_argument("--scenarios", default=",".join(SCENARIOS),
                        help="Comma-separated workload names, optionally including legacy for --stress")
    parser.add_argument("--resolutions", default="1920x1080,2560x1440,3840x2160")
    parser.add_argument("--repeats", type=int, default=2)
    parser.add_argument("--mode", choices=("smooth", "blocky"), default="smooth")
    parser.add_argument("--seconds", type=float, default=30)
    parser.add_argument("--warmup", type=float, default=2)
    parser.add_argument("--warm-templates", action="store_true", help="Prepare district templates during initial loading")
    parser.add_argument("--endurance-seconds", type=float, default=600)
    parser.add_argument("--legacy-seconds", type=float, default=60)
    parser.add_argument("--keep-going", action="store_true", help="Continue after ordinary validation failures")
    parser.add_argument("--frame-cap", type=int, default=0,
                        help="Cap the game at this many frames per second, as a display of that rate does; "
                             "0 leaves it uncapped. The frame rate is then the cap: read the latencies.")
    parser.add_argument("--env", action="append", default=[], metavar="NAME=VALUE",
                        help="Environment variable of every trial's process, NAME=VALUE; repeatable. "
                             "Each report names them under run.env. The runner keeps XDG_DATA_HOME and GODOT.")
    args = parser.parse_args()
    if args.output is None and not args.check_host:
        parser.error("--output is required for a measurement")
    if args.check_host and args.allow_shared_godot:
        parser.error("--check-host requires competing process checks")
    args.scenarios = args.scenarios.split(",")
    args.resolutions = args.resolutions.split(",")
    if len(set(args.scenarios)) != len(args.scenarios) or set(args.scenarios) - {*SCENARIOS, "legacy", "debris5"}:
        parser.error(f"Choose unique scenarios from {SCENARIOS + ('legacy', 'debris5')}")
    if len(set(args.resolutions)) != len(args.resolutions) or not all(
            re.fullmatch(r"[1-9]\d{2,4}x[1-9]\d{2,4}", size) for size in args.resolutions):
        parser.error("Use unique WIDTHxHEIGHT resolutions")
    if not (args.repeats > 0 and 1 <= args.warmup <= 60 and 3 <= args.seconds <= 7200
            and 8 <= args.endurance_seconds <= 7200 and 45 <= args.legacy_seconds <= 600):
        parser.error("Invalid repeats, warm-up (1..60) or duration (3..7200, endurance 8..7200, legacy 45..600)")
    if args.gpu_card and not re.fullmatch(r"card\d+", args.gpu_card):
        parser.error("--gpu-card requires a DRM node such as card1")
    if not 0 <= args.frame_cap <= 1000:
        parser.error("--frame-cap is a whole number of frames per second from 0 to 1000")
    if args.frame_cap and "legacy" in args.scenarios:
        parser.error("The legacy route takes no --frame-cap: measure it in a batch of its own")
    if args.warm_templates and "legacy" in args.scenarios:
        parser.error("The legacy route has no template warmup report")
    if not re.fullmatch("[a-zA-Z0-9_-]+", args.label):
        parser.error("Use letters, digits, underscores and hyphens for the label")
    try:
        args.env = environment(args.env)
    except ValueError as exc:
        parser.error(str(exc))
    args.watch_since = int(time.time()) if args.watch_amdgpu else None
    # Let the plotter refuse a batch cancelled before all planned trials finished.
    args.batch_id = uuid.uuid4().hex
    args.planned_trials = args.repeats * len(args.resolutions) * len(args.scenarios)
    return args


def materialize(args, work):
    demo = work / "Rivenfjord"
    src = args.demo.resolve()
    library = args.library
    if src.is_file():
        with zipfile.ZipFile(src) as archive:
            extract(archive, work)
    else:
        if not library and (src.parent / "voxel-gdext" / "Cargo.toml").is_file():
            run_to_end(["cargo", "build", "--locked", "--release", "-p", "voxel-gdext"], cwd=src.parent)
            library = src.parent / os.environ.get("CARGO_TARGET_DIR", "target") / "release" / LIBRARY
        shutil.copytree(src, demo, ignore=shutil.ignore_patterns(".godot", "*.uid", "*.import"))
    target = demo / "bin" / LIBRARY
    if library:
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(library, target)
    if not (demo / "start.sh").is_file() or not target.is_file():
        raise ValueError(f"{src} is missing the demo launcher or GDExtension")
    digest = hashlib.sha256()
    for path in sorted(demo.rglob("*")):
        if path.is_file() and path.suffix in {".ttf", ".gd", ".godot", ".tscn", ".gdshader", ".gdextension", ".sh"}:
            digest.update(path.relative_to(demo).as_posix().encode() + b"\0")
            digest.update(hashlib.sha256(path.read_bytes()).digest())
    return demo, {"demo_sha256": digest.hexdigest(), "library_sha256": hashlib.sha256(target.read_bytes()).hexdigest()}


def environment(items):
    """The variables `--env` names, in the order given. They reach the process of every trial."""
    variables = {}
    for item in items:
        name, sep, value = item.partition("=")
        if not sep or not re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*", name):
            raise ValueError(f"--env takes NAME=VALUE, not {item!r}")
        if name in ("XDG_DATA_HOME", "GODOT") or (sys.platform == "darwin" and name == "HOME"):
            raise ValueError(f"--env cannot set {name}: the runner sets it for every trial")
        if name in variables:
            raise ValueError(f"--env names {name} twice")
        variables[name] = value
    return variables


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
    if getattr(args, "warm_templates", False):
        cmd += ["--warm-templates"]
    if args.gpu_card:
        cmd += [f"--gpu-card={args.gpu_card}"]
    # A cap belongs to the workload: it follows the engine's own arguments.
    if args.frame_cap:
        cmd += [f"--fps-cap={args.frame_cap}"]
    return cmd


def validate(args, data, log, scenario, size, code):
    if not isinstance(data, dict):
        raise ValueError("Expected a JSON report object")
    if bool(data.get("template_warmup")) != getattr(args, "warm_templates", False):
        raise ValueError("Unexpected template warmup mode")
    if data.get("software_renderer"):
        raise ValueError("A software viewport cannot establish GPU performance")
    worker_columns(data)
    legacy = scenario == "legacy"
    marker = "PASS rendering measured" if legacy else f"COAST PASS {scenario} "
    if code != 0 or marker not in log or re.search(r"ERROR:|panicked at|leaked at exit|COAST FAIL|SCRIPT ERROR", log):
        raise ValueError(f"Godot failed (exit {code}) or logged errors")
    if not legacy and (data.get("success") is not True or data.get("scenario") != scenario
                       or data.get("mode") != args.mode or data.get("vsync_mode") != 0
                       or data.get("max_fps") != args.frame_cap):
        raise ValueError("Unexpected scenario, run status, mesh mode or frame limiter")
    if legacy and not data.get("saved"):
        raise ValueError("No save recorded by the legacy route")
    if args.adapter_contains and (not isinstance(data["adapter"], str)
                                  or args.adapter_contains.casefold() not in data["adapter"].casefold()):
        raise ValueError(f"Wrong GPU: {data['adapter']}")
    if re.findall(r"\d+", data["viewport"]) != size.split("x"):
        raise ValueError(f"Wrong render resolution: {data['viewport']}")
    frames = data["frames"]
    times = data["frame_ms_p50_p95_p99_p999_max"]
    if (not isinstance(times, list) or len(times) != 5
            or any(type(v) not in (int, float) or not math.isfinite(v) or v < 0 for v in times)
            or times != sorted(times)):
        raise ValueError("Invalid frame time percentiles")
    if (frames < 2 or data["drawn"] < frames - 1 or data["gpu_samples"] < frames * .9
            or type(data.get("average_fps")) not in (float, int) or data["average_fps"] <= 0
            or not math.isfinite(data["average_fps"]) or data["wall_seconds"] + .05 < duration(args, scenario)):
        raise ValueError("Insufficient drawn frames, GPU timings or measurement duration")
    if args.frame_cap and not args.frame_cap * .9 <= data["average_fps"] <= args.frame_cap * 1.02 + 1:
        raise ValueError("The game did not keep the requested frame cap")


def run_case(args, demo, metadata, scenario, size, repeat):
    check_cancelled()
    slug = f"{args.label}-{scenario}-{'route' if scenario == 'legacy' else args.mode}-{size}-{repeat}"
    print(f"Running {slug}", flush=True)
    target = args.output / f"{slug}.json"
    log_path = args.output / f"{slug}.log"
    suffixes = (".json", ".log", ".failed.json", ".trace.jsonl", ".host.csv")
    if any((args.output / f"{slug}{suffix}").exists() for suffix in suffixes):
        raise FileExistsError(f"Refusing to overwrite {slug}")
    cmd = command(args, scenario, size, demo)
    started = dt.datetime.now(dt.timezone.utc)
    with tempfile.TemporaryDirectory(prefix="coast-user-") as home:
        env = dict(os.environ, XDG_DATA_HOME=home, GODOT=args.godot, **args.env)
        if sys.platform == "darwin":
            # Godot uses ~/Library/Application Support on macOS, ignoring XDG.
            env["HOME"] = home
        timeout = duration(args, scenario) + args.warmup + 120
        trace = None
        if args.watch_amdgpu:
            attempt = dict(**metadata, scenario=scenario, mode="route" if scenario == "legacy" else args.mode,
                           resolution=size, repeat=repeat, requested_seconds=duration(args, scenario),
                           warmup_seconds=1 if scenario == "legacy" else args.warmup,
                           godot_process_check=not args.allow_shared_godot,
                           extra_process_checks=len(args.exclude_process), requested_card=args.gpu_card,
                           env=args.env)
            trace = TrialTrace(args.output / slug, args.gpu_card, attempt, args.watch_since)
        try:
            with trace or nullcontext():
                code, log = run_process(cmd, env, log_path, timeout, args.watch_since,
                                        exclusive=not args.allow_shared_godot, extra=args.exclude_process, rendered=True,
                                        on_launch=trace.launch if trace else None)
                run = dict(metadata, label=args.label, repeat=repeat, scenario=scenario,
                           watch_amdgpu=args.watch_amdgpu, godot_process_check=not args.allow_shared_godot,
                           extra_process_checks=len(args.exclude_process), env=args.env,
                           started_utc=started.isoformat(),
                           platform=platform.platform(), args=cmd[cmd.index("--resolution"):],
                           planned_trials=args.planned_trials, batch_id=args.batch_id)
                data, payload = read_report(args, log, scenario, size, code, started, slug, run)
                check_cancelled()
            # Publish only a fully written report, and never replace a concurrent result.
            with tempfile.NamedTemporaryFile(dir=args.output, mode="w", encoding="utf-8") as output:
                output.write(payload)
                output.flush()
                check_cancelled()
                os.link(output.name, target)
        except (BatchStopped, subprocess.TimeoutExpired, SystemExit, KeyboardInterrupt) as exc:
            reason = str(exc) if isinstance(exc, BatchStopped) else (
                "Trial timed out" if isinstance(exc, subprocess.TimeoutExpired) else "Trial cancelled")
            try:
                with log_path.open("a", encoding="utf-8") as output:
                    print(f"\nCOAST STOP {reason}", file=output)
            except OSError:
                pass  # Preserve the stop condition even if the log is unavailable.
            raise
        print(f"  {data['average_fps']:.1f} FPS, p99 {data['frame_ms_p50_p95_p99_p999_max'][2]:.2f} ms",
              flush=True)


def read_report(args, log, scenario, size, code, started, slug, run):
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
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
        validate(args, data, log, scenario, size, code)
        data["run"] = run
        payload = json.dumps(data, ensure_ascii=False, indent=2, allow_nan=False)
    except (ValueError, KeyError, TypeError, OverflowError) as exc:
        with path.open("rb") as src, (args.output / f"{slug}.failed.json").open("xb") as dest:
            shutil.copyfileobj(src, dest)
        if isinstance(exc, OverflowError):
            raise ValueError("Out-of-range report number") from exc
        raise
    return data, payload


def main():
    args = options()
    if args.check_host and args.watch_amdgpu:
        warning = boot_warning()
        if warning:
            print(f"WARNING {warning}", file=sys.stderr)
    try:
        check_host(args.watch_since, not args.allow_shared_godot, args.exclude_process)
    except BatchStopped as exc:
        print(f"STOP {exc}", file=sys.stderr)
        return 1
    if args.check_host:
        print("No competing process detected at this check. No application launched.")
        return 0
    args.output.mkdir(parents=True, exist_ok=True)
    failures = 0
    with tempfile.TemporaryDirectory(prefix="coast-demo-") as directory:
        try:
            demo, metadata = materialize(args, Path(directory))
        except (OSError, ValueError, zipfile.BadZipFile, subprocess.SubprocessError) as exc:
            print(f"FAIL build: {exc}. See {args.output}", file=sys.stderr)
            return 1
        for repeat in range(1, args.repeats + 1):
            for size in args.resolutions:
                for scenario in args.scenarios:
                    try:
                        run_case(args, demo, metadata, scenario, size, repeat)
                    except (OSError, ValueError, KeyError, TypeError, BatchStopped, subprocess.TimeoutExpired) as exc:
                        reason = "Trial timed out" if isinstance(exc, subprocess.TimeoutExpired) else str(exc)
                        print(f"FAIL {scenario} {size} trial {repeat}: {reason}. See {args.output}", file=sys.stderr)
                        failures += 1
                        if not args.keep_going or not isinstance(exc, (ValueError, KeyError, TypeError)):
                            return 1
    check_cancelled()
    return int(bool(failures))


if __name__ == "__main__":
    install_handlers()
    sys.exit(main())
