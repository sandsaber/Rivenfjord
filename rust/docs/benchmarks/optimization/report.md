# Shattered Coast benchmark

AMD Radeon 8060S Graphics (RADV STRIX_HALO) · Godot 4.7.2-stable (arch_linux)

**Uncontrolled desktop load.** These trials did not check for competing Godot processes.

Rows show the median of repeat measurements. The worst second and worst impact show the lowest value across all trials. Maxima and peaks are the largest observed. Slow frames count intervals above 16.67 ms across all repeats. Missing counters appear as a dash. Frame times include stalls. Low FPS values use the mean duration of the slowest frames.

![FPS by route](throughput.svg)

![Frame timings](latency.svg)

## Repeat range

| Route | Build | Runs | FPS | Min–max | Change |
|---|---|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 10s + 2s warm-up | Before | 2 | 420.4 | 391.0–449.8 | — |
| collapse / smooth · 1920×1080 · 10s + 2s warm-up | After | 2 | 485.4 | 482.5–488.3 | +15.5% |
| debris / smooth · 1920×1080 · 10s + 2s warm-up | Before | 2 | 471.2 | 459.4–483.0 | — |
| debris / smooth · 1920×1080 · 10s + 2s warm-up | After | 2 | 512.4 | 509.5–515.4 | +8.8% |
| edit / smooth · 1920×1080 · 10s + 2s warm-up | Before | 2 | 558.3 | 542.9–573.6 | — |
| edit / smooth · 1920×1080 · 10s + 2s warm-up | After | 2 | 700.8 | 696.6–705.0 | +25.5% |
| save / smooth · 1920×1080 · 10s + 2s warm-up | Before | 2 | 596.8 | 560.7–633.0 | — |
| save / smooth · 1920×1080 · 10s + 2s warm-up | After | 2 | 713.8 | 705.6–722.0 | +19.6% |
| voxelize / smooth · 1920×1080 · 10s + 2s warm-up | Before | 2 | 697.3 | 695.8–698.7 | — |
| voxelize / smooth · 1920×1080 · 10s + 2s warm-up | After | 2 | 727.8 | 722.6–733.0 | +4.4% |

## Frame rate

| Route | Build | 1% low | 0.1% low | Worst second | Worst impact FPS |
|---|---|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 10s + 2s warm-up | Before | 61.6 | 14.5 | 136.0 | 145.9 |
| collapse / smooth · 1920×1080 · 10s + 2s warm-up | After | 145.3 | 88.9 | 419.0 | 429.2 |
| debris / smooth · 1920×1080 · 10s + 2s warm-up | Before | 82.0 | 18.2 | 261.0 | 428.9 |
| debris / smooth · 1920×1080 · 10s + 2s warm-up | After | 129.1 | 83.6 | 465.0 | 523.5 |
| edit / smooth · 1920×1080 · 10s + 2s warm-up | Before | 122.5 | 45.8 | 419.0 | — |
| edit / smooth · 1920×1080 · 10s + 2s warm-up | After | 255.6 | 208.3 | 662.0 | — |
| save / smooth · 1920×1080 · 10s + 2s warm-up | Before | 147.6 | 68.1 | 358.0 | — |
| save / smooth · 1920×1080 · 10s + 2s warm-up | After | 253.1 | 169.5 | 565.0 | — |
| voxelize / smooth · 1920×1080 · 10s + 2s warm-up | Before | 128.8 | 56.1 | 573.0 | — |
| voxelize / smooth · 1920×1080 · 10s + 2s warm-up | After | 111.1 | 81.1 | 619.0 | — |

## Frame time in milliseconds

| Route | Build | p50 | p95 | p99 | p99.9 | Max | GPU p50 | GPU p99 | Render CPU p50 |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 10s + 2s warm-up | Before | 1.75 | 5.05 | 7.39 | 46.94 | 143.71 | 1.08 | 2.64 | 0.78 |
| collapse / smooth · 1920×1080 · 10s + 2s warm-up | After | 1.65 | 4.28 | 5.58 | 9.99 | 12.88 | 1.01 | 2.08 | 0.77 |
| debris / smooth · 1920×1080 · 10s + 2s warm-up | Before | 1.64 | 4.27 | 5.77 | 46.81 | 64.91 | 1.03 | 2.62 | 0.73 |
| debris / smooth · 1920×1080 · 10s + 2s warm-up | After | 1.62 | 3.90 | 5.65 | 10.90 | 13.49 | 0.99 | 2.05 | 0.75 |
| edit / smooth · 1920×1080 · 10s + 2s warm-up | Before | 1.26 | 4.33 | 5.35 | 7.25 | 240.83 | 0.80 | 1.80 | 0.38 |
| edit / smooth · 1920×1080 · 10s + 2s warm-up | After | 1.26 | 2.71 | 3.57 | 4.45 | 8.12 | 0.79 | 1.53 | 0.43 |
| save / smooth · 1920×1080 · 10s + 2s warm-up | Before | 1.35 | 3.66 | 5.36 | 7.55 | 47.20 | 0.84 | 2.07 | 0.42 |
| save / smooth · 1920×1080 · 10s + 2s warm-up | After | 1.29 | 2.51 | 3.45 | 4.53 | 12.48 | 0.76 | 1.53 | 0.44 |
| voxelize / smooth · 1920×1080 · 10s + 2s warm-up | Before | 1.21 | 2.76 | 4.16 | 11.95 | 49.51 | 0.79 | 1.50 | 0.40 |
| voxelize / smooth · 1920×1080 · 10s + 2s warm-up | After | 1.20 | 2.61 | 3.87 | 11.30 | 16.31 | 0.83 | 1.49 | 0.40 |

## Streaming and stalls

| Route | Build | Blocks/s | Meshes/s | Peak district queue | Slow frames |
|---|---|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 10s + 2s warm-up | Before | — | — | — | 13.0 |
| collapse / smooth · 1920×1080 · 10s + 2s warm-up | After | 0.0 | 0.0 | 22.0 | 0.0 |
| debris / smooth · 1920×1080 · 10s + 2s warm-up | Before | — | — | — | 11.0 |
| debris / smooth · 1920×1080 · 10s + 2s warm-up | After | 0.0 | 0.0 | 7.0 | 0.0 |
| edit / smooth · 1920×1080 · 10s + 2s warm-up | Before | — | — | — | 2.0 |
| edit / smooth · 1920×1080 · 10s + 2s warm-up | After | 0.0 | 0.0 | 1.0 | 0.0 |
| save / smooth · 1920×1080 · 10s + 2s warm-up | Before | — | — | — | 3.0 |
| save / smooth · 1920×1080 · 10s + 2s warm-up | After | 0.0 | 0.0 | 1.0 | 0.0 |
| voxelize / smooth · 1920×1080 · 10s + 2s warm-up | Before | — | — | — | 3.0 |
| voxelize / smooth · 1920×1080 · 10s + 2s warm-up | After | 0.0 | 0.0 | 0.0 | 0.0 |

## Sampled resources

| Route | Build | CPU % | GPU % | Peak RSS MiB | Peak video MiB | Draws | Visible primitives | Peak blocks |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 10s + 2s warm-up | Before | 9.3 | 61.5 | 800.1 | 112.8 | 1,511 | 668,846.5 | 1,706 |
| collapse / smooth · 1920×1080 · 10s + 2s warm-up | After | 5.3 | 60.0 | 844.5 | 111.9 | 1,518 | 670,709.5 | 1,706 |
| debris / smooth · 1920×1080 · 10s + 2s warm-up | Before | 8.6 | 63.0 | 748.0 | 111.0 | 1,484 | 654,076.5 | 1,706 |
| debris / smooth · 1920×1080 · 10s + 2s warm-up | After | 5.6 | 60.0 | 776.4 | 111.5 | 1,483 | 655,971.5 | 1,706 |
| edit / smooth · 1920×1080 · 10s + 2s warm-up | Before | 6.1 | 61.0 | 712.3 | 90.3 | 804 | 414,132 | 1,658 |
| edit / smooth · 1920×1080 · 10s + 2s warm-up | After | 6.3 | 66.0 | 658.0 | 90.4 | 800 | 414,306 | 1,658 |
| save / smooth · 1920×1080 · 10s + 2s warm-up | Before | 8.0 | 64.0 | 626.1 | 90.2 | 784 | 408,241 | 1,658 |
| save / smooth · 1920×1080 · 10s + 2s warm-up | After | 4.5 | 64.0 | 646.5 | 90.2 | 783.5 | 408,241 | 1,658 |
| voxelize / smooth · 1920×1080 · 10s + 2s warm-up | Before | 8.7 | 67.0 | 650.5 | 87.9 | 776 | 395,160 | 1,642 |
| voxelize / smooth · 1920×1080 · 10s + 2s warm-up | After | 9.2 | 69.0 | 696.8 | 87.6 | 776 | 395,165 | 1,642 |

## Work completed

| Route | Build | Cuts | Repairs | Publish p95 ms | Support cuts | Waves | Peak bodies | Debris cuts | Saves | Reloads | Models |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| collapse / smooth · 1920×1080 · 10s + 2s warm-up | Before | 0 | 0 | — | 30 | 3 | 64 | 0 | 0 | 0 | 0 |
| collapse / smooth · 1920×1080 · 10s + 2s warm-up | After | 0 | 0 | — | 30 | 3 | 64 | 0 | 0 | 0 | 0 |
| debris / smooth · 1920×1080 · 10s + 2s warm-up | Before | 0 | 0 | — | 20 | 2 | 64 | 24 | 0 | 0 | 0 |
| debris / smooth · 1920×1080 · 10s + 2s warm-up | After | 0 | 0 | — | 20 | 2 | 64 | 25.5 | 0 | 0 | 0 |
| edit / smooth · 1920×1080 · 10s + 2s warm-up | Before | 97 | 97 | 39.84 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| edit / smooth · 1920×1080 · 10s + 2s warm-up | After | 99 | 98 | 22.70 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| save / smooth · 1920×1080 · 10s + 2s warm-up | Before | 49 | 0 | 72.10 | 0 | 0 | 0 | 0 | 49 | 49 | 0 |
| save / smooth · 1920×1080 · 10s + 2s warm-up | After | 61.5 | 0 | 34.45 | 0 | 0 | 0 | 0 | 61.5 | 61.5 | 0 |
| voxelize / smooth · 1920×1080 · 10s + 2s warm-up | Before | 23 | 0 | 810.11 | 0 | 0 | 0 | 0 | 0 | 0 | 23 |
| voxelize / smooth · 1920×1080 · 10s + 2s warm-up | After | 53.5 | 0 | 346.71 | 0 | 0 | 0 | 0 | 0 | 0 | 53.5 |

Sampled CPU, GPU and draw values use the per-run median. Peak memory, blocks and bodies use per-run maxima. Raw trial values are available in [runs.csv](runs.csv).
