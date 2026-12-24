# Ore updates on three devices

Seven strikes in [AU 07](../ore-collapse/README.md) removed 277 cells
and credited 206 gold cells in every timing run. The A16 missed a
33.3 ms frame budget around four of the original seven strikes.
The revised path stayed below that threshold at all seven strikes
in the left-first run. All 21 strike windows across the three optimized
A16 runs stayed under 33.3 ms.

## What changed

The [cube mesher](../../rust/voxel-gdext/src/meshers.rs) supplies
both the visible mesh and the collision triangles from one set of
indexed CPU surfaces. Previously the [vein](../../rust/demo/mine/vein.gd)
requested a triangle mesh from the uploaded Godot mesh. This could
make a pick stroke wait on the renderer. The new path preserves
the volume, material slots, triangle order and 20 cm cell size.
It still rebuilds the small 28 × 15 × 13 volume synchronously.

The [mine](../../rust/demo/mine/mine.gd) draws the pick, dust, chips
and several views of the work face under a loading cover during the
existing terrain settling period. The extra view from the bridge matters.
On Mac the renderer requested one more shader specialization while
approaching the seam. After preparing that view the count stayed
constant on the approach. The cover hides these draws from the player.
Their cost is part of startup.

## Results

[All timings](results.csv) use a 1280 × 720 viewport and the same camera
path, with 75% 3D scale on A16 and full scale elsewhere. The table uses
the left-first collapse. Strike and mesh-plus-shape costs are medians
over seven edits. The frame window includes the strike frame and the
next three frames, so it captures the first visible particle draw.

| Device | Strike ms, before → after | Mesh and shape ms | Worst frame near any strike, ms | Frames/s |
| --- | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 11.61 → 5.33 | 11.49 → 5.11 | 13.45 → 8.70 | 120.14 → 120.57 |
| Galaxy A16 | 30.12 → 17.82 | 29.60 → 17.24 | 94.71 → 27.07 | 53.28 → 59.85 |
| Galaxy S26 Ultra | 16.58 → 12.24 | 16.20 → 11.81 | 58.85 → 18.01 | 116.09 → 118.85 |

On A16 the CPU triangle change alone reduced median strike time to
14.06 ms. The longest frame in the first strike window still took
98.30 ms. With preparation it took 22.44 ms. Across the full 840-frame
run the count over 33.3 ms fell from 16 to one. The remaining 36.78 ms
frame occurred five ticks before strike five. The p95 frame time
changed less, from 24.30 to 23.71 ms. Setup took 25.77 s before and
26.28 s after, including terrain generation.

The [probe](../../rust/demo/tools/ore_lab.gd) uses one fixed 60 Hz
physics step per frame. Frames/s measures wall-clock replay throughput.
The video uses separate matching captures at 20 fps. Bars show frame
times from runs without recording. This is one run per mode per device.
Startup, cache state and device clocks vary between launches. The
differences between the CPU-only change and the final version include
that variation. The measurements cover this vein and approach only.

* `legacy` replays the old mesh readback and skips underground preparation.
* `paired` shares triangles with collision and skips preparation.
* `ore` uses both changes. The left post breaks first.
* `held` keeps both supports. `reverse` breaks the right post first.

In the control with intact supports, all 18 rocks stayed in place.
Breaking the posts in either order released the same 25 bodies and
all 18 rocks fell over a metre. Their final poses vary.

The first two controls came from the same probe before tuning the
preparation views, which both controls bypass. The final three modes
ran after that tuning. The [smoke test](../../rust/voxel-gdext/smoke_test/mesher_api.gd)
compares both material slots and all vertex arrays with greedy meshing on
and off. The empty case clears both resources.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-11-endurance/README.md#reproduce).
Use a current release extension for both platforms. Keep the two
devices awake, use a fresh install and leave the raw output outside Git.
Run the phones in sequence if they share the same host port.

```bash
set -e
out=$(mktemp -d)
lab=scripts/physics/ore_lab.py
capture_ore() (
    set -e
    local name="$1"
    shift
    for mode in legacy paired ore held reverse; do
        python3 "$lab" "$out/${name}Timing" "$@" --trial "$mode"
    done
    for mode in legacy ore; do
        python3 "$lab" "$out/$name" "$@" --trial "$mode" --film
    done
)
capture_ore Mac
python3 "$lab" "$out/ore.apk" --export --godot "$GODOT_ANDROID"
run_ore() (
    set -e
    local device="$2" pkg=org.rivenfjord.ore
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/ore.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    capture_ore "$1" --device "$device"
)
run_ore A16 "$A16_DEVICE"
run_ore S26 "$S26_DEVICE"
python3 scripts/physics/ore_performance.py "$out" --save "$out/results.csv" --movie "$out/comparison.mp4"
python3 -m unittest discover -s scripts/tests -p test_ore_lab.py
```
