# F2 · Restarting the castle with a wall cut still pending

The [room test](../../rust/scripts/physics/check_rooms.py) ran the same
13-second collapse twice. One Jolt process ran through tick 780. In the
second run the driver killed the authority twice with SIGKILL. Both
clients reconnected to a fresh process each time. All **261 decoded
frames** matched the uninterrupted run at 20 Hz, including the repeated
keyframes at each restart. The clients compared body state, ownership,
water, town geometry and the frame checksum. Connection epochs changed.

| Tick | Event in the interrupted run | Observation |
| --- | --- | --- |
| 357 | Queue four wall cuts on lot 117 | The server recorded the requests in order, due at 450, 504, 564 and 582. |
| 564 | Kill the server with one bearing left | The new process verified slots 555 and 564 and selected 564 in 949 ms. |
| 573 | Join a third client | The last wall still held the floor. |
| 582 | Apply the pending cut | The last wall gave way once. |
| 600 | Kill the server during the fall | The replacement verified slots 582 and 600 and selected 600 in 952 ms. |
| 630 | Join a third client again | The room had no remaining bearings. |

These are two local loader timings on macOS with the same server build.
They include verification of both slots. They exclude process startup,
client reconnection and rendering. The driver uses loopback sockets.
It compares simulation output across processes on one host.

## What survives a crash

The [live session](../../rust/voxel-jolt/src/bin/castle_server/live.rs)
records accepted splits, pane strikes, wall cuts and deck cuts. Each
entry carries the tick before the next physics step. Wall and deck
requests also carry their due tick. Scripted splits enter the same list
as player inputs. The six records here cover two scripted splits and
four requests. Two rejected attempts left no entries.

Each [slot](../../rust/voxel-jolt/src/bin/castle_server/world.rs) has its
own immutable terrain, art and initial world. The server stores the
original body creation transforms and restores terrain in key order.
The dynamic file contains the journal through the saved tick alongside
the resulting physics, damage, ownership, flood and town state.

The next step after an accepted input requires a durable save before
the server sends its result. A request still in memory at process death
can be lost. Periodic saves can also leave a gap between the last frame
seen by a client and the last committed tick. Keep the whole directory
and use a single writer.

## What the replacement checks

The [E5 verifier](../../rust/voxel-jolt/src/checkpoint.rs) advances a
private solver from tick zero using the live command checks and fixed
step. Replaying a split or a town event emits no duplicate live event.
The replacement keeps the solver and its contact history only if the
entire regenerated checkpoint matches. Two valid slots must agree on
their common command history. Worlds created before F2 keep their
direct restore path because their inputs are unavailable.

The driver removed the request due at 582 from the journal at 564,
kept the saved town queue and poses, then recomputed the file checksum.
The replay rejected that slot and chose 555. The driver restored the
unmodified file before testing the actual restart at 564. Rust tests
also cover missing journals, seed repair and a changed physical target.
If neither slot validates, the process exits before opening a listener.

Replay work grows with elapsed time. The ordinary session ends at 780
ticks and interactive play at 23,400. The comparison above covers the
ordinary session. [F3](../f3-recovery/README.md) measures the interactive
limit and checks intermediate saves with active and sleeping bodies.

## Reproduce

From `rust/` on a Unix host with the native Jolt toolchain, run

```sh
set -e
out=$(mktemp -d)
tar -xf docs/benchmarks/live-castle/castle.tar.xz -C "$out"
cargo build --locked --release --manifest-path voxel-jolt/Cargo.toml --bin castle_server
cargo test --locked --release --manifest-path voxel-jolt/Cargo.toml
python3 scripts/physics/check_rooms.py "$out"
python3 scripts/physics/check_world.py "$out"
python3 scripts/physics/check_repeat.py "$out"
python3 scripts/physics/check_flood.py "$out"
```

The [live guide](../../rust/docs/LIVE_CASTLE.md#compact-saves-and-replay)
describes the save files and inspection command.
