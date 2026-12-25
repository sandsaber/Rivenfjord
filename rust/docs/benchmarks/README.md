# Shattered Coast measurements

For the later Mac M5 Pro, Galaxy A16 and Galaxy S26 Ultra comparison,
see [tower edits and mine ticks](../../../research/c6-rollout/README.md).
The [gallery](../../../doc/source/demos/index.md) shows the related
gameplay. Capture runs have a separate clock.

The [revision table](revisions.tsv) maps the IDs in the original measurement
files to the same source trees after the history migration. Artifact
checksums and recorded measurements retain their original values.

For fixed-step standalone servers see the [native physics comparison](../NATIVE_PHYSICS.md),
[shared fixtures](native-physics/fixtures.tar.xz) and [results](native-physics/results.json).

The [reproduction guide](../COAST_BENCH.md) describes the workloads, validity
checks and timers. Measurements use the real renderer and wall-clock
intervals, uncapped or at the frame cap of a workload. A fixed simulation
step is used only for recording
[the animation](../../../doc/source/images/shattered/collapse.webp).

The [Godot 4.8 report](godot-4.8/README.md) covers the `17f1c06e5` Linux
release at 1920 × 1080. It records individual runs, frame-time tails,
brush latency and physical collapses. The [runtime checks](runtime/README.md)
cover the updated sampler, checkpoint writer, mesh materials, streaming
and physics.

The [Teardown-class goals](teardown/README.md) report measures a later
build against the [goals of the guide](../COAST_BENCH.md#product-goals):
seven workloads uncapped and five at a cap of 60 on a private headless
gamescope, with the latency before and after the publication budget.

The [second measurement](teardown-2/README.md) is the record of the
build it names: a stroke waits for its job inside its frame, a cut is on
screen before its colliders are built, and the demo draws the shaders of a
publication while it loads. A cut on the wall is seen 16.6 ms after its
request at a cap of 60, where the first measurement had 33.2 ms.

The [third measurement](teardown-3/README.md) is the record of `d624076f1`:
the collider of a cut is built in the frame that shows it, and the sixth goal
is measured on the GPU. The script that judges `endurance` passes twenty
loops, and resident memory rises 22 MiB in them without coming down. The
record says that what grew was not known; it was attributed afterwards —
the storage of the measurement and the arenas of glibc, nothing live — in the
[guide](../COAST_BENCH.md#where-the-rise-of-the-third-measurement-is).

The [fourth measurement](teardown-4/README.md) is the newest: the standing
on the final build of the third part, `1ea637414`. The six goals hold as they
held. Resident memory, judged without the storage of the measurement, rose
0.12 MiB a loop in twenty. The rows that moved since the third moved with
the day or were a tail's, and none of them is shown to come from the build:
the build of the third measurement, run again the same afternoon, gives the
fourth's numbers, among them 22% less frame rate in `voxelize`. The 28 trials of that run are beside the record.
Its five series ran one trial after another, so the rule of the quiet host
was not met in them: the record names it, and the 24 trials of its three
lanes run again that evening, each after the host had calmed, are beside
them and give the same standing.

The [arena limit record](arena-limit/README.md) answers one question on
`2afef62dd`: what `MALLOC_ARENA_MAX=2` costs, in the frame and in the jobs
on the workers, by the protocol of the goals, two trials to a side. RSS
stands 148.5 to 166.8 MiB lower with the limit and flat over twenty
loops; without a cap p99 is 1.5 to 8.9% longer, a capped trial has more
frames over 18 ms, and the mesh job of a cut in `voxelize` takes 16%
longer. A GPU reset stopped its first trial of 600 seconds with the
limit; the five endurance trials that remained ran on 20 December 2026, on
a later build and a locked desktop, all passing, so the lane is eight of
its eight. The
host of 19 December was not reserved, and the rule of its load average
was not met: sixteen trials began above 1.5 and were not repeated. The
[guide](../COAST_BENCH.md#the-arena-limit-by-the-protocol-of-the-goals)
has the verdict and the recommendation.

The [Android report](android-1/README.md) is the first on a phone, a
Samsung Galaxy A16 5G: the noise kernels on each of its two kinds of core,
the parity of the lanes on the device, and three workloads at two
profiles of the demo.

The Godot 4.7.2 tables below remain tied to the earlier archive at
`124b67c21`. Three GPU resets interrupted 4.7.2 trials, including a later
endurance test of `36db2bac8`. A further reset interrupted a 4.8 trial.

**Desktop load was uncontrolled.** Other Godot work was reported on
the same host. The original runs did not log concurrent Godot processes,
so no individual overlap or cause of a reset can be established. Treat the
numbers below as observations on that desktop. Repeat the comparisons on
a reserved machine with the [process checks](../COAST_BENCH.md#check-for-other-godot-workloads)
enabled before using them as an isolated performance baseline.

## Packaged results

The [full tables](shattered/report.md) cover 33 successful packaged
trials and six original route runs. Two additional processes in that
matrix lost the Vulkan device. See [device interruptions](#device-interruptions) for
the failed attempts and the limits of the stability evidence.

| Workload | Resolution | Mean FPS | Worst second | 1% low | 0.1% low | p99 ms | Max ms | Frames over 16.67 ms |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| Explore | 1080p | 678.2 | 486 | 229.5 | 105.6 | 3.02 | 57.35 | 2 |
| Stream | 1080p | 1,036.4 | 514 | 206.7 | 115.5 | 3.09 | 19.44 | 1 |
| Voxelize | 1080p | 637.3 | 401 | 88.0 | 61.0 | 4.84 | 21.83 | 7 |
| Save and reload | 1080p | 653.9 | 283 | 215.9 | 161.1 | 4.02 | 14.40 | 0 |
| Edit Smooth | 1080p | 697.1 | 494 | 238.0 | 165.1 | 3.67 | 10.81 | 0 |
| Edit Blocky | 1080p | 646.1 | 517 | 217.1 | 102.2 | 3.65 | 24.42 | 2 |
| Moving debris | 1080p | 480.2 | 234 | 113.3 | 76.1 | 6.91 | 17.06 | 1 |
| Collapse Blocky | 1080p | 460.9 | 363 | 123.1 | 73.6 | 6.00 | 18.90 | 2 |
| Collapse Smooth | 1080p | 470.8 | 348 | 127.2 | 82.0 | 5.93 | 15.50 | 0 |
| Collapse Smooth | 1440p | 345.6 | 257 | 108.9 | 66.1 | 7.18 | 27.31 | 3 |
| Collapse Smooth | 2160p | 206.3 | 133 | 67.7 | 50.1 | 12.34 | 31.79 | 15 |

Each row uses two runs with a two-second warm-up. Full HD exploration
covered the full 36-second route. Other trials ran for 16 seconds plus
any drain time, so 1440p and 2160p exploration cover a shorter path.
The table gives medians of the two means, lows and p99s, the slowest
second and frame, and the total count of slow frames. Every measured
collapse second cleared 60 FPS. Individual frames exceeded the 16.67 ms
budget in Blocky at 1080p and Smooth at higher resolutions.

Each 1080p Smooth collapse trial issued 50 support cuts over five waves.
Peak usage reached 64 active bodies. Median GPU frame time was 1.06 ms,
system CPU load 8.6% and GPU load 63.5%. Peak process RSS reached 888 MiB
and renderer allocations reached 112 MiB. The two memory counters can
overlap on this APU. The wall responded in 21.4 ms at the median in
the edit test. A first conversion took 208.3 ms at the median in the
model test, compared with 0.87 ms from cache.

The median time to a playable world was 661 ms for Full HD exploration
and 540 ms for streaming. The fast flight loaded 751 terrain blocks and
built 383 meshes per second. It spent part of the route far from the
fortress, where the renderer submitted fewer objects.

![Measured frame rates and lows](shattered/throughput.svg)

The unchanged 60-second travel route includes different scenery after
adding the fortress. The two-run median for the original world at
`6f5eed247` was 937.1, 714.2 and 414.0 FPS at 1080p, 1440p and 2160p.
The single completed pass per resolution with the fortress reached
839.1, 659.8 and 393.8 FPS. This measures the cost of the expanded world.
The [paired trials](optimization/report.md) below compare the same
fortress before and after optimization.

## System and configuration

- AMD Ryzen AI Max+ 395 with Radeon 8060S Graphics, 32 logical processors.
- Linux 7.3.8, Mesa RADV 26.3.2, Godot 4.7.2, Vulkan Mobile. The CPU
  scaling governor reported `powersave`. Cooling and power limits were
  left at the host settings.
- Isolated Weston compositor with Xwayland, dummy audio, one output
  matching each requested resolution. No forced frame pacing. Each
  trial runs in a new Godot process. Driver caches may persist across
  processes. FPS counts Godot rendering throughput. It cannot establish
  display scanout frequency or input-to-photon latency.
- Release builds, seed 731, five terrain levels, view distance 192,
  vertical ratio 0.4 and eight terrain workers. Identical viewport,
  brush schedule, travel path and rendering settings within each pair.
  The original cabin and the new structural objects retain different
  editing systems. The district reserves its actual footprint in the
  vegetation generator.
- The tested archive was built from `124b67c21`. Its native library SHA-256
  is `a9f31ac4faa09ef777eaa9bc296944ba997d1203c525aeeef77fbec58fa0e9d6`.
  Default runs use Godot Physics. Jolt is selected explicitly for the
  separate backend comparison.

## Optimizing the same fortress

![Frame-time distribution before and after optimization](optimization/latency.svg)

Both configurations use the Shattered Coast fortress. The earlier capture
precedes the CPU collider handoff, particle warm-up, parallel sampling and
asynchronous district serialization. It is identified by its demo hash
`1748cbc85e2` and library hash `ea9217642fe` in the records. The packaged
build uses demo hash `2f1a2a8f6dd`. Each row below covers two runs per build,
10 seconds per run at 1920 × 1080 with a two-second warm-up. Elapsed time
includes draining outstanding work. FPS and latency percentiles are medians
of the two per-run results. The maximum is the worst individual frame.

| Workload | Mean FPS before → after | p99 frame ms before → after | Worst frame ms before → after |
| --- | ---: | ---: | ---: |
| Wall edits | 558.3 → 700.8 | 5.35 → 3.57 | 240.83 → 8.12 |
| Simultaneous collapse | 420.4 → 485.4 | 7.39 → 5.58 | 143.71 → 12.88 |
| Moving debris | 471.2 → 512.4 | 5.77 → 5.65 | 64.91 → 13.50 |
| Save and reload | 596.8 → 713.8 | 5.36 → 3.45 | 47.21 → 12.49 |
| Cold and cached imports | 697.3 → 727.8 | 4.16 → 3.87 | 49.51 → 16.31 |

The largest gains were in frame tails. Across the two final collapse
runs, 60 actual support cuts triggered six completed waves, with up to 64
moving bodies. No frame exceeded 16.67 ms in those two runs. Earlier
recordings show 13 such frames in that workload. The original reporter
attributed the start of reset to falling. The overall intervals and first
second of impact include the same events across both builds.

| Operation | Earlier median | Packaged median |
| --- | ---: | ---: |
| Static collision update per wall stroke | 14.516 ms | 4.436 ms |
| Accepted stroke to the next frame after publication | 34.101 ms | 21.370 ms |
| Ten simultaneous cuts to idle mesh and body queues | 583.544 ms | 273.877 ms |
| First preparation of a 9,216-triangle torus | 611.648 ms | 211.894 ms |
| Cached preparation of the same model | 1.457 ms | 1.109 ms |
| Fortress reload during the save workload | 43.577 ms | 26.588 ms |
| Completion of one save in that workload | 1.623 ms | 2.297 ms |

First-hit conversion of a complex model still spans several frames.
Rendering continues while the CPU workers run. Use eager preparation or
a prepared resource for an object that must react immediately. The
first-hit series uses a new scale on every other model. The packaged runs
completed 107 model conversions, including 54 cache misses. The timing for
a single save increased slightly while 123 save/reload cycles completed
instead of 98. The actor stores compressed changes on publication and
the sidecar writer runs on a worker. No scenario omits publication costs.

Cold shader compilation can contribute to one-time stalls. The demo now
draws a small sample of the actual particle materials behind the opaque
loading screen. Scene startup is recorded separately. The experiment
combines several changes and cannot attribute every frame-time difference
to one optimization.

## Physics and compute

The initial 10-second comparison on the same release library recorded
449.8 FPS for collapse with Godot Physics and 460.2 with Jolt. Moving
debris averaged 483.0 and 486.1 FPS respectively. One run per backend
does not establish which is faster. Both passed the functional tests
for collision, motion, further cuts and persistence. Rivenfjord uses
the physics server chosen for the project.

The [device experiment](../COMPUTE_PROBE.md) includes setup, dispatch,
readback, CPU validation, serialization and fallback tests. In a separate
three-run check of the packaged library, all quantized samples matched
the CPU reference for the two torus resolutions, reflected cylinder and
box. The 45,360-sample torus took 34.594 ms on a CPU cache miss and
2.435 ms on a warm device. The first small device bake took 51.044 ms
including initialization. The large-grid fallback ran on the CPU.

See the [architecture audit](../ARCHITECTURE_AUDIT.md#whole-fields-and-partial-sampling)
for the CPU grid benchmarks and limits on partial sampling.

## Device interruptions

On 13 December 2026 at 14:22:47 EET, the second 16-second 1080p save run
lost its Vulkan device. The AMDGPU kernel log recorded a timeout on
`gfx_0.1.0` associated with `kwin_wayland` and a successful GPU reset at
14:22:54. RADV reported that the Godot context was lost. Godot aborted
before writing a report. This evidence does not establish a root cause.

The failed process has no FPS sample. The following model conversion and
streaming processes completed. A separate `recheck` save run completed
95 save/reload cycles and exited successfully. The original successful
save trial and the recheck supply the two numeric rows. The interruption
remains a failed run and is recorded alongside the successful reports.

At 14:35:35 EET the second 1080p legacy comparison lost the device.
The kernel again reported a timeout on the compositor queue and a
successful reset at 14:35:42. Godot aborted before producing a report.
The matrix stopped before the second legacy pass at 1440p and 2160p.

### Interrupted endurance test

The next hardware trial used the default Godot Physics archive
at `36db2bac8`, Smooth mode and 1920 × 1080. The launcher requested 600
seconds with a two-second warm-up, VSync off and no frame cap. Godot
reported a playable world in 660.822 ms and began the endurance workload.

| Time on 13 December 2026 (EET) | Observation |
|---|---|
| 18:11:57 | The shell started the display wrapper and test. |
| 18:17:21 | AMDGPU reported a timeout on `gfx_0.1.0` and named `kwin_wayland` again. |
| 18:17:23 | The queue reset failed. The driver began a full GPU reset. |
| 18:17:27 | The driver reported successful recovery, followed by a device-wedged message. |
| 18:17:28 | The benchmark harness exited with status 1. |

The monitor detected the fault and stopped the child. **No frame-rate
or completed-circuit result is available.** The 324 seconds to the
timeout include display setup, loading and warm-up. The
[incident record](../../../doc/source/measurements/radeon-endurance.json)
contains UTC events, console excerpts and hashes for the archive,
library and demo. The [host samples](../../../doc/source/measurements/radeon-endurance.csv)
cover only 127.2–322.3 seconds after launch. These 40 readings show
61–80% device-wide GPU utilisation, a GPU edge temperature of 54–61 °C,
Godot RSS rising from 690.8 to 699.6 MiB and zero process swap.

All three timeouts named the same queue and process. The evidence does
not identify a cause or establish leak behaviour. The private compositor
shared the desktop GPU. Investigate the resets before further stress
testing on that host. The [short 1080p trials](godot-4.8/README.md)
on a newer build do not establish long-term GPU stability.

At 18:35:18 EET, outside any Rivenfjord hardware trial, the same host
logged a timeout on `gfx_0.0.0` with a different process. The fourth
reset completed at 18:35:24. This event is excluded from the trial count.
It shows that a reset also occurred without the benchmark running on
the GPU. It does not explain the earlier interruptions.

At 23:29:41 EET, a fifth host reset interrupted the
[Godot 4.8 reserved window](godot-4.8/README.md#reserved-window) during
collapse. Exploration and editing had already completed. The runner
stopped immediately. No other Godot process had been detected.

On 19 December 2026 at 16:01:44 EET, a sixth reset interrupted the
[arena limit record](arena-limit/README.md#the-gpu-reset), 131 seconds
into an endurance trial of 600 seconds on kernel 7.3.9. The subsection
below has it in the form of the one above.

### Interrupted arena limit trial

The trial was the `endurance` workload of the
[arena limit record](arena-limit/README.md) on `2afef62dd`: Smooth mode,
1920 × 1080, on a private headless gamescope, `MALLOC_ARENA_MAX=2` in
the launch environment, the first of the two trials of 600 seconds with
the limit that the record planned. The launcher requested 600 seconds
with a two-second warm-up, VSync off and no frame cap. Demo SHA-256
`f6d5c8f1f821eec61a3b5e36d11ba8b89d9a9b6f678b01af791e6808c87b04f6` and
native library SHA-256
`983255eff1d16989d37d17b134b9b1c82f18d2c44908cf5fb539ed92104616a1`, as
in every trial of the record.

| Time on 19 December 2026 (EET) | Observation |
|---|---|
| 15:59:35 | The runner started the display wrapper and the trial, 30 seconds after the verdict of the 180 s trial with the limit had passed. |
| 16:01:44 | AMDGPU reported a timeout on `gfx_0.0.0` (signaled 13324023, emitted 13324025) and named the game's process. No line of the driver precedes it in the journal of the trial. |
| 16:01:44 | The driver dumped the state of its blocks, wrote a device coredump file and began the reset of the ring. |
| 16:01:46 | `MES failed to respond to msg=RESET`: the reset of the ring failed, and the driver began a full GPU reset. |
| 16:01:46 | The runner's monitor read the fault in the journal and stopped its child, 131.4 seconds after the launch. The batch exited with status 1. |
| 16:01:47 to 16:01:50 | `kwin_wayland`, the compositor of the desktop, reported a pageflip timeout four times. |
| 16:01:48 to 16:01:50 | `MES failed to respond to msg=REMOVE_QUEUE` twice, then `failed to halt cp gfx`. |
| 16:01:50 | MODE2 reset. `GPU reset(2) succeeded!`, then `device wedged, but no recovery needed`. |
| 16:01:50 | The pageflip of the desktop arrived, 4,397 ms after its commit; the compositor logged its GPU as wedged and could not make its OpenGL context current. |
| 16:01:50 to 16:01:54 | Three timeouts of `sdma0` followed, each ending in `Ring sdma0 reset succeeded`. |
| 16:01:54 | The last line of the compositor about it. It has logged no pageflip timeout since. |

**What is recorded.** The trace of the trial with the kernel event, its
console line and its 132 readings of the GPU, in
`endurance/measurements.zip` of the record under `stopped/`: 67% busy on
average and at most 62 °C at the edge; in its last two readings 97 and
99% busy at 60 and 59 °C; 2,259 MiB of video memory in its last. **What
is not.** No frame rate, no circuit and no sample of the meter: the
trial was stopped 131 seconds in and wrote no report. The device coredump
of the driver lives in sysfs for minutes and was not copied in time. The
output of the display wrapper went with its temporary folder.

The evidence does not identify a cause. The timeout is on `gfx_0.0.0`,
as the fourth reset's was, and names the game's process, where the first
three named `kwin_wayland`. The first sign in the readings of the trial
is in its last four seconds, where the busy percentage of the device rose
from 65 to 99%: the count covers the whole card, and nothing says what
filled it. The GPU was at 60 °C and 67% busy on average, where the three
endurance trials before it had at most 63 °C and 66 to 67%; no other
Godot process existed. It is the first reset of this boot, which began
on 16 December with kernel 7.3.9; the second and third goal measurements
ran on that kernel without one. The record stops at that trial, as its
plan provided. The three trials of 600 seconds and the two of 180 seconds
that remain in its lane were left to the owner, who decided on 20 December
2026 that they run once, at an hour the desktop is not in use; they ran
that night, from 01:21 to 02:25 EET, all five passing, and the kernel
journal of the night holds no reset.

## Headless endurance and memory

The [separate headless test](../COAST_BENCH.md#check-district-persistence-without-rendering)
ran against the extracted release for 603.553 seconds. It completed 2,566
wall strokes and 72 cycles of removing supports, saving with work in flight,
unloading, reloading and restoring a disk checkpoint. The test read detached
bodies from all 72 saves. Each reset ended at 1,876 nodes, 1,424 terrain
blocks, zero orphan nodes, no outstanding district jobs and no active debris.
The object count ranged from 5,159 to 5,162. The process exited successfully.

**Memory growth remains open.** RSS rose from 260.9 to 352.4 MiB at the
same point in the cycle. The median for cycles 31–40 was 298.6 MiB and
the median for cycles 63–72 was 347.5 MiB. Peak sampled RSS was 352.8 MiB.
The harness retains a small statistics row for each pass. Two shorter
diagnostic processes ran alongside part of this test, each with a separate
save directory. These tests did not measure rendering performance.

- With `MALLOC_ARENA_MAX=2 MALLOC_TRIM_THRESHOLD_=131072` applied to the
  diagnostic process, RSS rose by 6.0 MiB over 23 cycles. The default run
  grew by 25.2 MiB over its first 23 cycles. The launcher retains the
  system defaults.
- In an independent 18-cycle run, a one-second glibc `mallinfo2` sampler
  recorded the last sample before each checkpoint in `cpu/heap.csv`.
  Space reported as free inside arenas rose from 27.8 to 48.7 MiB.
  Allocated space rose from 123.4 to 127.3 MiB. Direct mappings remained
  at 11.0 MiB. Retained allocator memory explains some of the RSS growth.
  These short observations cannot rule out a leak or predict a steady state.

The archive includes `cpu/district-soak.json`, `cpu/arena.json` and
`cpu/heap.json` for the three headless runs. No headless results enter
the FPS charts.

### Repeated district transitions

Two concurrent headless processes ran 80 accelerated cycles apiece with
isolated save directories. Each cycle cut the wall once. Both processes
passed all checkpoint, debris and geometry checks. All sampled checkpoints
had zero orphans and 1,876 nodes. The shorter waits isolate frequent
district changes from the longer repair sequence. Use `--rapid-cycles=80`
with the [headless script](../../scripts/check-world-soak.gd) to reproduce.

| glibc configuration | First RSS MiB | Last RSS MiB | Growth MiB | Median RSS cycles 71–80 MiB |
|---|---:|---:|---:|---:|
| Host defaults | 260.77 | 360.05 | 99.28 | 353.18 |
| Two arenas, 128 KiB trim threshold | 244.86 | 252.81 | 7.95 | 252.46 |

See `cpu/rapid-default.json` and `cpu/rapid-glibc2.json`. Both variables
changed together. This observation does not separate their effects or
measure the effect on rendering and latency. The release keeps the default
allocator settings.

A separate experiment forced the system jemalloc library into a single
headless process. It aborted at startup with a heap error during path
canonicalization before completing a cycle. The cause remains unconfirmed.
See `cpu/rapid-failure.txt`. The shipped launcher does not load jemalloc.

## Evidence

Download the [measurement archive](gpu-runs.zip) for the original route
(`baseline`), final matrix (`final`), paired trials (`trial`, `repeated`
and `paired`), intermediate experiments and device probes. The failure
notes for the first two interruptions are in `final/device-interruptions.txt`.
The third attempt is recorded separately [above](#interrupted-endurance-test).
The early instrumentation
did not measure voxel allocation size. Ignore its zero `voxel_bytes`
field. The packaged reporter omits that field.

To regenerate both plots from `rust/`, extract the archive to a fresh
folder and run the following in Bash.

```bash
mkdir -p target/coast-results
unzip docs/benchmarks/gpu-runs.zip -d target/coast-results
data=target/coast-results
python3 scripts/plot-coast.py --before "$data/baseline" --after "$data/final" \
    --output "$data/shattered"
python3 scripts/plot-coast.py \
    --before "$data"/trial/trial-{edit,collapse,debris,save,voxelize}-*.json "$data/repeated" \
    --after "$data/paired" --output "$data/optimization"
```
