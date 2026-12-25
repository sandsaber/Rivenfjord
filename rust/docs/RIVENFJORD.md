# Rivenfjord performance and verification

[Launch, controls and save format](../demo/README.md)

For the fortress build, see the [uncapped Shattered Coast results](benchmarks/README.md)
and [reproduction guide](COAST_BENCH.md). The capped tests below cover
earlier versions of the demo.

## Reproduction

Build the demo from the Rust workspace with `python3 scripts/package-fjord.py`.
The packager tests the extracted Linux project in fresh Godot processes. Test GPU performance on a Vulkan desktop with no other intensive
tasks. Use a fresh data directory to separate the benchmark from the
player's saves and shader cache.

```sh
cd target/packages
sha256sum -c Rivenfjord-linux-x86_64.zip.sha256
unzip Rivenfjord-linux-x86_64.zip -d /tmp/fjord-check
cd /tmp/fjord-check/Rivenfjord
export XDG_DATA_HOME="$(mktemp -d)"
bash start.sh --resolution 1920x1080 --disable-vsync --max-fps 120 -- --stress --seconds=120
```

The game prints the path to `stress.json`. Copy the result before repeating
the command. A run fails if its rolling one-second minimum is below 60 FPS,
its p99 frame duration exceeds 16.67 ms, GPU timing samples are missing,
or the edit and save checks fail. Check the process exit code and diagnostic
output separately. The JSON is written before shutdown.

## Local measurements

Godot 4.7.2, Vulkan Mobile, AMD Radeon 8060S Graphics (RADV STRIX_HALO),
Linux x86-64, release extension. The GPU rendered a 1920 × 1080 viewport
in an isolated Weston session. Tests used dummy audio. Frame times use
elapsed wall time, excluding scene initialization and one second of warm-up.
GPU times come from RenderingServer. They do not measure display scanout.

| Measurement | Fresh data directory | Repeat |
|---|---:|---:|
| Drawn frames / GPU samples | 14,400 / 14,400 | 14,400 / 14,400 |
| Average / minimum rolling FPS | 120 / 120 | 120 / 120 |
| Frame time p99 | 9.16 ms | 9.17 ms |
| Slowest frame | 9.54 ms | 9.63 ms |
| GPU time p99 | 2.08 ms | 2.03 ms |
| Frames above 16.67 ms | 0 | 0 |
| Scene initialization to play | 651 ms | 622 ms |
| Four terrain edits to mesh replacement | 16.4–16.6 ms | 16.6–33.2 ms |
| Peak process RSS | 619.3 MiB | 423.5 MiB |
| Peak video memory reported by Godot | 80.2 MiB | 80.4 MiB |
| Resident data block high-water mark | 2,376 | 2,376 |

The first run produced the complete report but the process stalled after
requesting exit. The test harness terminated it at the 155-second timeout.
The repeat exited successfully. Both traversals loaded 21,402 blocks,
released 19,572 and built 10,922 meshes. RSS stabilized on the circular
part of the route. System and video memory can overlap on this integrated
GPU. These measurements cover the tested route and configuration.

Seven capture runs and two additional stress runs under a debugger exited
normally. The 120-second diagnostic run used another fresh data directory.
It rendered 14,401 frames with a worst frame of 9.36 ms. The earlier exit
stall was not reproduced during these checks. Its cause is still unknown.

## What changed

- Terrain generation computes a terrain and cave profile once per XZ
  column. Blocks wholly outside the elevation band use uniform SDF values.
- The LOD terrain processes up to six nonempty mesh completions per
  game tick. Coverage still changes in atomic groups. Collision faces are
  written directly into packed arrays. A flight before these changes had
  individual frames up to 30.7 ms.
- The idle mesh cache ignores allocation-free uniform meshes and keeps
  at most 128 reusable arrays per pool.
- The vegetation renderer shares meshes, switches distant trees to simpler
  silhouettes and spreads planting work across frames. Cleared plants
  retain their absence after paging and reloading.
- The cabin retains one colour volume. Only affected 24³ sections and
  neighbors owning changed faces rebuild. Before this change, removing
  and replacing a wall produced frames of 17.8 and 18.3 ms in a 120-second
  run. The two measured runs in the table used section updates.

## Functional coverage

The save check cuts a wall, tests a player-sized capsule, digs into terrain,
verifies the lower collider and writes the world. The next process checks
the opening and the terrain values, repairs the wall and adds ground. The
controls check sends input events, including a held click while resuming,
and verifies a cut through the gable voxelized from triangle geometry. It
also forces a write failure, retries through autosave, checks fallback to
older metadata, visits the cave, walks, jumps, toggles sound and performance
statistics and requests a window close.

## Cabin brush timing

From the repository root, time the release library and cabin script together.

```sh
bash rust/demo/start.sh --headless --script res://tools/wall_benchmark.gd
```

The benchmark alternates cuts and repairs at a fixed point on the east
wall with a 1.2 m brush. Each process warms up for ten strokes and then
times 100 more. The clock includes the edit, recording the changed cells,
rebuilding the affected meshes and assigning the collision shapes. It
excludes rendering, physics ticks, save I/O and startup.

On Linux x86-64 with Godot 4.7.2, five alternating pairs of headless
release runs gave the following medians across the five processes.
The baseline used the demo at `1cec470a9`. Both versions ran the same
benchmark script.

| Implementation | Median stroke | Median of per-run p95 values |
|---|---:|---:|
| GDScript cell loop | 1.512 ms | 1.573 ms |
| Rust palette brush | 1.238 ms | 1.251 ms |

The median stroke took 18% less time. The larger cost of rebuilding meshes
and collision remains. In a separate replay of 64 seeded edits, each step
matched the previous implementation's colour buffer and ordered save delta
hashes. Restoring the snapshot reproduced the final buffer. The
[core regression tests](../voxel-core/tests/color_brush.rs) check individual
cells, padding, stroke order and invalid input against a full-volume scan.

## Linux display and exit checks

A short capture on Godot 4.7.2 with the native Wayland driver intermittently
stalled after writing its image in a headless Weston session. A minimal
control project with no GDExtension also stalled after writing a PNG and
requesting exit. In a separate trace of the capture scene the main thread
was waiting in `std::thread::join` and the Wayland event thread was in
`poll`. The trace does not establish which thread the main thread was
waiting for or whether the earlier stress-run stall had the same cause.

On the same machine, six control runs and six destructible-object captures
exited successfully using Godot's X11 driver through Xwayland. If the
native Wayland process hangs on exit and Xwayland is available, try
`bash start.sh --display-driver x11`. Check the process exit code in
addition to the rendered frames and saved report.

## Packaged destructible object check

On 2026-12-13 the extracted Linux demo completed the 120-second route
in Godot 4.7.2 with Vulkan Mobile on the Radeon 8060S at 1920 × 1080.
This run used `--display-driver x11` under Xwayland in an isolated Weston
session, dummy audio, disabled VSync and a 120 FPS cap. The process exited
with code zero after confirming the edits and save.

| Measurement | Result |
|---|---:|
| Drawn frames and GPU timing samples | 14,400 each |
| Mean and minimum rolling one-second FPS | 120 each |
| Frame time p99 and maximum | 9.164 ms and 11.035 ms |
| Frames above 16.67 ms | 0 |
| GPU time p99 | 2.895 ms |
| Startup to play | 904.6 ms |
| Four terrain edits to mesh replacement | 16.495–16.632 ms |
| Peak process RSS | 568.2 MiB |
| Peak video memory reported by Godot | 80.3 MiB |
| Maximum resident data blocks | 2,376 |

The demo packager also checked the mesh importer separately. A wall
assembled from two triangle surfaces blocked a ray, opened under a brush,
retained the opening through JSON serialization and blocked the ray again
after repair. Both desktop add-on variants passed the same test in fresh
projects.

## Uncapped baseline before Shattered Coast

The [six baseline runs](benchmarks/fjord-before.json) used the original
expedition route at `6f5eed247`. Godot 4.7.2 rendered the Mobile Vulkan
viewport on a Radeon 8060S using RADV, X11 through Xwayland and an
isolated Weston output matching the viewport. The release library came
from the verified Linux package. Its native sources were unchanged at
this revision. Each run used a new process and test save. Shader caches
could persist between runs.

| Resolution | Mean FPS, runs 1 / 2 | Minimum rolling FPS, runs 1 / 2 | p99 frame time, runs 1 / 2 |
| --- | ---: | ---: | ---: |
| 1920 × 1080 | 952.8 / 921.3 | 651 / 438 | 2.412 / 2.471 ms |
| 2560 × 1440 | 688.9 / 739.6 | 459 / 437 | 3.077 / 3.230 ms |
| 3840 × 2160 | 413.0 / 415.0 | 264 / 271 | 4.050 / 3.823 ms |

Use the matching display size and run twice per resolution from the
extracted demo. Repeat with `2560x1440` and `3840x2160`.

```sh
bash start.sh --display-driver x11 --audio-driver Dummy --resolution 1920x1080 --disable-vsync --max-fps 0 -- --stress --seconds=60
```

All six processes exited successfully after the cabin edits, four terrain
edits, save and flight. These numbers measure rendered frames in the
original scene. Display scanout, fortress collapse and cold model imports
are outside this baseline. The original reporter recorded percentiles
and slow frames only, so worst-percentile mean FPS cannot be recovered
from these runs.
