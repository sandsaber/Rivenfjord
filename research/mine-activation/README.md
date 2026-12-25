# Deep Shift · Activating prepared chunks

The [playable mine](../../rust/demo/mine/shift.gd) prepares Jolt collision
shapes before the player reaches a chunk. It also reuses stationary
scenery and the last two terrain shapes on immediate reversals.
The [prefetch implementation](../mine-prefetch/README.md) remains the
control. Both paths use the same Rust worker, lighting, water, camera,
terrain edits and four to six live chunks.

## What improved

Each device ran the control, the new policy twice, then the control
again in separate processes. The [pooled results](summary.csv) cover
38 crossings and 600 simulation batches per device and policy. Times
in milliseconds show the control and the new policy respectively.

| Device | Mean main-thread work at crossings | Main-thread p95 over the route | Route interval p95 | Longest interval |
| --- | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 3.73 → 1.75 | 3.54 → 3.27 | 9.26 → 9.29 | 9.88 → 9.90 |
| Galaxy A16 | 13.64 → 8.05 | 13.99 → 12.78 | 33.55 → 33.43 | 56.21 → 36.68 |
| Galaxy S26 Ultra | 8.14 → 3.79 | 7.40 → 6.41 | 9.56 → 8.69 | 16.76 → 10.94 |

A16 crossing work fell by 41%. Both [run pairs](runs.csv) improved.
The [crossing intervals](crossings.csv) averaged 23.37 → 22.87 ms.
The route still had 38 intervals over 33.333 ms, down from 40.
The single 56.21 ms outlier in the control occurred away from a crossing.
Two pairs cannot establish that warming shapes eliminates those outliers.
On S26 Ultra, crossings over 10 ms fell from ten to zero out of 38.

The CPU timer covers window changes, scheduled edits, water and display
updates. It excludes the separate worker. The interval includes waiting
for the next physics callback. Each run advances three ticks per batch
for 150 batches, then nine per batch for another 150. Setup, diagnostics,
crash recovery and capture run outside the route timings. This accelerated
replay measures the cost of crossing a boundary. A sustained walk with
frame presentation timestamps is still needed to explain A16 pacing.

## Where the time went

A [separate probe](activation.csv) attaches terrain nodes, their Jolt
shapes, fixtures and lights in sequence. It changes attachment order,
so only the diagnostic rows use this method. In the A16 control,
attaching prepared terrain shapes accounted for 128.11 ms over the route.
Fixtures took 1.83 ms and attaching lights with their halos took 1.42 ms.
The probe excludes shape builds during later edits and synchronous
fallbacks. It measures attachment CPU time, leaving shading cost unmeasured.

The new policy moved most shape creation to earlier batches. The same
probe spent 0.89 ms attaching terrain shapes and 165.74 ms warming
them. Speculation has a cost. In each measured run 40 shapes were warmed
and 34 prepared pages entered the scene. The most expensive warm step
on A16 took 10.90 ms. No batch both builds scenery for a newly staged
chunk and warms a shape. Across the two timed A16 runs, scenery creation
and reuse took 250.44 ms, down from 326.43 ms. The longest staging step
increased from 15.47 to 17.09 ms. The largest complete main-thread
batch fell from 20.88 to 18.73 ms.

## Lifetime and correctness

- A detached static body briefly enters a separate physics space, then
  leaves it immediately. Only an accepted revision enters the playable
  scene. The [walk probe](../../rust/scripts/physics/shift_walk.gd) checks
  the floor with a ray before activation, at the first physics boundary
  after entry, after eviction and after a reversal. It verifies the
  body RID, height and agreement with a fresh mesh and collider.
- Up to four detached scenery groups retain deterministic rails,
  parked carts, crystals and lamps. Groups with moving roof spans
  are excluded. The cache reused 17 groups per run.
- At most two shapes from the previous window change retain a copy
  of their padded colour bytes (11,664 bytes total, plus shape storage).
  A synchronous rebuild can reuse a shape only after comparing every
  byte, including the halo. This saved four shape activations per run.
  A test edits the border after eviction. Only the unaffected neighbour
  may reuse its shape. Neither cache changes saves or editing rights.
- The [driver](../../rust/scripts/physics/shift_lab.py) verifies the
  1,800-tick world, pedestrian and cart clearance, and [both restart
  boundaries](restarts.csv). The [report](../../rust/scripts/physics/shift_prefetch.py)
  checks the staging limits and rejects diagnostic samples in timed runs.
  The film uses independent captures aligned by tick. Each chart plots
  the mean main-thread time from the two uncaptured runs per policy on
  that device. Across 300 [frame pairs](images.csv) per device, mean
  absolute RGB error stayed below 0.04 on a 0–255 scale. The JPEG
  captures still differ at individual pixels.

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
    python3 "$lab" "$out/${name}Timing" --activation "$@"
    python3 "$lab" "$out/$name" "$@" --activation --film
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
python3 scripts/physics/shift_prefetch.py "$out" --activation --save "$out/tables" --movie "$out/comparison.mp4"
```
