# Shattered Coast benchmark

AMD Radeon 8060S Graphics (RADV STRIX_HALO) · Godot 4.8-stable (arch_linux)

The runner checked for competing Godot processes. Other GPU clients and short overlaps can go undetected.

Rows show the median of repeat measurements. The worst second and worst impact show the lowest value across all trials. Maxima and peaks are the largest observed. Slow frames count intervals above 16.67 ms across all repeats. Missing counters appear as a dash. Frame times include stalls. Low FPS values use the mean duration of the slowest frames.

![FPS by route](throughput.svg)

![Frame timings](latency.svg)

## Repeat range

| Route | Build | Runs | FPS | Min–max | Change |
|---|---|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 2 | 552.6 | 551.9–553.2 | — |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 2 | 570.0 | 566.0–574.1 | — |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 2 | 687.5 | 686.2–688.7 | — |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 2 | 760.7 | 759.3–762.1 | — |
| save / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 2 | 695.2 | 688.5–702.0 | — |
| stream / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 2 | 1032.7 | 1025.8–1039.7 | — |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 2 | 488.6 | 488.2–488.9 | — |

## Frame rate

| Route | Build | 1% low | 0.1% low | Worst second | Worst impact FPS |
|---|---|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 136.0 | 83.9 | 404.0 | 409.4 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 147.1 | 89.5 | 505.0 | 533.6 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 203.4 | 156.2 | 569.0 | — |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 312.5 | 160.5 | 579.0 | — |
| save / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 148.8 | 115.4 | 596.0 | — |
| stream / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 181.5 | 98.1 | 692.0 | — |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 100.7 | 76.0 | 449.0 | — |

## Frame time in milliseconds

| Route | Build | p50 | p95 | p99 | p99.9 | Max | GPU p50 | GPU p99 | Render CPU p50 |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 1.44 | 3.80 | 5.13 | 10.75 | 15.96 | 0.86 | 1.95 | 0.63 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 1.45 | 3.56 | 4.78 | 9.49 | 14.87 | 0.85 | 1.93 | 0.63 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 1.27 | 3.24 | 4.51 | 5.76 | 8.84 | 0.76 | 1.67 | 0.47 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 1.29 | 1.84 | 2.46 | 4.83 | 13.61 | 0.75 | 1.27 | 0.48 |
| save / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 1.29 | 2.64 | 5.51 | 8.25 | 10.12 | 0.75 | 1.53 | 0.49 |
| stream / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 0.81 | 1.86 | 3.32 | 8.48 | 15.30 | 0.54 | 1.21 | 0.23 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 1.10 | 7.24 | 8.65 | 11.35 | 15.42 | 0.94 | 1.85 | 0.33 |

## Streaming and stalls

| Route | Build | Blocks/s | Meshes/s | Peak district queue | Slow frames |
|---|---|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 0.0 | 0.0 | 22.0 | 0.0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 0.0 | 0.0 | 6.0 | 0.0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 0.0 | 0.0 | 1.0 | 0.0 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 65.9 | 34.3 | 0.0 | 0.0 |
| save / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 0.0 | 0.0 | 1.0 | 0.0 |
| stream / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 765.0 | 389.8 | 0.0 | 0.0 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 0.0 | 0.0 | 0.0 | 0.0 |

## Destruction workers and pending geometry

| Route | Build | Jobs/s | Mean wait µs | Mean work µs | Peak waiting | Peak running | Peak input MiB | Peak pending MiB | Taken MiB/s | Discarded MiB |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 40.6 | 402.6 | 1,082.4 | 6.0 | 4.0 | 2.1 | 24.4 | 17.0 | 0.0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 27.4 | 6.6 | 1,236.0 | 2.0 | 4.0 | 0.8 | 4.9 | 12.4 | 0.0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 19.8 | 14.8 | 5,629.3 | 1.0 | 1.0 | 0.1 | 1.3 | 17.4 | 0.0 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 0.0 | — | — | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 |
| save / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 29.1 | 15.8 | 2,132.5 | 1.0 | 1.0 | 0.1 | 1.3 | 18.4 | 0.0 |
| stream / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 0.0 | — | — | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 45.4 | 16.3 | 9,788.4 | 1.0 | 1.0 | 1.2 | 4.9 | 102.5 | 0.0 |

Worker peaks include startup. Rates and mean job timings use the measured window. Geometry volume covers vertex and UV2 payload before Godot conversion.

## Sampled resources

| Route | Build | CPU % | GPU % | Peak RSS MiB | Peak video MiB | Draws | Visible primitives | Peak blocks |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 5.1 | 59.0 | 1,040.2 | 114.4 | 1,235.5 | 531,312.5 | 1,706 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 5.0 | 59.0 | 1,075.9 | 113.0 | 1,234 | 530,021 | 1,706 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 3.8 | 61.5 | 904.7 | 91.0 | 798 | 416,541 | 1,658 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 3.6 | 63.0 | 942.5 | 91.7 | 918 | 408,358.5 | 2,248 |
| save / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 3.8 | 61.0 | 919.4 | 91.1 | 780.5 | 410,548 | 1,658 |
| stream / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 4.0 | 67.5 | 928.9 | 90.2 | 285.5 | 336,954.5 | 2,278 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 15.5 | 53.0 | 978.3 | 88.5 | 794 | 404,292 | 1,642 |

## Work completed

| Route | Build | Cuts | Repairs | Publish p95 ms | Next frame p50 ms | Next frame p95 ms | To collider p50 ms | To collider p95 ms | Settle p50 ms | Support cuts | Waves | Peak bodies | Debris cuts | Saves | Reloads | Models |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 0 | 0 | — | — | — | — | — | 213.91 | 50 | 5 | 64 | 0 | 0 | 0 | 0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 0 | 0 | — | — | — | — | — | 1,286.00 | 30 | 3 | 64 | 38 | 0 | 0 | 0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 158 | 158 | 9.96 | 10.19 | 11.60 | 14.43 | 16.64 | — | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 0 | 0 | — | — | — | — | — | — | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| save / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 116.5 | 0 | 10.72 | 11.16 | 12.37 | 16.14 | 19.28 | — | 0 | 0 | 0 | 0 | 116.5 | 116.5 | 0 |
| stream / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 0 | 0 | — | — | — | — | — | — | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 364 | 0 | 46.31 | 36.03 | 48.22 | 45.05 | 62.32 | — | 0 | 0 | 0 | 0 | 0 | 0 | 364 |

"Publish" counts from the request to the changed signal, "Next frame" to the first update after the publication and "To collider" to the first update with the actor at rest, the collider of the cut built. "Settle" counts from a wave of cuts to bodies at rest.
Sampled CPU, GPU and draw values use the per-run median. Peak memory, blocks and bodies use per-run maxima. Raw trial values are available in [runs.csv](runs.csv).
