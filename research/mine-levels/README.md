# Underflow · Water in three stacked galleries

The [interactive mine](../../rust/demo/mine/levels.gd) places three
independent water surfaces at the same horizontal coordinates. A player
can dig through the two upper floors. The middle gallery starts dry,
above a flooded bottom gallery and below an upper reservoir.

The [Rust model](../../rust/voxel-core/src/destruction/mine_levels.rs)
uses one 32 × 12 grid per floor. The 210 wettable cells per grid have
a 0.5 m pitch. Each gallery owns its horizontal velocities, water volumes
and rock thickness. Each strike removes one layer inside a rectangular
footprint. The same thickness map supplies padded voxel data for the
render mesh and Jolt collision. A connection opens when the final
rock voxel disappears.

## Results

The sealed control and [cascade](ledger.csv) started with 100,800 L.
In the control the player removed only the top layer of each slab.
The middle gallery stayed dry for all 600 ticks. The lower pool
remained at its initial volume.

| Location | Start | Sealed after 20 s | Cascade after 20 s |
| --- | ---: | ---: | ---: |
| Upper | 84,000 L | 84,000 L | 21,836.561 L |
| Middle | 0 L | 0 L | 35,175.009 L |
| Lower | 16,800 L | 16,800 L | 39,129.784 L |
| Between floors | 0 L | 0 L | 4,658.646 L |

[Collision probes](probes.csv) measured the original surface, a 500 mm
recess after one strike and a clear shaft after two. The first six
cells opened at tick 72. At 102 the first 173.688 L reached the middle
floor. Water had to travel horizontally to feed the second opening,
8.5 m away. That opening at tick 285 first changed the lower volume
at tick 315. At tick 300 both shafts held falling water.

[Recovery tests](recovery.csv) stopped the game process immediately
after publishing a checkpoint at tick 87. The middle gallery was still
dry and 2,631.305 L were falling. The driver verified SIGKILL on Mac
and force-stop with process exit on Android. A fresh process loaded
the checkpoint and completed the remaining 513 ticks. The water ledger
at each tick and the snapshot hashes at all 11 checkpoints matched the
continuous run on all three devices. Capture runs also matched.
The film shows the sealed and continuous runs. The restart check ran
separately without image capture.

## Transport model and limits

At 30 Hz the core delivers the oldest packets, removes new outflow
from donor cells, then calls the existing [horizontal solver](../../rust/voxel-core/src/destruction/flood.rs)
on each floor. With head `h` in metres, cell area `A = 0.25 m²` and
`dt = 1/30 s`, each open cell sends

```text
out_ml = min(available_ml, round(0.62 × A × sqrt(2 × 9.81 × h) × dt × 1,000,000))
```

The coefficient is an experimental parameter. Each packet keeps its
donor floor, horizontal cell, age and volume. A 30-tick delay approximates
the fall across 5 m at fixed spacing. Transfers use integer millilitres.
The validation checks the total, each gallery, both queues and the
arrival of each batch exactly 30 ticks after departure. The [core tests](../../rust/voxel-core/tests/mine_levels.rs)
also compare individual cells and horizontal velocity fields after restores
at ticks 87 and 300, test vertically aligned cuts and reject damaged saves.

This is a bounded section with three fixed elevations. It does not yet
discover floors in arbitrary streamed caves. Vertical transfer assumes
free downward discharge. A partial cut retains a sealed hydraulic floor
at the original elevation. Recess storage, pressure in full galleries,
backflow, buoyancy and interacting debris remain open. The local save
stores the world and pending transfers. The user returns to the cutaway.
The falling ribbons and spray visualize transfers without adding water.

## Cost

[Uncaptured samples](runs.csv) measure 200 updates of three simulation
ticks each, one run per mode. The solver timer includes the binding and
ledger. Main-thread work includes that time, scheduled cuts, rebuilding
affected slabs, water uploads, spray and camera updates. The interval
timer also includes the wait for the next physics callback.

| Cascade on | Solver p95 per three ticks | Main-thread work p95 | Batch interval p95 |
| --- | ---: | ---: | ---: |
| Mac M5 Pro | 0.045 ms | 0.272 ms | 8.607 ms |
| Galaxy A16 | 0.514 ms | 3.141 ms | 26.322 ms |
| Galaxy S26 Ultra | 0.458 ms | 1.785 ms | 8.742 ms |

These samples characterize a small accelerated test. See the separate
[frame presentation study](../mine-pacing/README.md) for a real-time walk.
The previous Deep Shift scene and its checkpoint format remain available.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-support/README.md#reproduce).
Build both release extensions first. The original runs used Godot 4.8
on Mac and the same Godot 4.7.1 Android APK on both phones. Install
Pillow and FFmpeg for the comparison. The commands below use one
local port sequentially. Run the Android commands on disposable test
installs. Keep captures, device selectors, APKs and raw logs local.

```bash
set -e
cargo test --locked -p voxel-core --test mine_levels
python3 -m unittest discover -s scripts/tests -p test_levels_lab.py
out=$(mktemp -d)
lab=scripts/physics/levels_lab.py
profile=$(cd "$out" && pwd -P)
for phase in dig restore; do
    HOME="$profile" XDG_DATA_HOME="$profile" RV_SHIFT_PROFILE="$profile" RV_SHIFT_PHASE="$phase" \
        godot --headless --path demo --fixed-fps 60 --script "$PWD/scripts/physics/levels_walk.gd"
done
capture_underflow() (
    local name="$1"
    shift
    python3 "$lab" "$out/${name}Timing" "$@"
    python3 "$lab" "$out/$name" "$@" --film
)
phone_underflow() (
    local device="$2" pkg=org.rivenfjord.underflow
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/underflow.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    capture_underflow "$1" --device "$device"
)
python3 "$lab" "$out/underflow.apk" --export --godot "$GODOT_ANDROID"
phone_underflow A16 "$A16_DEVICE"
capture_underflow Mac
phone_underflow S26 "$S26_DEVICE"
python3 scripts/physics/levels_report.py "$out" --save "$out/tables" --movie "$out/comparison.mp4"
```
