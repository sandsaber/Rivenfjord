# R&D 1.11a · CPU and GPU probe timing

Adaptive timing reduced CPU/GPU switches from 116 to 12 on Mac,
31 to 5 on A16 and 108 to 2 on S26 Ultra. All 4,320 edits reached
the publisher. Keep this mode optional. Turning forced probes off
produced even fewer switches in this workload. The city experiment
should test how quickly each mode reacts to a sustained change in
which processor is faster.

## Results

Each row covers three 20-second windows and 480 edits. Counts and
host seconds are totals. The last three columns give the median of
the corresponding window statistics in milliseconds. Each window uses
nearest rank for p95 and p99. Host time includes routing and submission
through the return of the build call. It excludes later GPU execution.

| Device | Mode | Frames | Probes | Switches | Returns | Host s | Median | p95 | p99 |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Mac M5 Pro | Periodic | 7,242 | 58 | 116 | 58 | 0.892 | 8.335 | 8.633 | 9.028 |
| Mac M5 Pro | Disabled | 7,432 | 0 | 0 | 0 | 0.518 | 8.320 | 8.672 | 12.361 |
| Mac M5 Pro | Adaptive | 7,369 | 6 | 12 | 6 | 0.563 | 8.333 | 8.640 | 9.104 |
| S26 Ultra | Periodic | 6,606 | 54 | 108 | 54 | 6.509 | 8.380 | 13.789 | 15.940 |
| S26 Ultra | Disabled | 6,765 | 0 | 0 | 0 | 4.709 | 8.369 | 13.957 | 15.472 |
| S26 Ultra | Adaptive | 6,797 | 1 | 2 | 1 | 4.740 | 8.364 | 13.281 | 15.202 |
| A16 | Periodic | 2,126 | 14 | 31 | 6 | 26.885 | 32.022 | 35.014 | 37.202 |
| A16 | Disabled | 2,043 | 0 | 4 | 0 | 7.081 | 33.111 | 34.012 | 37.434 |
| A16 | Adaptive | 2,053 | 3 | 5 | 0 | 9.993 | 33.115 | 34.365 | 38.710 |

Mac made two adaptive probes per window, near seconds 4 and 16.
Each switched back after one build. The median frame interval barely
changed. On A16, adaptive probes ran once per window near second 12,
with no immediate returns. Host time fell from 26.9 to 10.0 seconds,
but median frame time increased by 1.09 ms and p99 rose by 1.51 ms.
On S26 Ultra only one adaptive probe ran across the three windows.
Both p95 and p99 fell slightly.

Each device completed one final session. Starting temperatures and
background work varied. The OS thermal status stayed nominal. These
short windows provide evidence about switch counts. They do not
establish a general frame rate or energy improvement.

## Why the cooldown changed

The first adaptive version used a four-second wait for close estimates
even when the current path missed its budget. It ignored immediate
returns. In that pilot, periodic and adaptive runs recorded 120 and 24
switches on Mac, 26 and 25 on A16, and 108 and 2 on S26 Ultra. At 33 ms
per build, 120 builds already take about four seconds. The A16 also
returned immediately seven times in the adaptive run. We extended the
wait after a reversal or an overrun and repeated all three modes on
each device. The tables and film use only that second run.

## What changed

In [R&D 1.11](../rd01-11-endurance/README.md), a faster device reached
the 120-build probe threshold sooner. On Mac, 59 probes coincided with
118 switches in a minute. This experiment varies the probe rule while
keeping the switch forecast, queue handling and calibration fixed.

| Code | Mode | Rule for forcing a trial of the other processor |
| --- | --- | --- |
| A | Periodic | After 120 consecutive builds on one processor. |
| B | Disabled | No forced trial. The forecast can still switch processors. |
| C | Adaptive | Wait at least nine builds and four or twelve seconds. Skip expensive probes. |

[The scheduler](../../rust/voxel-core/src/destruction/scheduler.rs) uses
the last path and the current alternative, distinguishing a GPU upload
from reuse of resident inputs. If the two median frame intervals differ
by at most 10% of the current estimate and the current path meets its
budget, a probe becomes eligible after four seconds. Otherwise the wait
is twelve seconds. A probe that switches back on the next completed
build also selects the twelve-second wait until a later probe lasts
more than one build. The clock starts on the first successful build
and restarts on a switch or a failed probe.
A stale ticket cannot restart it.

The time limit for a probe is the larger of the frame budget and the
current median interval. The estimated switch penalty must fit in a
quarter of that limit. The destination's host submission estimate plus
the penalty and its queue delay must fit in the full interval. These
are experimental thresholds. A real queue imbalance of one frame
takes priority in all three modes. The [Godot API](../../doc/source/fracture.md#control-cpu-and-gpu-probes)
keeps the previous periodic behaviour by default.

## Method

The [scene](../../rust/demo/tools/endurance_lab.gd) used a 128³ field
and a 1280 × 720 viewport on Mac M5 Pro, Galaxy A16 and Galaxy S26 Ultra.
Each device ran ABC, BCA and CAB. Each 20-second window started with
a fresh scheduler. We excluded 30 calibration builds per window from
the results. The camera followed
the same path. The roof material changed every 125 ms and the castle
cycled through intact, breached and cutaway views. All three modes used
forecast policy 3 with a 16,667 µs budget. They rebuilt every frame.
The thermal stop remained active. No mode applied frame pacing or sent
the scripted power-saving request from 1.11.

The [window table](windows.csv) records counts, total host time and
frame intervals in microseconds. The [switch table](switches.csv) records
the elapsed time in milliseconds and zero-based frame within each
window. A switch crosses between CPU and GPU. Upload and reuse are on
the same processor. A return means the next build switched back.
The last switch of each window has no return if the window ends before
another build. A probe flag identifies a trial. It cannot establish
whether another routing rule would have made the same choice.

The [reporter](../../rust/scripts/physics/probe_report.py) checks each
revision, GPU input residency and the pre-switch forecast against prior
completions. The CSV replay checks event order, immediate returns, counts
and the minimum interval before an adaptive probe when the preceding
switch occurred in the same window. Individual frame checks require the
local raw captures. Filming replays one sampled state per load second
after measurement and recovery. The three device views share a workload
clock. They are separate sessions. A Mac attempt stopped with its
display asleep before producing a trace. The reported run used an
awake display throughout.

## Reproduce

From `rust/`, build the [release libraries](../rd01-1-adaptive/README.md#reproduce).
Use the [endurance setup](../rd01-11-endurance/README.md#reproduce)
for the Mac display, shader compiler, Android exporter, device selectors
and fonts. Run these checks against the published tables.

```sh
cargo test --locked -p voxel-core --lib destruction::scheduler
python3 -m unittest discover -s scripts/tests -p test_probe_report.py
python3 scripts/physics/probe_report.py ../research/rd01-11a-probes
```

For a fresh run, keep the Mac awake, use a free port and check that
the test package is absent before installing it.

```bash
set -e
out=$(mktemp -d)
lab=scripts/physics/probe_lab.py
caffeinate -di python3 "$lab" "$out/Mac" --film
python3 "$lab" "$out/probe.apk" --export --godot "$GODOT_ANDROID"
run_phone() (
    set -e
    local device="$2" pkg=org.rivenfjord.probes
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install "$out/probe.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    python3 "$lab" "$out/$1" --device "$device" --film
)
run_phone A16 "$A16_DEVICE"
run_phone S26 "$S26_DEVICE"
python3 scripts/physics/probe_report.py "$out" --save "$out/tables" \
    --movie "$out/comparison.mp4"
```
