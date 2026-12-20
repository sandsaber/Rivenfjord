"""Desktop trial supervision for the rendered and CPU-only Godot probes."""
import datetime as dt
import errno
import json
import os
from pathlib import Path, PurePosixPath
import re
import signal
import stat
import subprocess
import sys
import time
import zipfile


AMDGPU_FAULT = (r"amdgpu.*(?:ring .*timeout|GPU reset|(?:queue|job).*timed out|(?:VM|page) fault|"
                r"MES failed to respond to msg=RESET|failed to reset legacy queue)")
GODOT_NAME = re.compile(rb"godot(?:$|[ ._-]|v?\d)", re.IGNORECASE)
PROC = Path("/proc")
stop_signal = None


def request_stop(signum, _frame):
    # Never interrupt child creation or group cleanup, even on a second signal.
    global stop_signal
    stop_signal = signum


def install_handlers():
    for sig in (signal.SIGTERM, signal.SIGHUP, signal.SIGINT):
        signal.signal(sig, request_stop)


def check_cancelled():
    if stop_signal is not None:
        raise SystemExit(128 + stop_signal)


class BatchStopped(RuntimeError):
    """Do not start another process, even with --keep-going."""


class DeviceLost(BatchStopped):
    """Further trials may disrupt the host desktop."""

    def __init__(self, message="GPU device lost", *, event=None):
        super().__init__(message)
        self.event = event


def fault_event(raw):
    """Extract only the first matching timestamp, fault class and optional ring."""
    try:
        row = json.loads(raw.splitlines()[0])
        stamp = int(row["__REALTIME_TIMESTAMP"])
        when = dt.datetime.fromtimestamp(stamp / 1e6, dt.timezone.utc)
        message = row["MESSAGE"]
        if not isinstance(message, str):
            return None
    except (ValueError, KeyError, TypeError, IndexError, OSError, OverflowError):
        return None
    ring = re.search(r"\bring ((?:gfx|comp|sdma)[_0-9.]{1,24}) timeout", message, re.I)
    if ring:
        return dict(utc=when.isoformat(), kind="ring_timeout", ring=ring[1])
    for pattern, kind in [(r"(?:VM|page) fault", "memory_fault"), ("GPU reset", "gpu_reset"),
                          ("timed out|timeout", "timeout"), ("RESET|reset legacy queue", "queue_reset")]:
        if re.search(pattern, message, re.I):
            return dict(utc=when.isoformat(), kind=kind)
    return dict(utc=when.isoformat(), kind="amdgpu_fault")


def check_device(log):
    if re.search(r"VK_ERROR_DEVICE_LOST|device (?:was )?lost|radv/amdgpu: .*context is lost", log, re.I):
        raise DeviceLost("GPU device lost, stopping all trials")
    if re.search(AMDGPU_FAULT, log, re.I) or "AMDGPU error since the start of this batch" in log:
        raise DeviceLost("AMDGPU fault reported, stopping all trials")


def _journal(since):
    return subprocess.run(
        ["journalctl", "--dmesg", "--quiet", "--no-pager", "--output=json", "--output-fields=MESSAGE",
         f"--since=@{since}", "--grep", "(?i)" + AMDGPU_FAULT],
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=5)


def boot_warning():
    """Summarize prior trouble separately from the active batch's stop condition."""
    try:
        result = _journal(0)
    except (OSError, subprocess.TimeoutExpired):
        return "AMDGPU history unavailable"
    if result.stdout:
        events = (fault_event(line) for line in result.stdout.splitlines())
        hits = [e for e in events if e and e["kind"] == "ring_timeout"]
        unit = "ring timeout" if len(hits) == 1 else "ring timeouts"
        detail = f" ({len(hits)} {unit}, last at {hits[-1]['utc']})" if hits else ""
        return "AMDGPU faults in this boot" + detail + ". Investigate before stressing the device."
    if result.returncode != 1 or result.stderr:
        return "AMDGPU history unavailable"
    return None


def check_journal(since):
    """Check only the current boot. Keep unrelated kernel messages out of trial logs."""
    try:
        result = _journal(since)
        if result.stdout:
            raise DeviceLost("AMDGPU fault in kernel journal, stopping all trials", event=fault_event(result.stdout))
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


def process_options(parser):
    def prefix(name):
        encoded = os.fsencode(name).lower()
        if not encoded.strip() or len(encoded) > 15:
            raise ValueError("use a 1 to 15 byte process name prefix")
        return encoded

    group = parser.add_mutually_exclusive_group()
    group.add_argument("--allow-shared-godot", action="store_true",
                       help="Skip competing process checks and mark the reports unchecked")
    group.add_argument("--exclude-process", action="append", type=prefix, metavar="PREFIX", default=[],
                       help="Also stop on this Linux process name prefix (1-15 bytes, repeatable)")


def darwin_processes():
    """Only process names and identifiers, never command-line arguments."""
    try:
        table = subprocess.check_output(
            ["/bin/ps", "-axo", "pid=,pgid=,state=,ucomm="], timeout=5)
        for row in table.splitlines():
            pid, group, state, name = row.strip().split(None, 3)
            yield int(pid), int(group), state[:1], name
    except (OSError, ValueError, subprocess.SubprocessError) as exc:
        raise BatchStopped("Unable to read macOS process names and groups") from exc


def check_godot(trial_group=None, extra=()):
    """Read process names and groups only. Never signal other sessions."""
    if sys.platform == "darwin" and PROC == Path("/proc"):
        visible = False
        for pid, group, state, name in darwin_processes():
            visible |= pid == os.getpid()
            if state in (b"Z", b"X") or group == trial_group:
                continue
            if GODOT_NAME.match(name) or name.lower().startswith(tuple(extra)):
                raise BatchStopped("Concurrent Godot or excluded process detected")
        if not visible:
            raise BatchStopped("macOS process information is unavailable")
        return
    visible = False
    prefixes = tuple(extra)
    try:
        for directory in PROC.iterdir():
            if not directory.name.isdecimal():
                continue
            try:
                # The command name may contain spaces and closing parentheses.
                raw = (directory / "stat").read_bytes()
            except (FileNotFoundError, ProcessLookupError):
                continue  # Exited between directory enumeration and read.
            prefix, sep, rest = raw.rpartition(b") ")
            _, opening, name = prefix.partition(b" (")
            if not sep or not opening:
                raise BatchStopped("Unreadable Linux process metadata")
            visible |= int(directory.name) == os.getpid()
            godot = GODOT_NAME.match(name)
            if not godot and not name.lower().startswith(prefixes):
                continue
            state, _, group, _ = rest.split(None, 3)
            if state not in (b"Z", b"X") and int(group) != trial_group:
                kind = "Godot" if godot else "excluded"
                raise BatchStopped(f"Concurrent {kind} process detected. Leave the other session running and retry later")
    except (OSError, ValueError) as exc:
        raise BatchStopped("Unable to check for other Godot processes") from exc
    if not visible:
        raise BatchStopped("Linux process information is unavailable")


def check_host(watch_since, exclusive, extra=(), trial_group=None):
    if watch_since is not None:
        check_journal(watch_since)
    if exclusive:
        check_godot(trial_group, extra)


def exited(pid):
    # Keep the group leader's PID reserved until the last signal to its group.
    return os.waitid(os.P_PID, pid, os.WEXITED | os.WNOHANG | os.WNOWAIT) is not None


def signal_group(pid, sig):
    try:
        os.killpg(pid, sig)
    except PermissionError as exc:
        # Darwin reports EPERM for a group containing only its unreaped
        # leader. Never swallow a denial while the child is still running.
        if sys.platform != "darwin" or exc.errno != errno.EPERM or not exited(pid):
            raise


def stop_group(process):
    """Reap the launcher only after stopping any renderer left by the wrapper."""
    failed = False
    try:
        try:
            signal_group(process.pid, signal.SIGTERM)
            deadline = time.monotonic() + 2
            while not exited(process.pid) and time.monotonic() < deadline:
                time.sleep(.05)
            signal_group(process.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        except OSError as exc:
            failed = True
            try:
                # Wrapper children may still be signalled as a group; best effort.
                signal_group(process.pid, signal.SIGKILL)
            except OSError:
                pass
            process.kill()
            raise BatchStopped("Failed to stop the display process group") from exc
    finally:
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            if not failed:
                raise  # A group that survives SIGKILL is its own stop reason.


def run_to_end(cmd, cwd=None, env=None):
    """Run a build step that has no deadline, and stop it on a stop request.

    `subprocess.run` waits for the child to the end: PEP 475 makes the wait
    resume when the stop handler has only noted the signal. A build takes
    minutes, and nothing would say that the stop was seen.
    """
    check_cancelled()
    process = subprocess.Popen(cmd, cwd=cwd, env=env, start_new_session=True)
    try:
        while not exited(process.pid):
            check_cancelled()
            time.sleep(.1)
    finally:
        stop_group(process)
    check_cancelled()
    if process.returncode:
        raise subprocess.CalledProcessError(process.returncode, cmd)


def extract(archive, destination):
    """Extract a ZIP into `destination` and nowhere else.

    Python 3.12 extracts with the `data` filter, which keeps a member from
    writing outside the destination or restoring a link. Python 3.10 and 3.11
    have no filter, so every member is checked first.
    """
    root = Path(destination).resolve()
    for member in archive.infolist():
        name = PurePosixPath(member.filename.replace("\\", "/"))
        if (name.is_absolute() or ".." in name.parts
                or stat.S_ISLNK(member.external_attr >> 16)
                or not (root / name).resolve().is_relative_to(root)):
            raise zipfile.BadZipFile(f"Archive member {member.filename!r} leaves {root}")
    try:
        archive.extractall(root, filter="data")
    except TypeError:
        archive.extractall(root)


def mac_display_awake():
    # Metal can still report frames and GPU timestamps while the display
    # sleeps. Such a run measures a different presentation path.
    import ctypes
    try:
        graphics = ctypes.CDLL("/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics")
        graphics.CGMainDisplayID.restype = ctypes.c_uint32
        graphics.CGDisplayIsAsleep.argtypes = [ctypes.c_uint32]
        graphics.CGDisplayIsAsleep.restype = ctypes.c_bool
        display = graphics.CGMainDisplayID()
        return bool(display) and not graphics.CGDisplayIsAsleep(display)
    except (OSError, AttributeError) as exc:
        raise BatchStopped("Unable to check the macOS display state") from exc


def run_process(cmd, env, log_path, timeout, watch_since, *, exclusive=True, extra=(), on_launch=None,
                rendered=False):
    def check_trial(group=None):
        if rendered and sys.platform == "darwin" and not mac_display_awake():
            raise BatchStopped("The main display is asleep or unavailable. Keep it awake during rendered trials.")
        if group is None:
            check_host(watch_since, exclusive, extra)
        else:
            check_host(watch_since, exclusive, extra, group)

    with log_path.open("x", encoding="utf-8") as output, log_path.open(encoding="utf-8", errors="replace") as log:
        check_cancelled()
        check_trial()
        check_cancelled()
        process = subprocess.Popen(cmd, env=env, stdout=output, stderr=subprocess.STDOUT, start_new_session=True)
        try:
            if on_launch is not None:
                on_launch()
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
                    check_trial(process.pid)
                    next_check = time.monotonic() + 2
                time.sleep(min(.1, deadline - now))
        finally:
            stop_group(process)
        check_cancelled()
        log.seek(0)
        text = log.read()
        check_device(text)
        check_trial()
        check_cancelled()
        if process.returncode == 75:
            raise BatchStopped("Display runner requested a batch stop (exit 75)")
        if process.returncode < 0 or 128 < process.returncode < 128 + signal.NSIG:
            raise BatchStopped(f"Process interrupted (exit {process.returncode})")
        return process.returncode, text
