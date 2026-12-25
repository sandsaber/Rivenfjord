# Shattered Coast on Godot 4.8

These short tests use the Linux release from
[`17f1c06e5`](https://github.com/sandsaber/Rivenfjord/commit/17f1c06e5).
They exercise the Smooth mesher, Godot Physics, sparse edit pages and
parallel tile rebuilds. Keep these records separate from the
[Godot 4.7.2 measurements](../README.md#packaged-results). The builds,
runtime versions and some durations differ.

**Two results have competing-process checks.** Exploration and wall
editing completed once each in the reserved window. A GPU reset stopped
the first collapse trial. The [shared desktop series](#shared-desktop)
completed all six trials. Its collapse rate belongs only to that series.

## Protocol

- Ryzen AI Max+ 395, Radeon 8060S, Mesa 26.3.2 RADV, Linux 7.3.8, CPU
  governor `powersave`, Godot 4.8 stable `6b1d9928d`, Vulkan Mobile.
- The private Weston compositor and Xwayland both used the host GPU.
  The viewport was 1920 × 1080 with VSync disabled and no FPS cap.
  Audio used the Dummy driver. The rendering rate measures frames
  produced by Godot. It cannot measure physical display refresh.
- Each sequence runs explore, edit and collapse twice in that order.
  Every trial starts a new process with a private save directory and
  two seconds of warm-up after loading. The 36-second measurement covers
  one full exploration circuit. Driver and OS caches can persist between
  trials.
- For repeated trials the table gives both individual mean frame rates,
  their median, the medians of the frame-time percentiles and lows, and the
  worst rolling second and frame. The raw files include sampled CPU and GPU load, mesh
  and block counts, resident memory and per-phase measurements.
- Archive SHA-256
  `b3ee728d19183c91acdbe1a023768dc730b7f402e80ffe28a463c0a6441b7cef`.
  Native library SHA-256
  `aa6fd59591b0e83d3353b5786b82828553c16a3483861de195b6d84fa0258dd6`.

## Reserved window

The other Godot workload had exited. The process check passed before
launch at 21:28:03 UTC on 13 December 2026. Monitoring stayed enabled
throughout the batch, including checks for a renamed executable and
kernel faults. Neither completed trial exceeded 16.67 ms for any frame.

| Workload | Mean FPS | 1% low | 0.1% low | Worst second | p99 ms | Max ms |
|---|---:|---:|---:|---:|---:|---:|
| Explore | 748.0 | 288.6 | 167.0 | 567 | 2.67 | 9.17 |
| Cut and repair | 676.5 | 223.5 | 166.7 | 625 | 4.05 | 9.23 |
| Collapse | — | — | — | — | — | — |

![Single completed trials with competing-process checks](isolated/throughput.svg)

The two completed trials produced 51,281 frames and 51,281 GPU timings.
The wall completed 355 cuts and 355 repairs. The median time from an
accepted edit to the next frame after publication was 20.33 ms. The
95th percentile was 22.56 ms. The viewport CPU and GPU timing samples
do not measure monitor scan-out.

The third Godot process loaded the fortress and started the collapse
workload. At 21:29:41 UTC the kernel reported a timeout on `gfx_0.1.0`
and named `kwin_wayland`. The monitor stopped the batch before Godot
could write a collapse report. The driver reported a successful GPU
reset at 21:29:47. The second pass never started. This was the fourth
reset during a Rivenfjord hardware trial and the fifth on the host.
The log does not establish a cause. No concurrent Godot process was
detected, so the earlier competing workload cannot by itself explain
all the interruptions.

The [incident record](isolated/interrupted.json) contains the launch and
kernel timeline. The [19 host samples](isolated/host-samples.csv) cover
7.5–97.5 seconds after the batch started. See the [complete tables](isolated/report.md),
[per-trial values](isolated/runs.csv) and [two JSON reports](isolated/measurements.zip).
There are too few observations to infer a speedup or estimate repeat
variability for the reserved window.

## Shared desktop

**Another Godot process was active.** The preflight detected it before
the run. This series used `--allow-shared-godot` with kernel monitoring
enabled. The host CPU and memory were shared. All six trials completed
between 20:58:27 and 21:02:33 UTC on 13 December 2026. Godot supplied
132,058 rendered frame intervals and as many GPU timings over 216.006
measured seconds. The kernel logged no AMDGPU reset during this run.

| Workload | Trial 1 FPS | Trial 2 FPS | Mean FPS | 1% low | 0.1% low | Worst second | p99 ms | Max ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Explore | 727.3 | 742.8 | 735.1 | 258.9 | 138.5 | 538 | 2.92 | 13.36 |
| Cut and repair | 610.6 | 655.1 | 632.9 | 179.6 | 106.7 | 413 | 4.36 | 218.56 |
| Collapse | 452.3 | 480.0 | 466.1 | 112.4 | 76.6 | 310 | 7.00 | 17.47 |

![Measured frame rates and lows on the shared desktop](shared/throughput.svg)

Across both edit trials, the wall completed 708 cuts and 707 restorations.
The median interval from a brush request to the next frame after
publication was 20.53 ms in the first trial and 19.60 ms in the second.

One edit frame took **218.56 ms**. The first run's rendering CPU timer
peaked at 216.14 ms, GPU time at 4.03 ms and collider work at 8.40 ms.
The second run's longest frame was 12.00 ms. These are separate maxima.
The data does not establish a cause for the stall.

Each collapse trial issued 120 support cuts over 12 waves. Up to 64
bodies moved at once. The slowest first second of a wave averaged
318.8 FPS. Two frames exceeded 16.67 ms across the two collapse trials.

See the [full tables and charts](shared/report.md), [per-trial values](shared/runs.csv)
and [six JSON reports](shared/measurements.zip). The shared results
cannot establish isolated throughput or sustained GPU stability.

## Reproduce the workload

Follow the [host and driver checks](../../COAST_BENCH.md#check-for-other-godot-workloads)
before using a dedicated test host. Use an equivalent display setup
and a trusted demo ZIP. The default process checks should stay enabled
for a clean measurement.

```sh
# From rust/ on a reserved desktop
python3 scripts/benchmark-coast.py --demo target/packages/Rivenfjord-linux-x86_64.zip \
    --adapter-contains 8060S --watch-amdgpu --display-driver x11 --audio-driver Dummy \
    --scenarios explore,edit,collapse --mode smooth --seconds 36 --warmup 2 \
    --resolutions 1920x1080 --repeats 2 --output target/measure/coast-48
```

Regenerate both sets of charts without launching Godot.

```sh
unzip docs/benchmarks/godot-4.8/shared/measurements.zip -d target/radeon-48
unzip docs/benchmarks/godot-4.8/isolated/measurements.zip -d target/radeon-48
python3 scripts/plot-coast.py --after target/radeon-48/shared --output target/radeon-48/shared-charts
python3 scripts/plot-coast.py --require-process-check --after target/radeon-48/isolated \
    --output target/radeon-48/checked-charts
```
