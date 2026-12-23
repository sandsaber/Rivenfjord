# R&D 1.7 · Adaptive cut uploads and GPU time

**Decision.** Leave reduction off by default. For persistent cube meshes
that share geometry across many instances, try adaptive reduction first.
It kept 87.3% of the triangle savings with 39 of 80 replacements. Full
deferred reduction still had the lowest median GPU cost for the dense
Mac and A16 views. The S26 Ultra results varied too much to recommend
either policy for GPU speed alone.

## GPU cost

Viewport milliseconds per rendered frame. Each entry is the median of
12 window medians. Original keeps the first mesh. Deferred uploads every
smaller tile after edits stop. Adaptive filters the replacements and
paces the uploads. The last two columns count blocks in which the named
policy beat the original.

| Device | Panels | Original | Deferred | Adaptive | Deferred wins | Adaptive wins |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 1 | 0.339 | 0.333 | 0.338 | 12 | 10 |
| Mac M5 Pro | 16 | 1.007 | 0.962 | 0.976 | 12 | 12 |
| Galaxy A16 | 1 | 16.830 | 16.709 | 16.766 | 11 | 10 |
| Galaxy A16 | 16 | 38.728 | 37.692 | 37.878 | 12 | 12 |
| Galaxy S26 Ultra | 1 | 5.545 | 5.523 | 5.516 | 9 | 9 |
| Galaxy S26 Ultra | 16 | 6.678 | 6.665 | 6.683 | 7 | 7 |

The dense A16 view saved a median 0.827 ms per frame with adaptive
reduction and 1.028 ms with full reduction in paired comparisons.
These are medians of differences within blocks. Subtracting the column
medians can give a different value. The single-panel Mac difference
for adaptive was only about one microsecond. The S26 Ultra had timing
swings larger than the typical difference between policies.

## Cost of replacing meshes

Median main-thread polling and assignment time in milliseconds per
four cuts, including calls with no ready mesh. Peak is the slowest
single adaptive poll across all 12 timed sequences. The last column
comes from the separate filmed run.

| Device | Deferred | Adaptive | Reduction | Adaptive peak | Over 1.5 ms | Filmed peak |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 2.436 | 1.411 | 42.1% | 0.222 | 0/168 | 0.323 |
| Galaxy A16 | 31.491 | 18.035 | 42.7% | 19.565 | 24/373 | 1.328 |
| Galaxy S26 Ultra | 16.387 | 8.381 | 48.9% | 2.351 | 15/306 | 0.913 |

In a preliminary A16 run with only the native timer and a shared
deadline, 50 of 183 polls took over 1.5 ms. Estimating the next tile
cost reduced that count to 24 and spread the work over 373 polls.
The sample maximum remained close to 20 ms. The test cannot separate
a rendering stall from scheduling delays inside a poll. A follow-up
should trace long calls before tightening the limit.

As a rough comparison, divide the median main-thread polling cost of
the star alone by its paired GPU saving per frame. Count a result only
when at least 10 of 12 blocks agree on the direction. This is a
descriptive threshold. The 16 copies share one set of uploads.

| Device | Panels | Deferred frames | Adaptive frames |
| --- | ---: | ---: | ---: |
| Mac M5 Pro | 1 | 180 | 612 |
| Mac M5 Pro | 16 | 25 | 20 |
| Galaxy A16 | 1 | 124 | 159 |
| Galaxy A16 | 16 | 13 | 9 |

These are equivalent amounts of measured work. CPU and GPU can run
concurrently. The ratio excludes worker time and the first upload.
It cannot predict FPS or a break-even point for a different scene.
On the A16, 16 copies still took nearly 38 ms of viewport GPU time.
All nine films had 23 of 26 pieces clear the wall.

## Selection and frame budget

The [cut worker](../../rust/voxel-core/src/destruction/publication.rs)
can skip a tile before enqueueing when even removing its entire
interior cannot meet the threshold. Adaptive mode retains only cube
tiles. It skips smooth surfaces because the timber fixture in
[R&D 1.6](../rd01-6-punch/README.md) had no eligible patches. Other
smooth meshes could behave differently. Among retained tiles the
worker requires savings of at least 48 triangles and 8% of the tile,
including exterior surfaces. Both thresholds come from a pilot on
these panels. They need validation on other workloads.

| Four cuts | Later uploads | Triangles removed | Logical bytes submitted |
| --- | ---: | ---: | ---: |
| Original | 0 | 0 | 0 |
| Deferred | 80 | 7,776 | 18,717,312 |
| Adaptive | 39 | 6,792 | 12,574,848 |

The [main thread](../../rust/demo/tools/punch_lab.gd) waits 40 ticks
after the last edit in the film. Both reduction policies allow up to
four replacements per update. Adaptive also shares 1,500 µs across the
wall and all fragments. The native call reserves the duration of its
previous upload before starting another. The [shared budget](../../rust/demo/addons/rivenfjord/cut_upload_budget.gd)
includes assignment to the Godot view. Its initial estimate is half
the budget. Each observed upload batch updates the estimate to the
larger of 90% of the previous estimate and 125% of the mean tile cost
in that batch. The first ready tile can always make progress while
time remains. One upload cannot be interrupted.

## Measurement protocol

The [probe](../../rust/demo/tools/budget_lab.gd) uses three separate
runs for timing, GPU measurement and filming.

- [CPU](costs.csv). Each policy processes a star, two successive diagonal
  cuts and a timber zigzag. Six sequences run in each of two processes
  per policy in forward and reverse order. The 432 rows record microseconds,
  counts and logical bytes. Mac runs headless for this step. Android
  runs the exported app. Polls skip the quiet interval and sleep 0.5 ms
  between unfinished calls outside the timer. The second diagonal stroke
  supersedes the first wall mesh. The CSV charges shared polling to that
  second stroke. `interim` counts the superseded triangles. Only adaptive
  runs count overruns.
- [GPU](gpu.csv). Godot measures the 1280 × 720 viewport with
  `viewport_get_measured_render_time_gpu` in milliseconds. There is no
  capture or readback during timing. Each policy uses the same fixed
  camera and star cut, with the pieces pulled forward to expose the cut.
  One panel uses mesh instances. A 4 × 4 grid uses MultiMesh instances
  with shared mesh resources at quarter scale. Each density starts with
  36 warm-up frames. All six policy orders run twice. Each window skips
  eight frames after switching visibility, then takes 16 readings.
  The 216 windows contain 3,456 samples. The [reporter](../../rust/scripts/physics/budget_report.py)
  verifies the change in visible primitive count against the number of
  copies times the measured triangle savings. It also checks the GPU
  meshes against the corresponding CPU results.
- [Film](contacts.csv). The guided Jolt punch runs at 60 Hz with the
  same 15 mm contact inset in all policies. The movie shows every other
  tick at half speed with brief holds. The labels use separate timing
  runs. The reporter checks delta hashes across all policies and devices
  and mesh array hashes within each policy. An additional one-microsecond
  probe checks progress and order against an unlimited drain.

## Reproduce

From `rust/`, verify the tables and tests.

```sh
python3 scripts/physics/budget_report.py ../research/rd01-7-budget
python3 -m unittest discover -s scripts/tests -p test_budget_report.py
cargo test --locked -p voxel-core --test destruction_slice
```

Use the [build setup](../rd01-1-adaptive/README.md#reproduce) for both
release extensions. These runs used Godot 4.8 on Mac and the 4.7.1 Android
exporter. Set `GODOT_ANDROID` and the two local adb selectors. Use devices
without an existing Budget Lab install. The movie needs Pillow, FFmpeg
and Arial or font paths in `RV_FONT` and `RV_BOLD`. Keep the display on
and the GPU free of competing workloads. We captured the A16 film
first after a USB interruption. The other devices ran GPU windows
first. Compare policies within each device. Thermal state can vary.

```bash
set -e
out=$(mktemp -d)
lab=scripts/physics/budget_lab.py
run_budget_trials() {
    local folder="$out/$1"
    shift
    if [[ $folder == "$out/A16" ]]; then
        python3 "$lab" "$folder/film" "$@" --film
    fi
    python3 "$lab" "$folder/gpu" "$@" --trial gpu
    python3 "$lab" "$folder/ABC" "$@"
    for policy in adaptive deferred raw; do
        python3 "$lab" "$folder/CBA" "$@" --trial "$policy"
    done
    if [[ $folder != "$out/A16" ]]; then
        python3 "$lab" "$folder/film" "$@" --film
    fi
}
run_budget_trials Mac
python3 "$lab" "$out/probe.apk" --export --godot "$GODOT_ANDROID"
run_budget_phone() {
    adb -s "$2" install "$out/probe.apk"
    adb -s "$2" reverse --no-rebind tcp:42910 tcp:42910
    run_budget_trials "$1" --device "$2"
    adb -s "$2" reverse --remove tcp:42910
    adb -s "$2" uninstall org.rivenfjord.budgetlab
}
run_budget_phone A16 "$A16_DEVICE"
run_budget_phone S26 "$S26_DEVICE"
python3 scripts/physics/budget_report.py "$out" --save "$out/tables" \
    --movie "$out/comparison.mp4"
```
