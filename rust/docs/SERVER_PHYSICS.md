# Standalone rigid physics · stage 7a

For the later comparison of **two native servers** on macOS and Android,
see [stage 7b](NATIVE_PHYSICS.md). This page records the Godot-hosted
Jolt baseline.

Inspect the [measurements and input hashes](benchmarks/server-physics.json).
The playable demo keeps Jolt. Use the optional Rust server when Godot is
absent. Keep 60 Hz and start with four workers for one busy district on
the tested desktop. The Galaxy A16 missed that budget under load.

## Run without Godot

From `rust/` on Linux or macOS with the pinned Rust toolchain, run

```sh
cargo run --locked --release -p voxel-rapier --example rigid_server
cargo test --locked -p voxel-rapier --all-targets
cargo test --locked -p voxel-rapier --all-targets --features parallel
cargo tree --locked -p voxel-core --edges normal
```

The example drops a body, checks impact speed and sleep, excavates its
support and replaces it with a new generation. It prints `RIGID SERVER OK`
after 270 ticks. With two paths it reads a local scene and writes a JSON
trace. The separate [two-peer example](HEADLESS.md) still replicates terrain
only. A plain workspace build omits the solver package. An explicit
`--workspace` includes it. The default core tree contains neither Godot nor
Rapier.

The [adapter](../voxel-rapier/src/lib.rs) accepts trusted local data.
The [handoff](../voxel-core/src/destruction/rigid.rs) carries SI units and
xyzw unit quaternions. A member maps model coordinates to body coordinates.
The body maps those to world coordinates. Linear velocity belongs to the
centre of mass. Use the voxel mass, local centre and diagonal inertia.
Collision geometry contributes no extra mass.

1. Pump terrain updates and call `TerrainSync::sync` after publication on
   a fixed LOD0 terrain with retained geometry. A fresh bridge owns the
   server's whole terrain ID space. Pending edits keep the previous accepted
   surface. Empty revisions, lost demand and unload remove it. Direct
   `replace_terrain` also accepts explicit triangle meshes.
2. Stage all retirements and births for the current tick in one
   `Server::replace`. Slots count members, including compound children.
   Retired body and member IDs require newer generations. Invalid requests
   leave the old group intact. The host owns the sample partition.
3. Call `step` once per tick, then read `states`. Each approaching member
   pair yields the strongest point impulse once per contact episode.
   `Hit::response` applies the core material threshold. The host decides
   when to commit a fracture. No automatic secondary cuts run in the replay.
4. Save `checkpoint()` with the matching terrain and object state. On
   `Server::restore` reinstall terrain before the next step. The checkpoint
   keeps poses, velocities, sleep flags, generations and contact pairs.
   Rebuilding manifolds can wake a sleeping island. Handles and solver
   caches stay local. Keep terrain IDs stable if resuming contact episodes.

The tests cover real voxel fracture, mass and sample conservation, failed
replacement, a full pool, contact identity on an offset member, fast
collision at 250 m/s, sleep and reload, paging, excavation and reentry.
The live Jolt motion checks (single, bridge, six and ten) and the capacity
handoff check also passed. Network authority, peer reconciliation, late
join and atomic recovery across all three stores belong to
[stage 8](DESTRUCTION_PLAN.md#8-persistence-networking-and-release).

## Replay the comparison

Build the [demo extension](INTEGRATION.md) into `demo/bin` first. Use Godot
4.8, Python 3.9+ on macOS or Linux, and FFmpeg for the optional video.
Use a fresh folder for each export.

```sh
out=$(mktemp -d)
cargo build --locked --release -p voxel-rapier --features parallel --example rigid_server
for scene in single bridge six ten; do
    godot --headless --path demo --fixed-fps 60 --script "$PWD/scripts/physics/export.gd" -- "$out" "$scene" || exit 1
done
python3 scripts/physics/compare.py "$out"
```

The exporter uses the original castle cuts, seed 731 and medium collision
profile. It freezes each group at handoff and collects the local static
triangles after the cuts. Both solvers release all groups at tick zero
against that same final scenery. Export order and terrain arrival may vary
across runs. Compare engines within one export. The file hash identifies
that input. The video restores the district meshes and drives them with
the recorded four-worker transforms. Each camera restarts the same trace.
The ambient track comes from the first camera pass. Playback shows
simulation time, independent of capture speed.

```sh
for solver in jolt rapier; do
    dir="$out/${solver:0:1}film"
    godot --path demo --fixed-fps 60 --resolution 1920x1080 --write-movie "$dir.avi" \
        --script "$PWD/scripts/physics/film.gd" -- "$out" "$solver" "$dir" > "$dir.log" 2>&1 || exit 1
done
bash scripts/physics/encode.sh "$out" "$out/comparison.mp4"
```

## Results · 21 December 2026

Apple M5 Pro, macOS arm64, Godot 4.8 stable with the demo Jolt settings
(24 velocity steps), Rust 1.96.1 release, Rapier 0.36.1 with defaults
and `parallel`, Parry 0.31.1 and Rayon 1.12.0. Worker counts set the
Godot pool or `RAYON_NUM_THREADS`. They do not cap total process threads.
Each row covers one fresh process and 360 ticks. Times are nearest-rank
milliseconds. Jolt measures intervals between physics frames, including
the headless host loop. Rapier times the Rust step including contact
collection. Both exclude scene creation, state sampling and JSON output.
Peak RSS includes the entire process and trace buffers.

| Scene | Engine | Workers | p50 | p95 | p99 | Peak MiB | Asleep at 6 s |
|---|---|---:|---:|---:|---:|---:|---:|
| Ten | Jolt | 1 | 0.944 | 2.102 | 4.087 | 282.0 | 16/25 |
| Ten | Rapier | 1 | 1.115 | 3.457 | 5.805 | 55.4 | 16/25 |
| Ten | Jolt | 4 | 0.765 | 1.245 | 1.348 | 286.4 | 16/25 |
| Ten | Rapier | 4 | 0.765 | 1.874 | 3.352 | 56.1 | 16/25 |
| Six | Jolt | 4 | 0.116 | 0.639 | 1.013 | 235.7 | 15/15 |
| Six | Rapier | 4 | 0.414 | 1.039 | 1.814 | 41.1 | 5/15 |

The ten-support export has 231,424 samples, 6,560,918.75 kg, zero initial
linear momentum, 60 members, 25 bodies and 1,903 shapes including 301
static meshes. Maximum first-step centre displacement was 43.7 mm for
Jolt and 3.5 mm for Rapier. Maximum rise was 0.213 m and 0.230 m.
Rapier's default penetration recovery of 3 m/s threw the Watch desk up
1.139 m. Capping correction at 0.08 m/s kept rise under the 0.25 m
fixture threshold with four solver iterations. This trades faster overlap
recovery for a gentler response at seams. Check deep overlaps separately.

All nine scenes retained every expected body and shape at the sampled
boundaries. Drop, excavation and 64-slot pool reached their floors, the
eight-cube pile stayed above ground, and a moving cube displaced the second
cube. Jolt needed an explicit wake on support replacement. Rapier left
four bodies awake in the single-tower case and ten in the six-support case
at six seconds. Investigate settling before sizing concurrent districts.

## Galaxy A16

SM-A166B, Android 17, arm64. Build the Android binary with
`ANDROID_API=24 bash scripts/android-build.sh --server --strip`. Copy the
executable and unchanged scene files to a fresh device scratch directory.
Run `RAYON_NUM_THREADS=4 toybox time -v ./rigid_server ten.json trace.json`
and repeat with one worker. The static Linux executable also ran on the
phone's Linux kernel, including the 270-tick check and the ten-support
trace. A separate Linux distribution was not tested.

```sh
rustup target add aarch64-unknown-linux-musl
CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld cargo build --locked \
    --target aarch64-unknown-linux-musl --release -p voxel-rapier --features parallel --example rigid_server
```

| Native Rapier | Workers | p50 ms | p95 ms | p99 ms | Steps over 16.67 ms |
|---|---:|---:|---:|---:|---:|
| Six | 1 | 28.80 | 44.54 | 55.24 | 333/360 |
| Six | 4 | 5.01 | 10.74 | 20.13 | 5/360 |
| Six repeat | 4 | 14.21 | 22.21 | 23.94 | 135/360 |
| Ten | 1 | 22.91 | 43.74 | 54.12 | 331/360 |
| Ten | 4 | 8.13 | 17.60 | 42.78 | 20/360 |
| Ten repeat | 4 | 10.37 | 18.68 | 29.12 | 35/360 |

The Android Rapier body states matched the desktop replay at every
recorded tick. This observation does not guarantee cross-platform
determinism. The ten-support four-worker Android process peaked at
57,004 KiB. No rendering, networking or live voxel edits ran in that loop.

A separate Godot 4.7.1 Android release app ran the same four exported
files under Jolt with one and four workers. It verified the headless
display driver and advanced at a fixed 60 Hz simulation rate. The measured
frame intervals clustered near the phone's 90 Hz display cadence even on
the resting bridge. Treat them as paced intervals only. Peak RSS covered
all four scenes in one process (309 and 311 MiB). Jolt slept 0/4, 3/3,
5/15 and 16/25 bodies respectively in both runs. Device load and thermal
state were uncontrolled. These trials cannot establish a mobile solver
speed ranking or a sustained frame rate.
