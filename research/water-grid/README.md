# Adaptive water grid in the lower mine

The [mine demo](../../rust/demo/README.md#opening-the-spillway) can
replace four quiet 0.5 m columns with a single 1 m control volume.
Use `--adaptive-grid` to enable it. The original uniform grid remains
the default.

## Results

The adaptive step took about 29–33% more CPU time on this route. The
number of control volumes fell from 864 to 711 at the calmest sample,
a reduction of 17.7%. Averaged across all samples the reduction was
about 6%. We measured one timing pair per device. The small differences
in frame rate do not establish a sustained change.

| Device | Median grid step (µs) | Median water update (µs) | FPS | Mean / max depth difference (mm) |
| --- | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 22 → 29 | 124 → 134 | 120.13 → 120.07 | 0.166 / 4.188 |
| Galaxy A16 | 211 → 272 | 849.5 → 933 | 53.92 → 53.04 | 0.169 / 4.940 |
| Galaxy S26 Ultra | 94 → 125 | 393.5 → 413 | 117.97 → 117.88 | 0.166 / 4.188 |

The [measurements](results.csv) list the uniform run first. Within each
device pair, the arrival gauge triggered at the same tick in both modes.
That was tick 917 on Mac and S26 Ultra and tick 918 on A16, which uses
fewer spillway parcels. At every tick the sum of water in the lake,
on the grid and in flight matched the starting volume exactly.

The largest difference between the two runs in cumulative net flow
past the sill was 11,172 ml. For each run separately the cumulative flow
matched the volume downstream to the millilitre at every sample. The
Rust channel test also checks every cell over 1,200 ticks, including
sections through the middle and along the edge of a merged block.

## Still water without Godot

The [Rust example](../../rust/voxel-core/examples/water_grid.rs) alternates
the order of uniform and adaptive batches on a flat, fully wet grid.
It discards two warm-up pairs and reports the median per step over
ten batch pairs. Every step returns the same dense outputs as the mine.
Run `cargo run --locked --release -p voxel-core --example water_grid`
from `rust/`. The following measurements are from the Mac.

| Grid | Coarse and fine volumes | Uniform (µs) | Adaptive (µs) |
| --- | ---: | ---: | ---: |
| 32 × 48 | 612 | 12.56 | 19.27 |
| 128 × 128 | 4,852 | 127.11 | 206.89 |
| 256 × 256 | 17,908 | 511.71 | 844.26 |

Even at 256 × 256 with 73% fewer control volumes, the adaptive step
took longer. Tunnel geometry alone cannot explain the slowdown. Isolate
classification and reconstruction in separate experiments before
changing defaults.

## Method

The [Rust solver](../../rust/voxel-core/src/destruction/flood.rs) considers
aligned 2×2 patches and the eight fine neighbours sharing their edges.
They must have the same bed elevation, no rubble, at least 3 cm of water
and no pinned cells. The depth at each sample must be within 4 mm of the
first corner and both velocity components within 0.20 m/s. An existing
block can stay merged up to 8 mm and 0.30 m/s. A new wall, dry edge or
pinned cell overrides those thresholds immediately.

The [drain](../../rust/demo/mine/drain.gd) pins the breach jet, the
spillway landing area and immersed debris samples. The landing area
stays fine until the last airborne parcel returns. Field crests also
prevent merging around the rubble and the timber rack.

A block has one level for the pressure calculation. The solver skips
its four internal faces, keeps the eight fine perimeter segments and
uses the distance between volume centres for the pressure gradient.
The same signed integer transfer debits one side and credits the other.
The solver redistributes the result across four output cells to within
one millilitre. It reconstructs the internal fluxes from the local
balance and boundary flows. This keeps sections through a block
consistent with the change in stored water.

The host still supplies full arrays and gets fine depths, velocities,
fluxes and the original surface texture. The fine output is needed
for debris and rendering. Fewer control volumes do not reduce the
allocated grid or texture sizes in this version.

## Test route

The [lab](../../rust/demo/tools/grid_lab.gd) starts dry. Three spillways
open for six seconds and then close. A stone sill occupies seven of ten
columns across the main channel. The water can pass through the porous
sill, over it, through the gap or through the bypass. Eight pick strikes
begin at 19.5 seconds and the second opens the wall. The test uses a
fixed obstruction to isolate grid differences from rigid body variation.

Each run advances 1,800 ticks at 60 Hz. The report samples water depth
and cell layout every six ticks and at the end. Depth error includes
each fine column wet in either run. The arrival gauge is at 21 m and
triggers above 5 cm. The grid timer covers the solver and binding. The
water timer also includes inlets, particles and publication. FPS measures
the full run including instrumentation. Recordings run separately at
1280 × 720, with 75% render scale on A16 and full scale elsewhere.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-11-endurance/README.md#reproduce).
Use a current release extension for both platforms. Keep the two
devices awake, use a fresh install and leave the raw output outside Git.
Run the phones in sequence if they share the same host port.

```bash
set -e
out=$(mktemp -d)
lab=scripts/physics/grid_lab.py
capture_grid() (
    set -e
    local name="$1"
    shift
    for mode in uniform adaptive; do
        python3 "$lab" "$out/${name}Timing" "$@" --trial "$mode"
    done
    for mode in uniform adaptive; do
        python3 "$lab" "$out/$name" "$@" --trial "$mode" --film
    done
)
capture_grid Mac
python3 "$lab" "$out/grid.apk" --export --godot "$GODOT_ANDROID"
run_grid() (
    set -e
    local device="$2" pkg=org.rivenfjord.gridlab
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/grid.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    capture_grid "$1" --device "$device"
)
run_grid A16 "$A16_DEVICE"
run_grid S26 "$S26_DEVICE"
python3 scripts/physics/grid_report.py "$out" --save "$out/results.csv" --movie "$out/comparison.mp4"
python3 -m unittest discover -s scripts/tests -p test_grid_lab.py
```
