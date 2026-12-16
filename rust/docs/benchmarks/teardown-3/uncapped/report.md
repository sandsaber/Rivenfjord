# Shattered Coast benchmark

AMD Radeon 8060S Graphics (RADV STRIX_HALO) · Godot 4.8-stable (arch_linux)

The runner checked for competing Godot processes. Other GPU clients and short overlaps can go undetected.

Rows show the median of repeat measurements. The worst second and worst impact show the lowest value across all trials. Maxima and peaks are the largest observed. Slow frames count intervals above 16.67 ms across all repeats. Missing counters appear as a dash. Frame times include stalls. Low FPS values use the mean duration of the slowest frames.

![FPS by route](throughput.svg)

![Frame timings](latency.svg)

## Repeat range

| Route | Build | Runs | FPS | Min–max | Change |
|---|---|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 2 | 557.3 | 552.7–561.8 | — |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 2 | 567.7 | 566.7–568.7 | — |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 2 | 676.9 | 667.6–686.2 | — |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 2 | 758.6 | 752.1–765.0 | — |
| save / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 2 | 701.4 | 691.8–711.0 | — |
| stream / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 2 | 1031.8 | 1031.3–1032.3 | — |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 2 | 461.0 | 459.4–462.6 | — |

## Frame rate

| Route | Build | 1% low | 0.1% low | Worst second | Worst impact FPS |
|---|---|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 128.7 | 74.5 | 450.0 | 496.3 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 138.2 | 84.2 | 489.0 | 510.7 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 131.2 | 106.2 | 582.0 | — |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 307.7 | 162.4 | 582.0 | — |
| save / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 120.1 | 103.8 | 595.0 | — |
| stream / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 181.3 | 98.8 | 705.0 | — |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 98.0 | 75.4 | 421.0 | — |

## Frame time in milliseconds

| Route | Build | p50 | p95 | p99 | p99.9 | Max | GPU p50 | GPU p99 | Render CPU p50 |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 1.43 | 3.73 | 5.25 | 11.88 | 18.29 | 0.85 | 1.95 | 0.62 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 1.43 | 3.72 | 5.15 | 9.90 | 17.34 | 0.86 | 1.94 | 0.62 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 1.26 | 2.22 | 6.95 | 8.86 | 10.51 | 0.76 | 1.67 | 0.47 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 1.30 | 1.89 | 2.50 | 4.88 | 11.10 | 0.75 | 1.40 | 0.49 |
| save / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 1.28 | 2.35 | 7.74 | 9.16 | 11.75 | 0.76 | 1.54 | 0.48 |
| stream / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 0.82 | 1.86 | 3.33 | 8.45 | 14.57 | 0.53 | 1.22 | 0.23 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 1.15 | 7.94 | 9.19 | 12.11 | 15.03 | 0.97 | 1.86 | 0.34 |

## Streaming and stalls

| Route | Build | Blocks/s | Meshes/s | Peak district queue | Slow frames |
|---|---|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 0.0 | 0.0 | 22.0 | 2.0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 0.0 | 0.0 | 6.0 | 2.0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 0.0 | 0.0 | 1.0 | 0.0 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 65.9 | 34.3 | 0.0 | 0.0 |
| save / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 0.0 | 0.0 | 1.0 | 0.0 |
| stream / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 765.1 | 389.8 | 0.0 | 0.0 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 0.0 | 0.0 | 0.0 | 0.0 |

## Destruction workers and pending geometry

| Route | Build | Jobs/s | Mean wait µs | Mean work µs | Peak waiting | Peak running | Peak input MiB | Peak pending MiB | Taken MiB/s | Discarded MiB |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 40.6 | 401.0 | 1,069.5 | 6.0 | 4.0 | 2.1 | 23.4 | 17.0 | 0.0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 27.4 | 6.3 | 1,238.2 | 1.0 | 4.0 | 0.6 | 6.0 | 12.4 | 0.0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 19.8 | 16.4 | 5,600.1 | 1.0 | 1.0 | 0.1 | 1.3 | 17.4 | 0.0 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 0.0 | — | — | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 |
| save / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 29.5 | 14.2 | 2,075.7 | 1.0 | 1.0 | 0.1 | 1.3 | 18.6 | 0.0 |
| stream / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 0.0 | — | — | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 47.1 | 14.7 | 9,417.1 | 1.0 | 1.0 | 1.2 | 4.9 | 106.3 | 0.0 |

Worker peaks include startup. Rates and mean job timings use the measured window. Geometry volume covers vertex and UV2 payload before Godot conversion.

## Sampled resources

| Route | Build | CPU % | GPU % | Peak RSS MiB | Peak video MiB | Draws | Visible primitives | Peak blocks |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 5.3 | 59.0 | 1,043.7 | 113.0 | 1,235.5 | 531,269.5 | 1,706 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 5.3 | 59.5 | 1,086.8 | 112.9 | 1,243 | 534,870.5 | 1,706 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 3.9 | 61.0 | 887.9 | 91.1 | 797.5 | 416,353 | 1,658 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 3.8 | 63.5 | 940.4 | 91.7 | 918.5 | 408,166.5 | 2,248 |
| save / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 4.0 | 61.5 | 904.1 | 90.9 | 779.5 | 410,563 | 1,658 |
| stream / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 4.3 | 67.5 | 937.8 | 90.2 | 284.5 | 333,693 | 2,278 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 15.4 | 52.0 | 980.8 | 88.5 | 776 | 397,517 | 1,642 |

## Work completed

| Route | Build | Cuts | Repairs | Publish p95 ms | Next frame p50 ms | Next frame p95 ms | To collider p50 ms | To collider p95 ms | Settle p50 ms | Support cuts | Waves | Peak bodies | Debris cuts | Saves | Reloads | Models |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 0 | 0 | — | — | — | — | — | 217.28 | 50 | 5 | 64 | 0 | 0 | 0 | 0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 0 | 0 | — | — | — | — | — | 1,286.20 | 30 | 3 | 64 | 38 | 0 | 0 | 0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 158 | 158 | 10.22 | 13.10 | 15.69 | 13.10 | 15.69 | — | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 0 | 0 | — | — | — | — | — | — | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| save / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 118 | 0 | 10.81 | 14.97 | 16.90 | 14.97 | 17.89 | — | 0 | 0 | 0 | 0 | 118 | 118 | 0 |
| stream / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 0 | 0 | — | — | — | — | — | — | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 377 | 0 | 44.44 | 38.65 | 47.88 | 43.93 | 59.46 | — | 0 | 0 | 0 | 0 | 0 | 0 | 377 |

"Publish" counts from the request to the changed signal, "Next frame" to the first update after the publication and "To collider" to the first update with the actor at rest, the collider of the cut built. "Settle" counts from a wave of cuts to bodies at rest.
Sampled CPU, GPU and draw values use the per-run median. Peak memory, blocks and bodies use per-run maxima. Raw trial values are available in [runs.csv](runs.csv).
