# Shattered Coast benchmark

AMD Radeon 8060S Graphics (RADV STRIX_HALO) · Godot 4.8-stable (arch_linux)

The runner checked for competing Godot processes. Other GPU clients and short overlaps can go undetected.

Rows show the median of repeat measurements. The worst second and worst impact show the lowest value across all trials. Maxima and peaks are the largest observed. Slow frames count intervals above 16.67 ms across all repeats. Missing counters appear as a dash. Frame times include stalls. Low FPS values use the mean duration of the slowest frames.

![FPS by route](throughput.svg)

![Frame timings](latency.svg)

## Repeat range

| Route | Build | Runs | FPS | Min–max | Change |
|---|---|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 2 | 546.5 | 541.9–551.2 | — |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 2 | 566.1 | 560.2–571.9 | — |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 2 | 687.8 | 682.5–693.2 | — |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 2 | 764.4 | 757.3–771.5 | — |
| save / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 2 | 692.6 | 690.7–694.6 | — |
| stream / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 2 | 1023.9 | 1023.6–1024.2 | — |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 2 | 355.1 | 354.8–355.4 | — |

## Frame rate

| Route | Build | 1% low | 0.1% low | Worst second | Worst impact FPS |
|---|---|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 117.5 | 58.1 | 425.0 | 433.8 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 121.5 | 56.2 | 464.0 | 513.0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 95.1 | 63.1 | 583.0 | — |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 311.6 | 172.7 | 581.0 | — |
| save / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 91.2 | 63.7 | 657.0 | — |
| stream / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 180.5 | 96.2 | 695.0 | — |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 64.2 | 52.9 | 296.0 | — |

## Frame time in milliseconds

| Route | Build | p50 | p95 | p99 | p99.9 | Max | GPU p50 | GPU p99 | Render CPU p50 |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 1.45 | 3.81 | 5.16 | 13.69 | 42.48 | 0.85 | 1.95 | 0.62 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 1.45 | 3.48 | 4.91 | 11.71 | 53.17 | 0.85 | 1.92 | 0.63 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 1.21 | 2.19 | 9.30 | 12.39 | 42.02 | 0.76 | 1.48 | 0.45 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 1.29 | 1.85 | 2.50 | 4.84 | 9.94 | 0.75 | 1.36 | 0.48 |
| save / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 1.30 | 2.24 | 9.72 | 11.68 | 41.96 | 0.77 | 1.52 | 0.49 |
| stream / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 0.82 | 1.86 | 3.31 | 8.64 | 15.13 | 0.55 | 1.22 | 0.23 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 1.19 | 13.18 | 14.36 | 17.73 | 21.10 | 0.98 | 2.11 | 0.31 |

## Streaming and stalls

| Route | Build | Blocks/s | Meshes/s | Peak district queue | Slow frames |
|---|---|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 0.0 | 0.0 | 22.0 | 2.0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 0.0 | 0.0 | 6.0 | 5.0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 0.0 | 0.0 | 1.0 | 2.0 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 65.9 | 34.3 | 0.0 | 0.0 |
| save / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 0.0 | 0.0 | 1.0 | 2.0 |
| stream / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 765.0 | 389.8 | 0.0 | 0.0 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 0.0 | 0.0 | 0.0 | 22.0 |

## Destruction workers and pending geometry

| Route | Build | Jobs/s | Mean wait µs | Mean work µs | Peak waiting | Peak running | Peak input MiB | Peak pending MiB | Taken MiB/s | Discarded MiB |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 40.6 | 418.8 | 1,094.1 | 6.0 | 4.0 | 2.1 | 24.6 | 17.0 | 0.0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 27.2 | 6.5 | 1,227.6 | 2.0 | 4.0 | 0.6 | 6.2 | 12.4 | 0.0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 19.8 | 17.2 | 5,664.1 | 1.0 | 1.0 | 0.1 | 1.3 | 17.4 | 0.0 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 0.0 | — | — | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 |
| save / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 29.0 | 14.7 | 2,059.0 | 1.0 | 1.0 | 0.1 | 1.3 | 18.3 | 0.0 |
| stream / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 0.0 | — | — | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 39.2 | 19.4 | 9,090.5 | 1.0 | 1.0 | 1.2 | 4.9 | 88.6 | 0.0 |

Worker peaks include startup. Rates and mean job timings use the measured window. Geometry volume covers vertex and UV2 payload before Godot conversion.

## Sampled resources

| Route | Build | CPU % | GPU % | Peak RSS MiB | Peak video MiB | Draws | Visible primitives | Peak blocks |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 5.1 | 57.5 | 1,053.8 | 114.9 | 1,231 | 530,927 | 1,706 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 5.0 | 58.5 | 1,076.8 | 112.2 | 1,228 | 532,859.5 | 1,706 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 4.0 | 60.0 | 898.8 | 91.1 | 799 | 416,810 | 1,658 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 3.7 | 63.5 | 894.3 | 91.8 | 919.5 | 408,206 | 2,248 |
| save / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 3.8 | 60.5 | 914.9 | 90.9 | 782.5 | 410,568 | 1,658 |
| stream / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 4.1 | 68.0 | 915.3 | 90.2 | 285.5 | 332,017 | 2,278 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 12.8 | 43.0 | 961.8 | 88.6 | 775 | 397,507 | 1,642 |

## Work completed

| Route | Build | Cuts | Repairs | Publish p95 ms | Next frame p50 ms | Next frame p95 ms | Settle p50 ms | Support cuts | Waves | Peak bodies | Debris cuts | Saves | Reloads | Models |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 0 | 0 | — | — | — | 222.57 | 50 | 5 | 64 | 0 | 0 | 0 | 0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 0 | 0 | — | — | — | 1,286.60 | 30 | 3 | 64 | 37.5 | 0 | 0 | 0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 158 | 158 | 16.96 | 15.25 | 18.76 | — | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 0 | 0 | — | — | — | — | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| save / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 116 | 0 | 18.58 | 17.32 | 20.60 | — | 0 | 0 | 0 | 0 | 116 | 116 | 0 |
| stream / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 0 | 0 | — | — | — | — | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | Measured | 314.5 | 0 | 59.66 | 43.68 | 60.96 | — | 0 | 0 | 0 | 0 | 0 | 0 | 314.5 |

Sampled CPU, GPU and draw values use the per-run median. Peak memory, blocks and bodies use per-run maxima. Raw trial values are available in [runs.csv](runs.csv).
