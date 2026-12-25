# Teardown-class goals: third measurement

The [protocol](../../COAST_BENCH.md#product-goals) fixes six goals for a
scene of the Teardown class. The [second measurement](../teardown-2/README.md)
left the first bake of a model outside two frames and did not measure the
sixth goal. This is the standing with the collider of a cut built in the
frame that shows it, and with the sixth goal measured on the GPU: 1920 ×
1080 in Smooth mode.

The build is `d624076f1`. A stroke shows its tiles in the frame of its
request and builds the colliders of what it shows in the time that frame
has left; the other publishers of the frame share the time the stroke
waited for its job. This is the first record of `6ce8bb596`, `090358c5f`
and `c66c9b448`, which the second measurement named as unmeasured.
Twenty-four trials ran as before, and `endurance` ran twice, for 180
seconds and then for 600. Every one passed the checks of its workload.

Forty-nine commits later the [fourth measurement](../teardown-4/README.md)
takes this standing again on the final build of the third part, and runs the
build of this one the same day: the rows that moved between the two records
moved with the day or were a tail's, and none of them is shown to come from
the build. The loops of the table below are
numbered as `endurance-growth.py` numbers them.

## Protocol

The protocol of the second measurement, unchanged. Ryzen AI Max+ 395,
Radeon 8060S, Mesa 26.3.2 RADV, Linux 7.3.9, CPU governor `powersave`,
Godot 4.8 stable `6b1d9928d`, Vulkan Mobile, Godot Physics. Each trial ran
in a new process on a private headless gamescope
([harness](../../../scripts/gamescope-display.sh)), with a private data
folder. VSync off. Uncapped: `edit`, `collapse`, `debris`, `save` and
`voxelize` for 16 seconds, `explore` and `stream` for one 36-second
circuit, two seconds of warm-up, two repeats. Capped: the five editing and
collapse workloads at `--frame-cap 60`, 16 seconds, two repeats.

`endurance` ran uncapped with one repeat, first for 180 seconds and then,
its verdict passed, for 600: six loops and twenty. The GPU ran the two,
780 seconds in all, without a reset; long trials on this host have ended
in one before. The runner found no competing Godot process in any trial,
and nothing else ran during a batch.

Demo SHA-256 `5f360a208ae36788d1382e145d35a43f3787b9f94440257414f569b9178dc20a`
and native library SHA-256 `2225925a83a27f2f91a326d9515873df9275eb2da4a168f064dc6a8a4d5598d0`
in every trial.

## Standing against the goals

| Goal | Standing | Evidence |
|---|---|---|
| No second drops | Met on seven workloads | The worst rolling second of the seven uncapped workloads is 421 FPS, in `voxelize`. The other six stay at 450 FPS or more; the second measurement had 404 at the lowest. |
| A cut is seen at once | Met for `edit` and `save` in one frame, and for a prepared model in two. The first bake of a model takes three | At a cap of 60 the update after a cut on the wall comes 16.6 ms after the request at the median and 16.7 ms at the 95th percentile, as in the second measurement. A prepared model of `voxelize`: 12.9 and 27.3 ms. Its first bake: 45.7 and 45.9 ms, within three frames (50 ms) and not within two (33.3 ms). |
| A collapse costs no long frame | Met | `collapse`: frame time p99 18.7 and 18.5 ms, maximum 26.4 and 26.7 ms. `debris`: p99 18.6 and 18.8 ms, maximum 20.8 and 22.5 ms. |
| Objects are ready at load | Met | `prepare_execution` of a 9,216-triangle model at the 95th percentile: 32.9 and 33.1 ms uncapped, 26.8 and 27.3 ms capped. The second measurement had 35.3 and 34.2 ms uncapped. |
| Damage persists | Met | Every save workload passed its checks: 117–119 cut, save and reload cycles in each uncapped trial, 62 in each capped one. |
| Nothing accumulates | Met by the rule in twenty loops, with one reservation | The script finds no rise beyond tolerance in loops 4–20 for blocks, meshes, video memory, objects, orphan nodes or physics bodies. Resident memory rose 22.0 MiB against a tolerance of 25.2 and never came down. See below. |

The comfort goals hold as well: exploration averaged 759 FPS and editing
677 FPS uncapped.

## The collider is in the frame that shows the cut

A cut on the wall has its collider by the update that shows it. Its tiles
are installed in 0.9 ms and its colliders take 2.1–2.2 ms more, in the
same frame, after a mesh of 3.8 ms. In `edit` the collider measure equals
the next-frame measure in both trials, 16.6 ms at the median and 16.7–16.8
ms at the 99th percentile, as in the second measurement: the colliders of
a wall cut fit before the next update whether they are built in the frame
of the publication or in the step after it.

In `save` the slowest cut of a trial is seen in a third frame and has its
collider by then: 32.7 and 32.1 ms at the 99th percentile for both
measures. The second measurement had 49.0 and 32.6 ms for the collider of
that cut. That workload cuts the wall right after a reload, when the
actors around it publish what the reload restored. A fortress reload takes
67.0 ms at the 95th percentile, where the second measurement had 66.8 and
the first 83.4.

The colliders of a model take 6.8 ms at the median and 10.1 ms at the 95th
percentile. They begin in the frame of the publication now, so a model has
its collider 43.6 ms after the request at the median over all models of
`voxelize` (51.9 before) and 62.5 ms at the 95th percentile (62.7 before).
The workload cuts again when no actor of the fortress is busy, and an
actor is free sooner: a capped trial cuts 355 models against 314.

## Frame time at a cap of 60

Medians of the two trials; the worst second is the lower one.

| Workload | p50 ms | p95 ms | p99 ms | p99.9 ms | Max ms (median) | 1% low | 0.1% low | Worst second |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Edit | 16.67 | 16.82 | 16.85 | 16.98 | 16.98 | 59.2 | 58.9 | 59 |
| Save | 16.66 | 16.82 | 16.87 | 17.09 | 17.09 | 59.1 | 58.5 | 59 |
| Voxelize | 16.67 | 17.45 | 18.38 | 19.44 | 19.44 | 53.3 | 51.5 | 59 |
| Collapse | 16.70 | 17.55 | 18.60 | 26.54 | 26.54 | 45.2 | 37.7 | 59 |
| Debris | 16.70 | 17.51 | 18.69 | 21.64 | 21.64 | 50.0 | 46.3 | 59 |

![Capped frame times](capped/latency.svg)

The longest frame of `edit` and `save` is 16.9–17.2 ms in the trials.
`collapse` keeps one frame of 26.4–26.7 ms and `debris` one of 20.8–22.5
ms. The frame time of `voxelize` rose from the second measurement, by
0.6 ms at the 95th percentile and 1.2 ms at the 99th, to a longest frame
of 19.4–19.5 ms from 18.7: the colliders of a model are in the frame that
shows it now, within the budget of a stroke. The 1% and 0.1% lows of a
capped trial carry the pacing of the cap; read the p99 and the latency
tables instead.

## Latency at a cap of 60

Trial 1 / trial 2. "Next frame" counts from the request to the first
update after the publication, when the cut is on screen. "Collider" counts
to the first update with the actor at rest.

| Workload | Measure | p50 ms | p95 ms | p99 ms |
|---|---|---:|---:|---:|
| `edit` | Next frame | 16.57 / 16.56 | 16.68 / 16.68 | 16.73 / 16.81 |
| `edit` | Collider | 16.57 / 16.56 | 16.68 / 16.68 | 16.73 / 16.81 |
| `save` | Next frame | 16.49 / 16.50 | 16.68 / 16.64 | 32.73 / 32.09 |
| `save` | Collider | 16.49 / 16.50 | 16.68 / 16.64 | 32.73 / 32.09 |
| `save` | Fortress reload | 66.67 / 66.67 | 66.85 / 67.19 | 67.95 / 67.85 |
| `save` | One save | 33.43 / 33.43 | 33.54 / 33.52 | 34.73 / 34.11 |
| `voxelize` | Next frame, all models | 41.20 / 28.15 | 45.86 / 45.87 | 45.92 / 45.97 |
| `voxelize` | Next frame, prepared model | 12.93 / 12.83 | 27.52 / 27.10 | 28.24 / 27.91 |
| `voxelize` | Next frame, first bake | 45.65 / 45.74 | 45.88 / 45.90 | 45.99 / 46.11 |
| `voxelize` | Collider, all models | 43.96 / 43.15 | 62.51 / 62.45 | 62.69 / 62.70 |
| `voxelize` | Bake on the CPU workers | 24.98 / 25.04 | 28.32 / 29.88 | 31.67 / 32.22 |
| `voxelize` | Template from the cache | 1.42 / 1.35 | 1.92 / 1.89 | 2.11 / 1.97 |
| `voxelize` | Installation of one model | 2.18 / 2.14 | 3.61 / 3.25 | 4.31 / 3.76 |
| `voxelize` | Colliders of one model | 6.76 / 6.74 | 10.25 / 9.87 | 11.05 / 10.51 |
| `collapse` | Ten cuts to idle | 818.32 / 818.30 | 834.33 / 819.54 | 834.33 / 819.54 |
| `debris` | To idle | 1368.06 / 1367.98 | 1368.17 / 1368.65 | 1368.17 / 1368.65 |

A trial of `save` makes 62 cuts, so its 99th percentile is its slowest
cut. `voxelize` alternates a bake and a template from the cache, so a
median over all its models falls in one or the other; read the two rows
apart. A collapse settles 50 ms sooner than in the second measurement
and 20 ms sooner than in the first.

## Before and after the collider in the frame of the publication

The second measurement is the baseline. Medians of two trials at a cap of
60.

| Measure | Before | After |
|---|---:|---:|
| Wall: cuts in 16 seconds | 133.5 | 133.5 |
| Models cut in 16 seconds | 314.5 | 355.5 |
| Wall: request to publication, p50 | 6.50 ms | 6.45 ms |
| Wall: request to publication, p95 | 7.12 ms | 7.10 ms |
| Wall: request to the next frame, p50 | 16.59 ms | 16.57 ms |
| Wall: request to the next frame, p95 | 16.69 ms | 16.68 ms |
| Wall: request to its collider, p50 | 16.59 ms | 16.57 ms |
| Wall: request to its collider, p95 | 16.70 ms | 16.68 ms |
| Wall: request to its collider, p99 | 16.80 ms | 16.77 ms |
| Model: request to its collider, p50 | 51.93 ms | 43.56 ms |
| Model: request to its collider, p95 | 62.67 ms | 62.48 ms |
| Prepared model: request to the next frame, p50 | 12.54 ms | 12.88 ms |
| Prepared model: request to the next frame, p95 | 26.91 ms | 27.31 ms |
| First bake: request to the next frame, p50 | 45.82 ms | 45.70 ms |
| First bake: request to the next frame, p95 | 46.00 ms | 45.89 ms |
| `save`: request to its collider, p99 | 40.81 ms | 32.41 ms |
| Collapse: ten cuts to idle, p50 | 868.28 ms | 818.31 ms |
| Debris: to idle, p50 | 1,376.25 ms | 1,368.02 ms |
| Wall: frame time p99 / maximum | 17.08 / 17.25 ms | 16.85 / 16.98 ms |
| Voxelize: frame time p99 / maximum | 17.17 / 18.71 ms | 18.38 / 19.44 ms |
| Collapse: frame time p99 / maximum | 18.41 / 25.50 ms | 18.60 / 26.54 ms |
| Debris: frame time p99 / maximum | 18.44 / 22.78 ms | 18.69 / 21.64 ms |

The cut on the wall is seen as soon as before and has its collider by the
same update. A model has its collider 8 ms sooner at the median. The frame
time of `edit` and `save` did not grow: the colliders of a wall cut fit in
what the frame has left. The [complete tables](capped/report.md) and
[per-trial values](capped/runs.csv) hold the rest.

## Uncapped

FPS of trial 1 / trial 2; the other columns are medians, except the worst
second, which is the lower one.

| Workload | FPS | Median FPS | Worst second | 1% low | p99 ms | Max ms (median) |
|---|---:|---:|---:|---:|---:|---:|
| Explore | 752.1 / 765.0 | 758.6 | 582 | 307.7 | 2.50 | 10.51 |
| Stream | 1032.3 / 1031.3 | 1031.8 | 705 | 181.3 | 3.33 | 14.05 |
| Edit | 686.2 / 667.6 | 676.9 | 582 | 131.2 | 6.95 | 10.07 |
| Collapse | 561.8 / 552.7 | 557.3 | 450 | 128.7 | 5.25 | 16.45 |
| Debris | 568.7 / 566.7 | 567.7 | 489 | 138.2 | 5.15 | 17.26 |
| Save | 711.0 / 691.8 | 701.4 | 595 | 120.1 | 7.74 | 10.94 |
| Voxelize | 462.6 / 459.4 | 461.0 | 421 | 98.0 | 9.19 | 14.82 |

![Uncapped frame rates](uncapped/throughput.svg)

![Uncapped frame times](uncapped/latency.svg)

Against the second measurement, medians of the trials:

| Workload | FPS | 1% low | p99 ms | Max ms (median) | Worst second |
|---|---:|---:|---:|---:|---:|
| Explore | 760.7 → 758.6 | 312.5 → 307.7 | 2.46 → 2.50 | 11.96 → 10.51 | 579 → 582 |
| Stream | 1032.7 → 1031.8 | 181.5 → 181.3 | 3.32 → 3.33 | 14.74 → 14.05 | 692 → 705 |
| Edit | 687.5 → 676.9 | 203.4 → 131.2 | 4.51 → 6.95 | 8.28 → 10.07 | 569 → 582 |
| Collapse | 552.6 → 557.3 | 136.0 → 128.7 | 5.13 → 5.25 | 14.49 → 16.45 | 404 → 450 |
| Debris | 570.0 → 567.7 | 147.1 → 138.2 | 4.78 → 5.15 | 13.94 → 17.26 | 505 → 489 |
| Save | 695.2 → 701.4 | 148.8 → 120.1 | 5.51 → 7.74 | 9.85 → 10.94 | 596 → 595 |
| Voxelize | 488.6 → 461.0 | 100.7 → 98.0 | 8.65 → 9.19 | 15.34 → 14.82 | 449 → 421 |

The median FPS of six workloads is within 1.5% of the second measurement.
`voxelize` lost 5.6% and cut 3.6% more models in the time, 377 against
361–367: the same work in fewer, longer frames. The tail of the editing
workloads moved the same way. The 1% low of `edit` fell from 203 to 131
FPS and of `save` from 149 to 120; their p99 frame time rose from 4.5 and
5.5 ms to 7.0 and 7.7. A frame with a cut in it carries the colliders of
the cut now, 2.1–2.9 ms for a wall cut, where before the frames after it
did, and an uncapped trial puts no limit on a frame. The longest frame is
17.3 ms in the median of the trials and 18.3 ms in the worst trial, where
the second measurement had 14.5 and 16.0. Every rolling second of every
workload stayed above 421 FPS.

## Nothing accumulates

[`endurance-growth.py`](../../../scripts/endurance-growth.py) compares
every loop after the third with the third. Both trials passed:
[circuits 4–6](endurance/verdict-180.txt) and
[circuits 4–20](endurance/verdict-600.txt). The long trial made 1,189 cuts
and as many repairs and flew 40.4 km at 864 FPS on average.

| Loop | t s | Blocks | Meshed | RSS MiB | Video MiB | Objects | Orphan nodes | Bodies |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 3, the reference | 60.09 | 1,988 | 423 | 916.0 | 93.4 | 5,687 | 0 | 1 |
| 9 | 240.37 | 1,988 | 423 | 925.2 | 93.5 | 5,697 | 0 | 1 |
| 14 | 390.12 | 1,988 | 423 | 931.0 | 93.4 | 5,685 | 0 | 1 |
| 20 | 570.44 | 1,988 | 423 | 938.0 | 93.4 | 5,690 | 0 | 1 |

Resident memory is the reservation. It rose 22.0 MiB from the third loop
to the twentieth, against a tolerance of 25.2, and it did not come down
in one half-second sample of the trial. It rose in the six seconds of
cuts of a loop and in the flight alike. The measurement keeps 12 bytes a
frame in its timing arrays, about 5 MiB of the 22.0 for the 466,700 frames
after the third loop, and a sample each half-second on top of that. The
rest, 16.7 MiB at most, is attributed to nothing by this record. It is
not in what the goal counts: blocks, meshes, video memory, objects,
orphan nodes and bodies are flat from the fourth loop on. The rise is
1.3 MiB a loop over the seventeen and 1.2 over the last five, with no
sign of a plateau. At that rate a trial crosses the tolerance in its
twenty-fourth loop, 690 seconds in: three loops past the last one
measured. The one-hour trial of the protocol was not run.

## What this does not cover

- **Resident memory rises in a long trial and never comes down**, as the
  section above says. At the time of this record what grew was not known.
  It was attributed afterwards, on 2026-12-17: 0.80 MiB a loop is the
  storage of the measurement itself and 0.40–0.54 MiB the arenas of glibc
  holding freed memory; nothing live grows. The trials are in the
  [guide](../../COAST_BENCH.md#where-the-rise-of-the-third-measurement-is).
- **The first bake of a model is not seen within two frames.** The bake
  takes 25–30 ms on the CPU workers. A game prepares its models at load,
  and a prepared model is seen in one or two.
- **The slowest cut of a `save` trial is seen in a third frame**, with its
  collider, right after a reload.
- **The frame of a cut is longer when nothing caps the frame**: its
  colliders are built in it. The tail of the uncapped editing workloads is
  the price of a collider in the frame that shows the cut under a cap.
- **One endurance trial of each length, uncapped.** The verdict of the
  script says it itself: one trial is one observation.
- **The standing depends on the warm-up**, for the reason the
  [second measurement](../teardown-2/README.md#what-this-does-not-cover)
  gives.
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
python3 scripts/benchmark-coast.py --output target/measure/goals3-60 --label goals3-60 "${common[@]}" \
    --scenarios edit,collapse,debris,save,voxelize --seconds 16 --frame-cap 60
python3 scripts/benchmark-coast.py --output target/measure/goals3 --label goals3-uncapped "${common[@]}" \
    --scenarios edit,collapse,debris,save,voxelize --seconds 16
python3 scripts/benchmark-coast.py --output target/measure/goals3-travel --label goals3-travel "${common[@]}" \
    --scenarios explore,stream --seconds 36
python3 scripts/benchmark-coast.py --output target/measure/goals3-endurance180 --label goals3-endurance180 "${common[@]}" \
    --scenarios endurance --endurance-seconds 180 --repeats 1
python3 scripts/endurance-growth.py target/measure/goals3-endurance180/*.json
python3 scripts/benchmark-coast.py --output target/measure/goals3-endurance600 --label goals3-endurance600 "${common[@]}" \
    --scenarios endurance --endurance-seconds 600 --repeats 1
python3 scripts/endurance-growth.py target/measure/goals3-endurance600/*.json
```

Run the 600-second trial only after the verdict of the 180-second one.

Regenerate the charts and the verdicts without launching Godot. The
capped charts take the `after` set of the second measurement as their
baseline:

```sh
mkdir -p target/goals-second/capped target/goals-third/capped target/goals-third/uncapped \
    target/goals-third/endurance
unzip docs/benchmarks/teardown-2/capped/measurements.zip -d target/goals-second/capped
unzip docs/benchmarks/teardown-3/capped/measurements.zip -d target/goals-third/capped
unzip docs/benchmarks/teardown-3/uncapped/measurements.zip -d target/goals-third/uncapped
unzip docs/benchmarks/teardown-3/endurance/measurements.zip -d target/goals-third/endurance
python3 scripts/plot-coast.py --before target/goals-second/capped --after target/goals-third/capped \
    --output target/goals3-charts/capped
python3 scripts/plot-coast.py --after target/goals-third/uncapped --output target/goals3-charts/uncapped
python3 scripts/endurance-growth.py target/goals-third/endurance/goals3-endurance600-*.json
```
