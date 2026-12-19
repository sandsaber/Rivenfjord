# Shattered Coast benchmark

AMD Radeon 8060S Graphics (RADV STRIX_HALO) · Godot 4.8-stable (arch_linux)

The runner checked for competing Godot processes. Other GPU clients and short overlaps can go undetected.

Rows show the median of repeat measurements. The worst second and worst impact show the lowest value across all trials. Maxima and peaks are the largest observed. Slow frames count intervals above 16.67 ms across all repeats. Missing counters appear as a dash. Frame times include stalls. Low FPS values use the mean duration of the slowest frames.

![FPS by route](throughput.svg)

![Frame timings](latency.svg)

## Repeat range

| Route | Build | Runs | FPS | Min–max | Change |
|---|---|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 2 | 545.5 | 543.2–547.9 | — |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 2 | 572.8 | 569.6–576.0 | — |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 2 | 700.7 | 700.2–701.3 | — |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 2 | 767.4 | 763.5–771.4 | — |
| save / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 2 | 698.6 | 695.3–701.9 | — |
| stream / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 2 | 1042.2 | 1037.7–1046.6 | — |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 2 | 357.9 | 351.4–364.4 | — |

## Frame rate

| Route | Build | 1% low | 0.1% low | Worst second | Worst impact FPS |
|---|---|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 114.0 | 76.5 | 426.0 | 426.5 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 129.3 | 69.5 | 484.0 | 500.0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 129.2 | 108.0 | 602.0 | — |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 267.0 | 117.3 | 557.0 | — |
| save / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 116.1 | 95.2 | 604.0 | — |
| stream / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 166.4 | 93.3 | 716.0 | — |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 83.7 | 68.8 | 289.0 | — |

## Frame time in milliseconds

| Route | Build | p50 | p95 | p99 | p99.9 | Max | GPU p50 | GPU p99 | Render CPU p50 |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 1.35 | 4.21 | 6.10 | 12.10 | 14.45 | 0.92 | 2.13 | 0.57 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 1.33 | 3.85 | 5.30 | 11.25 | 31.17 | 0.91 | 1.97 | 0.57 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 1.19 | 2.29 | 7.14 | 8.70 | 11.31 | 0.82 | 1.74 | 0.44 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 1.24 | 2.01 | 2.72 | 6.09 | 11.98 | 0.79 | 1.54 | 0.47 |
| save / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 1.24 | 2.52 | 7.66 | 9.83 | 14.32 | 0.82 | 1.58 | 0.46 |
| stream / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 0.79 | 1.90 | 3.04 | 9.94 | 15.04 | 0.56 | 1.24 | 0.22 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 1.57 | 8.56 | 10.01 | 14.37 | 14.85 | 1.27 | 2.41 | 0.48 |

## Streaming and stalls

| Route | Build | Blocks/s | Meshes/s | Peak district queue | Slow frames |
|---|---|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 0.0 | 0.0 | 22.0 | 0.0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 0.0 | 0.0 | 6.0 | 3.0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 0.0 | 0.0 | 1.0 | 0.0 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 65.9 | 34.3 | 0.0 | 0.0 |
| save / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 0.0 | 0.0 | 1.0 | 0.0 |
| stream / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 765.0 | 390.9 | 0.0 | 0.0 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 0.0 | 0.0 | 0.0 | 0.0 |

## Destruction workers and pending geometry

| Route | Build | Jobs/s | Mean wait µs | Mean work µs | Peak waiting | Peak running | Peak input MiB | Peak pending MiB | Taken MiB/s | Discarded MiB |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 40.6 | 356.8 | 1,094.0 | 6.0 | 4.0 | 2.1 | 23.8 | 17.0 | 0.0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 27.3 | 6.5 | 1,153.0 | 2.0 | 3.0 | 0.6 | 5.3 | 12.7 | 0.0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 19.8 | 15.1 | 5,194.9 | 1.0 | 1.0 | 0.1 | 1.3 | 17.4 | 0.0 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 0.0 | — | — | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 |
| save / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 29.2 | 12.9 | 1,977.1 | 1.0 | 1.0 | 0.1 | 1.3 | 18.5 | 0.0 |
| stream / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 0.0 | — | — | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 45.3 | 12.5 | 9,643.2 | 1.0 | 1.0 | 1.2 | 4.9 | 102.3 | 0.0 |

Worker peaks include startup. Rates and mean job timings use the measured window. Geometry volume covers vertex and UV2 payload before Godot conversion.

## Sampled resources

| Route | Build | CPU % | GPU % | Peak RSS MiB | Peak video MiB | Draws | Visible primitives | Peak blocks |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 8.8 | 62.5 | 1,058.4 | 115.3 | 1,233.5 | 531,299.5 | 1,706 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 8.8 | 63.5 | 1,068.9 | 113.0 | 1,252 | 536,345.5 | 1,706 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 7.4 | 66.5 | 903.4 | 91.1 | 796 | 416,183 | 1,658 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 7.7 | 68.0 | 910.9 | 91.9 | 919 | 408,358.5 | 2,248 |
| save / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 7.5 | 65.0 | 916.3 | 91.0 | 782 | 410,563 | 1,658 |
| stream / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 8.3 | 69.5 | 923.4 | 90.3 | 286 | 332,899.5 | 2,252 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 18.6 | 54.0 | 971.1 | 88.5 | 776.5 | 397,522 | 1,642 |

## Work completed

| Route | Build | Cuts | Repairs | Publish p95 ms | Next frame p50 ms | Next frame p95 ms | To collider p50 ms | To collider p95 ms | Settle p50 ms | Support cuts | Waves | Peak bodies | Debris cuts | Saves | Reloads | Models |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 0 | 0 | — | — | — | — | — | 264.85 | 50 | 5 | 64 | 0 | 0 | 0 | 0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 0 | 0 | — | — | — | — | — | 1,285.93 | 30 | 3 | 64 | 38 | 0 | 0 | 0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 158 | 158 | 10.03 | 12.82 | 15.20 | 12.82 | 15.20 | — | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 0 | 0 | — | — | — | — | — | — | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| save / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 117 | 0 | 11.48 | 15.09 | 17.42 | 15.09 | 18.52 | — | 0 | 0 | 0 | 0 | 117 | 117 | 0 |
| stream / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 0 | 0 | — | — | — | — | — | — | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 363 | 0 | 45.27 | 38.52 | 49.30 | 44.53 | 59.90 | — | 0 | 0 | 0 | 0 | 0 | 0 | 363 |

"Publish" counts from the request to the changed signal, "Next frame" to the first update after the publication and "To collider" to the first update with the actor at rest, the collider of the cut built. "Settle" counts from a wave of cuts to bodies at rest.
Sampled CPU, GPU and draw values use the per-run median. Peak memory, blocks and bodies use per-run maxima. Raw trial values are available in [runs.csv](runs.csv).
