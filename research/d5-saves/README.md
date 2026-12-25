# D5 · Background saves and recovery in Free Dig

[Free Dig](../../rust/riven-host/README.md#free-dig) now saves on a
worker thread. The sight shows whether the latest visible edit has
reached disk. A process exit during a write restored the previous
confirmed cut on all three devices. Repeating the interrupted cut
produced the same two final files as the synchronous control.

## Main-thread cost and save latency

| Device | Synchronous hit | Queued hit | Reduction | Snapshot and enqueue | Background completion |
| --- | ---: | ---: | ---: | ---: | ---: |
| Mac M5 Pro, Metal offscreen | 8.92 ms | 0.36 ms | 96.0% | 0.013 ms | 9.10 ms |
| Galaxy A16, Vulkan | 9.37 ms | 1.25 ms | 86.7% | 0.126 ms | 10.41 ms |
| Galaxy S26 Ultra, Vulkan | 8.53 ms | 1.39 ms | 83.7% | 0.048 ms | 7.92 ms |

Each column reports the median of [24 successful strokes](hits.csv)
per mode and device, with 12 hits per pass and the order reversed on
the second pass. The miss writes nothing. Hit time starts before the
ray query and ends when the gameplay thread gets control back, before
the GPU upload. Background completion starts at snapshot capture and
ends when the writer finishes the file and directory operations. The
indicator changes on a subsequent poll. These intervals overlap.

The [D4 route](../d4-aim/README.md) runs twice in the current build.
Both paths now sync the parent directory after renaming on Unix, so
the synchronous numbers differ from the original D4 run. Mac used
a hidden window and a 1280 × 720 Metal texture because the display
was locked. Both phones presented through Vulkan. The recordings ran
separately. These measurements establish shorter main-thread stalls
on this route. They do not measure display FPS or total CPU savings.

## Ownership and failure handling

- [Mine::freeze](../../rust/voxel-core/src/destruction/mine.rs) copies
  cuts, the simulation tick, roof release times, water and field data.
  Meshes, GPU handles and prefetch tickets stay with the host.
- The [writer](../../rust/riven-host/src/writer.rs) has one active job
  and at most one waiting snapshot. New strokes replace only the waiting
  snapshot. Each contains the complete world. Acknowledgements advance
  the confirmed tick. Only a successful write rotates the slot.
- [Checkpoint publication](../../rust/riven-host/src/checkpoint.rs)
  encodes the original 17 records, syncs the temporary file, renames
  it over the alternate slot and syncs the directory on the tested
  platforms. Recovery picks the newest valid slot and ignores temporary
  files. A process kill after rename can leave a valid newer save even
  if its acknowledgement has yet to reach the game.
- Reload and normal exit drain the writer. On a write error they retry
  the current world once. A failed retry keeps the live world open.
  Suspension also requests a drain, but the OS may terminate the process.
  Only confirmed edits are safe to rely on. This test covers a process
  exit, not a power failure.

The blocked-writer test submits 24 edits while holding the first
write. It checks that the latest file contains all edits and that
damaging it recovers the first generation. A directory occupying the
temporary path forces a real write error. The test checks refusal to
reload, removal of the obstacle, retry, and shutdown with work pending.
A separate test disconnects the writer before acknowledgement.

## Interrupted recording

The crash mode uses its own fresh folder. On frame 151 it waits for
tick 37 to commit, applies the stroke for tick 38, and pauses the writer
after syncing just the first record of 17. The host captures the visible
result and exits with code 86 without draining the queue. The original
interactive save is untouched.

| Frame | Visible tick | Confirmed tick | Check |
| ---: | ---: | ---: | --- |
| 151 | 38 | 37 | The side opening is wide enough for a cart. |
| 152 | 37 | 37 | A new process opens the older slot. The narrow opening only fits the miner. |
| 153 | 38 | 37 | The replay repeats the hit. The cart fits again. |
| 269 | 39 | 39 | A later edit above the rail opening has also reached disk. |

The [checker](../../rust/scripts/physics/save_report.py) verifies the
partial file against the first record of tick 38, checks the restored
world records, padding, triangles and clearance against tick 37, and
compares the final slots across devices. Active geometry fingerprints
matched the control except at frame 152 as expected. The movie holds
the interrupted, recovered and repeated strokes for inspection. The
timing runs have no injected fault. All 12 hits per timed pass received
individual acknowledgements.

## Reproduce

From `rust/`, follow the [native host build instructions](../../rust/riven-host/README.md).
Use Bash, fresh folders, unlocked test phones without the test package
and the respective adb selectors in `A16` and `S26`. For a hidden Mac
run, set `RIVEN_HOST_OFFSCREEN=1` for the desktop commands.

```bash
set -e
OUT="$(mktemp -d)"
cd riven-host
cargo test --locked --release
cargo build --locked --release
host=target/release/riven-host
for mode in dig-time save-time dig-record dig-resume; do
    "$host" "$mode" "$OUT/Mac"
done
status=0
"$host" save-crash "$OUT/Mac" || status=$?
test "$status" = 86
"$host" save-recover "$OUT/Mac"
for mode in save-time dig-time; do
    "$host" "$mode" "$OUT/reverse/Mac"
done
bash android.sh
for label in A16 S26; do
    bash capture_android.sh "$OUT/$label" "${!label}" saves
    bash capture_android.sh "$OUT/reverse/$label" "${!label}" saves-reverse
done
cd ..
python3 scripts/physics/save_report.py "$OUT" --save "$OUT/report" --movie "$OUT/three-devices.mp4"
```

Omit `--movie` to skip Pillow and FFmpeg. Keep the captures and APKs local.
