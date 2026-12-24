# Adaptive water in the lower mine

The [mine](../../rust/demo/README.md#opening-the-spillway) keeps the
[hybrid water model](../hybrid-water/README.md) and varies how many
particles carry a given volume. The control runs the original flight
step in the same build. Both runs use the same cuts, camera and gate
schedule, with a 1,024 particle limit on Galaxy A16 and 2,048 elsewhere.

## Results

The adaptive mode reduced the average live count by 24–31% while the
spillway was open. It did not improve frame rate in the timing runs.
Each pair below shows fixed then adaptive. The [six timing runs](results.csv)
include the median update cost across all wet steps and separately
during the discharge.

| Device | Mean live during discharge | Peak live | Median water update during discharge (ms) | FPS |
| --- | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 1,144 → 788 | 1,302 → 1,021 | 0.539 → 0.545 | 120.81 → 120.40 |
| Galaxy A16 | 623 → 474 | 752 → 587 | 2.013 → 2.171 | 50.67 → 50.20 |
| Galaxy S26 Ultra | 1,131 → 803 | 1,346 → 1,026 | 0.817 → 1.034 | 117.30 → 117.17 |

All runs discharged 15.71 m³ through the gate. First contact moved by
at most one tick per pair. The largest balance error was 0 ml. No
emission or split hit the slot limit. A16 recorded 1,182 merges and
607 impact splits. Mac recorded 2,466 and 473, S26 Ultra 2,474 and 477.
A16 emits fewer, heavier parcels so more of its impacts qualify.

We repeated the timing pair on Mac and S26 Ultra in reverse order.
On Mac, the median water update during discharge was 0.553 ms in
adaptive mode and 0.543 ms in fixed mode. On S26 Ultra it was 1.069
and 1.092 ms respectively. The sign of the S26 difference changed,
while the mean count still fell from 1,153 to 803. A16 had one timing
pair. These short trials establish a reduction in live particles.
They do not establish a speedup. Candidate selection costs time and
the grid and fixed-capacity instance upload still run each wet step.

An early Mac trial split rebounds as small as 30 ml. The mean count
fell but the peak rose from 1,305 to 1,437. Raising the threshold to
260 ml reserved the second particle for larger impacts. The table
uses fresh measurements at the final threshold.

## What changes in flight

The [Rust step](../../rust/voxel-core/src/destruction/flight.rs) keeps
one merge candidate per open grid column. Primary parcels can join
above 18 cm of clearance when they share a source and a cell. In this
scene they must be within 30 cm horizontally, 13 cm vertically and
0.8 m/s in velocity. A fast stream can qualify if it moves together.

Position and velocity are volume-weighted. Each input must carry at
least 40 ml and the result at most 24 litres. A merge that would
increase the rounded 5% rebound by even one millilitre is skipped.
Order affects which pairs meet. The rule conserves volume and can
change trajectories, arrival times and the distribution across cells.

On a floor or water impact faster than 3.2 m/s downward, a rebound of
at least 260 ml splits into two parts. Opposing lateral impulses
preserve the horizontal momentum of that rebound. Each unprocessed
input keeps a slot. If none are spare, a single rebound carries the
full share. Secondary spray cannot merge or split again. Contacts with
walls still stop motion along the blocked axis.

## Controlled checks

In the [round-trip check](../../rust/demo/tools/hybrid_check.gd), two
3 litre parcels fell from the same height. The adaptive step merged
them and split the 300 ml rebound. The grid received the same volume
on every step in both modes. In a separate dry run with three slots,
merges freed slots for more water before the gate closed. All 28,171 ml
landed, with the first return on tick 45. The lake retained the water
from 97 rejected requests.

The [Rust tests](../../rust/voxel-core/src/destruction/flight.rs)
cover a pair across a ledge, mismatched velocities and sources, odd
rebound volumes and a full pool with later records still to process.

## Measurement protocol

The [lab](../../rust/demo/tools/hybrid_lab.gd) runs 1,200 fixed steps
at 60 Hz. The spillway is open for steps 720 through 1,109. The average
live count includes all sources during that interval. Particle steps
sum the live count after every update across the full run. The counters
record successful merges, additional particles created by impact splits
and splits skipped for lack of space. The balance check includes the
lake, airborne water and grid at every tick.

Water timings include simulation and submission of visual updates.
The movie uses separate runs with image capture. Labels use the most
recent sample at 10 Hz. Compare the same device across modes. A16
renders at 75% scale with fewer outlets sampled, while Mac and S26
Ultra use full scale. These are local Jolt simulations. The motion
of debris varies between runs.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-11-endurance/README.md#reproduce).
Use a current release extension for both platforms. Keep the two
devices awake, use a fresh install and leave the raw output outside Git.
Run the phones in sequence if they share the same host port.
For a reverse-order timing check, use a fresh output directory and
run the first loop with `adaptive hybrid` in place of `hybrid adaptive`.

```bash
set -e
out=$(mktemp -d)
lab=scripts/physics/hybrid_lab.py
godot --path demo --fixed-fps 60 --resolution 1280x720 --quit-after 3200 --script res://tools/hybrid_check.gd
capture_hybrid() (
    set -e
    local name="$1"
    shift
    for mode in hybrid adaptive; do
        python3 "$lab" "$out/${name}Timing" "$@" --trial "$mode"
    done
    for mode in hybrid adaptive; do
        python3 "$lab" "$out/$name" "$@" --trial "$mode" --film
    done
)
capture_hybrid Mac
python3 "$lab" "$out/hybrid.apk" --export --godot "$GODOT_ANDROID"
run_hybrid() (
    set -e
    local device="$2" pkg=org.rivenfjord.hybrid
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/hybrid.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    capture_hybrid "$1" --device "$device"
)
run_hybrid A16 "$A16_DEVICE"
run_hybrid S26 "$S26_DEVICE"
python3 scripts/physics/hybrid_report.py "$out" --adaptive --save "$out/results.csv" --movie "$out/comparison.mp4"
python3 -m unittest discover -s scripts/tests -p test_hybrid_lab.py
```
