# Castle contact and motion · 20 December 2026

[Stage 1](DESTRUCTION_PLAN.md#1-terrain-masonry-and-handoff-geometry) covers
a footing, its terrain and its immediate neighbours. The geometry and
fixtures are in `a6b1c9713`. The [older investigation](CASTLE_MOTION.md)
records the original 1.977 m upward step. Its camera left some ground
collision outside the active region, so that recording cannot serve as a
controlled timing baseline.

## Setup

The measurements below used a local release build of `voxel-gdext` with
the stage 1 changes on `cc159cb50` before committing. The embedded revision
was `cc159cb508aa191a307aa1253f318b619377a5ae`. The macOS library's SHA-256
was `d66584d776aa33c22735bc7645f7464f002b49d46053cc11f36ad415e5928d47`.
The two demo copies shared that library, the medium profile and the
same authored layout. The source copy reported
`GodotPhysicsDirectSpaceState3D`. The other used the Linux packager's
`jolt_settings` on macOS and reported `JoltPhysicsDirectSpaceState3D`.
No Linux archive was built in this run.

The host was an Apple M5 Pro with 18 logical CPUs and 64 GiB, running
Godot 4.8 stable. The [motion fixture](../demo/tools/castle_motion_check.gd)
cuts the same 23% band in every run. The terrain viewer starts at
(−67, 24, −65). Each run verifies collision under the supports, observes
contacts independently of damage, measures each centre of mass at 60 Hz
and waits at least 900 ticks after the last work or release. A separate
free body fell 2.724 mm on its first step. A box on a rigid floor stayed
supported. Async completion and contact ordering vary between runs.

## Local acceptance

Three runs per row per backend, with no change to the original 10 cm
first-step, 10 cm unexplained upward-step and 25 cm cumulative rise limits.
The figures use the maximum over the three runs for each backend. The
four omission rows disable one named intact collider in a diagnostic
copy of the RavenBase fixture.

| Scenario | Godot Physics passed | First step / rise (mm) | Jolt passed | First step / rise (mm) |
| --- | ---: | ---: | ---: | ---: |
| NorthFoot1 | 3/3 | 2.7 / 34.6 | 3/3 | 39.5 / 71.0 |
| RavenBase | 3/3 | 2.7 / 24.0 | 3/3 | 39.0 / 40.8 |
| Pier1 and Pier2 | 3/3 | 2.7 / 19.6 | 3/3 | 38.3 / 41.3 |
| Omit Court0_0 | 3/3 | 2.7 / 33.0 | 3/3 | 32.8 / 63.0 |
| Omit CaveGateBase | 3/3 | 2.7 / 20.2 | 3/3 | 39.0 / 40.8 |
| Omit NorthFoot0 | 3/3 | 2.7 / 23.2 | 3/3 | 39.0 / 40.8 |
| Omit Raven | 3/3 | 2.7 / 25.7 | 3/3 | 39.0 / 40.8 |

The slowest apparent releases had contacts. NorthFoot1 rested against its
stump and neighbouring buttresses. RavenBase could rest against Court0_0
and its own retained material. Six additional checks moved the viewer
180 m thirty ticks into the collapse, once per local fixture and backend.
All six passed. District unload and reentry have their own regression.

### Ownership under excavation

The [ground test](../demo/tools/ground_contact_check.gd) runs against
live streamed terrain. It changes the field before polling a worker, waits
for a deliberately deferred collider, edits again after tiles have staged,
and requires exactly one publication of the retried cut. Both backends
preserved the following counts through the same operations.

| Source | After cut | Static before digging | Embedded subset | Static after digging | Debris after digging |
| --- | ---: | ---: | ---: | ---: | ---: |
| NorthFoot1 with local digs | 28,560 | 7,559 | 1,439 | 0 | 28,560 |
| CrownBase | 6,320 | 6,320 | 5,688 | 0 | 6,320 |

The footing settled before save. Restoring it preserved the static count,
active body count and total. A legacy layout without an explicit tag
round-tripped a RavenBase delta against the original tapered plinth.
Standalone tests cover a ridge, an open pocket, a cave roof, a diagonal
cut, a buried strike, painted samples, both meshing modes and rejection
of a split that cannot fit all large islands.

### Collision fit

The tower owns the shared corner. The [citadel check](../demo/fortress/check.gd)
compares upper foundation triangles with the tower footprints. The largest
remaining projected overlap was 0.0000365 m² at the common top. This
measurement covers the authored joint. It cannot certify every contact
after the masonry rotates. All 175 source solids passed the walking and
geometry regression.

The [envelope tests](../voxel-core/tests/destruction_envelope.rs) compare
1, 4, 8, 32, 128 and 256 boxes. One box closes the door. Three boxes
preserve the full 1.5 m² opening at budgets of four or more, including
with the 8 cm contact clearance. A cut footing with a metal repair
needs 39 boxes for exact occupancy. At the demo budget of 128, the
exposed-face inset added zero excess volume, removed 1.8451 m³ of
collision volume from 8.7812 m³ and missed 6.4883 of 38.25 m² of sampled
surface contact. The occupied samples still determine mass and inertia.
Contact clearance remains a trade-off on thin and irregular pieces.

## Group checks for stage 2

| Fixture | Godot Physics passed | Max first / rise (m) | Jolt passed | Max first / rise (m) |
| --- | ---: | ---: | ---: | ---: |
| Six supports | 2/3 | 0.0027 / 0.7864 | 1/3 | 0.0419 / 1.8666 |
| Ten supports | 3/3 | 0.0027 / 0.1996 | 3/3 | 0.0913 / 0.2294 |
| Six with secondary hits | 3/3 | 0.0734 / 0.1088 | 1/3 | 0.0418 / 0.9928 |

**55 of the 60 primary runs passed.** The five failures all exceeded the
rise limit later in the simulation. None exceeded either single-step
threshold. No sustained underground escapes were observed in this matrix.
Earlier builds did show escapes, including when a terrain ray hit the
ground. Three runs cannot rule out a rare recurrence.

The largest rise was RavenGallery on Jolt. Its first displacement was
2.7 mm, rise during the first 30 intervals was zero and its largest
unexplained upward step was 1.4 mm. Its main contacts were Raven and
the tower posts. NorthWall0Sill on Godot Physics contacted NorthFoot0,
NorthWall0 and the buttresses. The next experiment should trace transfer
of momentum through those contacts and compare simultaneous activation.
Keep these cases failing until the group criteria are met.

## Real-time rendering

Separate from the 60 Hz capture, the Metal mobile renderer ran the
`collapse` benchmark at 1920 × 1080 with VSync disabled and a 60 FPS cap.
Each of three runs per backend used a fresh world, two seconds of warm-up
and eight seconds measured, completing three waves of ten support cuts.

| Backend | Mean FPS range | Frame p99 per run (ms) | Median p99 (ms) | Worst frame (ms) | Peak bodies |
| --- | ---: | --- | ---: | ---: | ---: |
| Godot Physics | 59.96–59.98 | 19.756, 19.327, 19.597 | 19.597 | 25.715 | 57 |
| Jolt | 59.98–60.00 | 20.132, 19.424, 19.379 | 19.424 | 22.128 | 59 |

All six workloads completed. One Jolt run missed the 20 ms p99 target
by 0.132 ms. The 50 ms maximum held. The uncapped and endurance targets
need separate measurements. The [recording driver](../scripts/capture-castle.gd)
uses a fixed step and prepares ten actors before filming. It demonstrates
the trajectory and makes no measurement of rendering throughput.

## Verification record

The Rust workspace passed with default features (3,183 tests) and all
features (3,185 tests). Each run ignored six timing or diagnostic tests.
Clippy, formatting, 177 Python checks, the Godot API comparison and the
standalone Rust server check passed. The driver now handles an empty
array under macOS Bash 3.2. The transcript reached scene 21, including
the failed write and retry, and the separate Forward+ rendering check
passed. Each backend passed 16 demo scenarios. Both Jolt rockfall runs
passed. ThreadSanitizer and the dependency advisory audit were skipped.

After committing the implementation, a fresh release build reported
`a6b1c9713c045ed149d6a1fa01a72389c0ab96fa`. The two live ground tests
and eight additional long runs (footing, tower, bridge and ten supports
on each backend) passed. These checks are independent of the matrix
above. The next documentation commit changes no runtime code.
