# Teardown-class goals: second measurement

The [protocol](../../COAST_BENCH.md#product-goals) fixes six goals for a
scene of the Teardown class. The [first measurement](../teardown/README.md)
left a cut waiting for two things: the frame after its request, and the
shaders of the first cut of a process. This is the standing with both out
of its way, at 1920 × 1080 in Smooth mode.

The build is `2e0f31c52`. A stroke waits for the job of its volume in what
its frame has to spare, so the cut shows in the frame of its request; it
shows its tiles before their colliders are built and builds them in the
steps after; and the demo draws the shaders of a publication once behind
its loading screen. Twenty-four trials ran, and every one passed the
checks of its workload.

Two commits after that build changed what a stroke does after its
publication, and nothing here measures them: `6ce8bb596` builds the first
colliders of a stroke in the frame that shows its tiles, and `090358c5f`
leaves the other publishers of a frame the time a stroke waited. The
[third measurement](../teardown-3/README.md) measures them.

## Protocol

The protocol of the first measurement, unchanged. Ryzen AI Max+ 395,
Radeon 8060S, Mesa 26.3.2 RADV, Linux 7.3.9, CPU governor `powersave`,
Godot 4.8 stable `6b1d9928d`, Vulkan Mobile, Godot Physics. Each trial ran
in a new process on a private headless gamescope
([harness](../../../scripts/gamescope-display.sh)), with a private data
folder: the real GPU, every frame presented, no window on the desktop.
VSync off. Uncapped: `edit`, `collapse`, `debris`, `save` and `voxelize`
for 16 seconds, `explore` and `stream` for one 36-second circuit, two
seconds of warm-up, two repeats. Capped: the five editing and collapse
workloads at `--frame-cap 60`, 16 seconds, two repeats. The runner found
no competing Godot process, and nothing else ran during a batch.

Demo SHA-256 `b210902327e6ab48a1141fee1632667c4a51820f1ef1c93d80bc300e662d8e16`
and native library SHA-256 `18471ae0eb2f01bd89625c8c4d367e8ba9387b8474f87cbb186f512c6fbf3cd1`
in every trial.

One measure changed with the build. The `edit_to_next_frame` of the first
measurement was taken at the first update with the actor at rest. A stroke
now shows its tiles before its colliders are built and stays busy until
the last of them, so that measure would have counted the colliders, a
frame after the cut is on screen. It is taken at the first update after
the publication now, and `edit_to_collider` at the first update with the
actor at rest. That is the measure the first measurement published, so
the two compare.

## Standing against the goals

| Goal | Standing | Evidence |
|---|---|---|
| No second drops | Met on seven workloads; `endurance` was not run | The worst rolling second of the seven uncapped workloads is 404 FPS, in `collapse`. The other six stay at 449 FPS or more. |
| A cut is seen at once | Met for `edit` and `save` in one frame, and for a prepared model in two. The first bake of a model takes three | At a cap of 60 the update after a cut on the wall comes 16.6 ms after the request at the median and 16.7 ms at the 95th percentile, where the first measurement had 33.2 and 33.4. A prepared model of `voxelize`: 12.5 and 26.9 ms. Its first bake: 45.8 and 46.0 ms, within three frames (50 ms) and not within two (33.3 ms). |
| A collapse costs no long frame | Met | `collapse`: frame time p99 18.4 and 18.5 ms, maximum 25.4 and 25.6 ms. `debris`: p99 18.1 and 18.8 ms, maximum 22.6 and 22.9 ms, where the first measurement had 42.9 and 43.9–45.5 ms. |
| Objects are ready at load | Met | `prepare_execution` of a 9,216-triangle model at the 95th percentile: 35.3 and 34.2 ms uncapped, 26.9 and 26.8 ms capped. The first measurement had 31.0 and 30.8 ms uncapped, and 27.4 ms capped. |
| Damage persists | Met | Every save workload passed its checks: 116–117 cut, save and reload cycles in each uncapped trial, 61–62 in each capped one. |
| Nothing accumulates | Not measured | See below. |

The comfort goals hold as well: exploration averaged 761 FPS and editing
688 FPS uncapped. One frame of a 60 Hz cap is 16.7 ms: a cut that shows in
the frame of its request measures a frame to the next update, and less
than that this measure cannot show.

## Frame time at a cap of 60

Medians of the two trials; the worst second is the lower one.

| Workload | p50 ms | p95 ms | p99 ms | p99.9 ms | Max ms (median) | 1% low | 0.1% low | Worst second |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Edit | 16.67 | 16.83 | 17.08 | 17.25 | 17.25 | 58.4 | 58.0 | 59 |
| Save | 16.67 | 16.81 | 16.87 | 17.32 | 17.32 | 58.8 | 57.7 | 59 |
| Voxelize | 16.66 | 16.84 | 17.17 | 18.71 | 18.71 | 56.6 | 53.5 | 59 |
| Collapse | 16.72 | 17.45 | 18.41 | 25.50 | 25.50 | 46.9 | 39.2 | 59 |
| Debris | 16.69 | 17.41 | 18.44 | 22.78 | 22.78 | 50.8 | 43.9 | 59 |

![Capped frame times](capped/latency.svg)

The longest frame of `edit` and `save` is 16.9–17.6 ms. In the first
measurement it was one frame of 43 ms, the first cut of the process: the
engine compiled the shaders and pipelines of a cut from a cold cache. The
demo draws the materials of a publication while it loads now, and that
frame is gone. `collapse` and `debris` keep one frame of 22.6–25.6 ms. The
1% and 0.1% lows of a capped trial carry the pacing of the cap; read the
p99 and the latency tables instead.

## Latency at a cap of 60

Trial 1 / trial 2. "Next frame" counts from the request to the first
update after the publication, when the cut is on screen. "Collider" counts
to the first update with the actor at rest.

| Workload | Measure | p50 ms | p95 ms | p99 ms |
|---|---|---:|---:|---:|
| `edit` | Next frame | 16.59 / 16.58 | 16.68 / 16.71 | 16.74 / 16.84 |
| `edit` | Collider | 16.59 / 16.58 | 16.69 / 16.71 | 16.76 / 16.84 |
| `save` | Next frame | 16.50 / 16.49 | 16.65 / 16.66 | 32.42 / 16.76 |
| `save` | Collider | 16.50 / 16.49 | 16.65 / 16.66 | 49.02 / 32.59 |
| `save` | Fortress reload | 66.67 / 66.66 | 66.84 / 66.83 | 67.66 / 67.78 |
| `save` | One save | 33.44 / 33.45 | 33.56 / 33.53 | 34.64 / 34.67 |
| `voxelize` | Next frame, all models | 42.34 / 27.64 | 45.96 / 45.93 | 46.08 / 46.03 |
| `voxelize` | Next frame, prepared model | 12.55 / 12.53 | 26.91 / 26.91 | 27.43 / 27.58 |
| `voxelize` | Next frame, first bake | 45.83 / 45.82 | 46.01 / 46.00 | 59.87 / 46.07 |
| `voxelize` | Collider, all models | 59.05 / 44.81 | 62.68 / 62.65 | 62.77 / 62.75 |
| `voxelize` | Bake on the CPU workers | 24.76 / 24.68 | 29.24 / 29.42 | 32.12 / 32.44 |
| `voxelize` | Template from the cache | 1.47 / 1.42 | 1.96 / 1.92 | 2.03 / 1.94 |
| `voxelize` | Installation of one model | 2.06 / 2.08 | 3.05 / 3.50 | 3.50 / 4.04 |
| `voxelize` | Colliders of one model | 6.69 / 6.70 | 9.65 / 9.99 | 10.57 / 10.89 |
| `collapse` | Ten cuts to idle | 868.16 / 868.39 | 918.18 / 901.33 | 918.18 / 901.33 |
| `debris` | To idle | 1384.71 / 1367.79 | 1384.94 / 1434.41 | 1384.94 / 1434.41 |

A cut on the wall has its collider by the next update: its tiles are
installed in 0.9 ms and its colliders take 2.1–2.2 ms, after a mesh of
3.8 ms. In `save` one cut in a hundred is seen in a third frame in the
first trial (32.4 ms at the 99th percentile) and waits for its collider in
both (49.0 and 32.6 ms): that workload cuts the wall right after a reload,
when the actors around it publish what the reload restored. A fortress
reload takes 66.8 ms at the 95th percentile, where the first measurement
had 83.4.

`voxelize` alternates a bake and a template from the cache, so a median
over all its models falls in one or the other; read the two rows apart.
The installation of a model no longer pays its colliders: 2.1 ms at the
median against 15.0 ms. They take 6.7 ms at the median and 9.8 ms at the
95th percentile, in the steps after the publication.

## Before and after the stroke that waits

The baseline is the `after` set of the first measurement, the build with
the publication budget of `5a416f13e`. Its next frame waited for the actor
at rest, which is the collider measure here, so those rows compare like
with like. Medians of two trials at a cap of 60.

| Measure | Before | After |
|---|---:|---:|
| Wall: cuts in 16 seconds | 132.5 | 133.5 |
| Models cut in 16 seconds | 199.0 | 314.5 |
| Wall: request to publication, p50 | 22.41 ms | 6.50 ms |
| Wall: request to publication, p95 | 23.70 ms | 7.12 ms |
| Wall: request to the next frame, p50 | 33.23 ms | 16.59 ms |
| Wall: request to the next frame, p95 | 33.39 ms | 16.69 ms |
| Wall: request to its collider, p50 | 33.23 ms | 16.59 ms |
| Wall: request to its collider, p95 | 33.39 ms | 16.70 ms |
| Prepared model: request to the next frame, p50 | 58.28 ms | 12.54 ms |
| Prepared model: request to the next frame, p95 | 58.91 ms | 26.91 ms |
| First bake: request to the next frame, p50 | 91.19 ms | 45.82 ms |
| First bake: request to the next frame, p95 | 92.13 ms | 46.00 ms |
| Wall: frame time p99 / maximum | 17.17 / 43.15 ms | 17.08 / 17.25 ms |
| Collapse: ten cuts to idle, p50 | 838.71 ms | 868.28 ms |
| Collapse: frame time p99 / maximum | 18.78 / 42.91 ms | 18.41 / 25.50 ms |
| Debris: to idle, p50 | 1,387.32 ms | 1,376.25 ms |
| Debris: frame time p99 / maximum | 18.06 / 44.70 ms | 18.44 / 22.78 ms |

The wall is seen in the frame of its request, a prepared model in one or
two frames, and the first bake in three. The longest frame of every
workload but `voxelize` was the first cut of the process; it is shorter by
17–26 ms. A collapse settles 30 ms later than in the first measurement,
in shorter frames. The [complete tables](capped/report.md) and
[per-trial values](capped/runs.csv) hold the rest.

## Uncapped

FPS of trial 1 / trial 2; the other columns are medians, except the worst
second, which is the lower one.

| Workload | FPS | Median FPS | Worst second | 1% low | p99 ms | Max ms (median) |
|---|---:|---:|---:|---:|---:|---:|
| Explore | 759.3 / 762.1 | 760.7 | 579 | 312.5 | 2.46 | 11.96 |
| Stream | 1039.7 / 1025.8 | 1032.7 | 692 | 181.5 | 3.32 | 14.74 |
| Edit | 686.2 / 688.7 | 687.5 | 569 | 203.4 | 4.51 | 8.28 |
| Collapse | 551.9 / 553.2 | 552.6 | 404 | 136.0 | 5.13 | 14.49 |
| Debris | 574.1 / 566.0 | 570.0 | 505 | 147.1 | 4.78 | 13.94 |
| Save | 702.0 / 688.5 | 695.2 | 596 | 148.8 | 5.51 | 9.85 |
| Voxelize | 488.2 / 488.9 | 488.6 | 449 | 100.7 | 8.65 | 15.34 |

![Uncapped frame rates](uncapped/throughput.svg)

![Uncapped frame times](uncapped/latency.svg)

`voxelize` rose from 355 to 489 FPS, and its p99 frame time fell from 14.4
to 8.6 ms: the colliders of the tiles of a model, 13–15 ms of the 15–18 ms
a publication took, are built after it now, in steps that keep to the
frame budget. The other six workloads are within 1.5% of the first
measurement in median FPS. The longest frame of `edit`, `save`, `collapse`
and `debris` is 14.5 ms at most in the median of the trials and 16.0 ms in
the worst trial, where the first measurement had 38.5–53.2 ms: that too
was the first cut of the process.

## What this does not cover

- **The first bake of a model is not seen within two frames.** The bake
  takes 25–29 ms on the CPU workers, as before. A frame of work waits for
  it, then the mesh; the cut is seen in the third frame. A game prepares
  its models at load, and a prepared model is seen in one or two.
- **A cut is on screen before it has its collider.** Its colliders take
  2.1–2.2 ms after its tiles are shown and are built inside the frame
  interval at the median: the update after the publication finds the actor
  at rest in `edit`. In `save` one cut in a hundred waits a third frame for
  it, and the colliders of a model take 9.7–10.0 ms at the 95th percentile
  after its publication.
- **A collapse settles 3.5% later**: 868 ms from ten cuts to idle at the
  median, against 839 ms in the first measurement, for a longest frame of
  25.6 ms against 42.9 ms.
- **Nothing accumulates was not measured on the GPU**, for the reason the
  [first measurement](../teardown/README.md#what-this-does-not-cover)
  gives: long trials on this host have ended in GPU resets. The
  [third measurement](../teardown-3/README.md#nothing-accumulates) runs
  it.
- **The standing depends on the warm-up.** A trial starts with a private
  data folder, and the demo compiles the shaders of a publication while it
  loads. A game that does not draw them pays the compilation in its first
  cut, as the first measurement shows.
- The goals are this project's reading of the Teardown class. No
  measurement of the game was made.
- Two repeats per workload. A trial is one observation.

## Reproduce

From `rust/` on a quiet machine with `godot` 4.7 or later and gamescope
3.14 or later on `PATH`:

```sh
common=(--runner scripts/gamescope-display.sh --adapter-contains 8060S --watch-amdgpu \
    --display-driver x11 --audio-driver Dummy --mode smooth --warmup 2 \
    --resolutions 1920x1080 --repeats 2)
python3 scripts/benchmark-coast.py --output target/measure/goals2-60 --label goals2-60 "${common[@]}" \
    --scenarios edit,collapse,debris,save,voxelize --seconds 16 --frame-cap 60
python3 scripts/benchmark-coast.py --output target/measure/goals2 --label goals2-uncapped "${common[@]}" \
    --scenarios edit,collapse,debris,save,voxelize --seconds 16
python3 scripts/benchmark-coast.py --output target/measure/goals2-travel --label goals2-travel "${common[@]}" \
    --scenarios explore,stream --seconds 36
```

Regenerate the charts without launching Godot. The capped charts take the
`after` set of the first measurement as their baseline:

```sh
mkdir -p target/goals-second/capped target/goals-second/uncapped
unzip docs/benchmarks/teardown/capped/measurements.zip -d target/goals-first
unzip docs/benchmarks/teardown-2/capped/measurements.zip -d target/goals-second/capped
unzip docs/benchmarks/teardown-2/uncapped/measurements.zip -d target/goals-second/uncapped
python3 scripts/plot-coast.py --before target/goals-first/after --after target/goals-second/capped \
    --output target/goals2-charts/capped
python3 scripts/plot-coast.py --after target/goals-second/uncapped --output target/goals2-charts/uncapped
```
