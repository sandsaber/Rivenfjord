"""Preserve monitored trial evidence independently of Godot and its temporary save."""
import csv
import datetime as dt
import json
from pathlib import Path
import re
import subprocess
import threading
import time

from coast_process import BatchStopped, DeviceLost, check_cancelled, check_journal


DRM = Path("/sys/class/drm")
PERIOD = 1.0
SENSORS = ("gpu_busy_pct", "vram_used_bytes", "gtt_used_bytes", "edge_millicelsius")


def utc():
    return dt.datetime.now(dt.timezone.utc).isoformat()


def device_paths(selected):
    """Do not guess which device was active when several AMD cards exist."""
    devices = []
    for path in DRM.glob("card*"):
        if not re.fullmatch(r"card[0-9]+", path.name) or (selected and selected != path.name):
            continue
        device = path / "device"
        if (device / "driver").resolve().name == "amdgpu":
            devices.append(device)
    if len(devices) != 1:
        return None, {}
    device = devices[0]
    paths = dict(gpu_busy_pct=device / "gpu_busy_percent", vram_used_bytes=device / "mem_info_vram_used",
                 gtt_used_bytes=device / "mem_info_gtt_used")
    for label in (device / "hwmon").glob("hwmon*/temp*_label"):
        try:
            name = label.read_text().strip()
        except (OSError, ValueError):
            continue
        if name == "edge":
            paths["edge_millicelsius"] = label.with_name(label.name.replace("_label", "_input"))
            break
    return device.parent.name, paths


def sample(paths):
    values = {}
    for key, path in paths.items():
        try:
            value = int(path.read_text().strip())
        except (OSError, ValueError):
            continue
        if key == "gpu_busy_pct" and not 0 <= value <= 100:
            continue
        if key.endswith("_bytes") and value < 0:
            continue
        values[key] = value
    return values


def outcome(exc):
    if exc is None:
        return "validated"
    if isinstance(exc, DeviceLost):
        return "device_lost"
    if isinstance(exc, subprocess.TimeoutExpired):
        return "timeout"
    if isinstance(exc, (SystemExit, KeyboardInterrupt)):
        return "cancelled"
    if isinstance(exc, BatchStopped):
        return "stopped"
    if isinstance(exc, (ValueError, KeyError, TypeError)):
        return "invalid_report"
    return "failed"


class TrialTrace:
    """The supervisor writes the lifecycle. Only the sampler touches the CSV."""

    def __init__(self, base, selected, metadata, watch_since=None):
        self.base = base
        self.selected = selected
        self.metadata = metadata
        self.watch_since = watch_since
        self.done = threading.Event()
        self.thread = None
        self.card = None
        self.sensor_status = "not_started"
        self.samples = 0

    def _record(self, **fields):
        print(json.dumps(dict(utc=utc(), **fields), allow_nan=False), file=self.events, flush=True)

    def __enter__(self):
        self.started = time.monotonic()
        self.events = self.base.with_suffix(".trace.jsonl").open("x", encoding="utf-8")
        try:
            self._record(event="attempt", **self.metadata)
        except BaseException:
            self.events.close()
            raise
        return self

    def launch(self):
        # Called inside the child cleanup scope. Never read sysfs in the guard.
        self.thread = threading.Thread(target=self._collect, daemon=True)
        try:
            self.thread.start()
        except RuntimeError as exc:
            self.thread = None
            raise BatchStopped("Cannot start the host sampler") from exc

    def _collect(self):
        try:
            self.card, paths = device_paths(self.selected)
        except (OSError, ValueError, RuntimeError):
            self.sensor_status = "unavailable"
            return
        if not paths:
            self.sensor_status = "no_unique_card"
            return
        try:
            with self.base.with_suffix(".host.csv").open("x", encoding="utf-8", newline="") as stream:
                writer = csv.DictWriter(stream, fieldnames=("utc", "elapsed_s", "card", *SENSORS))
                writer.writeheader()
                while not self.done.is_set():
                    values = sample(paths)
                    if self.done.is_set():
                        break
                    if values:
                        writer.writerow(dict(utc=utc(), elapsed_s=round(time.monotonic() - self.started, 6),
                                             card=self.card, **values))
                        stream.flush()
                        self.samples += 1
                    if self.done.wait(PERIOD):
                        break
            self.sensor_status = "recorded" if self.samples else "no_readings"
        except (OSError, ValueError, csv.Error):
            self.sensor_status = "write_failed"

    def __exit__(self, kind, exc, traceback):
        # run_process has already stopped and reaped its process group. A
        # blocked driver read must never hold up cancellation or the guard.
        ended = time.monotonic()
        if self.thread is not None:
            self.done.set()
            self.thread.join(timeout=0.5)
        stalled = self.thread is not None and self.thread.is_alive()
        stop = None
        if exc is None:
            try:
                check_cancelled()
            except SystemExit as cancelled:
                stop = exc = cancelled
        status = outcome(exc)
        if stalled or self.sensor_status == "write_failed":
            if not isinstance(exc, (BatchStopped, subprocess.TimeoutExpired, SystemExit, KeyboardInterrupt)):
                status = "sampler_stalled" if stalled else "write_failed"
                stop = BatchStopped(f"Host diagnostics failed ({status}), stopping all trials")
        record = dict(event="end", outcome=status, elapsed_s=round(ended - self.started, 6),
                      card=self.card, samples=self.samples, sensors="stalled" if stalled else self.sensor_status)
        if isinstance(exc, DeviceLost):
            # A console error can beat the next journal poll. Only retry
            # after child cleanup, and preserve the original device loss.
            if not exc.event and self.watch_since is not None:
                try:
                    check_journal(self.watch_since)
                except DeviceLost as fault:
                    exc.event = fault.event
                except BatchStopped:
                    pass
            if exc.event:
                record["kernel_event"] = exc.event
        if isinstance(exc, SystemExit) and isinstance(exc.code, int):
            record["exit_code"] = exc.code
        try:
            with self.events:
                self._record(**record)
        except OSError:
            if not isinstance(exc, (BatchStopped, subprocess.TimeoutExpired, SystemExit, KeyboardInterrupt)):
                raise
            # Keep the original stop condition even if storage is exhausted.
        if stop is not None:
            raise stop
