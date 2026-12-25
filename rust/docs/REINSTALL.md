# Moving edits and surface construction

20 December 2026 · [Plan](DESTRUCTION_PLAN.md) · [Trial data](benchmarks/reinstall.json) · [Fixed-work protocol](COAST_BENCH.md#compare-the-same-24-moving-edits)

**Replacing a moving field took less CPU time. The A16 frame and first
movement targets remain open.** The reference is `09a8954b8`. Release
libraries built from the subsequent working tree report the base hash.

## Same work on both builds

A 235,880-byte delta took 88 µs to retrieve and 5786 µs to convert to
text in one instrumented phone run. Staged workers now prepare the
padded Base64. The owner constructs the Godot string. The temporary
encoded copy takes four bytes per three binary bytes, plus padding.
The first read releases it when uniquely owned. Branches can share
the cache. The binary format and standalone dependencies are unchanged.

A moving edit also retains the exact prefix of its box colliders. Bounds,
order and solver bias must agree. Removal proceeds from the end. A new
hull, staged install or recycled body starts fresh. This retains the
last box layout in memory. The district still budgets 128 shapes.

The [fixture](../demo/tools/reinstall_bench.gd) cuts two rings of holes
in a released plinth moving through empty space. It checks every
archive against Godot and every shape count against the calculated
layout. Both builds and platforms agreed on all 24 sample and shape
counts, from 44,180 samples and 34 shapes after the first cut to
42,800 and 52 after the last. The peak was 126 shapes.

| Device and build | Prepare p50 ms | Install p50 ms | Install p95 ms |
| --- | ---: | ---: | ---: |
| Galaxy A16 reference | 6.314 | 4.669 | 6.601 |
| Galaxy A16 current | 6.604 | 2.284 | 4.633 |
| Mac reference | 1.986 | 0.896 | 1.246 |
| Mac current | 2.055 | 0.355 | 0.735 |

Both platforms used Jolt. Mac numbers are medians of three headless
release trials. Android ran the identical strokes as a scene node on
the matching 4.7.1 release template, one run per version. Preparation
is synchronous in this fixture and includes the extra encoding work.
Normal gameplay uses the worker queue.

## Rendered results

Use the [previous protocol](BURST.md). The A16 ran at 2340 × 1080,
low, 0.75 3D scale and warm templates for destruction. The M5 Pro
used Godot 4.8, Metal high, fullscreen 3456 × 2104, 60 FPS cap and
normal startup. Each row represents one trial.

| Route | FPS | Frame p99 ms | First movement ms |
| --- | ---: | ---: | ---: |
| A16 ten cuts, reference | 30.08 | 65.82 | 540 |
| A16 ten cuts, current | 30.48 | 60.90 | 543 |
| A16 five edits, reference | 29.12 | 58.68 | 497 |
| A16 five edits, current | 28.79 | 68.01 | 552 |
| A16 continuous edits, current | 28.23 | 81.40 | 411 |
| Mac ten cuts, reference | 60.00 | 19.48 | 99 |
| Mac ten cuts, current | 59.99 | 19.34 | 99 |
| Mac five edits, reference | 60.00 | 19.87 | 201 |
| Mac five edits, current | 60.00 | 18.84 | 201 |

Both ten-cut comparisons completed two waves. Each fixed-hit run reached
58 members. The five-hit A16 median edit latency increased from 50.3 to
60.4 ms despite faster installation in the controlled test. This interval
includes queueing, simulation, scheduling and a display frame. The
continuous run accepted 15 edits and cannot isolate cost per hit.
An earlier instrumented pair (`shapeBase` and `shapeAfter`) also differed
in accepted hit counts. Keep those data separate.

With normal startup the phone reached 42.62 FPS exploring, 33.33
streaming, 37.17 editing and 38.00 saving. Wall-edit median latency
rose from 103.5 to 131.7 ms. The mixed route recorded 12/12 overlapping
ray hits and restored all 16 bodies. Ground editing, repair, save and
return took 58, 63, 116 and 1710 ms. Both Mac backends restored 16 bodies.

The separate Android recording retained 629 timestamps over 20.91 s.
Its longest interval was 58 ms. From the recording camera the first
release took 1.09 s with warmup. The Mac video shows 720 fixed steps.
Neither video is included in the timing table.

## Where Transvoxel contributes

The smooth [object mesher](../voxel-core/src/destruction/mesh.rs) uses
regular cells at LOD 0. [Transvoxel](https://transvoxel.org/) also
supplies transition cells to stitch different terrain resolutions.
These fragments need no transition cells. Moving contact geometry comes
from the occupied field and certified source hulls in
[debris.rs](../voxel-core/src/destruction/debris.rs). Static collision
can still depend on surface triangles.

An isolated release probe on the M5 Pro used 11 authored meshes, pitch
0.25, margin 2, smooth mode and a horizontal cut at 23% of each model's
height. It rebuilt all dirty tiles of the parent and detached islands,
without live terrain. Each run summed per-tile elapsed time across
workers. After one warm-up, take 25 observations per model and sum the
per-model medians for each interval. [Per-model results](benchmarks/destruction-mesh-profile.json)
include both the normal code and a rejected BVH experiment.

| Interval within tile construction | Share |
| --- | ---: |
| Gather samples and check occupancy | 4.00% |
| Transvoxel regular cells | 12.28% |
| Reconstruct edge crossings and classify finishes | 2.68% |
| Split and emit triangles, including source projection and surface attributes | 81.04% |

These intervals exclude later indexing, uploads, physics and drawing.
Parallel intervals can overlap. They cannot predict device FPS. Reducing
the source BVH leaf size from four faces to two gave mixed results across
models. The runtime keeps the existing tree and Transvoxel tables.
Profile nearest-face selection and material projection separately next.

## Correctness

The three-or-more-member Jolt preset now reports up to 64 contact points.
At 32, the bridge missed an impact in five of 20 trials. At 64 it
passed all 20 and used up to 38 contacts. Godot Physics keeps 256.
The existing motion and early descent thresholds are unchanged.

The final sequential motion matrix passed 30/30 on both backends.
One of six extra viewer departures failed on Godot Physics when a
post rose 5.91 m. In a separate concurrent matrix a secondary strike
displaced an initially stationary fragment by 0.14 m in one step.
An extra 30-case stress run also saw a 3.42 m rise. The Jolt stress
set passed. The ordinary rockfall test passed on both backends. Godot
Physics again missed the additional hit required by the cascade test.
Retain these failures alongside the successful primary matrix.
