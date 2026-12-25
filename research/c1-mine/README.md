# C1 · A wet collapse in Deep Shift

Local updates rebuilt **21 pages instead of 176** for the same 11 edits.
Both local policies produced the same geometry, water and passage results.
The [six orders](dispatch.csv) disagree on whether reading the changed
columns in one pass is faster than processing them separately. Keep the
interactive scene on its direct dig path.

## What changed

The [replay](../../rust/demo/tools/mine_updates.gd) first opens a route
for the lake. Tick 62 repeats a brush without awarding more material or
publishing a page. Removing one timber post leaves the first span standing.
Water reaches the span before tick 300. Removing four voxels from the
other post above floor level releases it without opening a new bed cell.

At tick 312 the span still has 2.416 m of clearance. The Rust test
restores the simulation here. Flow across the seam drops from 52,697 ml
on tick 300 to 3,694 ml on tick 330. The cart and walker can no longer
pass. The control with the same post left intact demonstrates that
the falling span changes flow before the next brush. The bypass opens
on tick 362 and the second span drops on tick 422.

All 480 [state rows](flow.csv), 18 pairs of Jolt clearance checks and
17 [geometry and snapshot checks](audit.csv) agreed across policies and
devices. The lake retained 53,760 L throughout, including 5,037.431 L
in the side gallery at the end. Water and field IDs are compact diagnostics.
The [Rust tests](../../rust/voxel-core/tests/mine_updates.rs) also compare
the published page bytes and surface values directly and exercise an
unloaded seam, two edits before a tick and a rejected clock advance.

## Measurements

Each entry is the sum of main-thread update time in milliseconds over
the 11 frames with actual edits. It includes both simulation ticks,
mesh and collision publication, and preparing the water texture.
The [event table](events.csv) separates brush and publication time.
The [run table](runs.csv) includes initialization and draw intervals.

| Device | Full | Independent | Shared |
| --- | ---: | ---: | ---: |
| Mac M5 Pro | 145.105 | 17.110 | 17.047 |
| Galaxy A16 | 552.049 | 139.806 | 127.533 |
| Galaxy S26 Ultra | 374.274 | 69.799 | 64.723 |

Each policy ran once per device in the same order, with timing and film
in separate processes. The Mac also ran workspace checks during testing.
Android retained display waits. On A16 the independent and shared runs
took 5.531 and 5.632 seconds through the last draw. Faster edited frames
alone do not establish a faster run. The two local policies copied
122,472 input bytes per run versus 1,026,432 for full, counting one
18³ byte array per page after setup. These counts exclude mesh arrays
and GPU transfers. RSS includes Godot and rendering. At 2–53 samples
per run it can miss peaks.

The [protocol](protocol.md) isolates the brush with 32 replicas and all
six orders. The difference below is shared minus independent wall time
in microseconds per batch of 32 × 12 brush calls, including allocation
and binding overhead. Quartiles use linear interpolation.

| Device | Median | Middle 50% | Shared faster |
| --- | ---: | ---: | ---: |
| Mac M5 Pro | −2 | −3 to +1.25 | 4/6 |
| Galaxy A16 | −93 | −330 to +36 | 4/6 |
| Galaxy S26 Ultra | +5 | −77.25 to +128.5 | 3/6 |

The [implementation](../../rust/voxel-core/src/destruction/mine.rs)
keeps the normal water step in every rendered run. The full baseline
reconstructs the hydraulic bed, revisits both supports and republishes
all resident pages after each edit. Both local variants derive invalidation
from exactly the same ephemeral column list. Page data feeds both the
mesh and its Jolt shape. This experiment measures dependency tracking
in a resident map. Streaming, load redistribution between arbitrary
members and sustained device power need separate controls.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-support/README.md#reproduce).
Use a Mac release extension in `demo/bin` and an Android arm64 release
build. The measurements used Godot 4.8 on Mac and 4.7.1 on Android.
Set the device selectors and Android export executable locally. Use
disposable installs. Pillow and FFmpeg are needed only for the movie.
Keep captures, packages and device logs local.

```bash
set -e
cargo test --locked -p voxel-core --test mine_updates --test streamed_mine
out=$(mktemp -d)
lab=scripts/physics/mine_updates.py
capture_pair() (
    name="$1"
    shift
    python3 "$lab" "$out/${name}Timing" "$@"
    python3 "$lab" "$out/$name" "$@" --film
)
capture_pair Mac
python3 "$lab" "$out/app.apk" --export --godot "$GODOT_ANDROID"
device_pair() (
    pkg=org.rivenfjord.coupled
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
python3 scripts/physics/mine_updates_report.py "$out" --save "$out/tables" --movie "$out/comparison.mp4"
python3 -m unittest discover -s scripts/tests -p test_mine_updates.py
```
