# Standalone Jolt and Rapier · stage 7b

Download the [inputs](benchmarks/native-physics/fixtures.tar.xz) and
[96 run summaries](benchmarks/native-physics/results.json).

For the ten-support collapse, start with **four threads on the M5 Pro and
one on the Galaxy A16** for Jolt. These were the fastest tested Jolt
configurations on each device. The native Jolt adapter also used less
process memory. Keep the Rapier adapter available for pure Rust builds
and its existing damage and checkpoint features. The playable demo keeps
its Godot physics settings.

## Measurements · 21 December 2026

Each pair of numbers gives the first run and the repeat in reverse engine
order. Total time is the sum of 360 wall-clock step durations for six
simulated seconds. The active window covers steps 2–34, after initialization
and before any body slept. The last column counts individual steps above
16.67 ms. All times are milliseconds.

| Host | Threads | Engine | Total | Active window | p95 step | Over budget |
|---|---:|---|---:|---:|---:|---:|
| M5 Pro | 4 | Jolt | 65 / 66 | 16.5 / 16.7 | 0.54 / 0.56 | 0 / 0 |
| M5 Pro | 4 | Rapier | 319 / 319 | 66.5 / 64.5 | 1.75 / 1.70 | 0 / 0 |
| M5 Pro | 1 | Jolt | 124 / 123 | 49.0 / 47.7 | 1.20 / 1.22 | 0 / 0 |
| M5 Pro | 1 | Rapier | 507 / 507 | 120.2 / 121.4 | 2.91 / 3.14 | 0 / 0 |
| A16 | 4 | Jolt | 1,281 / 1,735 | 141.9 / 220.1 | 20.08 / 21.63 | 25 / 28 |
| A16 | 4 | Rapier | 2,921 / 2,902 | 556.0 / 513.9 | 16.64 / 17.66 | 18 / 19 |
| A16 | 1 | Jolt | 384 / 384 | 142.6 / 142.7 | 3.62 / 3.62 | 1 / 1 |
| A16 | 1 | Rapier | 2,512 / 2,499 | 605.7 / 605.2 | 15.90 / 15.86 | 17 / 17 |

The one-thread rows use the explicit serial controls. Rapier with its
parallel feature and a one-thread Rayon pool took **24.3–25.7 seconds**
on the A16. Building without that feature reduced the time to about
2.5 seconds with identical recorded states. The one-thread pool results
remain in the main data. Compare the `control-mac` and `control-a16` rows
for the serial builds. Device scheduling and temperature were uncontrolled.
The A16 four-thread Jolt runs had faster totals and more missed deadlines
than Rapier. None of these measurements includes a live game frame.

Peak process RSS on the four-thread ten-support run was 25.8 MiB for
Jolt and 59.3 MiB for Rapier on macOS, 15.5 and 57.1 MiB on Android.
RSS includes scene setup and trace buffers. The [stage 7a](SERVER_PHYSICS.md)
Godot host had a different memory footprint and timer boundary.

### What differed

- Both engines started with 25 bodies, 60 members, 231,424 samples,
  zero momentum and 1,903 shapes including 301 static meshes. Jolt
  uses one compound per dynamic body. Rapier attaches a collider per
  shape. Both use the same authored mass, principal inertia and centre.
- After 360 steps, Jolt slept 21 bodies on the Mac and 16 on Android.
  Rapier slept five on both devices. This accounts for some of the gap.
  Jolt also spent less time in the active window. For small controls
  including the pile and the secondary strike, Rapier was faster at four
  threads on both devices.
- Maximum rise on ten supports was 0.223 m for Jolt on Mac, 0.239 m on
  Android and 0.266 m for Rapier on both. Rapier exceeded the 0.25 m
  motion target on this prepared mesh. Its first displacement was only
  3.5 mm versus 86.5 mm for Jolt. On each host both engines repeated
  their own six- and ten-support trajectories across thread counts.
  Jolt trajectories differed between devices. Avoid depending on identical
  client-side results.
- The nine cases cover a single tower, a bridge, six and ten supports,
  drop, pile, strike, excavation and a full 64-member pool. Every trace
  passed identity, shape count, initial pose and velocity checks and
  the control checks in [compare.py](../scripts/physics/compare.py).
  Both apps ran without Godot. The video renders saved poses at 60 Hz
  in Godot afterwards. It shows the first four-thread trials, starting
  on Mac and switching to the A16 at six seconds. The interior and
  north wall shots replay the opening seconds on the phone.

## Scope and method

[voxel-jolt](../voxel-jolt/) is a separate Cargo workspace so its
C++ dependency stays outside the default build. It uses
[Oxijolt](https://github.com/pockerhead/oxijolt) 2.0.1 and Jolt 5.7.0
built from source. The adapter stages detached replacement bodies,
validates generations and member capacity, installs counter-clockwise
terrain revisions, handles sleep and linear CCD, and samples tick-stamped
poses and velocities. It rejects unsupported collision masks and incomplete
solver steps. It currently accepts the castle's layer 8 with all bits
enabled. The host supplies static meshes. The later [stage 8.1 server](CASTLE_RESTART.md) adds contact damage,
terrain synchronization and save recovery. The comparison still runs
with gameplay callbacks disabled.

Jolt runs 24 velocity iterations like the demo and one position iteration
to reduce the initial correction. Two position iterations moved Watch's
foundation 0.102 m on the first step of the initial export, above the
0.10 m target. Rapier 0.36.1 keeps its stage 7a settings. Both use
9.8 m/s², 60 Hz, friction 0.6 and damping 0.12 linear and 0.5 angular.
Jolt runs on the caller alone or the caller plus three workers. Parallel
Rapier uses one or four Rayon workers. These are adapter comparisons with
different algorithms and settings.

The [common replay loop](../scripts/physics/replay.rs) times motion
including collision resolution. It excludes terrain installation, gameplay
contact reporting, sampling and I/O. Both load the same files, checked by
SHA-256 on device. The [original exports](SERVER_PHYSICS.md#replay-the-comparison)
capture the parts at release, starting all groups together against the
post-cut scenery. Preparation reverses clockwise triangles and removes
the triangles the Jolt cooker rejects from both inputs. This removed 18
of 97,712 triangles on ten supports and 14 each on the other three exports.
The runner rejects further drops. The scene and solver settings affect
results. Do not extrapolate to arbitrary games or full multiplayer load.

## Reproduce from rust/

Use Rust 1.101.0, a C++ compiler, CMake and Python 3.9+. The archived
fixtures need no Godot installation. The setup below uses release builds
and separate directories to preserve both Rapier variants.

```sh
out=$(mktemp -d)
tar -xf docs/benchmarks/native-physics/fixtures.tar.xz -C "$out"
cargo test --locked --release --manifest-path voxel-jolt/Cargo.toml
cargo build --locked --release --manifest-path voxel-jolt/Cargo.toml
cargo build --locked --release -p voxel-rapier --features parallel --example rigid_server
cargo build --locked --release -p voxel-rapier --example rigid_server --target-dir target/serial
python3 scripts/physics/native.py "$out/mac" --inputs "$out/inputs"
python3 scripts/physics/native.py "$out/control" --inputs "$out/inputs" --serial-target target/serial
```

For Android use Ninja on PATH, an NDK, adb and an authorized arm64 device.
The measured SM-A166B ran Android 17. The build used NDK 28.2.13676358
and API 24. Set `SERIAL` to the identifier reported by `adb devices`.

```sh
rustup target add aarch64-linux-android
export ANDROID_API=24
bash scripts/android-build.sh --jolt-server --strip
bash scripts/android-build.sh --server --strip
CARGO_TARGET_DIR=target/serial bash scripts/android-build.sh --server-serial --strip
python3 scripts/physics/native.py "$out/a16" --inputs "$out/inputs" --device "$SERIAL"
python3 scripts/physics/native.py "$out/mobile-control" --inputs "$out/inputs" --device "$SERIAL" --serial-target target/serial
```

Each run needs a fresh output directory. With fresh stage 7a snapshots
use `--exports DIR` instead of `--inputs DIR` once, then reuse the resulting
`inputs/` for all devices. The summary records p50, p95, p99 and maximum
step times in that order. The ADB runner removes its own temporary directory.

For the optional video build the demo extension, install Godot 4.8 and
FFmpeg, and use Bash with the same `out` directory as above.

```bash
cp -R "$out/inputs" "$out/mac/"
cp "$out/ten.visual.json" "$out/mac/"
for solver in jolt rapier; do
    dir="$out/${solver:0:1}film"
    godot --path demo --fixed-fps 60 --resolution 1920x1080 --write-movie "$dir.avi" \
        --script "$PWD/scripts/physics/film.gd" -- "$out/mac" "$solver" "$dir" "$out/a16" > "$dir.log" 2>&1 || exit 1
done
bash scripts/physics/encode.sh "$out" "$out/comparison.mp4"
```
