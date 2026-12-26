# F4 · One replay through both castle saves

The [castle server](../../rust/voxel-jolt/src/bin/castle_server/world.rs)
now shares a live Jolt solver across two compatible saves. At tick 23,400,
the median time from launching the replacement to decoding the first
frame fell from **3.26 s to 1.82 s** on an Apple M5 Pro.

## Which state can go live?

1. Read each slot independently. Reject malformed files and impossible
   ownership revisions. Each split adds one host, so the owner count
   must equal the initial count plus the revision.
2. Order the slots by tick. Compare the starting checkpoints, world,
   format, art and terrain checksums, and the common command history.
3. For a compatible pair, replay from zero to the older tick and verify
   the complete checkpoint. Keep the solver, contact history, room and
   town. Apply only the remaining inputs and verify the newer tick.
4. If the older slot fails, check the newer one independently. If the
   solver advances past the older tick and fails the second check, discard
   it and reconstruct the older tick before opening a listener.
5. Check incompatible slots independently. Refuse two valid conflicting
   histories. A single valid slot still works. Pre-F2 worlds keep direct
   recovery. The save format and client timeout are unchanged.

The [room test](../../rust/scripts/physics/check_rooms.py) changed when
one request arrived without changing when it fired. Each journal still
reconstructed its own checkpoint. The server detected the conflict
and refused to start. Removing the request entirely made the newer
checkpoint fail and the older one win at tick 555. The uninterrupted
and restarted runs matched on all 261 decoded frames.

## Two clients across a process kill

The [reconnect test](../../rust/scripts/physics/check_castle_rejoin.py)
kept two Godot 4.8 processes alive on macOS, both running the castle
scene headless. After both acknowledged tick 23,265, the driver killed
the Jolt process with SIGKILL and delayed its replacement by 850 ms.
The clients used their existing retry logic on the same loopback port.

| Newest file | Restored tick | Listener ready | Both clients acknowledged | Matching broadcast checksums per client |
| --- | ---: | ---: | ---: | ---: |
| Intact | 23,250 | 2,683 ms | 3,173 ms | 51/51 |
| Truncated to 64 bytes | 23,101 | 2,581 ms | 3,158 ms | 100/100 |
| Wrong revision, valid checksum | 23,101 | 2,580 ms | 3,143 ms | 100/100 |

Times start at process death and include the delay. Each row represents
one restart. Both clients met the four-second deadline and agreed with
the uninterrupted capture through tick 23,400. The fallback at 23,101
also produced a keyframe between broadcasts. Both clients agreed on it.
Only regular broadcasts have reference checksums.

An ownership revision mismatch initially took 3.37 s to detect and
recover from in a separate loader test. The server now checks that
invariant before replay. Other failures, such as a changed velocity
with a recomputed checksum, can still require rebuilding the earlier
solver. The Rust tests check that fallback in both slot positions.
The four-second window is not guaranteed for every failure or machine.

## First frame on the same snapshots

Medians in milliseconds, three launches per pair. The [F3 baseline](../f3-recovery/measurements.csv)
replayed each slot independently. [F4 samples](measurements.csv) use the
same cached files, local Python client and [driver](../../rust/scripts/physics/measure_castle_recovery.py).
The driver checks the tick, the frame checksum and the starting tick of
each verification. Loader time excludes launch and connection. First
frame time includes them. These runs omit the supervisor delay.

| Earlier → later tick | F3 loader | F4 loader | F3 first frame | F4 first frame | Time saved |
| --- | ---: | ---: | ---: | ---: | ---: |
| 582 → 600 | 996.5 | 728.6 | 1,010.3 | 749.0 | 25.9% |
| 600 → 750 | 1,018.5 | 758.3 | 1,029.6 | 770.1 | 25.2% |
| 3,450 → 3,600 | 1,653.7 | 1,066.2 | 1,667.1 | 1,074.8 | 35.5% |
| 10,650 → 10,800 | 2,346.4 | 1,398.0 | 2,355.4 | 1,409.4 | 40.2% |
| 17,850 → 18,000 | 2,863.4 | 1,630.6 | 2,871.6 | 1,641.8 | 42.8% |
| 23,101 → 23,250 | 3,207.6 | 1,804.8 | 3,218.8 | 1,816.5 | 43.6% |
| 23,250 → 23,400 | 3,247.3 | 1,812.4 | 3,255.8 | 1,822.3 | 44.0% |
| 10,800 → 23,400 | 2,754.6 | 1,804.8 | 2,763.3 | 1,816.7 | 34.3% |

The last row pairs nonadjacent saves to cross a later pane strike.
The CSV retains the two read-only diagnostics for comparison. The
`read_us` column now includes comparing the replay origins. The
`step_us` column counts the common history once. Replay time still
grows with session length. The loader holds both slots during the
comparison. These tests did not measure peak memory or phone rendering.

## Reproduce

From `rust/` on macOS, use the [native Jolt toolchain](../../rust/docs/NATIVE_PHYSICS.md),
Python 3 and Godot 4.8. The capture takes 390 seconds plus startup and
save pauses. To reuse an F3 capture, omit `--capture`, point both drivers
at the existing capture directory and choose a new CSV path.

```sh
set -e
out=$(mktemp -d)
tar -xf docs/benchmarks/live-castle/castle.tar.xz -C "$out"
cargo build --locked --release --manifest-path voxel-jolt/Cargo.toml --bin castle_server
cargo test --locked --release --manifest-path voxel-jolt/Cargo.toml
cargo build --locked --release -p voxel-gdext
mkdir -p demo/bin
cp target/release/libvoxel_gdext.dylib demo/bin/
python3 scripts/physics/check_rooms.py "$out"
python3 scripts/physics/check_world.py "$out"
python3 scripts/physics/measure_castle_recovery.py "$out/worlds" "$out/results.csv" --capture "$out"
python3 scripts/physics/check_castle_rejoin.py "$out" "$out/worlds"
```

Keep raw logs and world files local. See the [operator guide](../../rust/docs/LIVE_CASTLE.md#compact-saves-and-replay)
for inspection and restart commands.
