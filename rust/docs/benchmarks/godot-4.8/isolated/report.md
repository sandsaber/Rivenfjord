# Shattered Coast benchmark

AMD Radeon 8060S Graphics (RADV STRIX_HALO) · Godot 4.8-stable (arch_linux)

The runner checked for competing Godot processes. Other GPU clients and short overlaps can go undetected.

Rows show the median of repeat measurements. The worst second and worst impact show the lowest value across all trials. Maxima and peaks are the largest observed. Slow frames count intervals above 16.67 ms across all repeats. Missing counters appear as a dash. Frame times include stalls. Low FPS values use the mean duration of the slowest frames.

![FPS by route](throughput.svg)

![Frame timings](latency.svg)

## Repeat range

| Route | Build | Runs | FPS | Min–max | Change |
|---|---|---:|---:|---:|---:|
| edit / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 1 | 676.5 | 676.5–676.5 | — |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 1 | 748.0 | 748.0–748.0 | — |

## Frame rate

| Route | Build | 1% low | 0.1% low | Worst second | Worst impact FPS |
|---|---|---:|---:|---:|---:|
| edit / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 223.5 | 166.7 | 625.0 | — |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 288.6 | 167.0 | 567.0 | — |

## Frame time in milliseconds

| Route | Build | p50 | p95 | p99 | p99.9 | Max | GPU p50 | GPU p99 | Render CPU p50 |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| edit / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 1.29 | 2.91 | 4.05 | 5.01 | 9.23 | 0.78 | 1.75 | 0.47 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 1.31 | 1.99 | 2.67 | 5.18 | 9.17 | 0.76 | 1.63 | 0.48 |

## Streaming and stalls

| Route | Build | Blocks/s | Meshes/s | Peak district queue | Slow frames |
|---|---|---:|---:|---:|---:|
| edit / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 0.0 | 0.0 | 1.0 | 0.0 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 65.9 | 34.3 | 0.0 | 0.0 |

## Sampled resources

| Route | Build | CPU % | GPU % | Peak RSS MiB | Peak video MiB | Draws | Visible primitives | Peak blocks |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| edit / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 5.0 | 65.0 | 875.7 | 90.3 | 794 | 413,831 | 1,658 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 5.0 | 67.0 | 889.6 | 90.8 | 918 | 406,447 | 2,248 |

## Work completed

| Route | Build | Cuts | Repairs | Publish p95 ms | Support cuts | Waves | Peak bodies | Debris cuts | Saves | Reloads | Models |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| edit / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 355 | 355 | 21.32 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 0 | 0 | — | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

Sampled CPU, GPU and draw values use the per-run median. Peak memory, blocks and bodies use per-run maxima. Raw trial values are available in [runs.csv](runs.csv).
