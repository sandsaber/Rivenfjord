# Android: Samsung Galaxy A16 5G

The first record on a phone. It has the kernels of the noise engine on
each of the two kinds of core of the device, the parity of the lanes on the
device, and three workloads of the demo at two profiles. The
[guide](../../COAST_BENCH.md#android) has the runner. The goals of the guide
are numbers for its reference desktop; this record says what the build does
on a weak machine and reads none of them as met or missed.

## Device and build

| | |
|---|---|
| Device | Samsung Galaxy A16 5G, `SM-A166B`, Android 17 (SDK 37), 3.5 GB of memory |
| SoC | Exynos 1330: 2 Cortex-A78 at 2.40 GHz (`cpu6` and `cpu7`) and 6 Cortex-A55 at 2.00 GHz (`cpu0` to `cpu5`) |
| GPU | ARM Mali-G68 through Vulkan 1.3, the mobile renderer |
| Display | 1080 × 2340 at 90 Hz, in landscape; the device keeps the VSync of its display on |
| Core | the arm64 library of `2afef62dd`, by `scripts/android-build.sh --strip` with NDK r30 for API 24; sha256 `c87677e9…` |
| Demo | the source of the Android export change, sha256 `e46a046c…`; the release template of Godot 4.8.stable (`6b1d9928d`), signed with a debug keystore |
| State | USB power, the battery at 80 %, the screen at its own brightness, the home screen in front; the SoC at 39 to 42 °C before a trial and 43 to 47 °C after it |

The app's process had 4 threads of the pool, half of the eight the device
gives it. Android reports no memory to the game (`OS.get_memory_info()`
gives −1, and `/proc/meminfo` cannot be opened from the app), so its
threads and its adapter decide the profile it picks for itself: `medium`.

## The kernels on each core

`noise_lanes_bench` from a snapshot of `2bdd3b952`, whose kernels are those
of `2afef62dd`: the crate's scalar call against the four lanes, in
nanoseconds a sample, on an iteration of 4096 samples. Each series ran
pinned to one core of its kind, with the screen off and the device idle:
`taskset 40` for `cpu6` and `taskset 01` for `cpu0`, under
`--bench --warm-up-time 1 --measurement-time 3`.

| Set | A78: crate | A78: lanes | crate over lanes | A55: crate | A55: lanes | crate over lanes |
|---|---:|---:|---:|---:|---:|---:|
| `2d_block` | 25.6 | 9.6 | 2.65 | 107.8 | 22.1 | 4.87 |
| `2d_fjord` | 25.6 | 9.6 | 2.66 | 108.4 | 22.1 | 4.90 |
| `2d_random_signs` | 30.8 | 9.7 | 3.19 | 109.8 | 22.1 | 4.96 |
| `3d_block` | 38.5 | 20.7 | 1.86 | 140.0 | 54.4 | 2.57 |
| `3d_block_at_origin` | 34.8 | 20.7 | 1.68 | 131.6 | 54.3 | 2.42 |
| `3d_random_signs` | 48.9 | 20.7 | 2.36 | 163.7 | 54.3 | 3.01 |
| `2d_fbm_block` | 76.8 | 28.8 | 2.66 | 328.1 | 83.7 | 3.92 |
| `3d_fbm_block` | 119.1 | 61.9 | 1.92 | 448.3 | 176.4 | 2.54 |
| `3d_fbm_5_block` | 205.8 | 101.2 | 2.03 | 745.3 | 283.6 | 2.63 |
| `3d_ridged_block` | 116.8 | 62.0 | 1.89 | 444.2 | 176.5 | 2.52 |
| `3d_pingpong_block` | 125.1 | 67.1 | 1.86 | 478.3 | 191.3 | 2.50 |
| `3d_block_improve_xy` | 42.6 | 21.6 | 1.97 | 185.1 | 75.9 | 2.44 |
| `3d_block_improve_xz` | 43.2 | 22.0 | 1.97 | 178.6 | 60.5 | 2.95 |

The lanes are 1.68 to 3.19 times as fast as the crate on the A78 and 2.42
to 4.96 times on the A55. The ask of the guide, 1.5 on `2d_block` and on
`3d_block`, holds on both cores, and it holds with more room on the little
one, where the scalar code loses more than the lanes do: on `2d_block` the
A55 takes 4.2 times the A78 for the crate and 2.3 times for the lanes, on
`3d_block` 3.6 and 2.6. A scheduler that gives the threads of a pool the
little cores has them run at these rates.

Two runs of the same binary are in the archive beside these. The first,
not pinned, had two of its measurements on the little core:
`3d_fbm_5_block` with the lanes and `3d_ridged_block` with the crate came
out 2.8 and 3.8 times slower than here, which is what the little core runs
them at. The second, on `cpu6` with the screen on and the launcher in
front, was 5 to 39 per cent slower on every set. A kernel benchmark of a
device is to say what state the device was in.

## Parity on the device

`noise_lanes_parity`, built from `2afef62dd`: 9 passed, 0 failed, in 18.9 s,
with `--test-threads 4` and the C++ golden file beside the binary. The same
test passed on the device from `2bdd3b952` and from `0745d35be`, and again
from the binary the [helper](../../INTEGRATION.md#android) builds, in
18.6 s. The NEON path gives the bits of the C++ on a real device.

## Workloads

`explore`, `collapse` and `edit` at `low` and at `medium`, two trials each
of 30 seconds after a warm-up of 2, through the runner, in one batch of
twelve. Every trial passed the checks of the workload. The frame times are
multiples of the display's interval, 11.1 ms: the device kept its VSync on,
and the report says so (`vsync_mode` 1, `vsync_settled` 1,
`vsync_requested` 0). `gpu_ms` is the time of the GPU in a frame and is not
bound to the interval.

| Profile | Workload | FPS | Worst second | 1% low | Frame p50/p95/p99/max ms | GPU p50/p99 ms | Render CPU p50/p99 ms | Startup ms |
|---|---|---:|---:|---:|---|---|---|---:|
| `low` | `explore` | 22.5 | 21.0 | 16.9 | 44.5 / 46.5 / 54.8 / 76.0 | 34.4 / 44.6 | 3.3 / 5.7 | 15 002 |
| `medium` | `explore` | 21.0 | 16.0 | 13.8 | 45.5 / 56.4 / 59.9 / 136.6 | 43.1 / 55.9 | 3.2 / 5.2 | 14 804 |
| `low` | `collapse` | 21.9 | 6.5 | 5.8 | 40.1 / 84.9 / 151.2 / 217.4 | 32.3 / 51.0 | 3.5 / 9.8 | 13 874 |
| `medium` | `collapse` | 18.8 | 12.5 | 6.5 | 50.3 / 77.3 / 115.5 / 214.4 | 48.3 / 64.6 | 3.5 / 10.1 | 14 529 |
| `low` | `edit` | 23.7 | 21.5 | 17.6 | 44.2 / 45.5 / 48.5 / 79.3 | 34.2 / 46.2 | 3.2 / 5.6 | 14 890 |
| `medium` | `edit` | 22.1 | 19.5 | 13.6 | 43.9 / 58.1 / 66.2 / 111.8 | 39.9 / 50.4 | 3.1 / 6.1 | 14 465 |

The medians of two trials. The trials one by one:

| Profile | Workload | Trial | FPS | Worst second | Frame p50/p95/p99/max ms | GPU p50/p95/p99 ms |
|---|---|---:|---:|---:|---|---|
| `low` | `explore` | 1 | 22.5 | 21.0 | 44.5 / 46.3 / 55.0 / 91.7 | 34.2 / 38.1 / 44.3 |
| `low` | `explore` | 2 | 22.5 | 21.0 | 44.5 / 46.7 / 54.6 / 60.3 | 34.7 / 39.2 / 44.9 |
| `medium` | `explore` | 1 | 21.3 | 17.0 | 45.1 / 55.6 / 57.7 / 125.5 | 42.9 / 49.8 / 54.4 |
| `medium` | `explore` | 2 | 20.8 | 15.0 | 45.9 / 57.1 / 62.1 / 147.7 | 43.4 / 53.9 / 57.5 |
| `low` | `collapse` | 1 | 20.4 | 7.0 | 42.5 / 98.3 / 146.3 / 191.2 | 32.5 / 42.6 / 56.5 |
| `low` | `collapse` | 2 | 23.4 | 6.0 | 37.6 / 71.5 / 156.2 / 243.5 | 32.1 / 38.0 / 45.6 |
| `medium` | `collapse` | 1 | 19.5 | 14.0 | 48.1 / 73.3 / 93.7 / 205.6 | 46.0 / 51.3 / 63.8 |
| `medium` | `collapse` | 2 | 18.0 | 11.0 | 52.4 / 81.4 / 137.3 / 223.2 | 50.7 / 53.0 / 65.3 |
| `low` | `edit` | 1 | 24.9 | 21.0 | 43.9 / 45.4 / 46.6 / 84.2 | 34.1 / 40.4 / 46.7 |
| `low` | `edit` | 2 | 22.6 | 22.0 | 44.4 / 45.6 / 50.4 / 74.5 | 34.4 / 40.5 / 45.7 |
| `medium` | `edit` | 1 | 22.2 | 19.0 | 43.6 / 57.8 / 65.9 / 124.2 | 39.9 / 44.8 / 51.3 |
| `medium` | `edit` | 2 | 22.1 | 20.0 | 44.1 / 58.5 / 66.6 / 99.5 | 40.0 / 45.1 / 49.5 |

### Startup

The demo plays when the terrain around the start has meshes, the flora
near the viewer is ready and the pool is empty, for five updates in a row,
and the fortress is not busy; after 15 seconds and sixty updates it plays
whatever is there. Every trial of this record played 13.8 to 15.1 seconds
after its start, with 1104 data blocks and 152 mesh blocks: ten by the
first rule, two at the timeout. The 152 mesh blocks are the whole set of
the arrival, which the reference desktop publishes as 152 at `low`
([COAST_BENCH.md](../../COAST_BENCH.md#android)), so the terrain is not
what the start waits for; which of the other terms holds it is part of the
breakdown below. The activity itself took 0.4 to 0.8 seconds to come up.
The time to calm was not measured: the
[stream probe](../../../demo/tools/stream_probe.gd) did not run on the
device (below).

### Edit

| Profile | Cuts in 30 s | Cuts a second | Next frame p50/p95/p99 ms | To collider p50/p95 ms | Mesh job p50 ms | Apply p50 ms | Collider p50 ms |
|---|---:|---:|---|---|---:|---:|---:|
| `low` | 36 | 1.2 | 221 / 267 / 364 | 460 / 577 | 17.3 | 8.3 | 10.9 |
| `medium` | 38 | 1.3 | 223 / 298 / 400 | 387 / 553 | 15.6 | 7.8 | 8.8 |

The medians of two trials. A cut is on screen 221 ms after its request at
the half, which is five frames of 44 ms; the jobs of the cut take 36 ms
together, 17 in the pool for the mesh, 8 to apply it and 11 for its
collider. The rest of the latency is the wait for the updates that carry
each step from one to the next, one a frame. On the reference desktop, at
800 frames a second, a frame is a millisecond and the same steps are not
seen. The workload asks for a cut at up to 20 a second and waits for the
one before: here it made one or two a second.

### Collapse

Two waves of ten structural cuts each. The first second of impact is its
own phase; `falling` is the settling; `reset` and `drain` come between and
after the waves.

| Profile | Trial | Peak bodies, moving | Impact: FPS, worst frame ms | Falling: FPS, p95/p99/max ms | Reset: FPS | Drain: FPS |
|---|---:|---|---|---|---:|---:|
| `low` | 1 | 64, 60 | 26 / 23, 95 / 161 | 18 / 24, 125 / 172 / 191 and 52 / 59 / 72 | 27 | 22 |
| `low` | 2 | 64, 59 | 28 / 26, 74 / 151 | 23 / 23, 80 / 165 / 244 and 52 / 91 / 173 | 31 | 23 |
| `medium` | 1 | 64, 62 | 17 / 18, 206 / 175 | 19 / 20, 76 / 112 / 200 and 71 / 75 / 75 | 23 | 20 |
| `medium` | 2 | 64, 62 | 16 / 18, 179 / 142 | 18 / 19, 82 / 117 / 177 and 59 / 74 / 75 | 20 | 17 |

The worst frame of the workload is 142 to 244 ms. At `low` the worst
second of the trial is lower than at `medium`, 6 to 7 frames against 11 to
14, in the settling of the first wave; this record does not say why.

### Memory

| Profile | Workload | PSS MiB | Native heap MiB | Graphics MiB | Video MiB | Draw calls | Visible primitives |
|---|---|---:|---:|---:|---:|---:|---:|
| `low` | `explore` | 609 | 355 | 179 | 82 | 744 | 177 k |
| `medium` | `explore` | 644 | 354 | 210 | 96 | 805 | 220 k |
| `low` | `edit` | 631 | 352 | 184 | 82 | 660 | 193 k |
| `medium` | `edit` | 794 | 342 | 349 | 96 | 728 | 234 k |
| `low` | `collapse` | 790 | 388 | 292 | 94 | 1040 | 284 k |
| `medium` | `collapse` | 855 | 348 | 369 | 106 | 1083 | 311 k |

One reading of `dumpsys meminfo` from the middle of each trial, the medians
of two; the draw calls and the primitives are the medians of the frames of
the trial. A quarter of the memory of the device is the app's at `medium`
under a collapse.

## Reading

At `medium` the device is bound by its GPU: the GPU takes 43 to 48 ms of a
frame of 44 to 50, and the render of the main thread 3 ms. `low` renders
at the scale of 0.75 and takes the GPU to 32 to 34 ms; the frame stays at
44, four intervals of the display, and the tail of `explore` and `edit`
gets shorter, from a p99 of 56 to 60 down to 48 to 55. The frame at `low`
is the work of the main thread between the frames, which this record does
not break down.

The demo runs on this device at 19 to 24 frames a second and does not
fail: every workload passed its checks, the SoC stayed below 47 °C through
twelve trials with 45 seconds between them, and nothing was logged as an
error. It has no touch controls: on a phone it shows its world and the
routes of its menu.

## What this record does not have

One device, one unit, two trials of each workload: observations, not a
verdict. There is no uncapped series, since the display keeps its VSync on;
`frame_ms` says what the display makes of the frame and `gpu_ms` is the
measure of the render load. The stream probe did not run on the device: an
exported game takes no `--script`, and a main loop set in the project
settings did not start. The breakdown of the fifteen seconds of the startup
and of the frame at `low` is work to do. `stream`, `voxelize`, `debris`,
`save` and `endurance` were not run.

## Reproduce

The kernels and the parity, from `rust/`, with the device attached and
authorized. The [Android helper](../../INTEGRATION.md#android) builds a
benchmark and a test as binaries for the device; the binaries of this
record came from a snapshot of the commit, linked as the helper links.
Put the device somewhere idle with its screen off before each series of
the kernels, and look at its temperatures before and after.

```sh
ANDROID_API=24 ./scripts/android-build.sh --bench noise_lanes_bench --strip
adb shell mkdir -p /data/local/tmp/bench
adb push target/aarch64-linux-android/release/noise_lanes_bench-aarch64 /data/local/tmp/bench/
adb shell 'cd /data/local/tmp/bench && taskset 40 ./noise_lanes_bench-aarch64 --bench --warm-up-time 1 --measurement-time 3'
adb shell 'cd /data/local/tmp/bench && taskset 01 ./noise_lanes_bench-aarch64 --bench --warm-up-time 1 --measurement-time 3'
ANDROID_API=24 ./scripts/android-build.sh --test noise_lanes_parity --strip
adb push target/aarch64-linux-android/release/noise_lanes_parity-aarch64 \
    voxel-core/tests/golden/fastnoise_lite_cpp.txt /data/local/tmp/
adb shell 'RV_GOLDEN_FILE=/data/local/tmp/fastnoise_lite_cpp.txt /data/local/tmp/noise_lanes_parity-aarch64 --test-threads 4'
```

The workloads, with the device awake, unlocked and on its home screen, and
Godot's export templates installed:

```sh
python3 scripts/benchmark-android.py --check-host --keystore ~/.local/share/godot/keystores/debug.keystore
python3 scripts/benchmark-android.py --output target/measure/android --label a16-low --profile low \
    --scenarios explore,collapse,edit --repeats 2 --seconds 30 --keystore ~/.local/share/godot/keystores/debug.keystore
python3 scripts/benchmark-android.py --output target/measure/android --label a16-medium --profile medium \
    --scenarios explore,collapse,edit --repeats 2 --seconds 30 --keystore ~/.local/share/godot/keystores/debug.keystore
```

`measurements.zip` holds the twelve results with their logs, the log of
each export, the four runs of the kernel benchmark and the parity, flat.

```sh
mkdir -p target/measure/android-1
unzip -d target/measure/android-1 rust/docs/benchmarks/android-1/measurements.zip
```
