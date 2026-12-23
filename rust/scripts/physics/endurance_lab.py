"""Sample the local OS while the scene runs. Send only anonymous scalar signals."""
import plistlib
import re
import struct
import subprocess
import sys
import threading
from pathlib import Path

import gallery
from scheduler_lab import install as install_scheduler
from rockfall_report import require

PACKAGE = "org.rivenfjord.endurance"
WINDOWS = "abcbcacab"  # ABC, BCA, CAB


def install(demo):
    install_scheduler(demo)
    project = demo/"project.godot"
    project.write_text(project.read_text().replace("tools/scheduler_lab.tscn", "tools/endurance_lab.tscn"))


def output(*args):
    return subprocess.check_output(args, timeout=6, stderr=subprocess.DEVNULL)


def android_reading(text):
    # The cache can contain an old peak. Only use a current HAL reading.
    match = re.search(r"Thermal Status:\s*(\d+)", text)
    require(match is not None, "missing Android thermal status")
    status = int(match[1])
    live = text.split("Current temperatures from HAL:")[-1] if "Current temperatures from HAL:" in text else ""
    skin = re.search(r"Temperature\{mValue=([\d.]+), mType=3, mName=SKIN,", live)
    temp = re.search(r"\btemperature:\s*(\d+)", text)
    return (status, int("saver=1" in text), round(float(skin[1])*10) if skin else -1,
            int(temp[1]) if temp else -1, 0)


def reading(device):
    if device:
        cmd = ('dumpsys thermalservice | grep -E "Thermal Status:|Current temperatures from HAL:|mName=SKIN,"; '
               'dumpsys battery | grep "temperature:"; echo saver=$(settings get global low_power)')
        return android_reading(output("adb", "-s", device, "shell", cmd).decode())
    scripts = str(Path(__file__).resolve().parents[1])
    if scripts not in sys.path:
        sys.path.insert(0, scripts)
    from coast_process import mac_display_awake
    require(mac_display_awake(), "display asleep")
    query = ('ObjC.import("Foundation"); var info = $.NSProcessInfo.processInfo; '
             '[info.thermalState, info.isLowPowerModeEnabled]')
    status, saver = output("osascript", "-l", "JavaScript", "-e", query).decode().strip().split(", ")
    batteries = plistlib.loads(output("ioreg", "-r", "-c", "AppleSmartBattery", "-a"))
    load = next((b["PowerTelemetryData"]["SystemLoad"] for b in batteries
                 if "SystemLoad" in b.get("PowerTelemetryData", {})), 0)
    return int(status), int(saver == "true"), -1, -1, load


def receive(conn, folder, trial, film, trials, frames, timeout, device, *, sampler=reading):
    stop = threading.Event()
    failures = []

    def monitor():
        try:
            while not stop.wait(2):
                packet = sampler(device)
                if not stop.is_set():
                    conn.sendall(struct.pack("<5i", *packet))
        except (OSError, ValueError, TypeError, subprocess.SubprocessError) as exc:
            if not stop.is_set():
                failures.append(type(exc).__name__)
                print("Telemetry failed", type(exc).__name__, flush=True)

    # Send the gallery greeting synchronously, before starting the monitor.
    conn.sendall(bytes([int(trial == "probes"), film]))
    worker = threading.Thread(target=monitor, daemon=True)
    worker.start()
    try:
        data = gallery.receive(conn, folder, trial, film, trials, frames, timeout, greeted=True)
    finally:
        stop.set()
        worker.join(timeout=8)
    require(not failures, "sensor collection interrupted")
    return data


def validate(data, trial="sustained"):
    require(not data["errors"] and data["trial"] == trial, "endurance run failed")
    require("".join(w["mode"] for w in data["runs"]) == WINDOWS, "incomplete crossover")
    require(len(data["sensors"]) > 60 and data["recovery_ms"] >= 20000, "incomplete telemetry")
    return [len(r["frames"]) for r in data["runs"]]


if __name__ == "__main__":
    gallery.suite(__doc__, ("sustained",), 360, install, PACKAGE, ["--endurance-lab"],
                  "Endurance Lab", validate, timeout=480, configurable_port=True, render_all=True,
                  quit_after=None, receiver=receive)
