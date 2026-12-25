# Teardown-class goals: fourth measurement

The [protocol](../../COAST_BENCH.md#product-goals) fixes six goals for a scene
of the Teardown class. The [third measurement](../teardown-3/README.md) is the
standing on `d624076f1`. This is the standing on the final build of the third
part, `1ea637414`, after the commits that changed what the protocol measures:
the automatic thread count of the pools of the terrains, the time of the
phases of a tick and of a publication, the publication held to a time budget
and the mesh of an edit applied ahead of the stream, the quality profiles, the
pool of mesh buffers by bytes, the noise sampled four voxels at a time and the
switch that keeps the mesh arrays of resident meshes. At 1920 × 1080 in Smooth
mode.

Twenty-four trials ran as in the third measurement, and `endurance` ran twice,
for 180 seconds and then for 600. Every one passed the checks of its workload,
and the six goals hold as they held. The rows that moved since the third
measurement moved with the day or were the tail of a trial, and none of them
is shown to come from the build: the build of the third measurement, compiled
again and run the same afternoon, gives the numbers of this record, not those
of its own, and this build, run again in the evening with each trial launched
after the host had calmed, gives the tables their numbers. The five series
ran one trial after another, so the rule of the quiet host was not met in
them: the record names it and holds that
[repeat](#the-rule-of-the-quiet-host). The tables are printed by
[`benchmark_tables.py`](../../../scripts/benchmark_tables.py) from the
archives beside this file.

## Protocol

The protocol of the third measurement, unchanged. Ryzen AI Max+ 395,
Radeon 8060S, Mesa 26.3.2 RADV, Linux 7.3.9, CPU governor `powersave`, Godot
4.8 stable `6b1d9928d`, Vulkan Mobile, Godot Physics. Each trial ran
in a new process on a private headless gamescope
([harness](../../../scripts/gamescope-display.sh)), with a private data
folder. VSync off. Uncapped: `edit`, `collapse`, `debris`, `save` and
`voxelize` for 16 seconds, `explore` and `stream` for one 36-second
circuit, two seconds of warm-up, two repeats. Capped: the five editing and
collapse workloads at `--frame-cap 60`, 16 seconds, two repeats.

`endurance` ran uncapped with one repeat, first for 180 seconds and then,
its verdict passed, for 600: six loops and twenty. The GPU ran the two,
780 seconds in all, without a reset. The day is 19 December 2026, from
17:52 to 18:21 EET. Each series was one call of the runner, started when no
Godot of another session existed and the one-minute load average was at most
1.5, and run from a frozen copy of the demo and the library of the checkout,
so that nothing another session built meanwhile could enter a trial. The
runner found no competing Godot process in any trial. Inside a series the
trials followed one another four seconds apart, each as soon as the one before
it had ended: only the first began after a wait for the host to calm. The two
trials of `endurance` each began a series of their own, after a wait.

Demo SHA-256 `f8ff16975582159e8ab927080336ad124adb75e1cecabee1fad57c834681997a`
and native library SHA-256 `983255eff1d16989d37d17b134b9b1c82f18d2c44908cf5fb539ed92104616a1`
in every trial. The library is the one the
[arena limit record](../arena-limit/README.md) ran on `2afef62dd`: the
checkout's release build has had that hash since, and `cargo build` finds it
fresh on `1ea637414`.

**The host was not reserved, and the rule of the quiet host was not met.**
The protocol asks two things of a launch: no Godot of another session, which
every trial had, and a one-minute load average of 1.5 or less, with a trial
that began above it run again. Each series began at 1.40 to 1.50. The trials
after the first began before the load of the series' earlier trials had left
the average, which rises through a series that runs back to back and takes
about a minute to fall. The session read 1.3 to 5.7 before those launches and
kept none of the readings, so the record cannot say which of the 24 began
above 1.5: most of them, and none was replaced in the tables. The rule's
repeat is
[the 24 trials of the three lanes run again in the evening](#the-rule-of-the-quiet-host),
each launched only after the average had fallen to 1.5 or less, with every
reading in the record. The 28 trials of the third's build that afternoon were
launched the same way, back to back. The desktop was in use: with no trial
running, the repeat's sampler found the host busy on 0.9 to 1.1 cores in nine
rows in ten. The preflight warned of four timeouts of the ring in this
boot, the first the [arena limit trial](../README.md#interrupted-arena-limit-trial)
met.

## Standing against the goals

| Goal | Standing | Evidence |
|---|---|---|
| No second drops | Met on seven workloads | The worst rolling second of the uncapped workloads is 289 FPS, in `voxelize`, where the third measurement had 421. The other six stay at 426 FPS or more, where the third had 450. |
| A cut is seen at once | Met for `edit` and `save` in one frame, and for a prepared model in two. The first bake of a model takes three | At a cap of 60 the update after a cut on the wall comes 16.56 ms after the request at the median and 16.80 ms at the 95th percentile; the third measurement had 16.57 and 16.68. The slowest cut of a `save` trial is seen in a second frame now, at 16.93 and 16.75 ms at the 99th percentile where the third measurement had 32.73 and 32.09. A prepared model of `voxelize`: 13.9 ms at the median and 21.1 at the 95th percentile (12.9 and 27.3 before). Its first bake: 45.6 and 45.9 ms (45.7 and 45.9), within three frames (50 ms) and not within two (33.3 ms). |
| A collapse costs no long frame | Met | `collapse`: frame time p99 18.27 ms and a longest frame of 24.07 ms (third: 18.60 and 26.54). `debris`: 18.10 and 24.07 (18.69 and 21.64). |
| Objects are ready at load | Met | `prepare_execution` of a 9,216-triangle model at the 95th percentile: 26.9 and 27.5 ms at a cap (third: 26.8 and 27.3), 32.9 and 35.4 ms without one (32.9 and 33.1). |
| Damage persists | Met | Every `save` trial passed its checks: 62 and 63 cut, save and reload cycles at a cap (third: 62 and 62), 117 and 117 without one (119 and 117). |
| Nothing accumulates | Met in twenty loops | Resident memory, judged without the storage the measurement keeps, stood at 929.3 MiB at the third loop and 932.0 at the twentieth: a rise of 2.7 MiB against a tolerance of 25.3, 0.12 MiB a loop. The third measurement, judged with that storage, rose 22.0 MiB over the same seventeen loops. Blocks, meshes, video memory, objects, orphan nodes and bodies are flat, and the process kept 67 threads from its second loop on. |

The comfort goals hold as well: exploration averaged 767 FPS and editing
701 FPS uncapped, where the third measurement had 759 and 677.

## The collider and the cut

A cut on the wall is published 5.31 ms after its request at the median and
6.38 ms at the 95th percentile (third: 6.45 and 7.10), and is seen in the next
update at 16.56 and 16.80 ms, with its collider by that update: at a cap of 60
a cut is seen as soon as the cap lets it be. In `save` the slowest cut of a
trial is seen in a second frame and has its collider in a third: 32.10 ms at
the 99th percentile in both trials, for the collider (32.73 and 32.09 before).
A fortress reload takes 66.6–66.7 ms at the median and 66.8–66.9 ms at the
95th percentile (66.7 and 66.9–67.2 before).

The colliders of a model take 6.8 ms at the median and 8.4–8.5 ms at the 95th
percentile (third: 6.8 and 9.9–10.3). A model has its collider 43.05 ms after
the request at the median over all models of `voxelize` (43.56 before) and
62.39 ms at the 95th percentile (62.48). A template from the cache is ready
in 0.81 ms at the median (1.42 and 1.35 before), and the bake of a model on
the CPU workers takes 24.9–25.2 ms at the median (25.0) and 27.3–28.3 ms at
the 95th percentile (28.3–29.9).

## Frame time at a cap of 60

Medians of the two trials; the worst second is the lower one.

| Workload | p50 ms | p95 ms | p99 ms | p99.9 ms | Max ms (median) | 1% low | 0.1% low | Worst second |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Edit | 16.67 | 16.88 | 16.99 | 17.21 | 17.21 | 58.6 | 58.1 | 59 |
| Save | 16.67 | 16.86 | 16.95 | 17.54 | 17.54 | 58.6 | 57.0 | 59 |
| Voxelize | 16.67 | 18.46 | 18.97 | 19.78 | 19.78 | 51.9 | 50.6 | 59 |
| Collapse | 16.67 | 17.62 | 18.27 | 24.07 | 24.07 | 48.5 | 41.6 | 59 |
| Debris | 16.67 | 17.50 | 18.10 | 24.07 | 24.07 | 51.7 | 42.0 | 59 |

![Capped frame times](capped/latency.svg)

The longest frame of `edit` is 17.1–17.3 ms in the trials and of `save`
17.5–17.6 ms; the third measurement had 16.9–17.0 and 17.0–17.2.
`collapse` keeps one frame of 23.4–24.7 ms (26.4–26.7 before) and `debris` one
of 21.6–26.5 ms (20.8–22.5); `voxelize` one of 19.8 ms (19.4–19.5). The 1% and
0.1% lows of a capped trial carry the pacing of the cap; read the p99 and the
latency tables instead.

## Latency at a cap of 60

Trial 1 / trial 2. "Next frame" counts from the request to the first
update after the publication, when the cut is on screen. "Collider" counts
to the first update with the actor at rest.

| Workload | Measure | p50 ms | p95 ms | p99 ms |
|---|---|---:|---:|---:|
| `edit` | Next frame | 16.54 / 16.57 | 16.77 / 16.82 | 16.90 / 16.95 |
| `edit` | Collider | 16.54 / 16.57 | 16.77 / 16.82 | 16.90 / 16.95 |
| `save` | Next frame | 16.54 / 16.48 | 16.74 / 16.70 | 16.93 / 16.75 |
| `save` | Collider | 16.54 / 16.53 | 16.77 / 16.70 | 32.10 / 32.10 |
| `save` | Fortress reload | 66.69 / 66.63 | 66.89 / 66.84 | 67.77 / 67.14 |
| `save` | One save | 33.35 / 33.38 | 33.57 / 33.57 | 33.66 / 33.62 |
| `voxelize` | Next frame, all models | 42.41 / 43.69 | 45.83 / 45.76 | 46.44 / 45.87 |
| `voxelize` | Next frame, prepared model | 13.90 / 13.94 | 27.17 / 15.01 | 28.78 / 27.72 |
| `voxelize` | Next frame, first bake | 45.61 / 45.62 | 45.89 / 45.80 | 46.53 / 45.91 |
| `voxelize` | Collider, all models | 42.41 / 43.69 | 62.37 / 62.41 | 62.49 / 62.53 |
| `voxelize` | Bake on the CPU workers | 24.92 / 25.18 | 27.30 / 28.27 | 28.12 / 29.24 |
| `voxelize` | Template from the cache | 0.81 / 0.81 | 1.85 / 1.75 | 1.94 / 2.04 |
| `voxelize` | Installation of one model | 2.49 / 2.30 | 3.49 / 3.30 | 4.11 / 4.43 |
| `voxelize` | Colliders of one model | 6.79 / 6.80 | 8.37 / 8.54 | 9.96 / 10.00 |
| `collapse` | Ten cuts to idle | 769.78 / 769.14 | 801.71 / 784.89 | 801.71 / 784.89 |
| `debris` | To idle | 1384.69 / 1351.65 | 1384.96 / 1385.36 | 1384.96 / 1385.36 |

A trial of `save` makes 62 or 63 cuts, so its 99th percentile is its slowest
cut. `voxelize` alternates a bake and a template from the cache, so a median
over all its models falls in one or the other; read the two rows apart. Its
95th percentile of the next frame of a prepared model moves with the phase a
cut has in the frame of the cap: the two trials have 27.17 and 15.01 ms.

## Before and after

The third measurement is the baseline. Medians of two trials at a cap of 60.

| Measure | Before | After |
|---|---:|---:|
| Wall: cuts in 16 seconds | 133.5 | 134.5 |
| Models cut in 16 seconds | 355.5 | 354 |
| Wall: request to publication, p50 | 6.45 ms | 5.31 ms |
| Wall: request to publication, p95 | 7.10 ms | 6.38 ms |
| Wall: request to the next frame, p50 | 16.57 ms | 16.56 ms |
| Wall: request to the next frame, p95 | 16.68 ms | 16.80 ms |
| Wall: request to its collider, p50 | 16.57 ms | 16.56 ms |
| Wall: request to its collider, p95 | 16.68 ms | 16.80 ms |
| Wall: request to its collider, p99 | 16.77 ms | 16.92 ms |
| Model: request to its collider, p50 | 43.56 ms | 43.05 ms |
| Model: request to its collider, p95 | 62.48 ms | 62.39 ms |
| Prepared model: request to the next frame, p50 | 12.88 ms | 13.92 ms |
| Prepared model: request to the next frame, p95 | 27.31 ms | 21.09 ms |
| First bake: request to the next frame, p50 | 45.70 ms | 45.61 ms |
| First bake: request to the next frame, p95 | 45.89 ms | 45.85 ms |
| `save`: request to its collider, p99 | 32.41 ms | 32.10 ms |
| Collapse: ten cuts to idle, p50 | 818.31 ms | 769.46 ms |
| Debris: to idle, p50 | 1,368.02 ms | 1,368.17 ms |
| Wall: frame time p99 / maximum | 16.85 / 16.98 ms | 16.99 / 17.21 ms |
| Voxelize: frame time p99 / maximum | 18.38 / 19.44 ms | 18.97 / 19.78 ms |
| Collapse: frame time p99 / maximum | 18.60 / 26.54 ms | 18.27 / 24.07 ms |
| Debris: frame time p99 / maximum | 18.69 / 21.64 ms | 18.10 / 24.07 ms |

A cut on the wall is published 1.1 ms sooner and a collapse settles 49 ms
sooner than in the third measurement; the cut is seen at the same update, and
its collider with it. A template from the cache takes 0.8 ms where the third
measurement had 1.4. These rows and the rest that moved are
[the day's or a tail's](#the-rows-that-moved-the-days-or-a-tails), not the build's. The
[complete tables](capped/report.md) and [per-trial values](capped/runs.csv)
hold the rest.

## Uncapped

FPS of trial 1 / trial 2; the other columns are medians, except the worst
second, which is the lower one.

| Workload | FPS | Median FPS | Worst second | 1% low | p99 ms | Max ms (median) |
|---|---:|---:|---:|---:|---:|---:|
| Explore | 763.5 / 771.4 | 767.4 | 557 | 267.0 | 2.72 | 11.54 |
| Stream | 1046.6 / 1037.7 | 1042.2 | 716 | 166.4 | 3.04 | 13.46 |
| Edit | 700.2 / 701.3 | 700.7 | 602 | 129.2 | 7.14 | 10.61 |
| Collapse | 543.2 / 547.9 | 545.5 | 426 | 114.0 | 6.10 | 14.35 |
| Debris | 569.6 / 576.0 | 572.8 | 484 | 129.3 | 5.30 | 26.55 |
| Save | 695.3 / 701.9 | 698.6 | 604 | 116.1 | 7.66 | 13.28 |
| Voxelize | 351.4 / 364.4 | 357.9 | 289 | 83.7 | 10.01 | 14.69 |

![Uncapped frame rates](uncapped/throughput.svg)

![Uncapped frame times](uncapped/latency.svg)

Against the third measurement, medians of the trials:

| Workload | FPS | 1% low | p99 ms | Max ms (median) | Worst second |
|---|---:|---:|---:|---:|---:|
| Explore | 758.6 → 767.4 | 307.7 → 267.0 | 2.50 → 2.72 | 10.51 → 11.54 | 582 → 557 |
| Stream | 1031.8 → 1042.2 | 181.3 → 166.4 | 3.33 → 3.04 | 14.05 → 13.46 | 705 → 716 |
| Edit | 676.9 → 700.7 | 131.2 → 129.2 | 6.95 → 7.14 | 10.07 → 10.61 | 582 → 602 |
| Collapse | 557.3 → 545.5 | 128.7 → 114.0 | 5.25 → 6.10 | 16.45 → 14.35 | 450 → 426 |
| Debris | 567.7 → 572.8 | 138.2 → 129.3 | 5.15 → 5.30 | 17.26 → 26.55 | 489 → 484 |
| Save | 701.4 → 698.6 | 120.1 → 116.1 | 7.74 → 7.66 | 10.94 → 13.28 | 595 → 604 |
| Voxelize | 461.0 → 357.9 | 98.0 → 83.7 | 9.19 → 10.01 | 14.82 → 14.69 | 421 → 289 |

The median FPS of six workloads is within 3.5% of the third measurement.
`voxelize` lost 22.4% and cut 3.7% fewer models in the time, 363 against 377:
every frame of it carries 0.4 ms more, at the median and in the tail, with
the same draws and the same primitives and the same time in the jobs on the
workers. Its worst second fell from 421 to 289 FPS. Every rolling second of
every workload stayed above 289 FPS.

## The rule of the quiet host

The protocol asks that a trial begin with a one-minute load average of 1.5 or
less, and that one which began above it be run again. The five series did not
keep that: [their trials followed one another](#protocol) before the load of
the earlier ones had left the average. So the three lanes that hold more than
one trial ran again on the same build, from 19:52 to 20:25 EET, each trial by
a call of the runner's own, launched only when no other benchmark or gamescope
ran and the average had fallen to 1.5 or less, from the same frozen demo and
library. The runner found no competing Godot process in any of the 24. The
reading before each launch is in [the archive](quiet/measurements.zip), in
`launches.csv`, with the host sampled once a second beside it in `host.csv`.
One attempt of `stream` ran while the session ran a command of its own beside
it; it was taken again and the first is not in the record. The last column is
the busy cores of the host in nine rows of ten while no trial ran:

| Lane | Trials | Load average before the launch | Wait for it | Host with no trial, cores |
|---|---:|---:|---:|---:|
| At a cap of 60 | 10 | 0.89–1.49 | 0–115 s | 0.9–1.1 |
| Without a cap, 16 s | 10 | 1.39–1.50 | 5–135 s | 0.9–1.1 |
| Without a cap, 36 s | 4 | 0.85–1.50 | 0–100 s | 0.9–1.1 |

The repeat gives the tables their numbers. At a cap the p99 is within 0.17 ms
of the first series in every workload. Without one the median FPS is within
2.7% in six workloads and 5.0% lower in `voxelize`, at 340 against 358, whose
worst second is 285 against 289: the lowest rolling second of the repeat is
285 FPS. The longest frame moves as a tail does, most in `debris`: the two
trials that stood out in the first series, at 21.9 and 31.2 ms, stand at 13.6
and 13.9 ms in the repeat, where the third measurement had 17.2 and 17.3 and
its build today 14.0 and 15.0. The
[section on the day](#the-rows-that-moved-the-days-or-a-tails) reads by the
last table the three rows that stood out.

Each cell of the next two tables is the median of two trials, the first series
→ its repeat; the worst second is the lower one. At a cap of 60:

| Workload | p99 ms | p99.9 ms | Max ms (median) | 1% low | Worst second |
|---|---:|---:|---:|---:|---:|
| Edit | 16.99 → 16.94 | 17.21 → 17.77 | 17.21 → 17.77 | 58.6 → 58.6 | 59 → 59 |
| Save | 16.95 → 16.93 | 17.54 → 18.23 | 17.54 → 18.23 | 58.6 → 58.4 | 59 → 59 |
| Voxelize | 18.97 → 18.94 | 19.78 → 19.69 | 19.78 → 19.69 | 51.9 → 52.3 | 59 → 59 |
| Collapse | 18.27 → 18.10 | 24.07 → 24.65 | 24.07 → 24.65 | 48.5 → 48.0 | 59 → 59 |
| Debris | 18.10 → 17.98 | 24.07 → 18.70 | 24.07 → 18.70 | 51.7 → 54.9 | 59 → 59 |

Without one:

| Workload | Median FPS | 1% low | p99 ms | Max ms (median) | Worst second |
|---|---:|---:|---:|---:|---:|
| Explore | 767.4 → 775.8 | 267.0 → 273.4 | 2.72 → 2.68 | 11.54 → 11.90 | 557 → 610 |
| Stream | 1042.2 → 1063.8 | 166.4 → 171.0 | 3.04 → 2.97 | 13.46 → 12.63 | 716 → 714 |
| Edit | 700.7 → 705.4 | 129.2 → 128.3 | 7.14 → 7.10 | 10.61 → 12.02 | 602 → 591 |
| Collapse | 545.5 → 557.9 | 114.0 → 115.7 | 6.10 → 5.93 | 14.35 → 18.02 | 426 → 407 |
| Debris | 572.8 → 580.8 | 129.3 → 136.0 | 5.30 → 5.35 | 26.55 → 13.74 | 484 → 487 |
| Save | 698.6 → 717.6 | 116.1 → 118.8 | 7.66 → 7.59 | 13.28 → 11.54 | 604 → 627 |
| Voxelize | 357.9 → 339.9 | 83.7 → 76.8 | 10.01 → 10.82 | 14.69 → 14.98 | 289 → 285 |

The longest frame of each trial, without a cap:

| Workload | First series | Repeat on a quiet host |
|---|---:|---:|
| Explore | 11.10 / 11.98 ms | 10.99 / 12.81 ms |
| Stream | 15.04 / 11.88 ms | 13.16 / 12.10 ms |
| Edit | 9.91 / 11.31 ms | 12.42 / 11.61 ms |
| Collapse | 14.24 / 14.45 ms | 16.15 / 19.89 ms |
| Debris | 21.93 / 31.17 ms | 13.61 / 13.87 ms |
| Save | 14.32 / 12.24 ms | 12.01 / 11.07 ms |
| Voxelize | 14.53 / 14.85 ms | 14.79 / 15.18 ms |

## The rows that moved: the day's, or a tail's

To learn whether the build moved a row, the tree of `d624076f1` was taken out
of git after the five series, its library built in a folder of its own, and
its demo and library run by the same runner the same afternoon, from 18:32 to
18:52: `voxelize` on each build in turn, then the five workloads at a cap, the
five without one and the two of travel on the build of the third measurement.
The 28 trials are in [baseline-today](baseline-today/measurements.zip). Their
library is a rebuild of that tree,
`b8038ec43178474bd64a8c0d5f74e1d5c4fe9b1a7c10ce418e6446b67ba0d604`, and
their demo has the hash of the third measurement.

FPS, medians of two trials, uncapped:

| Workload | Third, 16 December | Fourth, 19 December | Build of the third, today |
|---|---:|---:|---:|
| Explore | 758.6 | 767.4 | 777.2 |
| Stream | 1031.8 | 1042.2 | 1038.9 |
| Edit | 676.9 | 700.7 | 707.1 |
| Collapse | 557.3 | 545.5 | 550.0 |
| Debris | 567.7 | 572.8 | 588.3 |
| Save | 701.4 | 698.6 | 694.9 |
| Voxelize | 461.0 | 357.9 | 349.3 |

The rows of the tables above that moved by more than 5% between the two
records on which the build of the third measurement, today, stands with the
fourth:

| Measure | Third | Fourth | Build of the third, today |
|---|---:|---:|---:|
| `voxelize`: FPS, uncapped | 461.0 | 357.9 | 349.3 |
| `voxelize`: 1% low | 98.0 | 83.7 | 79.5 |
| `voxelize`: p99, uncapped | 9.19 ms | 10.01 ms | 10.35 ms |
| `voxelize`: frame p95 at a cap | 17.45 ms | 18.46 ms | 18.49 ms |
| `explore`: 1% low | 307.7 | 267.0 | 283.7 |
| `explore`: p99 | 2.50 ms | 2.72 ms | 2.71 ms |
| `collapse`: p99, uncapped | 5.25 ms | 6.10 ms | 6.00 ms |
| `collapse`: 1% low | 128.7 | 114.0 | 116.0 |
| `collapse`: 1% low at a cap | 45.2 | 48.5 | 47.3 |
| Wall: request to publication, p50, at a cap | 6.45 ms | 5.31 ms | 5.22 ms |
| Wall: request to publication, p95, at a cap | 7.10 ms | 6.38 ms | 6.53 ms |
| Prepared model: request to the next frame, p50 | 12.88 ms | 13.92 ms | 13.86 ms |
| Prepared model: request to the next frame, p95 | 27.31 ms | 21.09 ms | 20.73 ms |
| Collapse: ten cuts to idle, p50 | 818.31 ms | 769.46 ms | 768.39 ms |
| Template from the cache, p50, per trial | 1.42 / 1.35 ms | 0.81 / 0.81 ms | 0.81 / 0.81 ms |
| Mean work of a job at a cap, `edit` | 3,791.1 µs | 2,992.7 µs | 2,896.1 µs |
| Mean work of a job at a cap, `collapse` | 1,219.7 µs | 942.5 µs | 931.5 µs |
| Render CPU p50 at a cap, `collapse` | 0.64 ms | 1.10 ms | 1.08 ms |

On every row the build of the third measurement, today, stands where the
fourth does. The 95th percentile of a prepared model falls in one of two
frames, 27.17 and 15.01 ms in the trials here and 14.82 and 26.65 ms in those
of the third's build today. The other rows that moved by more than 5% are
tails: the longest frame of a trial, its lowest frame in a hundred or in a
thousand, or its p99. In seven of the ten the third's build of today moves as
much between its two trials as the two records differ, or stands on the other
side of the fourth from the third. Each cell gives trial 1 / trial 2:

| Measure | Third | Fourth | Build of the third, today |
|---|---:|---:|---:|
| `collapse`: longest frame at a cap | 26.40 / 26.68 ms | 24.70 / 23.43 ms | 22.96 / 33.51 ms |
| `debris`: longest frame at a cap | 20.83 / 22.45 ms | 26.54 / 21.59 ms | 25.31 / 18.67 ms |
| `collapse`: 0.1% low at a cap | 37.9 / 37.5 | 40.5 / 42.7 | 43.5 / 29.8 |
| `debris`: 0.1% low at a cap | 48.0 / 44.5 | 37.7 / 46.3 | 39.5 / 53.6 |
| `collapse`: longest frame, uncapped | 14.60 / 18.29 ms | 14.24 / 14.45 ms | 18.38 / 16.35 ms |
| `debris`: longest frame, uncapped | 17.17 / 17.34 ms | 21.93 / 31.17 ms | 13.97 / 14.96 ms |
| `save`: longest frame, uncapped | 10.13 / 11.75 ms | 14.32 / 12.24 ms | 10.63 / 10.48 ms |
| `debris`: 1% low, uncapped | 134.0 / 142.3 | 123.1 / 135.5 | 138.5 / 136.6 |
| `stream`: 1% low | 183.6 / 179.0 | 166.1 / 166.6 | 197.6 / 192.1 |
| `stream`: p99 | 3.25 / 3.41 ms | 3.10 / 2.98 ms | 3.42 / 3.32 ms |

In three the day is not the answer: the longest frame of `debris` without a
cap, 53.9% above the third measurement in the median, that of `save`, 21.4%
above, and the 1% low of `debris`, 6.5% below. There the two trials of the
third's build today lie together on the side of the third measurement, and
both trials of the fourth lie beyond them: 21.93 and 31.17 against 13.97 and
14.96 ms. The repeat of this build on the quiet host,
[above](#the-rule-of-the-quiet-host), settles two of them and brings the
third down. In `debris` it gives 13.61 and 13.87 ms, what the third's build
gives today, and 136.0 in the 1% low against 137.6. In `save` it gives 12.01
and 11.07 ms: 1.7 ms under the first series and 1.0 ms over the third's
build today, in the medians. The same build moves more between its two pairs
of trials than the two builds do: 26.55 against 13.74 ms in the longest
frame of `debris`, 13.28 against 11.54 in that of `save`. These rows are the
tail of the trials of the first series. What made the two trials of `debris`
long is not in the record, and whether the longest frame of a `save` trial
is longer on this build is not settled by four trials against two. In
`stream` the two builds stand apart the other way: in the p99 and in the 1%
low every trial of this build, those of the repeat included, is better than
both trials of the other, at 2.95 to 3.10 against 3.32 to 3.42 ms and 166 to
171 against 192 to 198 FPS, and on the sixteenth the third measurement lay
between the two.

Over every measure the protocol reads in the twelve lanes, 520 where both
sides are above zero (the five frame times, the frame rates and the worst
second, the five values of each timing and the counts of work), the script
counts what differs, in the medians and trial by trial:

| Comparison | Measures | By more than 5% | Every trial beyond the other's | By chance |
|---|---:|---:|---:|---:|
| The third measurement against its build of today | 520 | 249 | 302 | 1 in 3 |
| The two builds of one day, two trials of each | 520 | 136, 82 higher on this build and 54 lower | 171 | 1 in 3 |
| The two builds of one day, four of this build | 520 | 117, 58 higher on this build and 59 lower | 57 | 2 in 15 |

The day is the first row: the third measurement differs from its own build
of today in 249 measures and stands apart from it trial by trial in 302,
where chance gives 173. The two builds of one day differ in 136, 82 one way
and 54 the other, and stand apart in 171, where chance gives 173; with the
repeat, four trials of this build against two of the other, in 117, 58 and
59, and apart in 57, where chance gives 69. So the commits between the two
builds changed nothing that this protocol measures on this machine beyond
the spread of its trials and of chance over its measures. No row of the
tables above is theirs for certain: the three tails that stood out in the
first series came down in the repeat of this build, and the tails of `stream`
are among the 57 that chance gives 69 of.

The profiles are the commits that could have changed a frame, and they
changed none here: the machine classifies as `high`, which is what the demo
asked of every machine before, and the draws and the primitives of every
workload are those of the third measurement. What the day changes is not
known. The host samples of the trials hold the same temperature of the GPU,
52 to 56 °C, and 1.0 GiB more of its video memory in use, 2,486 against
1,461 MiB.

## Nothing accumulates

[`endurance-growth.py`](../../../scripts/endurance-growth.py) compares
every loop after the third with the third. Both trials passed:
[circuits 4–6](endurance/verdict-180.txt) and
[circuits 4–20](endurance/verdict-600.txt). The long trial made 1,190 cuts
and as many repairs and flew 40.4 km at 867 FPS on average; the third
measurement made 1,189 at 864. The loops are numbered as the script numbers
them.

| Loop | t s | Blocks | Meshed | RSS MiB | Video MiB | Objects | Orphan nodes | Bodies |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 3, the reference | 60.11 | 1,988 | 423 | 930.9 | 93.4 | 5,689 | 0 | 1 |
| 9 | 240.44 | 1,988 | 423 | 936.5 | 93.5 | 5,686 | 0 | 1 |
| 14 | 390.22 | 1,988 | 423 | 941.8 | 93.4 | 5,693 | 0 | 1 |
| 20 | 570.03 | 1,988 | 423 | 947.2 | 93.4 | 5,668 | 0 | 1 |

Resident memory rose 16.3 MiB from the third loop to the twentieth. Of
that, 13.6 MiB are the storage the measurement keeps for itself, its timing
arrays and its sampler rows, 1.61 MiB at the third loop and 15.21 at the
twentieth; this build carries the probes that divide it, which the build of
the third measurement did not. Without that storage the rise is 2.7 MiB in
seventeen loops, 0.12 MiB a loop, where the
[attribution](../../COAST_BENCH.md#where-the-rise-of-the-third-measurement-is)
found 0.4 to 0.5 MiB a loop of the allocator's retention in trials of 180
seconds. It is not attributed by this record. The 180 s trial passed with
357 cuts at 873 FPS; without the meter its resident memory stood at 943.2
MiB at the third loop and 945.4 at the sixth.

## What this does not cover

- **The differences from the third measurement are the day's or a tail's.**
  None of them is shown to be what the third part changed. What a commit
  changed is measured only by two builds on one day, as the 28 trials beside
  this record do; a comparison of two records three days apart on this
  desktop says where each build stands.
- **What the day changes is not known.** It moved 22% of the frame rate of
  `voxelize` and 18% of the time to a publication at a cap, with the same
  draws, the same jobs and the same temperature of the GPU.
- **The first bake of a model is not seen within two frames.** The bake
  takes 25–30 ms on the CPU workers. A game prepares its models at load,
  and a prepared model is seen in one or two.
- **The collider of the slowest cut of a `save` trial comes in a third
  frame**, though the cut itself is seen in the second.
- **The frame of a cut is longer when nothing caps the frame**: its
  colliders are built in it.
- **One endurance trial of each length, uncapped.** The verdict of the
  script says it itself: one trial is one observation.
- **The standing depends on the warm-up**, for the reason the
  [second measurement](../teardown-2/README.md#what-this-does-not-cover)
  gives.
- **The rule of the quiet host was not met in the five series**, and the
  tables stand on their trials. The 24 trials of the three lanes that ran
  again, each after the host had calmed, are beside them and give the same
  standing. What a reserved host would give is not in the record.
- The goals are this project's reading of the Teardown class. No
  measurement of the game was made.
- Two repeats per workload in a series; the repeat on the quiet host is a
  second pair. A trial is one observation.

## Reproduce

From `rust/` on a quiet machine with `godot` 4.7 or later and gamescope
3.14 or later on `PATH`:

```sh
common=(--runner scripts/gamescope-display.sh --adapter-contains 8060S --watch-amdgpu \
    --display-driver x11 --audio-driver Dummy --mode smooth --warmup 2 \
    --resolutions 1920x1080 --repeats 2)
python3 scripts/benchmark-coast.py --output target/measure/goals4-60 --label goals4-60 "${common[@]}" \
    --scenarios edit,collapse,debris,save,voxelize --seconds 16 --frame-cap 60
python3 scripts/benchmark-coast.py --output target/measure/goals4-uncapped --label goals4-uncapped "${common[@]}" \
    --scenarios edit,collapse,debris,save,voxelize --seconds 16
python3 scripts/benchmark-coast.py --output target/measure/goals4-travel --label goals4-travel "${common[@]}" \
    --scenarios explore,stream --seconds 36
python3 scripts/benchmark-coast.py --output target/measure/goals4-endurance180 --label goals4-endurance180 "${common[@]}" \
    --scenarios endurance --endurance-seconds 180 --repeats 1
python3 scripts/endurance-growth.py target/measure/goals4-endurance180/*.json
python3 scripts/benchmark-coast.py --output target/measure/goals4-endurance600 --label goals4-endurance600 "${common[@]}" \
    --scenarios endurance --endurance-seconds 600 --repeats 1
python3 scripts/endurance-growth.py target/measure/goals4-endurance600/*.json
```

Run the 600-second trial only after the verdict of the 180-second one.

The rule of the quiet host: the three lanes that hold more than one trial
again, a call of the runner a trial, each launched only when the one-minute
load average is 1.5 or less. The sampler of the host runs beside them, a row
a second:

```sh
python3 scripts/coast_host_sample.py target/measure/quiet-host.csv &
sampler=$!
echo "utc,trial,loadavg_before_launch,waited_s" > target/measure/quiet-launches.csv
again() {  # again LANE REP SCENARIOS [arguments of the runner...]
    local lane=$1 rep=$2 scenarios=$3 waited
    shift 3
    for scenario in ${scenarios//,/ }; do
        waited=0
        until awk '{exit !($1 <= 1.5)}' /proc/loadavg; do sleep 5; waited=$((waited + 5)); done
        echo "$(date -u +%FT%T.%N+00:00),$lane-$rep-$scenario-smooth-1920x1080-1,$(cut -d' ' -f1 /proc/loadavg),$waited" \
            >> target/measure/quiet-launches.csv
        python3 scripts/benchmark-coast.py --output "target/measure/$lane" --label "$lane-$rep" "${common[@]}" \
            --scenarios "$scenario" --repeats 1 "$@"
    done
}
again capped r1 edit,collapse,debris,save,voxelize --seconds 16 --frame-cap 60
again capped r2 edit,collapse,debris,save,voxelize --seconds 16 --frame-cap 60
again uncapped r1 edit,collapse,debris,save,voxelize --seconds 16
again uncapped r2 edit,collapse,debris,save,voxelize --seconds 16
again travel r1 explore,stream --seconds 36
again travel r2 explore,stream --seconds 36
kill "$sampler"
```

The build of the third measurement on the same day, for the column of the
section on the day. Its library is built in a folder of its own, and the
runner is given that demo and that library:

```sh
mkdir -p target/baseline
git archive d624076f1 rust | tar -x -C target/baseline
(cd target/baseline/rust && CARGO_TARGET_DIR="$PWD/target" cargo build --locked --release -p voxel-gdext)
base=(--demo target/baseline/rust/demo --library target/baseline/rust/target/release/libvoxel_gdext.so)
python3 scripts/benchmark-coast.py --output target/measure/ab-old-voxelize --label ab-old-voxelize \
    "${base[@]}" "${common[@]}" --scenarios voxelize --seconds 16
python3 scripts/benchmark-coast.py --output target/measure/ab-new-voxelize --label ab-new-voxelize \
    "${common[@]}" --scenarios voxelize --seconds 16
python3 scripts/benchmark-coast.py --output target/measure/ab-old-60 --label ab-old-60 \
    "${base[@]}" "${common[@]}" --scenarios edit,collapse,debris,save,voxelize --seconds 16 --frame-cap 60
python3 scripts/benchmark-coast.py --output target/measure/ab-old-uncapped --label ab-old-uncapped \
    "${base[@]}" "${common[@]}" --scenarios edit,collapse,debris,save,voxelize --seconds 16
python3 scripts/benchmark-coast.py --output target/measure/ab-old-travel --label ab-old-travel \
    "${base[@]}" "${common[@]}" --scenarios explore,stream --seconds 36
```

The archives are flat: the JSON, the log, the host samples and the trace of
every trial, packed with `zipfile`, as `zip` is not on every machine. The
archive of the repeat carries the readings before its launches and the rows
of the host sampler too:

```sh
python3 - <<'EOF'
import zipfile
from pathlib import Path
lanes = {"capped": ["goals4-60"], "uncapped": ["goals4-uncapped", "goals4-travel"],
         "endurance": ["goals4-endurance180", "goals4-endurance600"],
         "baseline-today": ["ab-old-voxelize", "ab-new-voxelize", "ab-old-60", "ab-old-uncapped",
                            "ab-old-travel"], "quiet": ["capped", "uncapped", "travel"]}
for lane, sources in lanes.items():
    target = Path("docs/benchmarks/teardown-4") / lane / "measurements.zip"
    target.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(target, "w", zipfile.ZIP_DEFLATED) as archive:
        for source in sources:
            for path in sorted((Path("target/measure") / source).iterdir()):
                archive.write(path, path.name)
        if lane == "quiet":
            archive.write("target/measure/quiet-launches.csv", "launches.csv")
            archive.write("target/measure/quiet-host.csv", "host.csv")
EOF
```

Regenerate the charts, the verdicts and the tables without launching Godot.
The capped charts take the third measurement as their baseline. The tables
are those of this README; the first command of the tables also prints the
repeat against its host and against the first series and the day against the
build, and the last prints the build of the third measurement against the
fourth, both of the same day:

```sh
mkdir -p target/goals-third/capped target/goals-third/uncapped target/goals-fourth/capped \
    target/goals-fourth/uncapped target/goals-fourth/endurance target/baseline-today target/quiet
unzip docs/benchmarks/teardown-3/capped/measurements.zip -d target/goals-third/capped
unzip docs/benchmarks/teardown-3/uncapped/measurements.zip -d target/goals-third/uncapped
unzip docs/benchmarks/teardown-4/capped/measurements.zip -d target/goals-fourth/capped
unzip docs/benchmarks/teardown-4/uncapped/measurements.zip -d target/goals-fourth/uncapped
unzip docs/benchmarks/teardown-4/endurance/measurements.zip -d target/goals-fourth/endurance
unzip docs/benchmarks/teardown-4/baseline-today/measurements.zip -d target/baseline-today
unzip docs/benchmarks/teardown-4/quiet/measurements.zip -d target/quiet
python3 scripts/plot-coast.py --before target/goals-third/capped --after target/goals-fourth/capped \
    --output target/goals4-charts/capped
python3 scripts/plot-coast.py --after target/goals-fourth/uncapped --output target/goals4-charts/uncapped
python3 scripts/endurance-growth.py target/goals-fourth/endurance/goals4-endurance180-*.json
python3 scripts/endurance-growth.py target/goals-fourth/endurance/goals4-endurance600-*.json
python3 scripts/benchmark_tables.py --capped target/goals-fourth/capped --uncapped target/goals-fourth/uncapped \
    --before-capped target/goals-third/capped --before-uncapped target/goals-third/uncapped \
    --endurance target/goals-fourth/endurance/goals4-endurance600-*.json --again target/quiet \
    --other-build target/baseline-today/ab-old-60-*.json target/baseline-today/ab-old-uncapped-*.json \
    target/baseline-today/ab-old-travel-*.json
python3 scripts/benchmark_tables.py --capped target/baseline-today/ab-old-60-*.json \
    --uncapped target/baseline-today/ab-old-uncapped-*.json target/baseline-today/ab-old-travel-*.json \
    --before-capped target/goals-fourth/capped --before-uncapped target/goals-fourth/uncapped
```
