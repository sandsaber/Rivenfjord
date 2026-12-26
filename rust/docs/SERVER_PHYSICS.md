# Standalone rigid physics · stage 7a

Rapier 3D was the first standalone server. [Stage 7b](NATIVE_PHYSICS.md)
then measured native Jolt against it. The ten-support collapse took 65 ms
instead of 319 ms on an M5 Pro with four threads and 384 ms instead of
2.5 s on a Galaxy A16 with one. Jolt became the server backend, and the
Rapier package left the repository in December 2026. Revision `328a4ed7`
is the last on `master` that has it. This page keeps the stage 7a record.
For a server use [the Jolt castle](CASTLE_RESTART.md).

Inspect the [measurements and input hashes](benchmarks/server-physics.json).

## Handoff

The [handoff](../voxel-core/src/destruction/rigid.rs) carries SI units and
xyzw unit quaternions. A member maps model coordinates to body coordinates.
The body maps those to world coordinates. Linear velocity belongs to the
centre of mass. Use the voxel mass, local centre and diagonal inertia.
Collision geometry contributes no extra mass.

## Export the scenes

Build the [demo extension](INTEGRATION.md) into `demo/bin` first. Use Godot
4.8 and a fresh folder for each export.

```sh
out=$(mktemp -d)
for scene in single bridge six ten; do
    godot --headless --path demo --fixed-fps 60 --script "$PWD/scripts/physics/export.gd" -- "$out" "$scene" || exit 1
done
```

The exporter uses the original castle cuts, seed 731 and medium collision
profile. It freezes each group at handoff and collects the local static
triangles after the cuts. A solver releases all groups at tick zero
against that same final scenery. Export order and terrain arrival may vary
across runs. Compare runs within one export. The file hash identifies
that input.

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

SM-A166B, Android 17, arm64. The static Linux executable also ran on the
phone's Linux kernel, including the 270-tick check and the ten-support
trace. A separate Linux distribution was not tested.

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
