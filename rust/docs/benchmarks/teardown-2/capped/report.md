# Shattered Coast benchmark

AMD Radeon 8060S Graphics (RADV STRIX_HALO) · Godot 4.8-stable (arch_linux)

The runner checked for competing Godot processes. Other GPU clients and short overlaps can go undetected.

Rows show the median of repeat measurements. The worst second and worst impact show the lowest value across all trials. Maxima and peaks are the largest observed. Slow frames count intervals above 16.67 ms across all repeats. Missing counters appear as a dash. Frame times include stalls. Low FPS values use the mean duration of the slowest frames.

![FPS by route](throughput.svg)

![Frame timings](latency.svg)

## Repeat range

| Route | Build | Runs | FPS | Min–max | Change |
|---|---|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 2 | 60.0 | 60.0–60.0 | — |
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 2 | 60.0 | 60.0–60.0 | +0.1% |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 2 | 60.0 | 60.0–60.0 | — |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 2 | 60.0 | 60.0–60.0 | +0.1% |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 2 | 60.0 | 60.0–60.0 | — |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 2 | 60.0 | 60.0–60.0 | +0.1% |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 2 | 60.0 | 60.0–60.0 | — |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 2 | 60.0 | 60.0–60.0 | +0.1% |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 2 | 60.0 | 60.0–60.0 | — |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 2 | 60.0 | 60.0–60.0 | -0.0% |

## Frame rate

| Route | Build | 1% low | 0.1% low | Worst second | Worst impact FPS |
|---|---|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 45.6 | 23.3 | 59.0 | 59.3 |
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 46.9 | 39.2 | 59.0 | 59.8 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 46.9 | 22.4 | 59.0 | 59.2 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 50.8 | 43.9 | 59.0 | 59.8 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 50.3 | 23.2 | 59.0 | — |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 58.4 | 58.0 | 59.0 | — |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 50.5 | 23.2 | 59.0 | — |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 58.8 | 57.7 | 59.0 | — |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 58.4 | 55.8 | 59.0 | — |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 56.6 | 53.5 | 59.0 | — |

## Frame time in milliseconds

| Route | Build | p50 | p95 | p99 | p99.9 | Max | GPU p50 | GPU p99 | Render CPU p50 |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 16.69 | 17.76 | 18.78 | 42.91 | 42.93 | 1.54 | 1.94 | 0.64 |
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 16.72 | 17.45 | 18.41 | 25.50 | 25.64 | 1.56 | 1.94 | 0.63 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 16.71 | 17.42 | 18.06 | 44.70 | 45.46 | 1.54 | 1.93 | 0.62 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 16.69 | 17.41 | 18.44 | 22.78 | 22.95 | 1.53 | 1.99 | 0.62 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 16.66 | 16.98 | 17.17 | 43.15 | 43.63 | 1.44 | 1.88 | 0.44 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 16.67 | 16.83 | 17.08 | 17.25 | 17.62 | 1.51 | 1.91 | 0.42 |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 16.66 | 16.83 | 16.98 | 43.07 | 44.22 | 1.41 | 1.85 | 0.39 |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 16.67 | 16.81 | 16.87 | 17.32 | 17.61 | 1.45 | 1.84 | 0.37 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 16.66 | 16.85 | 16.92 | 17.91 | 18.01 | 1.49 | 1.86 | 0.33 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 16.66 | 16.84 | 17.17 | 18.71 | 18.73 | 1.57 | 1.87 | 0.36 |

## Streaming and stalls

| Route | Build | Blocks/s | Meshes/s | Peak district queue | Slow frames |
|---|---|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 0.0 | 0.0 | 22.0 | 994.0 |
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 0.0 | 0.0 | 22.0 | 1,047.0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 0.0 | 0.0 | 11.0 | 1,030.0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 0.0 | 0.0 | 11.0 | 1,019.0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 0.0 | 0.0 | 1.0 | 919.0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 0.0 | 0.0 | 1.0 | 990.0 |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 0.0 | 0.0 | 1.0 | 936.0 |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 0.0 | 0.0 | 1.0 | 935.0 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 0.0 | 0.0 | 0.0 | 934.0 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 0.0 | 0.0 | 0.0 | 917.0 |

## Destruction workers and pending geometry

| Route | Build | Jobs/s | Mean wait µs | Mean work µs | Peak waiting | Peak running | Peak input MiB | Peak pending MiB | Taken MiB/s | Discarded MiB |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 40.7 | 290.5 | 1,327.4 | 6.0 | 4.0 | 2.1 | 26.0 | 17.2 | 0.0 |
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 40.7 | 97.4 | 1,235.7 | 5.0 | 4.0 | 0.4 | 12.0 | 17.1 | 0.0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 26.8 | 9.8 | 1,336.7 | 2.0 | 4.0 | 0.8 | 5.5 | 12.3 | 0.0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 27.0 | 9.8 | 1,372.3 | 2.0 | 4.0 | 0.8 | 6.0 | 12.6 | 0.0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 16.6 | 38.1 | 3,841.2 | 1.0 | 1.0 | 0.1 | 1.3 | 14.5 | 0.0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 16.7 | 39.4 | 3,784.4 | 1.0 | 1.0 | 0.1 | 1.3 | 14.7 | 0.0 |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 14.2 | 20.3 | 1,660.3 | 1.0 | 1.0 | 0.1 | 1.3 | 8.9 | 0.0 |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 15.3 | 20.5 | 1,606.5 | 1.0 | 1.0 | 0.1 | 1.3 | 9.7 | 0.0 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 24.8 | 18.1 | 8,181.1 | 1.0 | 1.0 | 1.2 | 4.9 | 56.0 | 0.0 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 39.2 | 18.4 | 7,978.8 | 1.0 | 1.0 | 1.2 | 4.9 | 88.6 | 0.0 |

Worker peaks include startup. Rates and mean job timings use the measured window. Geometry volume covers vertex and UV2 payload before Godot conversion.

## Sampled resources

| Route | Build | CPU % | GPU % | Peak RSS MiB | Peak video MiB | Draws | Visible primitives | Peak blocks |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 1.8 | 10.0 | 1,075.9 | 114.4 | 1,235 | 529,433 | 1,706 |
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 1.6 | 10.0 | 1,057.4 | 115.5 | 1,229.5 | 527,687 | 1,706 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 1.6 | 10.0 | 1,020.1 | 112.3 | 1,221.5 | 524,063 | 1,706 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 1.7 | 10.0 | 1,108.3 | 112.6 | 1,224.5 | 523,322 | 1,706 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 1.0 | 9.0 | 917.4 | 91.1 | 801 | 416,931 | 1,658 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 0.8 | 10.0 | 907.4 | 91.1 | 796 | 417,428 | 1,658 |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 0.8 | 9.0 | 902.5 | 91.1 | 784.5 | 410,548 | 1,658 |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 0.7 | 9.0 | 928.5 | 91.1 | 783.5 | 410,578 | 1,658 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 6.4 | 9.5 | 961.4 | 88.3 | 777 | 397,532 | 1,642 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 9.6 | 10.5 | 982.7 | 90.7 | 815 | 411,565 | 1,642 |

## Work completed

| Route | Build | Cuts | Repairs | Publish p95 ms | Next frame p50 ms | Next frame p95 ms | To collider p50 ms | To collider p95 ms | Settle p50 ms | Support cuts | Waves | Peak bodies | Debris cuts | Saves | Reloads | Models |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 0 | 0 | — | — | — | — | — | 838.71 | 50 | 5 | 64 | 0 | 0 | 0 | 0 |
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 0 | 0 | — | — | — | — | — | 868.28 | 50 | 5 | 64 | 0 | 0 | 0 | 0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 0 | 0 | — | — | — | — | — | 1,387.32 | 30 | 3 | 64 | 36.5 | 0 | 0 | 0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 0 | 0 | — | — | — | — | — | 1,376.25 | 30 | 3 | 64 | 37 | 0 | 0 | 0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 132.5 | 131.5 | 23.70 | 33.23 | 33.39 | — | — | — | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 133.5 | 133 | 7.12 | 16.59 | 16.69 | 16.59 | 16.70 | — | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 57 | 0 | 25.09 | 33.19 | 33.35 | — | — | — | 0 | 0 | 0 | 0 | 57 | 57 | 0 |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 61.5 | 0 | 7.17 | 16.50 | 16.65 | 16.50 | 16.66 | — | 0 | 0 | 0 | 0 | 61.5 | 61.5 | 0 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 199 | 0 | 80.00 | 58.94 | 91.95 | — | — | — | 0 | 0 | 0 | 0 | 0 | 0 | 199 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 314.5 | 0 | 36.84 | 34.99 | 45.94 | 51.93 | 62.67 | — | 0 | 0 | 0 | 0 | 0 | 0 | 314.5 |

"Publish" counts from the request to the changed signal, "Next frame" to the first update after the publication and "To collider" to the first update with the actor at rest, the collider of the cut built. "Settle" counts from a wave of cuts to bodies at rest.
Sampled CPU, GPU and draw values use the per-run median. Peak memory, blocks and bodies use per-run maxima. Raw trial values are available in [runs.csv](runs.csv).
