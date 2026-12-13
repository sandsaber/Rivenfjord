# Runtime checks after the Radeon measurements

These tests use the same Ryzen AI Max+ 395 host, Linux x86-64, Rust
1.96.1 and Godot 4.7.2. The [Radeon tables](../README.md) refer to the
earlier release at `54b2881f`. The cause of the three
[system GPU resets](../README.md#device-interruptions) remains unresolved.
The tests here cover CPU preparation, storage, streaming and software
rendering. Keep them separate from hardware frame-rate comparisons.
The [source measurements](measurements.zip) include per-process JSON,
CSV tables and the supporting memory and file-write probes.

## Physical debris in Godot

![Measured time between physics callbacks for Godot Physics and Jolt](../../../../doc/source/images/performance/physics.svg)

The [physics probe](../../../scripts/bench-debris-physics.gd) perforated
64 copies of a Blender panel and removed a horizontal band from each one.
The detached sections used 1,536 box shapes in total. The probe reset
their poses and velocities on the same tick, then let each backend
simulate the pile for 480 steps. At 60 steps per second this represents
eight seconds of simulation. Every body was asleep at the end of all ten
runs. The pile settled in different configurations on the two backends.

| Backend | Median time for 480 steps | Median interval during ticks 61–180 | p95 during ticks 61–180 | Slowest interval overall |
|---|---:|---:|---:|---:|
| Godot Physics | 1,519.68 ms | 4.611 ms | 8.169 ms | 10.561 ms |
| Jolt Physics | 309.52 ms | 0.563 ms | 0.724 ms | 3.915 ms |

Five process pairs alternated backend order using the same library at
`0fd6c0b3` and an isolated save folder per trial. Each plotted point is
the median of 75 intervals from 15 consecutive ticks across five runs.
The intervals include scene processing and data collection. Initial
preparation and mesh installation finished before timing began. The
simulation ran without a renderer and with a fixed time step. Jolt used
about one fifth of the elapsed time in this specific pile test. Godot
Physics reached sleep earlier in the median trace. Neither result predicts
the frame rate of a full game. See the [reproduction steps](../../COAST_BENCH.md#compare-physical-fragments)
and the `ticks.csv` table in the archive.

## First use of a model

![Cold CPU preparation by mesh and pitch](../../../../doc/source/images/performance/bakes.svg)

The [Godot probe](../../../scripts/bench-object-bake.gd) calls
`RivenVolume.prepare` on a new field and polls for completion at 100 µs
intervals. Each trial uses 12 horizontal scales per shape and pitch.
A second call at each scale must be a cache hit and must reproduce the
same template. Timings start before mesh extraction and end on the first
successful poll. They exclude hashing, mesh rebuild, collider installation
and rendering.

| Source | Pitch | Median cold ms before → after | p95 cold ms before → after | Median cached ms after |
|---|---:|---:|---:|---:|
| Torus, 9,216 triangles | 0.12 m | 104.11 → 23.60 | 124.15 → 28.15 | 1.51 |
| Torus, 9,216 triangles | 0.18 m | 118.84 → 17.75 | 125.27 → 20.39 | 1.29 |
| Cylinder, 2,048 triangles | 0.036 m | 52.14 → 7.58 | 85.70 → 9.38 | 0.37 |
| Box, 12 triangles | 0.035 m | 12.65 → 5.12 | 14.60 → 5.55 | 0.16 |
| Box, 12 triangles | 0.095 m | 6.48 → 2.88 | 7.36 → 3.90 | 0.16 |

The column scheduler previously gave equally sized strips to each worker.
Some strips crossed much more geometry than others, and a small grid
could run on a single thread even with thousands of triangles. That
explains the longer time at 0.18 m for the original torus. Workers now
claim batches based on grid and source complexity. The spatial hierarchy
uses a geometric midpoint split when the smaller child contains at least
a quarter of the faces. It falls back to a median split on skewed input.
Distance-only queries skip the nearest point's texture weights.

Five pairs of release processes ran in alternating order. The before and
after runtime sources correspond to `77dfbab1` and `8659b038` respectively.
The records identify the actual binaries by SHA-256. Across 1,200 calls,
the serialized grids matched byte for byte for every corresponding input.
Median process CPU time per 120 calls fell from 7.41 to 5.16 seconds.
These runs occurred without concurrent builds. They do not measure
the scheduling impact on other workloads in a game.

From `rust/`, run the same probe once per build in a fresh Godot process.

```sh
data=$(mktemp -d)
XDG_DATA_HOME="$data" bash demo/start.sh --headless \
    --script "$PWD/scripts/bench-object-bake.gd"
cat "$data/godot/app_userdata/Rivenfjord/object-bake.json"
```

A separate [four-worker test](../../../voxel-core/tests/destruction_service.rs)
started four cold requests for the same 56³ box together. Sharing the
in-flight bake reduced median elapsed time from 30.06 to 9.49 ms and CPU
time from 118.67 to 30.99 ms. This compares `623a9b41` and the change in
`01e57b4b`, with three warm-up processes and 21 alternating pairs.
The timings include process startup. Other CPU work could overlap this test.

## Repeated saves and district reloads

![Allocator retention during 240 accelerated cycles](../../../../doc/source/images/performance/memory.svg)

Two simultaneous headless processes ran the [accelerated district test](../../COAST_BENCH.md#check-district-persistence-without-rendering)
for 240 cycles each. Every cycle cut one wall and two bridge supports,
committed a checkpoint with detached parts, left the district, returned,
restored the checkpoint and drained the debris pool. Both runs completed
in about 430 seconds, with no pending district jobs, active bodies or
orphan nodes at any checkpoint.

Both used the same release library and game scripts except for
`archive.gd`. The first run used the original worker pool. The second
used the persistent writer and verified temporary file from the
`34001c58` change, before the final slot parity check was added.
The single writer reuses temporary serialization space across saves.

| Median over 20 cycles | First 20 | Cycles 111–130 | Last 20 |
|---|---:|---:|---:|
| Free space in glibc arenas, original | 44.8 MiB | 82.7 MiB | 90.3 MiB |
| Free space in glibc arenas, persistent writer | 35.1 MiB | 42.3 MiB | 42.1 MiB |
| In use, original | 126.0 MiB | 130.1 MiB | 130.9 MiB |
| In use, persistent writer | 124.4 MiB | 127.4 MiB | 128.2 MiB |

A diagnostic thread sampled glibc `mallinfo2` at 100 ms intervals. Each
row uses the last available sample before the checkpoint. The allocator
stayed at its default settings. Other processes were active and the host
swapped memory during the run, which makes RSS alone misleading. The
CSV files include RSS, high-water mark, swap and direct mappings. The
harness itself retains per-cycle records. The test shows reduced retention
in this workload. It cannot exclude a leak over longer play sessions.

The longer headless workload on `0fd6c0b3` completed 72 checkpoints
and 2,552 wall strokes in 602.91 seconds. Each cycle read its committed
debris, unloaded the district, checked the restored wall and drained
the pool. Every sample had 1,876 nodes, 1,424 terrain blocks, zero orphan
nodes and no queued district work. Peak RSS reached 281.2 MiB. Swap use
reached 73.3 MiB. See `district-soak.json` in the measurement archive.

## Disrupted writes

The [checkpoint tests](../../../demo/tools/checkpoint_check.gd) run against
the extracted demo. A Linux child process with a 512-byte file limit first
saves 238 bytes, then attempts two larger writes. Both writes must fail,
both reopen checks must return generation 1 and the next small write must
succeed. The previous implementation acknowledged two incomplete files.

The [region tests](../../../voxel-core/src/streams/region/region_file.rs)
exercise short writes, journal recovery, interrupted replacement and gaps
between sectors. In a separate Linux test, limiting the file size to the
existing region length forced an error on append, equal-size overwrite and
growth. Blocks 42, 43 and 44 remained readable on the live handle and after
reopening. The Godot test reproduced the growth failure across three
processes. Before the fix the same test returned 43, 44 and a read error.

The extra I/O is measurable. On the local Btrfs volume a region of 4,096
blocks took 8.61 → 23.59 µs per append and 7.51 → 24.35 µs per same-size
overwrite. These are medians of batch averages, with five alternating
process pairs, one append batch and three 100-write replacement batches
per process. Each write includes LZ4 serialization of a 16³ block with
one changed voxel. Other host workloads can affect these timings.
When a replacement changes the sector count, it also needs room for a
staged copy of the region. Power loss and simultaneous independent
processes writing the same world remain outside these tests.

## Materials and collision

The [finish tests](../../../voxel-core/tests/destruction_finish.rs)
cover material choice along an intact bevel, cut faces, small builds,
secondary UVs and vertex colours. An intact Smooth test box previously
received 2.55 m² of cut material on its edges. After the fix that area was
zero. An independent Godot check found no colour mismatch at 192 sampled
Smooth positions and 165 Blocky positions on a continuous gradient. The
import and restore tests use a two-material model exported with Blender 5.3.

Smooth triangles crossing from one finish to another now split at shared
edge midpoints. A closed-mesh check counts every directed edge and its
reverse before and after cropping the detached piece. This removes visible
teeth at the boundary, with a small cost on the tested wall.

| Median per cut | One finish per triangle | Split boundaries |
|---|---:|---:|
| Visible triangles | 6,200 | 6,472 |
| Collider installation | 3.13 ms | 3.34 ms |
| Synchronous stroke | 5.40 ms | 5.67 ms |
| Solid samples | 6,092 | 6,092 |

The headless check used four pairs of Godot processes with an 8.5 × 4.5 × 3 m
box, 0.25 m pitch and 1.68 m cuts followed by 2.4 m repairs. Each side
recorded 80 cuts and 80 repairs after discarding the first four operations
per process. The test disabled effects on this isolated object to time
geometry and collision. A software-rendered test was running in parallel.
Treat these small differences as an indication of cost, not a frame-rate
prediction.

## Streaming across the coast

A separate Godot run used an isolated Xvfb display and Mesa llvmpipe
26.3.2 at 1920 × 1080 with the Vulkan Mobile renderer, six software
rendering threads and no access to the graphics device. The workload
alternates six seconds of wall edits with a 24-second flight, with no
fixed timestep or FPS cap. **This is a software stability test.**
Its output is excluded from all Radeon tables.

The first run uncovered a real failure. The terrain stopped accepting
updates on the first flight and reported `InvalidAcceptedSnapshot`.
All 19 later circuits had zero terrain loads, unloads and mesh builds.
The scenario's old totals still produced a success marker. The external
runner rejected the run on the engine errors. The isolated system also
had no DRM directory, which the sampler now checks before reading.

The [reentry fix](https://github.com/sandsaber/Rivenfjord/commit/45194212)
keeps coarse collision data ready and assigns a fresh revision to a changed
payload. A focused release test failed on the old library and passed three
times after the fix. Four more runs varied the time given to workers
between submissions. The [automated route](../../../demo/tools/coverage_check.gd)
includes two irregular circuits and a final teleport. It requires fresh
terrain and active visual and collision coverage at the destination.

The retry with the fix and [per-circuit checks](https://github.com/sandsaber/Rivenfjord/commit/e7ced7dc)
completed 20 circuits in 600.20 s without logged errors. It recorded
234,686 loads, 234,980 unloads, 99,736 mesh builds, 63 cuts, 63 repairs
and 20 district unloads. No orphan nodes were sampled. RSS peaked at
1,934.6 MiB, and the host swapped up to 1,444.5 MiB of this process
during the last three circuits. Build jobs were active. The late fall
in RSS does not demonstrate a reduction in live memory.

The Jolt run at `0fd6c0b3` completed 20 circuits in 600.07 seconds. It
loaded 224,894 blocks, unloaded 224,868 and built 91,669 meshes, with
54 cuts and 53 repairs. No coverage errors or orphan nodes appeared.
The host was also building libraries, so the two software runs cannot
establish a difference in backend speed. The archive has a summary and
per-circuit CSV for each attempt, including the rejected one.

### Distribution checks

The two Linux demo ZIPs built from `98d6c9b2` contain the same native
library and scripts. Only `project.godot` differs. The packager checked
the same actions on both backends, including mesh import, wall edits,
debris, short writes, camera travel and process restart. The 64-body
physics test and two long follow-up tests above used the earlier
`0fd6c0b3` build. Its Linux shared library and the shipped binary differ
only in the embedded commit and ELF build identifiers.

The final workspace test runs passed 2,894 tests with default features
and 2,896 with all features. The five ignored timing or diagnostic tests
passed separately. ThreadSanitizer passed ten tests, including concurrent
cache clearing and abandoned mesh results. The [archive test target](../../../fuzz/README.md)
also completed 2,396,607 inputs over 101 seconds without a failure.
It limits the input and declared decompressed payload to 64 KiB.
