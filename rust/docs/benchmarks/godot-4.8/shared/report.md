# Shattered Coast benchmark

AMD Radeon 8060S Graphics (RADV STRIX_HALO) · Godot 4.8-stable (arch_linux)

**Uncontrolled desktop load.** These trials did not check for competing Godot processes.

Rows show the median of repeat measurements. The worst second and worst impact show the lowest value across all trials. Maxima and peaks are the largest observed. Slow frames count intervals above 16.67 ms across all repeats. Missing counters appear as a dash. Frame times include stalls. Low FPS values use the mean duration of the slowest frames.

![FPS by route](throughput.svg)

![Frame timings](latency.svg)

## Repeat range

| Route | Build | Runs | FPS | Min–max | Change |
|---|---|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 2 | 466.1 | 452.3–480.0 | — |
| edit / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 2 | 632.9 | 610.6–655.1 | — |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 2 | 735.1 | 727.3–742.8 | — |

## Frame rate

| Route | Build | 1% low | 0.1% low | Worst second | Worst impact FPS |
|---|---|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 112.4 | 76.6 | 310.0 | 318.8 |
| edit / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 179.6 | 106.7 | 413.0 | — |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 258.9 | 138.5 | 538.0 | — |

## Frame time in milliseconds

| Route | Build | p50 | p95 | p99 | p99.9 | Max | GPU p50 | GPU p99 | Render CPU p50 |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 1.63 | 4.85 | 7.00 | 11.37 | 17.47 | 1.12 | 2.55 | 0.68 |
| edit / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 1.33 | 3.26 | 4.36 | 6.04 | 218.56 | 0.93 | 1.86 | 0.46 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 1.29 | 2.18 | 2.92 | 5.59 | 13.36 | 0.89 | 1.66 | 0.47 |

## Streaming and stalls

| Route | Build | Blocks/s | Meshes/s | Peak district queue | Slow frames |
|---|---|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 0.0 | 0.0 | 22.0 | 2.0 |
| edit / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 0.0 | 0.0 | 1.0 | 1.0 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 65.9 | 34.3 | 0.0 | 0.0 |

## Sampled resources

| Route | Build | CPU % | GPU % | Peak RSS MiB | Peak video MiB | Draws | Visible primitives | Peak blocks |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 13.1 | 65.0 | 1,070.0 | 114.3 | 1,523.5 | 679,652.5 | 1,706 |
| edit / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 16.2 | 69.5 | 919.1 | 90.4 | 794 | 414,166 | 1,658 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 16.9 | 75.0 | 978.1 | 91.2 | 914.5 | 406,196 | 2,248 |

## Work completed

| Route | Build | Cuts | Repairs | Publish p95 ms | Support cuts | Waves | Peak bodies | Debris cuts | Saves | Reloads | Models |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 0 | 0 | — | 120 | 12 | 64 | 0 | 0 | 0 | 0 |
| edit / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 354 | 353.5 | 23.58 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | Measured | 0 | 0 | — | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

Sampled CPU, GPU and draw values use the per-run median. Peak memory, blocks and bodies use per-run maxima. Raw trial values are available in [runs.csv](runs.csv).
