# F3 · How long does a castle restart take?

The first recovered frame took **3.26 s** at the end of a 390-second
castle session on an Apple M5 Pro. Replaying both save slots separately
accounted for most of the wait. [F4](../f4-rejoin/README.md) subsequently
enabled one continuous replay through both slots on the live server.

The live baseline below used [F2](../f2-castle/README.md).
An arbitrary intermediate save lost agreement in all nine trials
that started with moving castle bodies. A faster restart is only useful
if the server can trust the resulting world.

## First frame and server work

Medians in milliseconds from three runs per pair. The first seven rows
use the slots as saved. The last row pairs the three-minute save with
the final save from the same world, crossing a later glass strike.

| Earlier → later tick | Play time (s) | Read | Setup | Steps | Verify | Loader | First frame | Shared probe | Cold probe |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 582 → 600 | 10 | 121 | 277 | 393 | 201 | 996 | 1,010 | 748 | mismatch |
| 600 → 750 | 12.5 | 121 | 276 | 420 | 198 | 1,018 | 1,030 | 784 | mismatch |
| 3,450 → 3,600 | 60 | 122 | 278 | 1,051 | 199 | 1,654 | 1,667 | 1,081 | mismatch |
| 10,650 → 10,800 | 180 | 121 | 278 | 1,749 | 200 | 2,346 | 2,355 | 1,438 | 521 |
| 17,850 → 18,000 | 300 | 121 | 276 | 2,260 | 200 | 2,863 | 2,872 | 1,684 | 556 |
| 23,101 → 23,250 | 387.5 | 121 | 275 | 2,609 | 199 | 3,208 | 3,219 | 1,831 | 584 |
| 23,250 → 23,400 | 390 | 120 | 277 | 2,649 | 199 | 3,247 | 3,256 | 1,851 | 583 |
| 10,800 → 23,400 | 390 | 122 | 278 | 2,148 | 199 | 2,755 | 2,763 | 1,869 | 949 |

Each column has its own median. At the final adjacent pair, stepping
took about 82% of loader time. The two files represent nearly the same
history. The live loader advances 23,250 + 23,400 steps. The shared
probe advances 23,400 steps and checks both boundaries.

## Do we need additional checkpoints?

- **Shared replay** matched both checkpoints in 24 of 24 trials. It
  checked the two origins and the common command history, verified the
  earlier tick and carried the same Jolt solver into the remaining
  steps. Its final adjacent pair took 1.85 s, about 43% below the live
  loader's 3.25 s. This compares server work. The probe never listened
  for clients. [F4](../f4-rejoin/README.md) covers fallback and the
  first frame on the live server.
- **Cold restart** reconstructed the earlier slot directly and replayed
  the remaining commands. Even an 18-step gap during the fall diverged.
  All 15 trials starting with all 27 castle bodies asleep and an empty
  contact ledger matched the target. That includes the 12,600-step
  gap. This is one world with a long quiet period. Neither sleep nor an
  empty ledger guarantees a safe boundary in other worlds. The cellar
  still reconstructs its local solver from tick zero during validation.

The [Godot client](../../rust/demo/tools/castle_client.gd) allows four
seconds from disconnect detection to a recovered snapshot. The slowest
of the 24 local joins took 3.765 s, leaving just 235 ms. These joins
bypass the client's 600 ms retry cadence and omit supervisor delay.
Adding the [earlier controlled pause](../../rust/scripts/physics/crash_world.py)
of 850 ms to the final median would give 4.11 s even before retry timing.
This estimate illustrates the risk. The experiment did not measure a
Godot timeout.

## Method

The [driver](../../rust/scripts/physics/measure_castle_recovery.py)
ran one `play-rooms` session at 60 Hz with two loopback clients on macOS.
The clients split two compounds, struck a pane and scheduled four wall
cuts. The room lost its last bearing at tick 582. A second pane strike
near tick 23,100 exercised a later input. The driver copied both slots
at seven completed saves and killed the test process after tick 23,400.

Each [sample](measurements.csv) starts a fresh server with a disposable
copy of a saved pair. The files are in the OS cache. A returning Python
client connects as soon as the server listens and checks the first
decoded frame against the tick and checksum from the live session.
The driver also tests both candidate paths in separate processes.
It runs three passes, reversing the case order between passes.

The CSV uses microseconds. The four phases sum both slot checks.

- `read_us` covers file reads, decoding, checksums and pairing the
  immutable geometry with the initial and target checkpoints.
- `setup_us` covers the private world and its initial solver, including
  terrain, ownership and game state checks.
- `step_us` covers the fixed steps, inputs, town and water simulation.
- `verify_us` covers the reconstructed game payload and full checkpoint
  comparison. `load_us` also includes slot selection and final setup.
- `first_frame_us` starts before process launch and ends after decoding
  the first keyframe. It includes listener polling and the local join.
- `cold_us` and `shared_us` measure the [read-only trials](../../rust/voxel-jolt/src/bin/castle_server/world.rs)
  through the final comparison. They include checking that the origins
  agree. They exclude client startup. A zero match flag disqualifies a
  result regardless of its speed.

## Reproduce

Use revision `b912eaec5` for the original two-replay baseline. Later
builds time the current live path with the same driver.
From `rust/` on a Unix host with Python 3 and the native Jolt toolchain,
run the following commands. The capture takes 390 seconds plus startup
and save pauses. Keep the snapshots and process logs local.

```sh
set -e
out=$(mktemp -d)
tar -xf docs/benchmarks/live-castle/castle.tar.xz -C "$out"
cargo build --locked --release --manifest-path voxel-jolt/Cargo.toml --bin castle_server
python3 scripts/physics/measure_castle_recovery.py "$out/worlds" "$out/results.csv" --capture "$out"
```

Omit `--capture` and choose a new CSV path to reuse the saved pairs.
For a single trial, run `castle_server probe-replay DIRECTORY shared`
or `castle_server probe-replay DIRECTORY cold`. The latter exits with
an error when the rebuilt checkpoint diverges. Both commands require
two F2 slots. Neither accepts clients or writes to the world.
