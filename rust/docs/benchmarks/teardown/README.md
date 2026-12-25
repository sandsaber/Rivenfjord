# Teardown-class goals: first measurement

The [protocol](../../COAST_BENCH.md#product-goals) fixes six goals for a
scene of the Teardown class. This is the first measurement of a build
against all of them, at 1920 × 1080 in Smooth mode. It records what is
met, what is not and what was not measured.

The build is `5a416f13e` with the changes committed beside this report: the
bake shared between threads by its work, the publication budget that
serves a stroke first, and the frame cap of the harness. Twenty-four
trials ran, and every one passed the checks of its workload.

The [second measurement](../teardown-2/README.md) stands against the same
goals for the build that took the frame after a request, and the shaders
of the first cut, out of the way of a cut; the
[third](../teardown-3/README.md) for the build that builds the collider of
a cut in the frame that shows it, with the sixth goal measured.

## Protocol

- Ryzen AI Max+ 395, Radeon 8060S, Mesa 26.3.2 RADV, Linux 7.3.8, CPU
  governor `powersave`, Godot 4.8 stable `6b1d9928d`, Vulkan Mobile, Godot
  Physics.
- Each trial ran in a new process on a private headless gamescope
  ([harness](../../../scripts/gamescope-display.sh)): the real GPU, every
  frame presented, no window on the desktop. The runner found no competing
  Godot process. Nothing else ran on the machine during a batch.
- VSync off. Uncapped: `edit`, `collapse`, `debris`, `save` and `voxelize`
  for 16 seconds, `explore` and `stream` for one 36-second circuit, two
  seconds of warm-up, two repeats. Capped: the five editing and collapse
  workloads at `--frame-cap 60`, 16 seconds, two repeats.
- Demo SHA-256 `164a703d1e99ff40b918ef44d5c356d121311efa66dc146b6c3fdbc48f6aef60`
  and native library SHA-256 `bc72c13a03a2b69eb7e9ff6e31286c71e4a7fa82da0744c9071a4ba528bda471`
  in every trial.

## Standing against the goals

| Goal | Standing | Evidence |
|---|---|---|
| No second drops | Met | The worst rolling second of the seven uncapped workloads is 296 FPS, in `voxelize`. The other six stay at 425 FPS or more. |
| A cut is seen at once | Met for `edit` and `save`, not for `voxelize` | At a cap of 60 the frame after a cut on the wall comes 33.2 ms after the request at the median and 33.4 ms at the 95th percentile; the cut of the save workload 33.2 and 33.3–33.4 ms. The first cut of a 9,216-triangle model takes 58.9 ms at the median and 92 ms at the 95th percentile. |
| A collapse costs no long frame | Met | `collapse`: frame time p99 18.5 and 19.1 ms, maximum 42.9 ms in both trials. `debris`: p99 18.0 and 18.2 ms, maximum 43.9 and 45.5 ms. Each maximum is one frame, the first cut of the process. |
| Objects are ready at load | Met | `prepare_execution` of a 9,216-triangle model at the 95th percentile: 31.0 and 30.8 ms uncapped, 27.4 ms in both capped trials. |
| Damage persists | Met | Every save workload passed its checks: 116 cut, save and reload cycles in each uncapped trial, 57 in each capped one. |
| Nothing accumulates | Not measured | See below. |

The comfort goals hold as well: exploration averaged 764 FPS and editing
688 FPS uncapped. Two frames of a 60 Hz cap are 33.3 ms: a cut that is
published in the frame after its request cannot measure less, so that is
the target of the second goal.

## Frame time at a cap of 60

Medians of the two trials; the worst second is the lower one.

| Workload | p50 ms | p95 ms | p99 ms | p99.9 ms | Max ms | 1% low | 0.1% low | Worst second |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Edit | 16.66 | 16.98 | 17.17 | 43.15 | 43.15 | 50.3 | 23.2 | 59 |
| Save | 16.66 | 16.83 | 16.98 | 43.07 | 43.07 | 50.5 | 23.2 | 59 |
| Voxelize | 16.66 | 16.85 | 16.92 | 17.91 | 17.91 | 58.4 | 55.8 | 59 |
| Collapse | 16.69 | 17.76 | 18.78 | 42.91 | 42.91 | 45.6 | 23.3 | 59 |
| Debris | 16.71 | 17.42 | 18.06 | 44.70 | 44.70 | 46.9 | 22.4 | 59 |

![Capped frame times](capped/latency.svg)

The maximum of each trial is one frame, the first cut of the process. The
engine compiles the shaders and pipelines of a cut with a cold cache, and
every trial starts with a private data folder. Three `edit` processes that
shared one folder measured 43.1, 17.4 and 17.0 ms for their longest frame.
The 1% and 0.1% lows of a capped trial carry that frame and the pacing of
the cap; read the p99 and the latency tables instead.

## Latency at a cap of 60

Trial 1 / trial 2. "Next frame" counts from the request to the frame after
the publication.

| Workload | Measure | p50 ms | p95 ms | p99 ms |
|---|---|---:|---:|---:|
| `edit` | Next frame | 33.23 / 33.22 | 33.36 / 33.42 | 33.49 / 33.88 |
| `save` | Next frame | 33.21 / 33.17 | 33.38 / 33.32 | 76.70 / 74.49 |
| `save` | Fortress reload | 66.81 / 66.69 | 83.36 / 83.36 | 83.84 / 83.52 |
| `save` | One save | 33.40 / 33.45 | 33.53 / 34.13 | 33.60 / 34.46 |
| `voxelize` | Next frame, all models | 58.95 / 58.93 | 91.85 / 92.05 | 92.21 / 92.20 |
| `voxelize` | Next frame, prepared model | 58.31 / 58.24 | 58.94 / 58.88 | 58.95 / 58.93 |
| `voxelize` | Next frame, first bake | 91.05 / 91.33 | 92.09 / 92.17 | 92.28 / 92.21 |
| `voxelize` | Bake on the CPU workers | 24.86 / 25.34 | 29.77 / 30.33 | 32.24 / 32.59 |
| `voxelize` | Installation of one model | 14.91 / 15.07 | 20.80 / 19.81 | 21.79 / 21.92 |
| `collapse` | Ten cuts to idle | 818.07 / 859.34 | 861.67 / 885.71 | 861.67 / 885.71 |
| `debris` | To idle | 1394.63 / 1380.01 | 1402.00 / 1384.63 | 1402.00 / 1384.63 |

A few cuts of the save workload take five frames: between one and five in
a hundred, at a p99 of 75–77 ms. That workload cuts the wall right after a
reload, when the actors around it publish what the reload restored.

## Before and after the publication budget

The baseline is the same library with the two scripts of `5a416f13e`: an
actor spent at most its own `apply_budget_us` on a publication step, and
the district stopped after 2.4 ms of actors per frame. Medians of two
trials at a cap of 60.

| Measure | Before | After |
|---|---:|---:|
| Wall: cuts in 16 seconds | 80 | 132.5 |
| Wall: request to publication, p95 | 101.34 ms | 23.70 ms |
| Wall: request to the next frame, p50 | 99.94 ms | 33.23 ms |
| Wall: request to the next frame, p95 | 116.46 ms | 33.39 ms |
| Wall: frame time p99 / maximum | 16.85 / 42.08 ms | 17.17 / 43.15 ms |
| Collapse: ten cuts to idle, p50 | 1,186.99 ms | 838.71 ms |
| Collapse: frame time p99 / maximum | 18.06 / 44.50 ms | 18.78 / 42.91 ms |
| Debris: to idle, p50 | 1,493.25 ms | 1,387.32 ms |
| Debris: frame time p99 / maximum | 17.92 / 46.59 ms | 18.06 / 44.70 ms |

The wall answers in the second frame instead of the sixth, and a collapse
settles 29% sooner, for 0.1–0.7 ms more at p99 of the frame time. The
[complete tables](capped/report.md) and [per-trial values](capped/runs.csv)
hold the rest.

## Uncapped

FPS of trial 1 / trial 2; the other columns are medians, except the worst
second, which is the lower one.

| Workload | FPS | Median FPS | Worst second | 1% low | p99 ms | Max ms |
|---|---:|---:|---:|---:|---:|---:|
| Explore | 771.5 / 757.3 | 764.4 | 581 | 311.6 | 2.50 | 9.94 |
| Stream | 1024.2 / 1023.6 | 1023.9 | 695 | 180.5 | 3.31 | 15.13 |
| Edit | 693.2 / 682.5 | 687.8 | 583 | 95.1 | 9.30 | 42.02 |
| Collapse | 551.2 / 541.9 | 546.5 | 425 | 117.5 | 5.16 | 42.48 |
| Debris | 571.9 / 560.2 | 566.1 | 464 | 121.5 | 4.91 | 53.17 |
| Save | 690.7 / 694.6 | 692.6 | 657 | 91.2 | 9.72 | 41.96 |
| Voxelize | 355.4 / 354.8 | 355.1 | 296 | 64.2 | 14.36 | 21.10 |

![Uncapped frame rates](uncapped/throughput.svg)

![Uncapped frame times](uncapped/latency.svg)

| Workload | Measure | p50 ms, trial 1 / 2 | p95 ms, trial 1 / 2 |
|---|---|---:|---:|
| `edit` | Next frame | 15.31 / 15.20 | 19.91 / 17.62 |
| `save` | Next frame | 17.23 / 17.42 | 21.03 / 20.17 |
| `save` | Fortress reload | 14.39 / 14.34 | 20.44 / 20.45 |
| `voxelize` | Next frame, prepared model | 27.07 / 27.66 | 35.98 / 35.41 |
| `voxelize` | Next frame, first bake | 54.92 / 54.57 | 62.50 / 65.41 |
| `collapse` | Ten cuts to idle | 219.93 / 225.22 | 299.77 / 303.00 |
| `debris` | To idle | 1288.31 / 1284.90 | 1289.13 / 1295.27 |

Peak resident memory of a trial was 882–1,077 MiB; the two memory counters
of this APU can overlap.

**`voxelize` trades frame rate for work.** Before a stroke took its budget
in one step, the same workload ran at 436 FPS and completed 277 models in
16 seconds; it now runs at 355 FPS and completes 315. A cut of a large
model is published in one or two frames of about 13 ms instead of being
spread thin over about ten, so there are fewer, longer frames and more
models per second, and the frame after a cut comes sooner. Its worst
second fell from 391–399 to 296–302 FPS and still clears the floor four
times over. The two earlier trials are in the archive under `superseded`.

## The bake of a model

The [device experiment](../../COMPUTE_PROBE.md) records the same build on
the real device, in its section on complete templates on Godot 4.8: a bake
of the 15,360-sample torus grid takes 3.2 ms on a CPU miss where the 4.7.2
report had 12.8 ms, and 1.65 ms warm on the device. The verification of a
device bake took a median of 10.2 ms on that grid and 22.4 ms on the
larger one in a process before the change, and 0.56 and 0.62 ms in the
first process after it. The [check records](compute-check.zip) hold both.

## What this does not cover

- **Nothing accumulates was not measured on the GPU.** The endurance
  workload runs for 600 seconds, and long trials on this host have ended
  in GPU resets that also took the desktop compositor's queue down (see
  [the index](../README.md#interrupted-endurance-test)). The
  [headless district soak](../README.md#headless-endurance-and-memory)
  remains the evidence, and it leaves memory growth open.
- **A first cut of a model that was not prepared.** Such a cut of a
  9,216-triangle model is seen after 92 ms at a cap of 60, and after a
  prepared one after 59 ms. The bake takes 25–29 ms on the CPU workers,
  beyond the budget of the device baker, and the installation of the
  2.4 MB of mesh payload spends 13–15 ms of its 15–18 ms on the collider,
  on the calling thread. A frame of work waits for the bake and another for
  the mesh. Both costs are on the way to the first cut of any large model.
- **A cut right after a reload** takes five frames in one to five of a
  hundred cases, as the latency table shows.
- The goals are this project's reading of the Teardown class. No
  measurement of the game was made.
- Two repeats per workload. A trial is one observation.
- An earlier trial of the day failed with `Failed to cut structural
  support`: a fragment of an earlier cut had the support rebuilding an
  impact when its staggered cut came. The workload now waits for such a
  support, for at most two seconds in all.

## Reproduce

From `rust/` on a quiet machine with `godot` 4.7 or later and gamescope
3.14 or later on `PATH`:

```sh
common=(--runner scripts/gamescope-display.sh --adapter-contains 8060S --watch-amdgpu \
    --display-driver x11 --audio-driver Dummy --mode smooth --warmup 2 \
    --resolutions 1920x1080 --repeats 2)
python3 scripts/benchmark-coast.py --output target/measure/goals-60 "${common[@]}" \
    --scenarios edit,collapse,debris,save,voxelize --seconds 16 --frame-cap 60
python3 scripts/benchmark-coast.py --output target/measure/goals "${common[@]}" \
    --scenarios edit,collapse,debris,save,voxelize --seconds 16
python3 scripts/benchmark-coast.py --output target/measure/goals-travel "${common[@]}" \
    --scenarios explore,stream --seconds 36
```

Regenerate the charts without launching Godot:

```sh
mkdir -p target/goals-raw/uncapped target/goals-raw/capped
unzip docs/benchmarks/teardown/uncapped/measurements.zip -d target/goals-raw/uncapped
unzip docs/benchmarks/teardown/capped/measurements.zip -d target/goals-raw/capped
python3 scripts/plot-coast.py --after target/goals-raw/uncapped --output target/goals-charts/uncapped
python3 scripts/plot-coast.py --before target/goals-raw/capped/before \
    --after target/goals-raw/capped/after --output target/goals-charts/capped
```
