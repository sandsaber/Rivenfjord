# E2 · Repeated cuts and recovery

A new process restored a beam in mid-fall. An old request still targeted a
solid post behind it. The host rejected that request and ignored two
repeated cuts. Removing the rear bearings then released exactly one more
beam. The water carried both pieces through the gallery.

## What matched

| Device | Renderer | Matching world snapshots | Stale requests rejected | Empty retries | Final beams |
| --- | --- | ---: | ---: | ---: | ---: |
| Mac M5 Pro | Metal offscreen | 216/216 | 1 | 2 | 2 |
| Galaxy A16 | Vulkan | 216/216 | 1 | 2 | 2 |
| Galaxy S26 Ultra | Vulkan | 216/216 | 1 | 2 | 2 |

The control keeps the whole mine resident and runs only the valid hits.
The streamed run flushes the save, exits and resumes in a new process.
The [checker](../../rust/scripts/physics/retry_report.py) compares every
serialized world in both runs to the Mac control, checks motion across
devices and compares mesh checksums with each device's resident run when
the relevant pages are present. Frames 29 and 30 have identical JPEG
bytes within each run. The hit flash now follows the replay clock so
drawing the same step twice preserves its brightness.

The [device totals](runs.csv) and [shared trace](trace.csv) describe a
fixed replay. The film pauses at key events. Frame rate and restart
latency were outside this test. This is a clean process restart after a
confirmed write. A crash during a write is a separate recovery test.

| Frame | Event | Expected effect |
| ---: | --- | --- |
| 12, 24 | Cut the two front bearings | The second cut frees eight cells as one beam. |
| 29, 30 | Save and redraw tick 7 | Height 1.1711 m, vertical speed −1.962 m/s. The next step continues the fall. |
| 34 | Apply an old request to the intact rear row | Reject the old revision, reply 1. |
| 38 | Repeat a spent front hit at the current revision | No change, reply 2. |
| 48, 62 | Cut both rear bearings | Release the second beam. The first retains its motion. |
| 74 | Repeat the last hit | No change, reply 2. |
| 84, 98 | Breach the reservoir and widen the opening | The total stays at 53.76 m³ through tick 192. |

## Ownership and limits

[SupportState](../../rust/voxel-core/src/destruction/support/change.rs)
tracks up to 64 members of one fixed layout. Its revision is the attached
set. That set can only shrink. Scope a command to its owner and lifetime
before comparing revisions. A rebuild, repair or reused instance ID needs
a fresh host generation. Two unrelated structures can have identical masks.

A successful cut partitions the previous set into directly removed members,
other members that lost support, and survivors. The first two groups are
disjoint. The core enumerates released IDs in ascending order. A stale
revision or an invalid member leaves the state intact. Reconstruct the
state from the saved removals and restore the corresponding bodies from
the same checkpoint. Reconstruction emits no events.

- The [mine](../../rust/voxel-core/src/destruction/mine/drift.rs) resolves
  both 8 × 4 rows before editing either. The low 32 bits address the rear
  row. The front row occupies the upper half. Only unsupported wood falls.
  The host groups it in the existing x-major order to preserve body IDs.
  A delayed hit retains its original cell address.
- The [Jolt room](../../rust/voxel-jolt/src/town/rooms.rs) keeps four
  bearings and an upper storey. The struck wall gets an outward impulse.
  The upper storey falls under gravity when the last wall goes.
  `request_wall_if` checks the bearing mask at enqueue and execution.
  Saved conditional requests retain that mask. Existing absolute schedules
  still use `request_wall`. The room test restores a pending stale cut,
  then issues a fresh one and checks the first wall's body handle.
- The [castle](../e1-support/README.md) still uses the full graph and
  ordered collapse waves. The compact API assumes fixed links.

The [core tests](../../rust/voxel-core/tests/support_change.rs) cover
4,096 combinations of prior damage and hit masks, including a cycle and
an isolated member. The separate live Jolt test restored ticks 564 and
600 and joined at 573 and 630. The film shows the mine only.

## Reproduce

From `rust/`, supply the extracted [castle fixture](../../rust/docs/LIVE_CASTLE.md)
and two unlocked Android test devices with the host package absent.
Follow the [host setup](../../rust/riven-host/README.md) for the Android tools.

```bash
set -e
OUT="$(mktemp -d)"
cargo run --locked -p voxel-core --example support_paths
cargo test --locked -p voxel-core --test support_change --test mine_drift
cargo test --locked --release --manifest-path voxel-jolt/Cargo.toml
cargo build --locked --release --manifest-path voxel-jolt/Cargo.toml --bin castle_server
python3 scripts/physics/check_rooms.py "$CASTLE_FIXTURE"
cd riven-host
cargo build --locked --release
for mode in retry-control retry-record retry-resume; do
    RIVEN_HOST_OFFSCREEN=1 target/release/riven-host "$mode" "$OUT/Mac"
done
bash android.sh
bash capture_android.sh "$OUT/A16" "$A16" retry
bash capture_android.sh "$OUT/S26" "$S26" retry
cd ..
python3 scripts/physics/retry_report.py "$OUT" --save "$OUT/report" --movie "$OUT/three-devices.mp4"
```

Omit `--movie` to skip Pillow and FFmpeg. Keep raw snapshots, recordings
and APKs local.
