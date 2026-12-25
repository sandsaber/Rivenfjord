# Deep Shift · Preparing chunks before a crossing

The [playable mine](../../rust/demo/mine/shift.gd) now prepares the next
two chunks while the player moves. A [Rust worker](../../rust/voxel-core/src/destruction/mine.rs)
generates voxel data and meshes. Godot can install a prepared chunk as
soon as it enters the active window. The [original on-demand path](../streamed-mine/README.md)
still handles missed predictions and late or invalid results.

## Results

[Two runs per policy on each device](runs.csv), in opposite orders.
The table pools 38 crossings and 600 simulation batches per policy and
device. Times in milliseconds show on-demand loading → prefetch.

| Device | Main-thread work at a crossing, mean | Crossing interval, mean | Route interval p95 | Longest interval |
| --- | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 5.80 → 3.94 | 9.06 → 8.39 | 9.32 → 9.30 | 11.87 → 10.25 |
| Galaxy A16 | 18.83 → 14.54 | 24.08 → 22.61 | 33.40 → 33.52 | 41.25 → 37.58 |
| Galaxy S26 Ultra | 11.47 → 7.91 | 12.50 → 9.53 | 13.29 → 9.16 | 17.32 → 16.58 |

On S26 Ultra, [crossings](crossings.csv) over 10 ms fell from 32 to
13 out of 38. Both run pairs improved route p95. On A16 the largest
main-thread batch fell from 23.98 to 20.55 ms. The longest staging step
alone cost 15.11 ms. The full route still had 42 intervals above
33.333 ms with prefetch and 38 without it. A16 needs more work.
On Mac, crossing work fell in both pairs, while the route p95 moved
by only 0.022 ms. The table uses the final Mac runs after compilation
and the smoke suite had finished. An earlier pilot during the build
also showed lower crossing work (3.78 → 2.48 ms) with little change
in interval p95 (9.19 → 9.32 ms).

The [pooled measurements](summary.csv) count the complete route so
that preparing a chunk early cannot hide a stall in a preceding batch.
The main-thread timer covers the window update, scheduled cuts, water
steps and display updates. The interval also includes the wait for the
next physics callback. The lab advances three 30 Hz steps per batch for
the first half and nine for the second half. It runs with a fixed Godot
time step and measures wall time separately. These are replay intervals.
The experiment does not measure uncapped gameplay FPS.

The window timer includes preparation, teardown and activation. Scenery
time covers decoration construction. Terrain time includes polling,
conversion to Godot resources and synchronous mesh and shape builds
during window updates. Staging includes the work on a detached chunk.
Those timers overlap. They exclude worker CPU time and GPU duration.
Setup includes the first synchronous load. Two repetitions show the
direction of the observed change on this route, with limited evidence
about longer sessions or thermal effects.

## Ownership and trade-offs

1. The last nonzero movement along the rail predicts the next band.
   Camera jumps and reversals can exhaust the available lead time.
   The route used 34 of 38 incoming pages from prefetch on each pass.
   The two immediate reversals at ticks 45 and 177 used the synchronous path.
2. One persistent worker accepts at most one outstanding job per mine.
   Each request copies the sparse cuts and cube mesher settings. The
   worker reconstructs the padded 18³ buffer and builds CPU surfaces.
   No Godot object crosses the thread boundary. Shutdown disconnects
   the queue and joins the worker.
3. The [binding](../../rust/voxel-gdext/src/mine_stream.rs) polls without
   waiting. The main thread creates a mesh and a concave shape from the
   same triangles. It dresses at most one detached chunk per update.
   The mine retains its fixed palette and opaque shader throughout a run.
4. Four to six active chunks own gameplay collision. Up to two additional
   detached chunks consume memory. The route prepared 42 chunks per run
   and discarded eight unused predictions. No claim about lower total
   memory or energy follows from the main-thread timings.
5. Every edit invalidates outstanding tickets for its affected chunks
   and their one-cell border, including absent neighbours. The core
   checks the ticket at collection and again at activation. A failed
   claim leaves the dirty bit set for a fresh build. The transfer never
   expands the editable region. Snapshot data excludes the worker and
   tickets. A restored mine cannot accept a node from a previous world.

## Checks

The [Rust tests](../../rust/voxel-core/tests/streamed_mine.rs) cover
stale halos, delayed delivery across restore, double claims and teardown
with work pending. The [Mac walking test](../../rust/scripts/physics/shift_walk.gd)
cuts a seam after two detached chunks arrive. It requires one rejection
and one successful claim. Padded cells, mesh arrays and collision faces
must match a fresh build on both sides.

The [device driver](../../rust/scripts/physics/shift_lab.py) replays
the same input and camera sequence. It checks all 1,800 ticks against
the resident control and compares loaded masks, damage, water, both
falling spans, checkpoint hashes and pedestrian and cart clearance.
[Process recovery](restarts.csv) covered a partial write and a committed
snapshot at tick 378 on all three devices.

Video capture repeats the two policies separately from timing.
The chart shows the mean main-thread time for each batch across the two
uncaptured runs, with an independent vertical scale per device. The
[image check](images.csv) compares 300 decoded JPEG pairs per device.
The mean absolute RGB error was below 0.05 on a 0–255 scale for each
device. Only 14 frames per device were pixel-identical. This check
complements the exact geometry comparison in the seam test.

## Next test

Separate the cost of attaching the Jolt shape, lights and carts to the
scene on A16. Measure the wait for physics and display presentation on
a sustained walk before increasing the lookahead distance.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-support/README.md#reproduce).
Build both release extensions first. The original runs used Godot 4.8
on Mac and the same Godot 4.7.1 Android APK on both phones. Install
Pillow and FFmpeg for the comparison. The commands below use one
local port sequentially. Run the Android commands on disposable test
installs. Keep captures, device selectors, APKs and raw logs local.

```bash
set -e
cargo test --locked -p voxel-core --test streamed_mine
python3 -m unittest discover -s scripts/tests -p test_shift_lab.py
out=$(mktemp -d)
lab=scripts/physics/shift_lab.py
python3 "$lab" "$out/walk" --walk
capture_deepshift() (
    local name="$1"
    shift
    python3 "$lab" "$out/${name}Timing" --prefetch "$@"
    python3 "$lab" "$out/$name" "$@" --prefetch --film
)
phone_deepshift() (
    local device="$2" pkg=org.rivenfjord.deepshift
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/deepshift.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    capture_deepshift "$1" --device "$device"
)
python3 "$lab" "$out/deepshift.apk" --export --godot "$GODOT_ANDROID"
phone_deepshift A16 "$A16_DEVICE"
capture_deepshift Mac
phone_deepshift S26 "$S26_DEVICE"
python3 scripts/physics/shift_prefetch.py "$out" --save "$out/tables" --movie "$out/comparison.mp4"
```
