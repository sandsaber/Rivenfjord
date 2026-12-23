# R&D 2.1 · Real-time GPU debris

At 30 draws per second the [previous solver](../rd02-debris/README.md)
needed six seconds for 1.5 seconds of motion. The new clock ran the same
180 steps in about 1.5 seconds on all three devices. Both controls used
16,384 pieces from 16 pillars. The draw rate stayed the same.

| Device | One step per draw | Elapsed time | First two close views, pieces | Flight with a 100 ms stall | Peak steps still due |
| --- | ---: | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 6.002 s | 1.501 s | 16,384 → 131,072 | 1.508 s | 7 |
| Galaxy A16 | 6.005 s | 1.504 s | 16,384 → 2,048 | 1.527 s | 8 |
| Galaxy S26 Ultra | 6.001 s | 1.502 s | 16,384 → 131,072 | 1.510 s | 7 |

Keep the clock and choose detail before each visual burst. The coarse
tier spacing costs detail on A16. Its first close view took 33.515 ms
at p95, just above the 33.333 ms limit. The second took 22.555 ms
at 2,048 pieces. Test a tier between those counts before tuning the
threshold. S26 Ultra reached 8.760 ms at p95 with 131,072 pieces but
its slowest draw still took 51.217 ms.

## What the numbers cover

[Measurements](bursts.csv) cover one sequence per device at 1280 × 720
on Metal (Godot 4.8) and Vulkan (Godot 4.7.1 on Android). The two paced
controls took 180 and 45 draws. They did not train the controller.
Eight more bursts ran at the device's own cadence. They used two close
views, a fast pan, another close view, a 2 MiB limit, simulated power
saving, a 100 ms pause after step 60 and a final close view.

* Each flight starts after setup and ends at the last draw. Setup
  includes allocation and the first draw. It took 608 ms on A16 and
  197 ms on S26 Ultra for the first control. S26 Ultra also spent 77 ms
  preparing its first 131,072-piece burst. Check `setup_us` separately
  when estimating latency from impact to first motion.
* All 24 unpaced flights took 1.508–1.543 s. All three devices chose
  2,048 pieces for the pan, memory limit and saver. The stall left up
  to eight steps queued. The final close view used 16,384 pieces on Mac
  and S26 Ultra and 2,048 on A16. The OS reported no thermal pressure
  during this short test.
* The movie uses a second pass on each device. It samples the viewport
  every six steps and places those images on the measured timeline.
  The adaptive section plays at half speed. Capture and readback
  fall outside the timed flights.
* The harbour test runs one effect at a time. It excludes overlapping
  impacts, a sustained thermal load and the million-piece stress case.
  Jolt still owns damage and gameplay contacts. These fragments stay
  local and never enter saves or replication.

## Controller and checks

The [Rust controller](../../rust/voxel-core/src/destruction/debris_budget.rs)
starts at 16,384 pieces. At each draw it issues up to six 120 Hz steps
from elapsed microseconds and carries the rest forward. The GPU clears
the grid and rebuilds contacts for every step in the same compute list.

Before allocation the [scene](../../rust/demo/tools/realtime_lab.gd)
allows up to 32 MiB or one sixteenth of available memory, whichever is
smaller. Android supplies system `MemAvailable` over the test connection.
The fallback is 8 MiB when no estimate exists. This allowance covers
the solver and draw buffers only. Pitch must cover two projected pixels
and one step of camera travel, up to 128 mm. Pressure levels 0, 1 and 2
cap the count at 131,072, 16,384 and 2,048.

If p95 exceeds 33.333 ms or more than one step remains queued after
any draw, the next limit falls to one eighth of the selected count
with a floor of 2,048. At or below 14 ms with no backlog, the limit
can grow eightfold if the next finer tier exceeds the current limit.
An active burst keeps its pitch throughout the flight.

The [audit](../../rust/scripts/physics/realtime_report.py) independently
replays the choices and step counts from the raw traces. Across 5,400
timed steps it found no dropped steps or truncated contact searches.
The GPU sums `round(64 × (v²/2 + 9.81y))` across equal-mass pieces before
and after each step. Divide by 64 times the count for J/kg. Each output
matched the next input. The aggregate never rose within a step at this
precision. This diagnostic omits spin, allows dissipation and counts
speed clamps separately. It cannot establish energy conservation.

## Follow-up experiments

These are test ideas drawn from public demos. The clips alone cannot
establish their implementations or comparable throughput.

* [Cory's voxel demo](https://x.com/cory_wasnt_here/status/2135525332367094241)
  reports groups sharing motion. Compare one impulse per group with
  individual contacts, then split only around impacts. Report represented
  voxels separately from active groups and independent pieces.
* [Gabe's fleet demo](https://x.com/GabrielRTH83340/status/2130794275638305094)
  moves between local action and a wide view. Measure active, simulated
  and drawn counts separately as the camera leaves and returns.
* The Brickadia terrain clip shows large falling sections and small
  details together. Compare retaining a connected slab with immediately
  emitting loose fragments. Check which pieces change cover and which
  can fade into distant dust.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-11-endurance/README.md#reproduce).
Check the controller, audit tests and published summary first.

```sh
cargo test --locked -p voxel-core --lib destruction::debris_budget
python3 -m unittest discover -s scripts/tests -p test_realtime_report.py
python3 scripts/physics/realtime_report.py ../research/rd02-1-realtime/bursts.csv
```

For a full trace audit and local film, use fresh installs on unlocked
devices. Keep the APK, traces and frames outside Git.

```bash
set -e
out=$(mktemp -d)
lab=scripts/physics/realtime_lab.py
caffeinate -di python3 "$lab" "$out/Mac" --film
python3 "$lab" "$out/probe.apk" --export --godot "$GODOT_ANDROID"
run_phone() (
    set -e
    local device="$2" pkg=org.rivenfjord.realtime21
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
python3 scripts/physics/realtime_report.py "$out" --save "$out/bursts.csv" --movie "$out/comparison.mp4"
```
