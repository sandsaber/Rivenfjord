# A timber jam in the lower mine

[Open the lake](../../rust/demo/README.md#jamming-the-rack) above eight
loose sleepers and four stone chips. Can the flood carry timber into
the bars, build a head difference and break the pins? How much water
gets through if the bars hold?

## Results

All nine timing runs use the same eight pick rays, five-layer wall,
initial lake volume and fixed 60 Hz simulation. An empty rack passes
89.90 m³ in the main line during the 24 s replay. With debris, about
3.8 m³ passed by step 510 versus 8.04 m³ without debris. Both sets of
pins were still intact at that point.

[Timing results](results.csv) use the first through-cut as time zero
for jam and release. A jam requires at least two sleepers near the
rack, contact with a bar and an estimated open width below 3 m.

| Device | Jam s | Release s | Level drop m | Main flow before → after m³/s | Reinforced → standard total m³ |
| --- | ---: | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 5.82 | 8.03 | 0.469 | 2.77 → 5.21 | 68.41 → 85.89 |
| Galaxy A16 | 5.80 | 8.02 | 0.469 | 2.77 → 5.15 | 72.23 → 86.08 |
| Galaxy S26 Ultra | 5.82 | 8.28 | 0.455 | 2.90 → 5.17 | 72.68 → 86.07 |

The flow averages cover the second before the release sample and
seconds two to three after it. The net counters include reverse flow.
Five sleepers seen at the rack later crossed one metre downstream
on each standard run. None crossed in the reinforced runs. The largest
downstream movement of a stone chip in the standard runs was 4.36–4.70 m.
The volume checks across the lake, both branches and the downstream
section closed to the millilitre at each sample.

## Model and controls

The [Rust step](../../rust/voxel-core/src/destruction/flood.rs) samples
the existing 50 cm water grid along each rigid body. Each point receives
buoyancy from its immersed volume, vertical damping and quadratic drag
from relative horizontal velocity. The opposite horizontal drag impulse
updates the sampled water velocity. Overlapping points share the cell's
inertia. Godot applies forces at the sample offsets, so Jolt also sees
torque. The same step covers released roof pieces in normal play.
The earlier [flood probe](../mine-flood/README.md) keeps the original
uncoupled setup as a baseline.

The [catcher](../../rust/demo/mine/debris_rack.gd) projects nearby
timber bounds onto ten half-metre lanes at 11 m. The projected thickness
restricts the existing porous flux. It follows the moving bodies after
failure. The open width is a diagnostic using 0.75 m as the reference
blockage depth. The actual solver uses the individual lane heights.
This approximation does not resolve every gap or displace the water
volume occupied by solids.

For each lane of width *w* and blockage height *b*, the force from
a water depth *h* is `ρ g w a (h − a/2)` with `a = min(h, b)`.
The model subtracts downstream force from upstream force. The
positive load reaches the pins only while a sleeper contacts a bar.
It passes through a 0.16 s exponential filter. Both the instantaneous
and filtered loads must exceed the pin limit. Jolt takes over the
released bars, which receive pressure while still near the rack.
The 11.9 kN standard and 90 kN reinforced settings are gameplay
parameters. This simplified local model has no calibration for actual
structures, no network authority and no persistence.

* The [pressure check](../../rust/demo/tools/jam_check.gd) tests low
  pressure, missing contact, a short load spike, 30 s at equal head
  and restored pressure. It isolates the pin rule from Jolt.
* The [scene probe](../../rust/demo/tools/jam_lab.gd) records load and
  contact at release, timber identities, discharge, head and conserved
  volumes. The [validator](../../rust/scripts/physics/jam_report.py)
  checks that the head falls and flow increases after failure.

## Related work

[Solenthaler et al., section 4.3](https://matthias-research.github.io/pages/publications/SPHShallow.pdf#page=4)
describe immersion and relative-velocity forces on rigid objects.
This implementation applies those ideas to the existing regular grid.
[Follett, Schalko and Nepf](https://doi.org/10.1029/2020GL089346)
study the relation between log packing, drag and upstream water rise.
Here Jolt supplies the moving geometry, and the projected lanes give
a coarse estimate of the blocked section. A possible next test is
[Chentanez and Müller's hybrid approach](https://matthias-research.github.io/pages/publications/hfFluid.pdf#page=6)
to local spray and foam at the release front. The current spray is visual.

## Frame timing

| Device | Frames/s with release | Frame p95 ms | Worst ms | Median wet update ms |
| --- | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 120.42 | 8.65 | 14.24 | 0.36 |
| Galaxy A16 | 50.54 | 23.54 | 72.06 | 1.49 |
| Galaxy S26 Ultra | 118.18 | 8.80 | 36.81 | 0.81 |

Each device ran one timing pass per mode. The A16 peak occurred
at the opening view. The wet update includes CPU coupling, the water
step and texture submission. The Jolt step and GPU rendering run
separately. Frames/s measures fixed-step replay throughput. The viewport
is 1280 × 720, with 75% 3D scale on A16 and full scale elsewhere.
Separate captures provide the 20 fps movie. The gauges follow each
recording, while the final numbers use the timing passes. Motion can
vary between launches.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-11-endurance/README.md#reproduce).
Use a current release extension for both platforms. Keep the two
devices awake, use a fresh install and leave the raw output outside Git.
Run the phones in sequence if they share the same host port.

```bash
set -e
out=$(mktemp -d)
lab=scripts/physics/jam_lab.py
godot --headless --path demo --script res://tools/jam_check.gd
capture_jam() (
    set -e
    local name="$1"
    shift
    for mode in empty braced break; do
        python3 "$lab" "$out/${name}Timing" "$@" --trial "$mode"
    done
    for mode in braced break; do
        python3 "$lab" "$out/$name" "$@" --trial "$mode" --film
    done
)
capture_jam Mac
python3 "$lab" "$out/jam.apk" --export --godot "$GODOT_ANDROID"
run_jam() (
    set -e
    local device="$2" pkg=org.rivenfjord.jam
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/jam.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    capture_jam "$1" --device "$device"
)
run_jam A16 "$A16_DEVICE"
run_jam S26 "$S26_DEVICE"
python3 scripts/physics/jam_report.py "$out" --save "$out/results.csv" --movie "$out/comparison.mp4"
python3 -m unittest discover -s scripts/tests -p test_jam_lab.py
```
