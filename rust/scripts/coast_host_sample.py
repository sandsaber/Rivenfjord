#!/usr/bin/env python3
"""Sample the host once a second while a measurement runs.

Usage:
    python3 scripts/coast_host_sample.py OUTPUT.csv

One row a second: `utc`, `loadavg_1m` and `busy_cores`, every core of the
machine that was not idle, those of the trial included. No name of another
program is written. The rows go beside the trials in the archive of a record,
where benchmark_tables.py reads what the host did between the trials. It ends
on SIGTERM or SIGINT. Standard library only, Python 3.10+.
"""
import datetime as dt
import os
from pathlib import Path
import signal
import sys
import time

HEADER = "utc,loadavg_1m,busy_cores"


def busy_ticks(proc):
    """The jiffies every core of the machine spent other than idle and iowait."""
    for line in (Path(proc) / "stat").read_text().splitlines():
        if line.startswith("cpu "):
            parts = [int(value) for value in line.split()[1:]]
            idle = parts[3] + (parts[4] if len(parts) > 4 else 0)
            return sum(parts) - idle
    raise ValueError(f"{proc}/stat has no line for the machine")


def load_average(proc):
    """The one-minute load average."""
    return (Path(proc) / "loadavg").read_text().split()[0]


def cores(before, after, seconds, ticks):
    """The cores a second between two readings of the jiffies."""
    return (after - before) / (ticks * seconds)


def sample(output, proc="/proc", pause=time.sleep, ticks=None, now=time.monotonic):
    """Write a row a second; `pause` returns False to end the sampling."""
    ticks = ticks or os.sysconf("SC_CLK_TCK")
    print(HEADER, file=output, flush=True)
    then = now()
    before = busy_ticks(proc)
    while True:
        if not pause():
            return
        moment = now()
        busy = cores(before, busy_ticks(proc), moment - then, ticks)
        print(f"{dt.datetime.now(dt.timezone.utc).isoformat()},{load_average(proc)},{busy:.2f}",
              file=output, flush=True)
        then, before = moment, busy_ticks(proc)


def main(argv=None):
    argv = sys.argv if argv is None else argv
    if len(argv) != 2:
        return sys.exit("usage: coast_host_sample.py OUTPUT.csv")
    running = True

    def stop(*_):
        nonlocal running
        running = False

    def pause():
        if running:
            time.sleep(1)
        return running

    signal.signal(signal.SIGTERM, stop)
    signal.signal(signal.SIGINT, stop)
    with open(argv[1], "w", encoding="utf-8") as output:
        sample(output, pause=pause)
    return 0


if __name__ == "__main__":
    sys.exit(main())
