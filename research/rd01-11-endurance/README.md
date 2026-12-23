# R&D 1.11 · Sustained load and switch-cost prediction

**Decision.** Keep both new policies opt-in. The forecast beat a
zero-cost estimate on all three devices in the forecast-only windows.
Periodic probes also caused many unnecessary switches. Under pressure
the adaptive policy reused a valid display mesh and paced rendering.
It delivered every requested edit. The test did not measure joules or
establish a battery-life improvement.

## Run and limits

Each device ran one crossover session with nine 20-second windows and
20 seconds of recovery. The [scene](../../rust/demo/tools/endurance_lab.gd)
uses the two real publishers from [R&D 1.10](../rd01-10-scheduler/README.md)
at 128³ and 1280 × 720. It moves the camera, alternates a roof material
eight times per second and cycles the intact castle, breach and cutaway
every two seconds. Each policy saw 480 revisions over 60 seconds. The
[window table](windows.csv) covers 42,609 frame requests across all
devices. Calibration and recovery are outside that count.

| Policy | Routing | Power-saving response |
| --- | --- | --- |
| A | Original automatic selection | None |
| B | Forecast plus periodic probes | None |
| C | Forecast and pressure-aware probes | Keep unchanged meshes and pace frames |

The order was ABC, BCA, CAB. Each window uses a fresh scheduler with
30 calibration calls. The render buffers stay allocated. Each window
starts with 14 seconds of normal power requests. The last six seconds
include a scripted saver request to exercise the application response.
Only C acts on it. No OS settings changed. Hardware temperatures and
driver state carry over between windows. This tests short-term adaptation
under continuous work. It does not isolate a policy's thermal effect
or simulate hours of play.

## Live signals

The [runner](../../rust/scripts/physics/endurance_lab.py) sampled the
host or connected phone about every two seconds over a local connection.
The [303 readings](sensors.csv) use elapsed milliseconds. Skin and
battery temperatures are in tenths of a degree Celsius, with −1 for
unavailable data. Thermal status and the OS saver flag remained zero
throughout all three sessions. No operating-system thermal throttling
event was observed.

| Device | Initial skin | Peak skin | Last skin | Initial battery | Last battery |
| --- | ---: | ---: | ---: | ---: | ---: |
| Galaxy A16 | 27.8 °C | 32.1 °C | 31.9 °C | 25.5 °C | 27.2 °C |
| Galaxy S26 Ultra | 29.0 °C | 35.9 °C | 31.3 °C | 25.9 °C | 29.0 °C |

Android uses only the current HAL skin sensor in `dumpsys thermalservice`.
The cached value can describe an earlier peak. Battery temperature comes
from `dumpsys battery`. Both phones were on USB power. Net battery current
does not account for the external contribution. Device power was
unavailable, so the load and ratio columns are zero on Android.
The peak S26 reading occurred around 47 seconds into the session.
The A16 peaked after the last load window. The final sensor sample
is the last one received during recovery, with the surface hidden.

Mac used the OS thermal and low-power flags and the whole-system
`SystemLoad` counter in AppleSmartBattery power telemetry. The counter
changed infrequently. The initial median was 48,024 raw units and the
last reading was 28,791. The graph normalizes by the initial median.
This includes other processes and attached devices. The counter never
crossed the high-load threshold, so the controlled saver interval
exercised the Mac's strong response. The run cannot attribute the
counter change to the scheduler.

## Work and pacing

| Device | Policy | Frames | Meshes kept | Rebuilds | Probes | Switches | Host seconds |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Mac M5 Pro | A | 7,304 | 0 | 7,304 | 0 | 0 | 0.494 |
| Mac M5 Pro | B | 7,346 | 0 | 7,346 | 59 | 118 | 0.876 |
| Mac M5 Pro | C | 5,582 | 384 | 5,198 | 39 | 78 | 0.669 |
| Galaxy A16 | A | 2,086 | 0 | 2,086 | 0 | 7 | 13.939 |
| Galaxy A16 | B | 2,100 | 0 | 2,100 | 12 | 25 | 18.637 |
| Galaxy A16 | C | 2,103 | 1,623 | 480 | 0 | 3 | 13.028 |
| Galaxy S26 Ultra | A | 6,786 | 0 | 6,786 | 0 | 1 | 21.822 |
| Galaxy S26 Ultra | B | 6,684 | 0 | 6,684 | 50 | 105 | 19.450 |
| Galaxy S26 Ultra | C | 2,618 | 2,138 | 480 | 0 | 4 | 4.850 |

Host time covers the decision and work through submission. GPU work
continues asynchronously. Lower refresh rates reduce the total number
of requests. The original control rebuilds even when nothing changes,
so the table measures the opportunity to skip repeated work in this
test. A game already skipping static geometry may see little benefit.

The following frame intervals in milliseconds are medians of the three
corresponding phase statistics. Each window uses the nearest rank for
P95. Intervals include pacing delays and display cadence.

| Device | A normal median / P95 | C normal median / P95 | C saver median / P95 |
| --- | ---: | ---: | ---: |
| Mac M5 Pro | 8.33 / 8.64 | 8.33 / 8.64 | 34.36 / 34.37 |
| Galaxy A16 | 33.08 / 34.27 | 26.18 / 35.99 | 33.54 / 34.03 |
| Galaxy S26 Ultra | 8.37 / 12.92 | 16.83 / 17.00 | 33.52 / 33.58 |

A16 improved its normal median at the expense of a longer tail. On
S26 the scheduler traded refresh rate for less work. On Mac the
adaptive run used more host time than the control.

## How the forecast works

The [Rust scheduler](../../rust/voxel-core/src/destruction/scheduler.rs)
tracks CPU, new GPU uploads and GPU reuse separately. It compares
the host time on each transition with the upper median of up to nine
previous non-switch calls on the destination path. Negative differences
count as zero. The upper median of the last nine such costs predicts
the next transition before observing it. The scheduler charges one
quarter of that forecast to the alternative route, assuming four
rebuilds to recover the cost. A real queue imbalance of one frame
takes priority. After 120 consecutive builds on one backend, the
scheduler tries the alternative if pressure is zero. Display-only
frames do not count as builds.

The [switch table](switches.csv) records the destination baseline,
forecast and observed excess in microseconds. The original policy uses
−1 for a missing prediction. The [reporter](../../rust/scripts/physics/endurance_report.py)
replays the histories from the 30 calibration calls and subsequent
completions and checks every recorded forecast against the previous
samples. Calibration warms CPU, uploads, reuse and then alternating
publishers. The remaining 333 transitions with a prediction are scored
outside calibration.

| Device | B samples | B mean absolute error | Predicting zero | C samples | C mean absolute error |
| --- | ---: | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 118 | 0.917 ms | 1.506 ms | 78 | 1.098 ms |
| Galaxy A16 | 25 | 2.375 ms | 4.301 ms | 3 | 1.829 ms |
| Galaxy S26 Ultra | 105 | 2.488 ms | 6.917 ms | 4 | 5.528 ms |

This estimates excess host work, including changes in geometry,
allocator behaviour and timing noise. It cannot identify a causal
switching cost. The C samples on the phones are too few to compare
predictors. A more accurate prediction alone did not guarantee better
frame pacing. Before enabling automatic probing by default, test an
uncertainty threshold and a wall-clock cooldown against a cache-only
control.

## Pressure and recovery

Thermal levels 0, 1 and 2 mean nominal, elevated and hot. The runner
raises the level at a skin temperature increase of 2 °C and 5 °C over
the median of three initial readings. These are experimental performance
thresholds. A power ratio of 1,500 per thousand raises level 1 and a
saver request raises level 2. The response rises immediately and drops
after three lower environment updates. A saver transition also sends
an update. The runner stops at Android thermal status 3 or Mac state 2
or higher, or after a 12-second telemetry gap.

An independent overload accumulator grows when the unpaced interval
exceeds the target by more than 10% and shrinks on other frames. Each
step contributes up to 100 ms. At 1.5 seconds of accumulated overrun
it requests level 1, with a ceiling of three seconds. C uses the higher
of the two pressures. The demo targets a minimum interval of 16,667 µs
or 33,333 µs at levels 1 or 2. Only a successfully published, unchanged
revision can be kept. Late and failed jobs cannot train the estimates.
The [API guide](../../doc/source/fracture.md#forecast-transitions-and-respond-to-sustained-load)
describes the caller's responsibilities.

## Reproduce

Run from `rust/`. The public tables contain phase aggregates, switch
observations and sensor samples. Raw per-frame logs and captures remain
local. Replaying the CSV files recomputes the summary. Checking individual
forecasts requires the raw run directory.

```sh
cargo test --locked -p voxel-core --lib destruction::scheduler
python3 -m unittest discover -s scripts/tests -p test_endurance_report.py
python3 scripts/physics/endurance_report.py ../research/rd01-11-endurance
```

Follow the [release build setup](../rd01-1-adaptive/README.md#reproduce).
The runs used Godot 4.8 on Mac and the 4.7.1 Android exporter with the
same shader as R&D 1.9. Put `glslc` on PATH or set `GLSLC`. Keep the Mac
display awake. Set `GODOT_ANDROID` and the two local adb selectors.
Use fresh test installs. The film needs Pillow, FFmpeg and Arial or
font paths in `RV_FONT` and `RV_BOLD`. It replays one sampled scene per
load second after measurement. It reconstructs the sampled geometry
even when the recorded action was to keep a mesh. Elapsed sensor times
include baseline, calibration and recovery. The load clock excludes
those periods.

```bash
set -e
out=$(mktemp -d)
lab=scripts/physics/endurance_lab.py
python3 "$lab" "$out/Mac" --film
python3 "$lab" "$out/probe.apk" --export --godot "$GODOT_ANDROID"
run_phone() (
    set -e
    local device="$2"
    adb -s "$device" install "$out/probe.apk"
    trap 'adb -s "$device" uninstall org.rivenfjord.endurance' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall org.rivenfjord.endurance' EXIT
    python3 "$lab" "$out/$1" --device "$device" --film
)
run_phone A16 "$A16_DEVICE"
run_phone S26 "$S26_DEVICE"
python3 scripts/physics/endurance_report.py "$out" --save "$out/tables" \
    --movie "$out/comparison.mp4"
```
