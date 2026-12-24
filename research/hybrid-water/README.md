# Water in flight in the lower mine

The [mine](../../rust/demo/README.md#opening-the-spillway) now tracks
water between the moment it leaves a jet or a moving timber and the
moment it reaches the floor or water surface. The upper outlet delivered
15.71 m³ from the lake in each hybrid run. Its first splash reached the
flooded passage 35–36 ticks after opening. The grid control deposited
the same stream directly on the grid as soon as the gate opened.

## Measurements

Each pair lists the grid control first. The last column gives the peak
number of live particles and the configured limit. See [results.csv](results.csv)
for frame times, volumes by source and the timing of the rack failure.

| Device | FPS | Median water update (ms) | Frame p95 (ms) | Peak / limit |
| --- | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 120.00 → 120.00 | 0.188 → 0.241 | 8.50 → 8.53 | 1,360 / 2,048 |
| Galaxy A16 | 50.57 → 49.94 | 1.506 → 1.852 | 23.64 → 23.72 | 733 / 1,024 |
| Galaxy S26 Ultra | 117.24 → 117.11 | 0.600 → 0.977 | 8.68 → 8.73 | 1,408 / 2,048 |

The [test scene](../../rust/demo/tools/hybrid_lab.gd) runs eight picks,
a timber jam, then a 6.5 s discharge from the side passage. Each run
renders 1,200 frames with one 60 Hz simulation tick per frame. FPS measures
wall-clock throughput. The water timer starts at the first through-cut
and includes CPU work and submission of visual updates. GPU rendering
contributes to the full frame time. A16 uses 0.75 render scale, the others
use 1.0. The slowest hybrid frame on A16 took 77.1 ms at the camera cut
to the spillway. The film uses separate captures aligned by tick.

The rack opened 0.28–0.47 s earlier with particles in these timing runs.
We measured one pair per device. Jolt contacts vary across runs and the
low profile samples fewer jets and wakes. Repeat with fixed budgets and
multiple trials to estimate the effect of water in flight on the jam.
These are local simulations. No network or save format changed.

## Transfer rules

[Chentanez and Müller](https://matthias-research.github.io/pages/publications/hfFluid.pdf)
describe combining a height field with particles for local detail.
The [mine outlets](../../rust/demo/mine/hybrid.gd) sample three sources.

- Each selected opening above the surface sends up to a fifth of its
  discharge into flight, capped at 450 ml per parcel. The grid takes
  the rest, including any share that cannot fit.
- The spillway draws from the same finite lake above a 2.65 m lip.
  Water that cannot enter flight stays in the lake.
- Moving debris can lift up to 75 ml per sample out of a wet cell.
  The cell keeps that volume if the particle pool is full.

The [Rust step](../../rust/voxel-core/src/destruction/flight.rs) integrates
ballistic motion, mixes horizontal velocity on landing and allows one
rebound. Godot draws the parcels in one MultiMesh. Foam and the continuous
water sheets carry no volume. The grid mediates forces on Jolt debris.
The model uses one surface per cell and omits particle collisions and
direct droplet impulses on rigid bodies.

At every tick the lake, grid and airborne water summed to 2,110,000,000 ml.
Each source also balanced emissions against returns and remaining flight.
All spillway water landed before the end. Some wake spray was still flying.
No request hit the limit during the normal trials. In a separate dry test
with three slots, the gate kept 105 excess requests in the lake. The
first landing occurred at tick 43 and all 7,683 ml returned to the grid.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-11-endurance/README.md#reproduce).
Use a current release extension for both platforms. Keep the two
devices awake, use a fresh install and leave the raw output outside Git.
Run the phones in sequence if they share the same host port.

```bash
set -e
out=$(mktemp -d)
lab=scripts/physics/hybrid_lab.py
godot --path demo --fixed-fps 60 --resolution 1280x720 --quit-after 3200 --script res://tools/hybrid_check.gd
capture_hybrid() (
    set -e
    local name="$1"
    shift
    for mode in grid hybrid; do
        python3 "$lab" "$out/${name}Timing" "$@" --trial "$mode"
    done
    for mode in grid hybrid; do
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
python3 scripts/physics/hybrid_report.py "$out" --save "$out/results.csv" --movie "$out/comparison.mp4"
python3 -m unittest discover -s scripts/tests -p test_hybrid_lab.py
```
