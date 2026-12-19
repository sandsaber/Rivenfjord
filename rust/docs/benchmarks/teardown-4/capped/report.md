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
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 2 | 60.0 | 60.0–60.0 | -0.0% |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 2 | 60.0 | 60.0–60.0 | — |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 2 | 60.0 | 60.0–60.0 | -0.0% |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 2 | 60.0 | 60.0–60.0 | — |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 2 | 60.0 | 60.0–60.0 | +0.0% |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 2 | 60.0 | 60.0–60.0 | — |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 2 | 60.0 | 60.0–60.0 | +0.0% |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 2 | 60.0 | 60.0–60.0 | — |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 2 | 60.0 | 60.0–60.0 | +0.0% |

## Frame rate

| Route | Build | 1% low | 0.1% low | Worst second | Worst impact FPS |
|---|---|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 45.2 | 37.7 | 59.0 | 59.8 |
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 48.5 | 41.6 | 59.0 | 59.8 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 50.0 | 46.3 | 59.0 | 59.8 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 51.7 | 42.0 | 59.0 | 59.9 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 59.2 | 58.9 | 59.0 | — |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 58.6 | 58.1 | 59.0 | — |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 59.1 | 58.5 | 59.0 | — |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 58.6 | 57.0 | 59.0 | — |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 53.3 | 51.5 | 59.0 | — |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 51.9 | 50.6 | 59.0 | — |

## Frame time in milliseconds

| Route | Build | p50 | p95 | p99 | p99.9 | Max | GPU p50 | GPU p99 | Render CPU p50 |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 16.70 | 17.55 | 18.60 | 26.54 | 26.68 | 1.55 | 1.95 | 0.64 |
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 16.67 | 17.62 | 18.27 | 24.07 | 24.70 | 1.59 | 1.97 | 1.10 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 16.70 | 17.51 | 18.69 | 21.64 | 22.45 | 1.54 | 1.94 | 0.63 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 16.67 | 17.50 | 18.10 | 24.07 | 26.54 | 1.57 | 1.96 | 1.05 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 16.67 | 16.82 | 16.85 | 16.98 | 17.05 | 1.49 | 1.86 | 0.43 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 16.67 | 16.88 | 16.99 | 17.21 | 17.32 | 1.51 | 1.90 | 0.63 |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 16.66 | 16.82 | 16.87 | 17.09 | 17.23 | 1.44 | 1.84 | 0.38 |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 16.67 | 16.86 | 16.95 | 17.54 | 17.59 | 1.46 | 1.88 | 0.69 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 16.67 | 17.45 | 18.38 | 19.44 | 19.51 | 1.53 | 1.86 | 0.44 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 16.67 | 18.46 | 18.97 | 19.78 | 19.81 | 1.63 | 2.46 | 0.80 |

## Streaming and stalls

| Route | Build | Blocks/s | Meshes/s | Peak district queue | Slow frames |
|---|---|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 0.0 | 0.0 | 22.0 | 1,018.0 |
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 0.0 | 0.0 | 23.0 | 967.0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 0.0 | 0.0 | 8.0 | 1,023.0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 0.0 | 0.0 | 7.0 | 965.0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 0.0 | 0.0 | 1.0 | 1,001.0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 0.0 | 0.0 | 1.0 | 952.0 |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 0.0 | 0.0 | 1.0 | 939.0 |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 0.0 | 0.0 | 1.0 | 964.0 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 0.0 | 0.0 | 0.0 | 948.0 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 0.0 | 0.0 | 0.0 | 958.0 |

## Destruction workers and pending geometry

| Route | Build | Jobs/s | Mean wait µs | Mean work µs | Peak waiting | Peak running | Peak input MiB | Peak pending MiB | Taken MiB/s | Discarded MiB |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 40.6 | 95.1 | 1,219.7 | 5.0 | 4.0 | 0.5 | 14.7 | 17.0 | 0.0 |
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 40.7 | 76.6 | 942.5 | 5.0 | 4.0 | 0.5 | 12.2 | 17.2 | 0.0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 27.0 | 10.0 | 1,330.2 | 2.0 | 4.0 | 0.8 | 6.8 | 12.4 | 0.0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 27.1 | 7.2 | 1,024.8 | 2.0 | 4.0 | 0.6 | 6.8 | 12.8 | 0.0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 16.7 | 21.9 | 3,791.1 | 1.0 | 1.0 | 0.1 | 1.3 | 14.7 | 0.0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 16.8 | 22.4 | 2,992.7 | 1.0 | 1.0 | 0.1 | 1.3 | 14.8 | 0.0 |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 15.5 | 21.2 | 1,638.2 | 1.0 | 1.0 | 0.1 | 1.3 | 9.8 | 0.0 |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 15.6 | 20.0 | 1,397.5 | 1.0 | 1.0 | 0.1 | 1.3 | 9.8 | 0.0 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 44.3 | 16.9 | 7,950.7 | 1.0 | 1.0 | 1.2 | 4.9 | 100.1 | 0.0 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 44.1 | 13.3 | 7,872.9 | 1.0 | 1.0 | 1.2 | 4.9 | 99.7 | 0.0 |

Worker peaks include startup. Rates and mean job timings use the measured window. Geometry volume covers vertex and UV2 payload before Godot conversion.

## Sampled resources

| Route | Build | CPU % | GPU % | Peak RSS MiB | Peak video MiB | Draws | Visible primitives | Peak blocks |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 2.1 | 10.0 | 1,099.0 | 114.4 | 1,229 | 529,618 | 1,706 |
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 4.7 | 10.0 | 1,019.8 | 114.5 | 1,235.5 | 531,294.5 | 1,706 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 1.8 | 10.0 | 1,063.1 | 112.3 | 1,209 | 519,003 | 1,706 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 4.4 | 10.0 | 1,076.5 | 112.6 | 1,227 | 527,452.5 | 1,706 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 0.9 | 10.0 | 912.2 | 90.8 | 796 | 416,275 | 1,658 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 3.5 | 10.0 | 911.4 | 91.1 | 796 | 416,353 | 1,658 |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 0.8 | 9.0 | 906.2 | 91.1 | 784 | 410,563 | 1,658 |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 3.5 | 9.0 | 919.7 | 91.1 | 785 | 410,578 | 1,658 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 11.1 | 10.0 | 972.2 | 90.9 | 815 | 412,021 | 1,642 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 13.9 | 10.0 | 977.3 | 90.9 | 796.5 | 404,990 | 1,642 |

## Work completed

| Route | Build | Cuts | Repairs | Publish p95 ms | Next frame p50 ms | Next frame p95 ms | To collider p50 ms | To collider p95 ms | Settle p50 ms | Support cuts | Waves | Peak bodies | Debris cuts | Saves | Reloads | Models |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 0 | 0 | — | — | — | — | — | 818.31 | 50 | 5 | 64 | 0 | 0 | 0 | 0 |
| collapse / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 0 | 0 | — | — | — | — | — | 769.46 | 50 | 5 | 64 | 0 | 0 | 0 | 0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 0 | 0 | — | — | — | — | — | 1,368.02 | 30 | 3 | 64 | 37.5 | 0 | 0 | 0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 0 | 0 | — | — | — | — | — | 1,368.17 | 30 | 3 | 64 | 37.5 | 0 | 0 | 0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 133.5 | 133.5 | 7.10 | 16.57 | 16.68 | 16.57 | 16.68 | — | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 134.5 | 134 | 6.38 | 16.56 | 16.80 | 16.56 | 16.80 | — | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 62 | 0 | 7.29 | 16.49 | 16.66 | 16.49 | 16.66 | — | 0 | 0 | 0 | 0 | 62 | 62 | 0 |
| save / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 62.5 | 0 | 6.76 | 16.51 | 16.72 | 16.54 | 16.74 | — | 0 | 0 | 0 | 0 | 62.5 | 62.5 | 0 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | Before | 355.5 | 0 | 36.76 | 34.67 | 45.87 | 43.56 | 62.48 | — | 0 | 0 | 0 | 0 | 0 | 0 | 355.5 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up · 60 FPS cap | After | 354 | 0 | 36.36 | 43.05 | 45.80 | 43.05 | 62.39 | — | 0 | 0 | 0 | 0 | 0 | 0 | 354 |

"Publish" counts from the request to the changed signal, "Next frame" to the first update after the publication and "To collider" to the first update with the actor at rest, the collider of the cut built. "Settle" counts from a wave of cuts to bodies at rest.
Sampled CPU, GPU and draw values use the per-run median. Peak memory, blocks and bodies use per-run maxima. Raw trial values are available in [runs.csv](runs.csv).
