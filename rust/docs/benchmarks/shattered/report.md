# Shattered Coast benchmark

AMD Radeon 8060S Graphics (RADV STRIX_HALO) · Godot 4.7.2-stable (arch_linux)

**Uncontrolled desktop load.** These trials did not check for competing Godot processes.

Rows show the median of repeat measurements. The worst second and worst impact show the lowest value across all trials. Maxima and peaks are the largest observed. Slow frames count intervals above 16.67 ms across all repeats. Missing counters appear as a dash. Frame times include stalls. Low FPS values use the mean duration of the slowest frames.

![FPS by route](throughput.svg)

![Frame timings](latency.svg)

## Repeat range

| Route | Build | Runs | FPS | Min–max | Change |
|---|---|---:|---:|---:|---:|
| collapse / blocky · 1920×1080 · 16s + 2s warm-up | After | 2 | 460.9 | 460.1–461.7 | — |
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | After | 2 | 470.8 | 457.0–484.6 | — |
| collapse / smooth · 2560×1440 · 16s + 2s warm-up | After | 2 | 345.6 | 329.6–361.7 | — |
| collapse / smooth · 3840×2160 · 16s + 2s warm-up | After | 2 | 206.3 | 203.2–209.3 | — |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | After | 2 | 480.2 | 465.3–495.1 | — |
| edit / blocky · 1920×1080 · 16s + 2s warm-up | After | 2 | 646.1 | 607.9–684.2 | — |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | After | 2 | 697.1 | 687.3–706.9 | — |
| edit / smooth · 2560×1440 · 16s + 2s warm-up | After | 2 | 460.0 | 454.1–465.8 | — |
| edit / smooth · 3840×2160 · 16s + 2s warm-up | After | 2 | 269.2 | 256.0–282.4 | — |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | After | 2 | 678.2 | 647.7–708.7 | — |
| explore / smooth · 2560×1440 · 16s + 2s warm-up | After | 2 | 598.6 | 580.4–616.8 | — |
| explore / smooth · 3840×2160 · 16s + 2s warm-up | After | 2 | 321.1 | 313.8–328.4 | — |
| legacy · 1920×1080 · 60s + 1s warm-up | Before | 2 | 937.1 | 921.3–952.8 | — |
| legacy · 1920×1080 · 60s + 1s warm-up | After | 1 | 839.1 | 839.1–839.1 | -10.4% |
| legacy · 2560×1440 · 60s + 1s warm-up | Before | 2 | 714.2 | 688.9–739.6 | — |
| legacy · 2560×1440 · 60s + 1s warm-up | After | 1 | 659.8 | 659.8–659.8 | -7.6% |
| legacy · 3840×2160 · 60s + 1s warm-up | Before | 2 | 414.0 | 413.0–415.0 | — |
| legacy · 3840×2160 · 60s + 1s warm-up | After | 1 | 393.8 | 393.8–393.8 | -4.9% |
| save / smooth · 1920×1080 · 16s + 2s warm-up | After | 2 | 653.9 | 632.9–675.0 | — |
| stream / smooth · 1920×1080 · 16s + 2s warm-up | After | 2 | 1036.4 | 994.5–1078.3 | — |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | After | 2 | 637.3 | 618.9–655.6 | — |

## Frame rate

| Route | Build | 1% low | 0.1% low | Worst second | Worst impact FPS |
|---|---|---:|---:|---:|---:|
| collapse / blocky · 1920×1080 · 16s + 2s warm-up | After | 123.1 | 73.6 | 363.0 | 365.6 |
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | After | 127.2 | 82.0 | 348.0 | 350.7 |
| collapse / smooth · 2560×1440 · 16s + 2s warm-up | After | 108.9 | 66.1 | 257.0 | 296.7 |
| collapse / smooth · 3840×2160 · 16s + 2s warm-up | After | 67.7 | 50.1 | 133.0 | 160.7 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | After | 113.3 | 76.1 | 234.0 | 319.2 |
| edit / blocky · 1920×1080 · 16s + 2s warm-up | After | 217.1 | 102.2 | 517.0 | — |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | After | 238.0 | 165.1 | 494.0 | — |
| edit / smooth · 2560×1440 · 16s + 2s warm-up | After | 148.1 | 72.9 | 415.0 | — |
| edit / smooth · 3840×2160 · 16s + 2s warm-up | After | 125.0 | 89.7 | 164.0 | — |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | After | 229.5 | 105.6 | 486.0 | — |
| explore / smooth · 2560×1440 · 16s + 2s warm-up | After | 193.0 | 87.8 | 432.0 | — |
| explore / smooth · 3840×2160 · 16s + 2s warm-up | After | 113.2 | 75.1 | 203.0 | — |
| legacy · 1920×1080 · 60s + 1s warm-up | Before | — | — | 438.0 | — |
| legacy · 1920×1080 · 60s + 1s warm-up | After | — | — | 558.0 | — |
| legacy · 2560×1440 · 60s + 1s warm-up | Before | — | — | 437.0 | — |
| legacy · 2560×1440 · 60s + 1s warm-up | After | — | — | 421.0 | — |
| legacy · 3840×2160 · 60s + 1s warm-up | Before | — | — | 264.0 | — |
| legacy · 3840×2160 · 60s + 1s warm-up | After | — | — | 249.0 | — |
| save / smooth · 1920×1080 · 16s + 2s warm-up | After | 215.9 | 161.1 | 283.0 | — |
| stream / smooth · 1920×1080 · 16s + 2s warm-up | After | 206.7 | 115.5 | 514.0 | — |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | After | 88.0 | 61.0 | 401.0 | — |

## Frame time in milliseconds

| Route | Build | p50 | p95 | p99 | p99.9 | Max | GPU p50 | GPU p99 | Render CPU p50 |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| collapse / blocky · 1920×1080 · 16s + 2s warm-up | After | 1.74 | 4.37 | 6.00 | 11.24 | 18.90 | 1.01 | 2.01 | 0.81 |
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | After | 1.68 | 4.39 | 5.93 | 10.55 | 15.50 | 1.06 | 2.11 | 0.76 |
| collapse / smooth · 2560×1440 · 16s + 2s warm-up | After | 2.38 | 5.65 | 7.18 | 12.25 | 27.31 | 1.44 | 2.97 | 1.01 |
| collapse / smooth · 3840×2160 · 16s + 2s warm-up | After | 3.89 | 8.43 | 12.34 | 17.66 | 31.79 | 2.72 | 4.63 | 1.50 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | After | 1.64 | 4.32 | 6.91 | 11.79 | 17.06 | 1.04 | 2.84 | 0.74 |
| edit / blocky · 1920×1080 · 16s + 2s warm-up | After | 1.35 | 2.89 | 3.65 | 6.54 | 24.42 | 0.79 | 1.50 | 0.45 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | After | 1.25 | 2.84 | 3.67 | 4.88 | 10.81 | 0.80 | 1.64 | 0.43 |
| edit / smooth · 2560×1440 · 16s + 2s warm-up | After | 1.74 | 4.22 | 5.44 | 9.02 | 33.47 | 1.24 | 1.96 | 0.59 |
| edit / smooth · 3840×2160 · 16s + 2s warm-up | After | 3.30 | 5.78 | 7.11 | 9.52 | 16.39 | 2.82 | 4.62 | 0.74 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | After | 1.39 | 2.27 | 3.02 | 6.48 | 57.35 | 0.82 | 1.56 | 0.46 |
| explore / smooth · 2560×1440 · 16s + 2s warm-up | After | 1.54 | 2.55 | 3.19 | 9.24 | 14.36 | 1.12 | 1.97 | 0.52 |
| explore / smooth · 3840×2160 · 16s + 2s warm-up | After | 2.89 | 4.99 | 6.26 | 12.18 | 16.15 | 2.32 | 3.72 | 0.59 |
| legacy · 1920×1080 · 60s + 1s warm-up | Before | 1.00 | 1.82 | 2.44 | 5.64 | 18.27 | 0.68 | 1.52 | — |
| legacy · 1920×1080 · 60s + 1s warm-up | After | 1.12 | 2.00 | 2.66 | 5.61 | 14.49 | 0.68 | 1.31 | — |
| legacy · 2560×1440 · 60s + 1s warm-up | Before | 1.28 | 2.44 | 3.15 | 8.16 | 18.21 | 1.09 | 1.82 | — |
| legacy · 2560×1440 · 60s + 1s warm-up | After | 1.44 | 2.57 | 3.26 | 7.55 | 18.60 | 1.04 | 1.82 | — |
| legacy · 3840×2160 · 60s + 1s warm-up | Before | 2.35 | 3.23 | 3.94 | 10.68 | 17.04 | 2.12 | 3.25 | — |
| legacy · 3840×2160 · 60s + 1s warm-up | After | 2.45 | 3.63 | 4.51 | 10.59 | 16.79 | 2.22 | 3.44 | — |
| save / smooth · 1920×1080 · 16s + 2s warm-up | After | 1.33 | 2.88 | 4.02 | 6.02 | 14.40 | 0.79 | 2.06 | 0.44 |
| stream / smooth · 1920×1080 · 16s + 2s warm-up | After | 0.81 | 1.91 | 3.09 | 7.23 | 19.44 | 0.52 | 1.35 | 0.18 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | After | 1.24 | 3.07 | 4.84 | 14.63 | 21.83 | 0.91 | 1.92 | 0.40 |

## Streaming and stalls

| Route | Build | Blocks/s | Meshes/s | Peak district queue | Slow frames |
|---|---|---:|---:|---:|---:|
| collapse / blocky · 1920×1080 · 16s + 2s warm-up | After | 0.0 | 0.0 | 22.0 | 2.0 |
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | After | 0.0 | 0.0 | 22.0 | 0.0 |
| collapse / smooth · 2560×1440 · 16s + 2s warm-up | After | 0.0 | 0.0 | 22.0 | 3.0 |
| collapse / smooth · 3840×2160 · 16s + 2s warm-up | After | 0.0 | 0.0 | 22.0 | 15.0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | After | 0.0 | 0.0 | 7.0 | 1.0 |
| edit / blocky · 1920×1080 · 16s + 2s warm-up | After | 0.0 | 0.0 | 1.0 | 2.0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | After | 0.0 | 0.0 | 1.0 | 0.0 |
| edit / smooth · 2560×1440 · 16s + 2s warm-up | After | 0.0 | 0.0 | 1.0 | 3.0 |
| edit / smooth · 3840×2160 · 16s + 2s warm-up | After | 0.0 | 0.0 | 1.0 | 0.0 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | After | 65.9 | 34.3 | 0.0 | 2.0 |
| explore / smooth · 2560×1440 · 16s + 2s warm-up | After | 87.9 | 46.1 | 0.0 | 0.0 |
| explore / smooth · 3840×2160 · 16s + 2s warm-up | After | 87.9 | 46.1 | 0.0 | 0.0 |
| legacy · 1920×1080 · 60s + 1s warm-up | Before | — | — | — | 2.0 |
| legacy · 1920×1080 · 60s + 1s warm-up | After | — | — | — | 0.0 |
| legacy · 2560×1440 · 60s + 1s warm-up | Before | — | — | — | 2.0 |
| legacy · 2560×1440 · 60s + 1s warm-up | After | — | — | — | 1.0 |
| legacy · 3840×2160 · 60s + 1s warm-up | Before | — | — | — | 1.0 |
| legacy · 3840×2160 · 60s + 1s warm-up | After | — | — | — | 1.0 |
| save / smooth · 1920×1080 · 16s + 2s warm-up | After | 0.0 | 0.0 | 1.0 | 0.0 |
| stream / smooth · 1920×1080 · 16s + 2s warm-up | After | 750.6 | 382.6 | 0.0 | 1.0 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | After | 0.0 | 0.0 | 0.0 | 7.0 |

## Sampled resources

| Route | Build | CPU % | GPU % | Peak RSS MiB | Peak video MiB | Draws | Visible primitives | Peak blocks |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| collapse / blocky · 1920×1080 · 16s + 2s warm-up | After | 5.3 | 59.5 | 870.8 | 111.9 | 1,525.5 | 673,785 | 1,706 |
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | After | 8.6 | 63.5 | 888.0 | 112.0 | 1,526 | 673,656 | 1,706 |
| collapse / smooth · 2560×1440 · 16s + 2s warm-up | After | 8.4 | 66.5 | 995.8 | 156.6 | 1,524 | 673,192 | 1,706 |
| collapse / smooth · 3840×2160 · 16s + 2s warm-up | After | 12.1 | 79.5 | 889.7 | 240.3 | 1,519 | 670,876.5 | 1,706 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | After | 8.2 | 63.5 | 810.8 | 111.9 | 1,472.5 | 648,924.5 | 1,706 |
| edit / blocky · 1920×1080 · 16s + 2s warm-up | After | 7.1 | 67.5 | 650.3 | 90.3 | 799.5 | 414,082 | 1,658 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | After | 6.1 | 66.0 | 652.3 | 90.2 | 800 | 414,262 | 1,658 |
| edit / smooth · 2560×1440 · 16s + 2s warm-up | After | 7.9 | 72.0 | 662.6 | 131.1 | 800 | 413,821 | 1,658 |
| edit / smooth · 3840×2160 · 16s + 2s warm-up | After | 12.7 | 91.5 | 639.8 | 224.8 | 799.5 | 413,991 | 1,658 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | After | 9.6 | 72.5 | 666.1 | 90.8 | 916 | 406,321.5 | 2,248 |
| explore / smooth · 2560×1440 · 16s + 2s warm-up | After | 6.3 | 85.5 | 675.4 | 133.1 | 917 | 403,484 | 2,058 |
| explore / smooth · 3840×2160 · 16s + 2s warm-up | After | 9.6 | 98.0 | 654.2 | 217.2 | 915 | 399,487 | 2,058 |
| legacy · 1920×1080 · 60s + 1s warm-up | Before | — | — | 605.9 | 80.8 | — | — | 2,376 |
| legacy · 1920×1080 · 60s + 1s warm-up | After | — | — | 676.3 | 91.9 | — | — | 2,376 |
| legacy · 2560×1440 · 60s + 1s warm-up | Before | — | — | 412.4 | 126.4 | — | — | 2,376 |
| legacy · 2560×1440 · 60s + 1s warm-up | After | — | — | 664.2 | 134.7 | — | — | 2,376 |
| legacy · 3840×2160 · 60s + 1s warm-up | Before | — | — | 421.7 | 209.9 | — | — | 2,376 |
| legacy · 3840×2160 · 60s + 1s warm-up | After | — | — | 681.4 | 219.0 | — | — | 2,376 |
| save / smooth · 1920×1080 · 16s + 2s warm-up | After | 7.9 | 69.0 | 654.6 | 90.1 | 783 | 408,211 | 1,658 |
| stream / smooth · 1920×1080 · 16s + 2s warm-up | After | 9.3 | 70.5 | 667.8 | 88.9 | 256.5 | 296,573.5 | 2,226 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | After | 13.1 | 72.0 | 722.0 | 87.9 | 772 | 395,120 | 1,642 |

## Work completed

| Route | Build | Cuts | Repairs | Publish p95 ms | Support cuts | Waves | Peak bodies | Debris cuts | Saves | Reloads | Models |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| collapse / blocky · 1920×1080 · 16s + 2s warm-up | After | 0 | 0 | — | 50 | 5 | 64 | 0 | 0 | 0 | 0 |
| collapse / smooth · 1920×1080 · 16s + 2s warm-up | After | 0 | 0 | — | 50 | 5 | 64 | 0 | 0 | 0 | 0 |
| collapse / smooth · 2560×1440 · 16s + 2s warm-up | After | 0 | 0 | — | 50 | 5 | 64 | 0 | 0 | 0 | 0 |
| collapse / smooth · 3840×2160 · 16s + 2s warm-up | After | 0 | 0 | — | 50 | 5 | 64 | 0 | 0 | 0 | 0 |
| debris / smooth · 1920×1080 · 16s + 2s warm-up | After | 0 | 0 | — | 30 | 3 | 64 | 38 | 0 | 0 | 0 |
| edit / blocky · 1920×1080 · 16s + 2s warm-up | After | 158 | 157 | 23.82 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| edit / smooth · 1920×1080 · 16s + 2s warm-up | After | 158 | 158 | 23.67 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| edit / smooth · 2560×1440 · 16s + 2s warm-up | After | 157 | 156 | 31.37 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| edit / smooth · 3840×2160 · 16s + 2s warm-up | After | 153.5 | 153.5 | 45.72 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| explore / smooth · 1920×1080 · 36s + 2s warm-up | After | 0 | 0 | — | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| explore / smooth · 2560×1440 · 16s + 2s warm-up | After | 0 | 0 | — | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| explore / smooth · 3840×2160 · 16s + 2s warm-up | After | 0 | 0 | — | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| legacy · 1920×1080 · 60s + 1s warm-up | Before | — | — | — | — | — | — | — | — | — | — |
| legacy · 1920×1080 · 60s + 1s warm-up | After | — | — | — | — | — | — | — | — | — | — |
| legacy · 2560×1440 · 60s + 1s warm-up | Before | — | — | — | — | — | — | — | — | — | — |
| legacy · 2560×1440 · 60s + 1s warm-up | After | — | — | — | — | — | — | — | — | — | — |
| legacy · 3840×2160 · 60s + 1s warm-up | Before | — | — | — | — | — | — | — | — | — | — |
| legacy · 3840×2160 · 60s + 1s warm-up | After | — | — | — | — | — | — | — | — | — | — |
| save / smooth · 1920×1080 · 16s + 2s warm-up | After | 96 | 0 | 35.27 | 0 | 0 | 0 | 0 | 96 | 96 | 0 |
| stream / smooth · 1920×1080 · 16s + 2s warm-up | After | 0 | 0 | — | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| voxelize / smooth · 1920×1080 · 16s + 2s warm-up | After | 85 | 0 | 336.56 | 0 | 0 | 0 | 0 | 0 | 0 | 85 |

Sampled CPU, GPU and draw values use the per-run median. Peak memory, blocks and bodies use per-run maxima. Raw trial values are available in [runs.csv](runs.csv).
