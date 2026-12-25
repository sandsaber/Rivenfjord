# Finding the source surface after a cut

20 December 2026 · [Plan](DESTRUCTION_PLAN.md) · [Measurements](benchmarks/surface.json) · [Protocol](COAST_BENCH.md#compare-full-surface-rebuilds)

**Rebuilding a cut surface got faster on both devices. Tuning stops
at this checkpoint.** The Galaxy A16 still misses the frame p99 target and response
varies between waves. The reference is `9a75f7f1b`. The new libraries
were built with the source changes in the working tree. Their embedded
revision still names the reference. The data file identifies each binary
by its SHA-256 digest.

## What changed

The [previous profile](REINSTALL.md#where-transvoxel-contributes)
identified triangle emission as the largest cost inside tile construction.
An instrumented run across 11 castle models measured 10.97 ms selecting
source faces and checking their orientation, and 1.56 ms interpolating
attributes for 71,500 projected triangles. These intervals are nested
inside emission. The timers themselves raised the measured emission time
from 15.45 to 16.54 ms. The models have uniform vertex colors. Gradient
colors can require additional corner queries.

The [source hierarchy](../voxel-core/src/destruction/source/bvh.rs)
stores a box with each triangle index in traversal order. The query
skips the expensive closest-point calculation when the box is farther
away than the accepted hit. It keeps near ties for the exact comparison
and resolves equal distances in source order. The extra 24 bytes per
source triangle cost 24 MiB at the one-million-face limit. Each immutable
source shares its index among edits. Calculating the same boxes during
each query saved the memory but took 12.13 ms for emission compared with
11.12 ms using stored boxes.

[Chart selection](../voxel-core/src/destruction/source.rs) first searches
within one pitch for a remeshed face. A miss retries the complete search.
Overlapping shells keep the existing boundary test. The cut, contact
geometry, material policy, sparse terrain, Transvoxel tables, solver
settings and save formats are unchanged.

On the M5 Pro, the sum of per-model medians across the four tile
intervals fell from 19.10 to 14.83 ms. Parallel tile intervals can overlap.
All 16,469,719 bytes of the eleven instrumented output dumps matched.
The comparison covered tile coordinates, material slots, vertex counts,
positions, normals, UVs, colors and tangents. The probe included secondary
UV arrays when present. Its full-search and optimized versions ran in
temporary copies of the core. The new unit tests also compare filtered,
bounded searches with exhaustive triangle evaluation and exercise a
projection beyond the first radius.

## Fixed work through the public extension

The [repeatable fixture](../demo/tools/surface_bench.gd) times the complete
synchronous rebuild, including support and separation. Times below are
the sum of eleven medians after one warm-up and 25 measured iterations per
model. Every model improved. All trials agreed on detached pieces, solid
sample counts and 257,166 emitted vertices. Counts alone do not verify
render attributes.

| Device | Reference ms | Current ms | Reduction |
| --- | ---: | ---: | ---: |
| Galaxy A16, Godot 4.7.1 | 76.660 | 60.929 | 20.5% |
| M5 Pro, Godot 4.8 | 12.680 | 9.789 | 22.8% |

Mac results use the median of three fresh headless runs per build in
ABBAAB order. Android used the same fixture as a scene node on the
release template once per build. Both use Jolt. The earlier CPU probe
and this elapsed-time fixture time different operations.

## Rendered collapse and moving edits

The [protocol](BURST.md) kept smooth mode, 60 Hz simulation, 64 slots,
the complete settling window and drain. Each entry below is a single
run. The SM-A166B used Jolt, 2340 × 1080, low at 0.75 scale, 175 warm
templates, three seconds of warm-up and ten seconds between trials.
Battery Saver was off. Battery temperature was 30.0–30.4 °C on the
reference and 30.7–31.0 °C on the candidate. Mac ran high, Metal,
3456 × 2104 fullscreen, VSync off, capped at 60 FPS with two seconds of
warm-up and normal startup. Both requested eight seconds plus drain.

| Route | FPS before / after | Frame p99 ms before / after | First movement ms before / after |
| --- | ---: | ---: | ---: |
| A16 ten cuts | 30.72 / 31.03 | 58.64 / 62.26 | 602 / 540 |
| A16 five edits | 28.91 / 28.62 | 58.93 / 69.31 | 460 / 418 |
| A16 continuous | 28.19 / 28.42 | 74.92 / 69.47 | 421 / 410 |
| Mac Jolt ten cuts | 59.99 / 60.00 | 19.34 / 19.88 | 99 / 99 |
| Mac Jolt five edits | 60.00 / 59.99 | 18.84 / 18.67 | 201 / 184 |
| Mac Jolt continuous | 60.00 / 59.99 | 18.87 / 19.89 | 184 / 184 |
| Mac Godot Physics ten cuts | 59.98 / 59.97 | 18.51 / 20.08 | 100 / 83 |
| Mac Godot Physics five edits | 59.98 / 59.98 | 18.95 / 19.66 | 201 / 201 |

Both ten-cut comparisons ran two waves and reached 58 members. First
movement uses the lower observation. The slower A16 wave took **865 ms**
versus 700 ms previously. Both five-edit runs completed one wave. On
the phone their median edit-to-frame time fell from 73.0 to 41.6 ms.
On the Mac with Jolt it rose from 16.2 to 27.9 ms. Continuous runs
accepted 16 hits on Android and 22 on Mac in each version. Individual
contacts and the number of moving members varied.

On the phone, p99 with active debris matched the full-window p99 for
all six trials. The five-edit route had 16 frames over 50 ms out of
229, previously 18 out of 232. Their mean duration rose from 54.2 to
58.6 ms. The interval from the first physics tick to the process signal
rose from 24.6 to 31.6 ms on those frames. Median GPU time stayed close
to 29 ms. Timers overlap. Faster surface generation alone cannot meet
the frame target. On Mac with Jolt the active continuous p99 increased
from 20.18 to 20.24 ms.

## Separate physics thread experiment

Enabling a separate physics thread in a temporary project made direct
space access fail during debris installation. Reading the backend on
the first physics tick fixed that lookup. A moving edit still failed
when the benchmark cast a ray outside the physics tick. The two-wave
route without these edit rays completed on the phone at 29.81 FPS,
80.53 ms p99 and 666 ms to first movement. The mean physics window in
frames over 50 ms fell to 17.06 ms, but the complete frames took longer.
The window includes callbacks and waits. Keep the current threading
configuration and retain the ray checks.

## World interaction

The other routes used normal startup. The Android reference here is
the [prior release trial](REINSTALL.md), with the same library as the
fresh destruction baseline. Streaming loaded 5,764 blocks and built
2,771 meshes on both versions. Median wall-edit latency fell from 131.7
to 110.7 ms. The slowest edit rose from 299 to 316 ms. The two timed
runs completed 61 and 70 cut or repair operations. Save and reload
completed 13 and 15 cycles. These counts vary with throughput.

| A16 route | FPS before / after | Frame p99 ms before / after |
| --- | ---: | ---: |
| Explore | 42.62 / 42.80 | 35.34 / 34.25 |
| Stream | 33.33 / 38.61 | 45.11 / 38.21 |
| Wall edits | 37.17 / 38.96 | 49.11 / 48.11 |
| Save and reload | 38.00 / 39.80 | 37.26 / 39.86 |

On the fullscreen Mac both Jolt builds held 59.98–60.00 FPS through
these four routes. Frame p99 changed from 18.49 to 18.64 ms exploring,
18.60 to 18.58 ms streaming, 19.71 to 20.37 ms editing and 18.61 to
18.36 ms saving. Both completed 135 edits and streamed 6,094 blocks.
The save route completed 29 cycles after the change versus 30 before.

During simultaneous collapse, movement, picking and terrain edits the
phone registered 19 hits in 19 overlapping frames, previously 12/12.
The worst interval remained about 71.5 ms. Ground cuts took 56 ms
versus 58, repair took 81 versus 63, saving took 111 versus 116 and
returning took 2,009 versus 1,710. Both versions loaded 840 blocks and
built 304 meshes. Mac registered 8/8 overlapping hits with Jolt and
7/7 with Godot Physics. Every mixed run recovered all 16 saved bodies.
Recheck the slower repair and return across multiple fresh saves.

## What the camera saw

The Mac recording follows 720 fixed steps at 60 Hz with normal startup.
The front tower tips first, then the side towers separate. The phone
recorded 601 frames over 20.89 seconds with warm templates and the
capture camera. The first release took 1,273 ms while recording.
Twenty frame intervals exceeded 50 ms. From 5.707789 to 5.852133 s the
front tower kept tipping in the same direction across a 144 ms gap.
The video retains the original timestamps. The capture itself can add
delay. Neither recording contributed to the performance tables.

### Same camera without screen recording

Temporary A16 diagnostics used the same viewpoint, ten simultaneous
cuts, low profile, warm templates and Jolt. Each run covered 12 seconds
from the cuts. A monotonic clock measured intervals between process
signals and the first displacement of an occupied center over 1 mm.
Counts include the first interval from the cut request.

| Probe | First movement ms | Frames over 50 ms | Longest ms |
| --- | ---: | ---: | ---: |
| Current settings | 1,142 | 17 / 379 | 83.9 |
| Three distinct nearby cells out to 108 m | 611 | 18 / 366 | 78.7 |
| Same settings with install phase timers | 550 | 20 / 367 | 84.0 |
| Same timers, polling coordinated jobs without waiting | 560 | 27 / 364 | 81.2 |

Five of the 17 slow baseline frames coincided with a change in active
body count. The longest interval ended 6.215 s after the cuts, with
58 bodies and no new handoff. It included 55.3 ms between the pre-draw
and post-draw signals and 25.6 ms across four physics ticks. These
intervals include waits. The camera can hitch even without recording.
This does not identify the cause of the 144 ms gap in the separate video.

The wider range made the first response faster from this distant camera.
It did not reduce the number of long frames. Its effect on traversal
and district return is unverified. Keep the existing 52 m range and
the current wait policy. No diagnostic variant ships.

The trial identifiers in the data file use `faceOldA` and `faceA` for
the Android destruction pair and `ptA` for the discarded thread probe.
`packedWorldRoutes` and `faceRoutes` hold the other phone workloads.
On Mac `packed` denotes the reference and `face` the candidate. A final
`G` selects Godot Physics. The CPU probe compares `projection0` with
`releaseFace`. The two intermediate probes add timers (`projectionTimes`)
or calculate bounds on demand (`nearLive`).

## Verification

The primary 30 cases passed on each backend. All 180 cut ledgers
balanced, with zero ticks of generation skew. All six viewer departures
and 60 extra stress cases passed. The largest rises in the primary runs
were 0.2055 m with Jolt and 0.1861 m with Godot Physics. Neither solver
was retuned. Both normal and cascade rockfalls passed on each backend
this time. Keep the [earlier intermittent failures](REINSTALL.md#correctness)
in the regression history.

Both backends passed the six support and handoff fixtures and 16 demo
checks each. The standalone server saved, replicated and reloaded a
fresh world. The 17-step verification passed, including 3,208 default
and 3,210 all-feature Rust tests with six ignored per suite, 202 Python
tests, Clippy, formatting, all 21 smoke checks and API comparison.
Existing upstream omissions remain. ThreadSanitizer and the dependency
audit were outside this run. The sandbox denied macOS swap and system
certificate queries in headless checks. The release recordings and
rendered benchmarks ran outside that sandbox.
