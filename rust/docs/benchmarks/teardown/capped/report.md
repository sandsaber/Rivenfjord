# Shattered Coast benchmark

AMD Radeon 8060S Graphics (RADV STRIX_HALO) · Godot 4.8-stable (arch_linux)

The runner checked for competing Godot processes. Other GPU clients and short overlaps can go undetected.

Rows show the median of repeat measurements. The worst second and worst impact show the lowest value across all trials. Maxima and peaks are the largest observed. Slow frames count intervals above 16.67 ms across all repeats. Missing counters appear as a dash. Frame times include stalls. Low FPS values use the mean duration of the slowest frames.

![FPS by route](throughput.svg)

![Frame timings](latency.svg)

## Repeat range

| Route | Build | Runs | FPS | Min–max | Change |
|---|---|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 2 | 60.0 | 59.9–60.0 | — |
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 2 | 60.0 | 60.0–60.0 | +0.0% |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 2 | 59.9 | 59.9–60.0 | — |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 2 | 60.0 | 60.0–60.0 | +0.0% |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 2 | 60.0 | 60.0–60.0 | — |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 2 | 60.0 | 60.0–60.0 | -0.0% |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 2 | 60.0 | 60.0–60.0 | — |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 2 | 60.0 | 60.0–60.0 | — |

## Frame rate

| Route | Build | 1% low | 0.1% low | Worst second | Worst impact FPS |
|---|---|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 47.4 | 22.5 | 59.0 | 59.2 |
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 45.6 | 23.3 | 59.0 | 59.3 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 47.4 | 21.5 | 59.0 | 59.1 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 46.9 | 22.4 | 59.0 | 59.2 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 51.4 | 23.8 | 59.0 | — |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 50.3 | 23.2 | 59.0 | — |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 50.5 | 23.2 | 59.0 | — |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 58.4 | 55.8 | 59.0 | — |

## Frame time in milliseconds

| Route | Build | p50 | p95 | p99 | p99.9 | Max | GPU p50 | GPU p99 | Render CPU p50 |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 16.70 | 17.41 | 18.06 | 44.50 | 45.31 | 1.54 | 1.95 | 0.64 |
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 16.69 | 17.76 | 18.78 | 42.91 | 42.93 | 1.54 | 1.94 | 0.64 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 16.70 | 17.38 | 17.92 | 46.59 | 47.61 | 1.55 | 1.94 | 0.61 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 16.71 | 17.42 | 18.06 | 44.70 | 45.46 | 1.54 | 1.93 | 0.62 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 16.67 | 16.79 | 16.85 | 42.08 | 42.67 | 1.45 | 1.86 | 0.39 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 16.66 | 16.98 | 17.17 | 43.15 | 43.63 | 1.44 | 1.88 | 0.44 |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 16.66 | 16.83 | 16.98 | 43.07 | 44.22 | 1.41 | 1.85 | 0.39 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 16.66 | 16.85 | 16.92 | 17.91 | 18.01 | 1.49 | 1.86 | 0.33 |

## Streaming and stalls

| Route | Build | Blocks/s | Meshes/s | Peak district queue | Slow frames |
|---|---|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 0.0 | 0.0 | 22.0 | 1,042.0 |
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 0.0 | 0.0 | 22.0 | 994.0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 0.0 | 0.0 | 15.0 | 1,047.0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 0.0 | 0.0 | 11.0 | 1,030.0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 0.0 | 0.0 | 1.0 | 953.0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 0.0 | 0.0 | 1.0 | 919.0 |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 0.0 | 0.0 | 1.0 | 936.0 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 0.0 | 0.0 | 0.0 | 934.0 |

## Destruction workers and pending geometry

| Route | Build | Jobs/s | Mean wait µs | Mean work µs | Peak waiting | Peak running | Peak input MiB | Peak pending MiB | Taken MiB/s | Discarded MiB |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 41.0 | 175.5 | 1,334.3 | 6.0 | 4.0 | 1.4 | 17.1 | 17.6 | 0.0 |
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 40.7 | 290.5 | 1,327.4 | 6.0 | 4.0 | 2.1 | 26.0 | 17.2 | 0.0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 26.9 | 19.0 | 1,412.1 | 2.0 | 4.0 | 0.7 | 7.2 | 12.6 | 0.0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 26.8 | 9.8 | 1,336.7 | 2.0 | 4.0 | 0.8 | 5.5 | 12.3 | 0.0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 10.0 | 19.2 | 3,819.5 | 1.0 | 1.0 | 0.1 | 1.3 | 8.7 | 0.0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 16.6 | 38.1 | 3,841.2 | 1.0 | 1.0 | 0.1 | 1.3 | 14.5 | 0.0 |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 14.2 | 20.3 | 1,660.3 | 1.0 | 1.0 | 0.1 | 1.3 | 8.9 | 0.0 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 24.8 | 18.1 | 8,181.1 | 1.0 | 1.0 | 1.2 | 4.9 | 56.0 | 0.0 |

Worker peaks include startup. Rates and mean job timings use the measured window. Geometry volume covers vertex and UV2 payload before Godot conversion.

## Sampled resources

| Route | Build | CPU % | GPU % | Peak RSS MiB | Peak video MiB | Draws | Visible primitives | Peak blocks |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 1.7 | 10.0 | 988.4 | 113.5 | 1,248.5 | 529,051 | 1,706 |
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 1.8 | 10.0 | 1,075.9 | 114.4 | 1,235 | 529,433 | 1,706 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 1.5 | 10.0 | 1,082.3 | 114.4 | 1,216 | 512,844 | 1,706 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 1.6 | 10.0 | 1,020.1 | 112.3 | 1,221.5 | 524,063 | 1,706 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 0.7 | 9.0 | 923.1 | 91.2 | 801 | 416,883 | 1,658 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 1.0 | 9.0 | 917.4 | 91.1 | 801 | 416,931 | 1,658 |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 0.8 | 9.0 | 902.5 | 91.1 | 784.5 | 410,548 | 1,658 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 6.4 | 9.5 | 961.4 | 88.3 | 777 | 397,532 | 1,642 |

## Work completed

| Route | Build | Cuts | Repairs | Publish p95 ms | Next frame p50 ms | Next frame p95 ms | Settle p50 ms | Support cuts | Waves | Peak bodies | Debris cuts | Saves | Reloads | Models |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 0 | 0 | — | — | — | 1,186.99 | 50 | 5 | 64 | 0 | 0 | 0 | 0 |
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 0 | 0 | — | — | — | 838.71 | 50 | 5 | 64 | 0 | 0 | 0 | 0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 0 | 0 | — | — | — | 1,493.25 | 30 | 3 | 64 | 38.5 | 0 | 0 | 0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 0 | 0 | — | — | — | 1,387.32 | 30 | 3 | 64 | 36.5 | 0 | 0 | 0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 80 | 79 | 101.34 | 99.94 | 116.46 | — | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 132.5 | 131.5 | 23.70 | 33.23 | 33.39 | — | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 57 | 0 | 25.09 | 33.19 | 33.35 | — | 0 | 0 | 0 | 0 | 57 | 57 | 0 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 199 | 0 | 80.00 | 58.94 | 91.95 | — | 0 | 0 | 0 | 0 | 0 | 0 | 199 |

Sampled CPU, GPU and draw values use the per-run median. Peak memory, blocks and bodies use per-run maxima. Raw trial values are available in [runs.csv](runs.csv).
