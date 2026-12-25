# C5 · Rendered confirmation in two scenes

The shared local pass changed median paired elapsed time by less
than 0.7% in either direction in every scene and device pair. Neither
shared dispatch nor adaptive selection passed the [adoption test](protocol.md).
Keep independent local updates as the comparison baseline. See the
[research note](findings.md) for all five experiments.

## Results

Median milliseconds through the last draw. The final two columns compare
shared against independent within each matched order. Positive savings
mean the shared run finished sooner. A difference of medians can have
a different sign from the median paired difference.

| Device | Scene | Full | Independent | Shared | Adaptive | Shared saving | Wins |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Mac M5 Pro | Castle | 331.998 | 331.998 | 332.007 | 332.033 | +0.005% | 7/12 |
| Mac M5 Pro | Mine | 332.250 | 332.139 | 332.295 | 332.245 | −0.031% | 4/12 |
| Galaxy A16 | Castle | 1338.263 | 1411.707 | 1404.515 | 1357.486 | +0.673% | 6/12 |
| Galaxy A16 | Mine | 881.271 | 890.442 | 893.899 | 895.005 | −0.470% | 5/12 |
| Galaxy S26 Ultra | Castle | 336.743 | 336.316 | 336.854 | 337.017 | −0.573% | 5/12 |
| Galaxy S26 Ultra | Mine | 333.415 | 333.707 | 333.673 | 334.050 | +0.208% | 7/12 |

On A16 the castle's shared saving ranged from −29.08% to +20.55%.
Adaptive saved 5.34% against shared there, but won only 9 of 12 pairs
and saved 3.56% against independent. The [paired comparisons](comparison.csv)
include p95 and first opening latency, all outliers and the pass flag.
The three processes per device give limited evidence about run variance.

### Where CPU time went

The following medians cover the 40 solves, including the checkpoint and
selection cost, before passage publication, instance generation and draw
waits. Units are milliseconds. These measurements do not predict frame
rate. The same 38,034,560 bytes of face records were submitted in each
castle run, and 2,989,312 bytes in each mine run after setup.

| Device | Scene | Full | Independent | Shared | Adaptive |
| --- | --- | ---: | ---: | ---: | ---: |
| Mac M5 Pro | Castle | 48.184 | 6.223 | 6.048 | 6.375 |
| Mac M5 Pro | Mine | 30.053 | 3.175 | 3.182 | 3.414 |
| Galaxy A16 | Castle | 230.757 | 28.454 | 27.773 | 29.809 |
| Galaxy A16 | Mine | 144.231 | 15.195 | 14.796 | 16.302 |
| Galaxy S26 Ultra | Castle | 98.969 | 12.117 | 11.755 | 12.182 |
| Galaxy S26 Ultra | Mine | 71.267 | 6.713 | 6.707 | 7.196 |

All 288 timed sequences and the separate captures reproduced the reference
state rows and passage outcomes. All processes agreed on the checkpoint
bytes for each scene. The archive used 6,153 bytes for the castle and
1,363 for the mine. The [C3 discrepancy](../c3-sluice/README.md) concerns
a different water model and remains open.

## What the comparison covers

The [driver](../../rust/demo/tools/combined_lab.gd) runs the existing
64³ castle and mine inputs, then adds four close/reopen cycles at the
passage and eight quiet updates. The [C4 selector](../c4-policy/README.md)
uses its original slab calibration in each launch. All four policies
use the same vertical fall rule and two-basin water model. Jolt tests
clearance against boxes built from the collision columns. It does not
integrate the falling tower in this experiment.

The [state ledger](state.csv) records the first six steps before the
checkpoint, a replay through landing, a second impact on the castle and
the changing drain in the mine. On step 6 the castle has 3,535 free
cells and the mine has 264. Both land on step 15. The second castle
impact dislodges 3,151 cells on step 19. Water totals 33,000,000 ml
across the two basins. The final receiving volumes are 16,500,000 ml.

The first process saves the grid, both water volumes and the tick in
an RCG1 packet for each scene. The next two processes receive those
packets through the runner. They reject a repeated edit and compare
their remaining steps with a continuous full replay. Separately, each
timed run encodes and loads a fresh world at the same mid-fall boundary.
This charges reconstruction to the comparison. The input transfer and
process startup stay outside the timer. The [API guide](../../doc/source/mine.md#combined-replay-checkpoints)
describes the format. This is a local restart check. The separate
[B2 experiment](../rift-eviction/README.md) covers server eviction
and unacknowledged edits.

## Measurement boundaries

The [protocol](protocol.md) fixes three independent launches and four
paired orders in each. Four observations share each fit. The unit is a
complete 40-step sequence from the start of the loop through post-draw,
including waits. The [run table](runs.csv) also gives cold setup, owner
work, total solve time including the checkpoint, submitted bytes and
the grid's own buffer estimate. The estimate excludes Jolt, graphics
allocations and transient scratch memory. The [model table](model.csv)
lists the separate fit and transition estimates. Schedule digits 0, 1
and 2 mean full, independent local and shared local. Calibration and
capture are excluded from elapsed times.

A post-draw interval includes waiting and does not measure screen
presentation or GPU time. The first opening measures work through
post-draw on step 10 in the castle and step 19 in the mine. The earlier
mine breach passes water through a narrow channel before the probe fits.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-support/README.md#reproduce).
Use the Mac release extension and Android arm64 build. We used Godot 4.8
on Mac and 4.7.1 on both phones. Use fresh output directories and
disposable installs. Set device selectors locally. Run each suite in
order so runs 1 and 2 can read run 0's snapshots. Pillow and FFmpeg are
needed for the movie. Keep packages, trace files and video local.

```bash
set -e
cargo test --locked -p voxel-core --test grouping
out=$(mktemp -d)
lab=scripts/physics/combined_lab.py
capture_pair() (
    name="$1"
    shift
    python3 "$lab" "$out/${name}Timing" "$@"
    python3 "$lab" "$out/$name" "$@" --film
)
capture_pair Mac
python3 "$lab" "$out/app.apk" --export --godot "$GODOT_ANDROID"
device_pair() (
    pkg=org.rivenfjord.combined
    device="$2"
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/app.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    capture_pair "$1" --device "$device"
)
device_pair A16 "$A16_DEVICE"
device_pair S26 "$S26_DEVICE"
python3 scripts/physics/combined_report.py "$out" --save "$out/tables" --movie "$out/comparison.mp4"
python3 -m unittest discover -s scripts/tests -p test_combined_lab.py
```
