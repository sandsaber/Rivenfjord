# Performance

Choose the operation you want to speed up. A frame includes work outside
the voxel solver, from physics and mesh upload to presentation. The
[demo gallery](demos/index.md) shows the scenes behind these measurements.

## Tower cuts and mine ticks

<picture>
  <source media="(max-width: 640px)" srcset="images/performance/engine-defaults-mobile.svg">
  <img src="images/performance/engine-defaults.svg" alt="Median CPU time before and after C6 for 480 mine ticks and 17 tower edits on Mac M5 Pro, Galaxy A16 and Galaxy S26 Ultra.">
</picture>

Each cell below shows the median of 12 CPU sequences before → after C6,
in milliseconds. The middle column includes the support work in the
first column. The mine column covers 16 seconds of simulated time.

| Device | Support and extraction | 17 edits with CPU mesh rebuilds | 480 mine ticks |
| --- | ---: | ---: | ---: |
| Mac M5 Pro | 2.74 → 1.23 | 19.56 → 18.13 | 57.85 → 7.89 |
| Galaxy A16 | 7.57 → 4.67 | 70.92 → 69.94 | 119.30 → 30.71 |
| Galaxy S26 Ultra | 7.94 → 3.41 | 50.51 → 45.20 | 58.34 → 8.88 |

[Anchor repair](fracture.md#reuse-anchor-paths-across-edits) saves work
after repeated cuts. On A16 the total tower update cost changed sign
when the launch order reversed. The evidence supports faster support
checks there, with no reliable gain for the whole edit.
[Deep Shift](demos/deep-shift.md) skips unused diagnostics. In all 720
recorded pairs, the decoded mine images matched on each device.

See the [C6 report](https://github.com/sandsaber/Rivenfjord/blob/master/research/c6-rollout/README.md)
for replay controls and raw samples. Use the separate
[frame pacing test](https://github.com/sandsaber/Rivenfjord/blob/master/research/mine-pacing/README.md)
to examine presentation and GPU waits.

## Frame pacing on Android

Set `display/window/frame_pacing/android/swappy_mode` to
`pipeline_forced_on` (0) in your project. Godot 4.8 paces Android frames
with Swappy, and its default mode picks the frame rate by itself. On a
Galaxy A16 with a 90 Hz display it settled on one frame in four refreshes.
The frame stayed at 44 ms with half the resolution, without the terrain and
without shadows. The measured GPU time stayed near 33 ms in all of them,
probably because the GPU lowers its clock when it has less to do.

| `swappy_mode` | FPS | Median frame |
|---|---:|---:|
| `auto_fps_auto_pipeline`, the default | 22.4 and 23.5 | 44 ms |
| `pipeline_forced_on` | 38.8 and 41.5 | 23 ms |
| `enable_frame_pacing` off | 38.6 and 41.1 | 24 ms |

These are two runs of 20 seconds each of the demo's `stream` workload in the
`low` profile on one phone. The second runs had the modes in reverse order.
Keep Swappy on: without it, ready frames waited longer for the display in
the [mine](https://github.com/sandsaber/Rivenfjord/blob/master/research/mine-pacing/README.md),
which ran at 43 FPS with the automatic mode too.

## Rendering the fortress

The following desktop tests use a release GDExtension on Linux x86-64,
a Ryzen AI Max+ 395 and Godot 4.7.2 or 4.8.

The [Godot 4.8 measurements](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/benchmarks/godot-4.8/README.md)
use the release at `17f1c06e5` with Godot Physics, Vulkan Mobile and Smooth
surfaces. Each route runs at 1920 × 1080 for 36 seconds after warm-up.
The Radeon 8060S rendered uncapped with VSync off.

| Workload | Reserved window, one run | Shared desktop, run 1 | Shared desktop, run 2 |
|---|---:|---:|---:|
| Explore | 748.0 FPS | 727.3 FPS | 742.8 FPS |
| Cut and repair | 676.5 FPS | 610.6 FPS | 655.1 FPS |
| Collapse | Interrupted | 452.3 FPS | 480.0 FPS |

The shared trials ran with another Godot process active. The first
wall test had one 218.56 ms frame. That stall did not recur on the
second pass or during the reserved window. The cause is unknown.

!!! warning "The reserved series stopped during collapse"
    The other Godot process had exited. The kernel reported a graphics
    queue timeout and GPU reset during collapse. The monitor stopped
    the batch before Godot could save a collapse report. No second pass
    ran. See the [incident record](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/benchmarks/godot-4.8/isolated/interrupted.json).
    Keep the two series separate when comparing builds.

### Earlier resolution comparison

The hardware measurements below used the Radeon 8060S, Mesa RADV 26.3.2,
Vulkan Mobile, Xwayland, seed 731 and revision `124b67c21`. The demo kept
five terrain levels and a view distance of 192. VSync and the frame cap were
off. Each row gives the median of two average frame rates and two p99
frame times, plus the slowest rolling second across both runs.

| Workload | Resolution | Average FPS | Worst second | p99 frame time |
| --- | --- | ---: | ---: | ---: |
| Explore the coast | 1920 × 1080 | 678.2 | 486 | 3.02 ms |
| Cut and repair a wall | 1920 × 1080 | 697.1 | 494 | 3.67 ms |
| Collapse, Smooth | 1920 × 1080 | 470.8 | 348 | 5.93 ms |
| Collapse, Blocky | 1920 × 1080 | 460.9 | 363 | 6.00 ms |
| Collapse, Smooth | 2560 × 1440 | 345.6 | 257 | 7.18 ms |
| Collapse, Smooth | 3840 × 2160 | 206.3 | 133 | 12.34 ms |

Exploration covered a 36-second route. The other tests ran for 16 seconds
plus any time needed to drain the queues. The 4K collapse still had 15
frames longer than 16.67 ms over two runs. Its 0.1% low was 50.1 FPS.
The [full report](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/benchmarks/README.md)
includes the frame-time distribution and the cost of adding the fortress.

!!! warning "Limits of the hardware results"
    The original trials did not check for competing Godot processes on
    the desktop. Their results need an isolated repeat. Three other
    trials ended in desktop GPU resets. The driver recovered
    each time. The cause remains unknown. The FPS table predates the later
    CPU, material, storage and streaming changes and excludes software Vulkan.

The third interruption occurred during a ten-minute 1080p Smooth test of
the default Linux archive at `36db2bac8`. About 324 seconds after launching
the test script, AMDGPU reported a graphics queue timeout. The monitor
stopped the test. Godot wrote no final report. The later short trials
on `17f1c06e5` still leave long-term Radeon stability unverified.
The [incident record](measurements/radeon-endurance.json) contains the
launch arguments, checksums and kernel timeline. The
[40 host samples](measurements/radeon-endurance.csv) cover only the interval
from 127.2 to 322.3 seconds after launch.

The [Linux preflight](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/COAST_BENCH.md#check-for-other-godot-workloads)
checks for competing Godot processes without launching a game. The two
benchmark runners stop by default if another visible Godot session is detected.
Reserve the machine for measurements even when this check passes.

## Preparing an imported mesh

![Elapsed CPU time for uncached preparation of five model and pitch combinations](images/performance/bakes.svg)

The newer sampler shares column batches across workers. At 0.12 m pitch
the median preparation of a 9,216-triangle torus fell from 104.1 to
23.6 ms. The median for a cached copy was 1.5 ms. This separate headless
test timed mesh extraction, worker execution and polling. It excluded
the subsequent mesh rebuild, collider installation and rendering.

Use a [prepared resource](fracture.md#set-resolution-and-bake-a-resource)
for a door or floor that needs to respond immediately. For many identical
objects, keep mesh data, scale and grid settings consistent to share one
bake. Measure the time from the accepted input through the next frame
after publication as well as the frame rate.

## Local edits and rollback

![Requested memory for a local cut, construction and replay of the saved delta](images/performance/edit-pages.svg)

On a 128 × 128 × 64 object, keeping a rollback copy and cutting a small
sphere requested 87,296 bytes with the new page storage. The previous
implementation requested 2,097,336 bytes. Building inside the hole
requested 53,712 bytes instead of 3,145,808. An untouched instance can
reuse its prepared source without a new allocation.

The [allocation counts](measurements/volume-allocations.csv) exclude
the initial bake, mesh output and physics. A cut spanning the whole object
can change every page. The [replay check](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/benchmarks/runtime/README.md#replay-across-releases)
compares geometry, compound boxes and saves across the storage change.

## Where finished geometry waits

![Mesh data waiting for Godot, comparing peaks at publication with periodic samples](images/performance/worker-queues.svg)

When several pieces break at once, the game can accumulate finished
meshes between frames. In one collapse check, sampling about twice a
second saw **12.38 MiB** at most. Counting the payload as each batch
became available captured a **15.88 MiB** peak. The debris workload
showed 5.34 MiB in samples and an 8.22 MiB peak.

The [eight workload checks](measurements/worker-queues.csv) used Godot
4.8 and llvmpipe at 1280 × 720. Exploration and fast streaming did
no object remeshing, so the chart omits both. The counters exclude
renderer copies and spare capacity. These software runs verify queue
accounting. They cannot establish hardware frame rates.

Use [`RivenVolume.worker_stats()`](api/class_reference.md#rivenvolume)
to check whether jobs are still waiting for a worker or completed meshes
are waiting for the game. Compare `peak_pending_mesh_bytes` with
`pending_mesh_bytes` after uploads finish. The [runtime report](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/benchmarks/runtime/README.md#destruction-worker-windows)
includes the raw reports and reproduction steps.

## Preparing impact colliders

The Rust check on 64 chips from 16 wall impacts took **146 µs** per
batch in the repeat series, down from **393 µs**. It checks all three
axes for gaps during one scan of the occupancy mask. This timing covers
box decomposition and convex hull input generation. It excludes Godot
and the actual physics step. See the [five pairs in each series](measurements/impact-colliders.csv)
and the [measurement protocol](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/benchmarks/runtime/README.md#impact-collider-preparation).

## Falling debris

![Time per simulation update for a pile of detached panels](images/performance/physics.svg)

Each trial detached 64 pieces from imported panels, installed 1,536
collision boxes and ran 480 physics steps without rendering. Over five
pairs of runs the median elapsed times were 1,520 ms with Godot Physics
and 310 ms with Jolt. Every body slept by the final step. Godot Physics
reached sleep sooner in the median trace. The two solvers produced
different piles.

For scenes with many simultaneous contacts, start by testing Jolt with
the same [collision budget](physics_collision.md#rigid-debris) as your
game. Use the same backend throughout a saved-world comparison.

## Saving and revisiting a district

The [checkpoint test](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/benchmarks/runtime/README.md#ten-minute-checkpoint-test)
ran without rendering for 607.6 seconds. It completed 73 saves and
reloads, 2,679 wall edits and 6,110 asynchronous jobs. No pending mesh
data, active debris or orphan nodes remained at any of the 73 resets.
The test exercised the CPU path. The Radeon endurance run remains open.

![Free memory retained by the allocator during repeated checkpoints](images/performance/memory.svg)

A single writer thread now handles each active save. In a 240-cycle
comparison, median free memory retained by glibc during the final 20
cycles fell from 90.3 to 42.1 MiB. Compare samples at matching points
in the route, including pending jobs, bodies, objects and orphan nodes.
Resident memory alone can fall when the operating system swaps pages out.

A separate ten-minute software Vulkan test found a terrain revision error
on reentry. After the fix, all 20 circuits loaded and unloaded terrain,
rebuilt meshes and completed wall edits. The
[runtime checks](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/benchmarks/runtime/README.md)
include measurements and failure cases. Use the
[benchmark guide](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/COAST_BENCH.md)
to repeat the tests on your target platform.
