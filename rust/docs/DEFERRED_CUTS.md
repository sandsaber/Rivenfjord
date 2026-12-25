# Stage 9.4 · Deferred cuts on moving debris

A queued hit follows the moving material through preparation and restart.
Two rotating masonry blocks moved their hit points by 1.19 m and 3.28 m
before the cuts took effect. Reversing the preparation order and killing
the process during a save produced the same nine fragment deltas on Mac
and Galaxy A16.

[Inspect all 16 traces](benchmarks/deferred-94/traces.zip).

## What the recording shows

| Tick at 60 Hz | Event |
|---:|---|
| 6 | Queue both impacts. Copper rings follow the local hit points. |
| 48 | Publish A. Five pieces of A and intact B own all 7,680 samples. |
| 60 | Commit the six bodies and one pending command for B together. |
| 72 | Stop the test process after verifying the next temporary file, before renaming it. The last captured frame is tick 70. |
| 60 again | Start a new process. Restore the last committed file and prepare B again. |
| 82 | Publish B. The nine bodies retain 3,840 samples and 13,125 kg per source. |

The [driver](../scripts/physics/deferred.py) ran the ordered control,
reversed preparation, interruption and recovery twice per device on
22 December 2026. One pass transferred a 1280 × 720 frame every other
tick. The other skipped capture. The driver used SIGKILL on its Mac
child and Android force-stop on the dedicated probe package. The video
aligns simulation ticks and omits application startup time.

The [scene](../demo/tools/deferred.gd) deliberately starts the second
worker job after the first result is ready so both completion orders
are reproducible. Admission order and the two scheduled ticks stay
fixed. The test checks that the original body lost material around the
local point, compares its world position with the control, and checks
the owner and digest of every fragment after another reload. Waiting
one physics sync for the restored bodies before restarting the clock
removed a 13.5 cm discrepancy at the second cut on Mac.

## Timing without frame capture

Each device ran 120 additional individual cuts after four warmups.
Each cut started on a fresh moving block with a reused pool. The timer
excludes setup and the deliberate delay used in the film. The Mac used
Godot 4.8 on an M5 Pro, Metal for capture and headless for these timings.
The SM-A166B used Godot 4.7.1 with Vulkan throughout. Both used Jolt and
native builds from `19f655338` with the stage 9.4 scripts.

| Measured interval | Mac p50 | Mac p99 | A16 p50 | A16 p99 |
|---|---:|---:|---:|---:|
| Queue and dispatch | 0.016 ms | 0.022 ms | 0.178 ms | 0.492 ms |
| Publish ready result | 0.385 ms | 0.451 ms | 4.203 ms | 7.625 ms |
| Queue through publication | 2.242 ms | 2.556 ms | 16.927 ms | 40.408 ms |

The nearest-rank p99 is sample 119 in ascending order. The full interval
includes worker latency and polling on subsequent frames. Rendering and
frame pacing differ. These figures cannot isolate CPU speed. In the
uncaptured restart, reading and restoring six bodies took 4.491 ms on
Mac and 18.910 ms on A16, excluding startup and the next physics sync.
Those are single observations. Recovery can still exceed one 60 Hz frame.

## Ownership and limits

The [optional pool](../demo/addons/rivenfjord/deferred_debris.gd) reuses
the existing Rust impact rebuild on a copy-on-write branch. It checks
the node lease, volume identity and revision, physical host and pending
branch before publication. A stale result releases only its own slots.
The ordinary pool now emits `moving_split` after replacing or retiring
the original so a listener sees each sample once.

Use a dedicated pool with stable settings and enough room for four
additional bodies per queued impact. The queue accepts at most 32
commands and one per member. Start preparation explicitly for each ID.
If capacity temporarily runs out, retry preparation when space returns.
A negative status means the command will be rejected when it reaches
the head. A late job waits for readiness. Scheduled ticks are earliest
publication times.

A checkpoint contains the published records, cursor and pending local
commands. The command identifies its target by slot, source and delta
digest within that snapshot. The single writer verifies a temporary
file before replacing the last save. The payload limit is 32 MiB.
Use trusted local saves with the same project and resolver. A checksum
detects damage. A corrupt committed file fails closed. Keep an older
backup if recovery from media corruption matters.

This experiment covers process interruption with rollback to the last
commit. It does not cover power loss, concurrent writers, persistence
of every intermediate tick or replay of the full solver state. The
district, castle and standalone server keep their existing save formats.

## Reproduce from rust/

```sh
bash demo/start.sh --headless --fixed-fps 60 res://tools/deferred_check.tscn
bash demo/start.sh --fixed-fps 60 res://tools/deferred.tscn
python3 -m unittest discover -s scripts/tests -p test_deferred.py
```

The [Godot checks](../demo/tools/deferred_check.gd) exercise recycled
nodes, a changed assembly host, a weak hit, insufficient capacity,
malformed commands and truncated saves. For capture, follow the
[Android setup](PHYSICS_REPLAY.md#reproduce-from-rust) with fresh release
libraries, a free port, Pillow, FFmpeg and a test device without
`org.rivenfjord.probe94`.

```sh
out=$(mktemp -d)
python3 scripts/physics/deferred.py "$out/Mac" --film
python3 scripts/physics/deferred.py "$out/repeat-Mac"
python3 scripts/physics/deferred.py "$out/probe.apk" --export --godot "$GODOT_ANDROID"
adb -s "$ANDROID_SERIAL" install "$out/probe.apk"
adb -s "$ANDROID_SERIAL" reverse --no-rebind tcp:42910 tcp:42910
python3 scripts/physics/deferred.py "$out/A16" --device "$ANDROID_SERIAL" --film
python3 scripts/physics/deferred.py "$out/repeat-A16" --device "$ANDROID_SERIAL"
adb -s "$ANDROID_SERIAL" reverse --remove tcp:42910
adb -s "$ANDROID_SERIAL" uninstall org.rivenfjord.probe94
python3 scripts/physics/deferred_movie.py "$out" "$out/comparison.mp4"
```
