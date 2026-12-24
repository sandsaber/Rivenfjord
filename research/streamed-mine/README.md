# Deep Shift · A flooded mine across streamed chunks

The [playable scene](../../rust/demo/mine/shift.tscn) has two rail galleries,
a reservoir, two timber-supported spans and two breakable bypass walls.
On Mac M5 Pro, Galaxy A16 and Galaxy S26 Ultra, all 1,800 ticks agreed
across a fully resident run, a streamed run and both restart cases.
The three devices also produced identical serialized world digests at
ticks 369, 378 and 1,800. The experiment covers this map and input sequence.

## What streams

The [Rust world](../../rust/voxel-core/src/destruction/mine.rs) generates
32 × 16 × 128 cells at 0.4 m pitch. It retains a sparse set of cuts per
chunk, two release times and a 32 × 128 water grid. At each position the
[Godot host](../../rust/demo/mine/shift.gd) materializes both chunks in
the current band and one band on either side. Each 16³ chunk owns a
padded voxel buffer, a mesh, a Jolt collider and scenery. Crossing the
window boundary destroys those resources. Revisiting a chunk regenerates
its halo from the original terrain and the latest edits on both sides.
A brush that crosses an unloaded boundary fails before changing any cell.

The streamed route loaded 44 chunks including the initial six, evicted
38 and rebuilt 68 meshes including edits. The resident run loaded 16,
evicted zero and rebuilt 40. Peak live chunk count fell by 62.5% from
16 to six. Shared resources, the simulation and allocator overhead remain
outside that count. This bounded scene uses synchronous generation.
It does not measure total memory or asynchronous terrain I/O.

## What changed underground

- The [Jolt sweeps](routes.csv) test a 0.68 m wide pedestrian capsule
  and a 1.45 m wide loaded-cart envelope. The first opening inside a
  chunk admitted the pedestrian at tick 12 and the cart at 21. Across a
  seam the same cuts admitted them at 30 and 42. Each probe checks the
  starting volume before sweeping. Timings include the batch, publication,
  a physics boundary and both queries. On A16 the streamed widening took
  14.84 ms inside the chunk and 21.18 ms at the seam in this run.
- The first post cut left each span standing. Breaking the last
  six-connected path from a post base to its head released the spans
  at ticks 150 and 360. The core integrates vertical free fall from the
  release tick at 30 Hz. Jolt tests the resulting kinematic obstacles.
  Both spans blocked the track. The first still blocked it at 1,080
  after unloading and returning.
- A floor-level cut breached the reservoir at tick 72. At 215 one layer
  still separated the side gallery. Flow through the bypass began at
  240 when the final layer broke. The second cross-passage opened at
  375. The [water ledger](flow.csv) kept exactly 53,760,000 ml at every
  tick. The first millilitre reached the lower main gallery at 1,123.
  It held 550.847 L at the end. The side gallery held 18,512.810 L.
  The z47 flux sums both galleries, including the open bypass.
- Water uses one surface per column and a rising obstruction under
  each descending span. Rock at floor level controls connectivity.
  The water field keeps advancing outside the viewer's window.

A separate headless Mac [walking test](../../rust/scripts/physics/shift_walk.gd)
uses the first-person ray and the character controller. An early version
left a sill after a low strike. The corrected brush clears it. The player
walked through the cut, opened the reservoir, crossed the seam, stopped
against a parked cart and passed both carts on foot. The walk evicted
12 chunks. A fresh process restored all 108 removed cells from the exit
save. The Android runs use scripted cuts and physics queries. The brush
and window-close adjustments only affect free play.

## Process loss

The [checkpoint writer](../../rust/demo/mine/shift_store.gd) alternates
two slots. Each file contains 16 compressed edit records and a header
with tick, releases, water volumes, exact field bits and page fingerprints.
The writer flushes and closes a temporary file before renaming it.
Recovery selects the newest valid complete slot. The [core tests](../../rust/voxel-core/tests/streamed_mine.rs)
also reject missing, corrupted and mixed records.

The [driver](../../rust/scripts/physics/shift_lab.py) kills the Mac child
with SIGKILL or force-stops the disposable Android package and verifies
exit. At tick 378 the harness unloaded the affected area before writing.
The second span still had 1.435 m to fall. The two tests stopped at
controlled boundaries while the application waited for termination.

| Last write | Recovery in a fresh process | What the replay checked |
| --- | --- | --- |
| First of two changed neighbours, 203 bytes in a temporary file | Tick 369, 408 removed cells, clearance 2.759 m | Reject the incomplete file. Repeat nine simulation ticks including the cut at 375. |
| Complete generation, 18,859 bytes after rename | Tick 378, 520 removed cells, clearance 1.435 m | Resume at 379 without repeating the cut. The second span landed at 385. |

[Recovery records](recovery.csv) include SHA-256 over all snapshot records
before stepping the restored world and at the end. Per-tick checks compare
damage counts, release times, heights, flows, four water inventories and
32-bit field fingerprints. The Rust test also compares surface arrays
through tick 2,700. A separate capture run repeated the committed restart.
The film aligns the resident and restarted runs by tick and omits launch
time. The partial-write test runs without capture.

The lab supplies the deterministic inputs after rollback. In free play,
unsaved inputs since the last checkpoint are lost. The player starts on
the entrance track. This test covers local process loss. Power failure,
remote rejoin, free rigid fragments and recovery of active solver contacts
remain open.

## Timing

[One uncaptured pass per mode and device](summary.csv). Setup includes
scene creation and the initial chunk builds. Each interval spans a
simulation batch and the wait for the next physics callback. There are
150 batches of three ticks followed by 150 of nine ticks. Capture,
save, restart and diagnostic runs are separate from these two controls.
These timings cannot establish gameplay FPS or a repeatable speedup.

| Device | Setup, resident → streamed | Interval p95, resident → streamed | Streamed maximum | Validate and restore tick 378 |
| --- | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 27.95 → 14.72 ms | 8.835 → 8.747 ms | 16.098 ms | 1.931 ms |
| Galaxy A16 | 112.67 → 187.28 ms | 33.485 → 33.548 ms | 35.093 ms | 2.477 ms |
| Galaxy S26 Ultra | 26.86 → 77.02 ms | 8.821 → 12.260 ms | 17.498 ms | 0.977 ms |

Restore covers reading and validating slots and installing the selected
world. Process launch, terrain rebuild and first draw are separate.
On S26 Ultra, 16 of 19 batches that loaded chunks exceeded 10 ms,
compared with 10 of 281 other batches. The corresponding means were
12.76 and 8.43 ms. Repeat with alternating order and separate generation,
mesh construction, collision publication and lighting. Test preparing the
next band on workers with revision checks before changing defaults.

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
    python3 "$lab" "$out/${name}Timing" "$@"
    python3 "$lab" "$out/$name" "$@" --film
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
python3 scripts/physics/shift_report.py "$out" --save "$out/tables" --movie "$out/comparison.mp4"
```
