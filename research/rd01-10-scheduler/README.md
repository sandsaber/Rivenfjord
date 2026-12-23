# R&D 1.10 · Dynamic CPU and GPU surface scheduling

**Decision.** Keep automatic routing opt-in. The scheduler ran both
publishers, rejected late results and recovered from a simulated loss
of GPU availability on all three devices. It did not consistently
match the best fixed policy. On the largest grid the A16 favoured CPU.
S26 Ultra had a slightly better median on GPU and a lower P95 on CPU.
The Mac largely followed display cadence.

## Frame intervals

Milliseconds per frame. Each entry gives **median / P95** including
initial exploration. The tests rebuild the current surface every frame.
They do not measure a server tick or ordinary gameplay with cached meshes.

| Device | Grid | CPU only | GPU only | Automatic |
| --- | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 32³ | 8.30 / 9.05 | 8.32 / 9.39 | 8.33 / 9.00 |
| Mac M5 Pro | 64³ | 8.33 / 9.07 | 8.33 / 8.92 | 8.34 / 8.91 |
| Mac M5 Pro | 128³ | 8.34 / 8.78 | 8.35 / 8.73 | 8.33 / 8.93 |
| Galaxy A16 | 32³ | 21.82 / 23.01 | 21.93 / 22.87 | 21.71 / 23.40 |
| Galaxy A16 | 64³ | 22.22 / 32.95 | 22.26 / 33.23 | 22.25 / 33.01 |
| Galaxy A16 | 128³ | 26.42 / 36.19 | 33.11 / 40.77 | 28.43 / 39.38 |
| Galaxy S26 Ultra | 32³ | 8.34 / 8.71 | 8.31 / 8.76 | 8.32 / 8.65 |
| Galaxy S26 Ultra | 64³ | 8.32 / 8.81 | 8.33 / 8.75 | 8.35 / 9.03 |
| Galaxy S26 Ultra | 128³ | 8.52 / 9.25 | 8.38 / 12.17 | 8.47 / 13.98 |

## Decisions on the 128³ grid

| Device | CPU | GPU upload | GPU reuse | Backend changes | Median request call |
| --- | ---: | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 12 | 18 | 114 | 3 | 9 µs |
| Galaxy A16 | 107 | 7 | 30 | 7 | 30 µs |
| Galaxy S26 Ultra | 108 | 6 | 30 | 6 | 3 µs |

A preliminary policy kept sampling the upload route even after slow
resident frames. On A16 at 128³ it changed backends 24 times in 144
requests. The revised policy changed 7 times. Its median dropped from
29.63 to 28.43 ms, while P95 rose from 37.36 to 39.38 ms. These are
separate trials on the same fixtures, so they cannot isolate the effect
of tuning from changes in load. Only the final trials enter the tables.

The S26 Ultra chose CPU again at request 17 in all three large-grid
runs. Returning to CPU can require reallocating the instance buffer
when the face count changes. At 128³ the median difference in host
time on a matching switch back to CPU was +12.38 ms on A16 and
+13.17 ms on S26 Ultra. These are just three observations per phone.
They compare the automatic request with the same tick, grid, order
and path in the fixed run. This includes other timing variation.
A switch to GPU in the middle of a revision often needs an upload
where the fixed GPU path already has data. Those calls have no direct
match and are excluded.

The next experiment should measure both the cost of switching and
the time a decision stays useful during longer sessions. Revisit
stale estimates after a change in load. Keep the CPU and GPU controls
and vary edit frequency before selecting defaults.

## Routing rules

One [scheduler](../../rust/voxel-core/src/destruction/scheduler.rs)
owns the history and GPU residency of one fixed-size surface. The
[Godot class](../../doc/source/fracture.md#schedule-visual-surface-rebuilds)
wraps it for the main thread. The scheduler has no device list.
Use a separate instance for each grid. The paths are the
[R&D 1.9](../rd01-9-direct/README.md) CPU reference, a GPU rebuild
with a full field upload, and a GPU rebuild reusing the last successfully
uploaded revision. Changing revision always requires another upload
before reuse.

1. Reject a negative or superseded revision. Every accepted request
   supersedes its predecessor, even at the same revision. If an
   outstanding GPU write might replace the input buffer, forget the
   resident revision. A stale completion cannot publish or change the
   estimates.
2. Use CPU when the caller says the GPU path is unavailable. Otherwise
   fixed policies select their requested backend. In automatic mode
   avoid a queue that trails the other by at least the frame budget.
3. Learn from the first four CPU observations. Sample the applicable
   GPU path until it has four observations. One upload observation
   suffices once the resident path has four.
4. For each path take separate upper medians of host time and frame
   interval over its last nine observations. For a fresh upload,
   also use the resident frame estimate as a lower bound once learned.
   This discourages a switch for one cheap submission followed by slow
   frames. There is no periodic resampling of an idle backend.
5. Score each candidate by the maximum of its predicted frame, host
   time and the current viewport time, plus its queue estimate.
   If both fit the budget, add one eighth of each candidate's host
   time to favour more main-thread headroom. Keep the current backend
   within 2% of the lower score or 100 µs, whichever is larger.

These constants are experimental. A stream that changes grid size,
renderer or buffer ownership should start with a fresh scheduler.
The owner still orders device writes and checks the ticket before
making a result visible. Invalidating a ticket cannot cancel a dispatch
already issued to the device.

## What was measured

The [scene](../../rust/demo/tools/scheduler_lab.gd) keeps two output
buffers ready, one for each backend. Only the selected backend rebuilds
on a request. Keeping both avoids pipeline startup during a switch and
uses additional memory. The field starts on CPU. The shader, materials,
1280 × 720 viewport and 24 × side² GPU face capacity match R&D 1.9.

- Each policy requests 48 complete rebuilds per size. Every eight
  requests a new revision selects the intact castle, a tower breach or a
  cutaway, cycling twice. Repeated rebuilds of the same revision isolate
  reuse cost. A real game could skip them entirely when the mesh is valid.
- Each process visits 32³, 64³ and 128³ in order. The three processes
  rotate policies ABC, BCA and CAB. A forces CPU, B forces GPU and C
  selects automatically. Each policy starts with eight publisher warm-up
  frames and an empty timing history. The automatic path's initial
  exploration counts toward its reported cost.
- The budget is 16,667 µs. CPU work runs immediately on the main thread
  with no extra CPU queue. GPU delay measures time to enter the render
  callback. The next request uses that observation, halved after each
  CPU request. It cannot measure outstanding work inside the GPU.
  The viewport meter supplies recent draw time, which can lag an edit.
- [Batch measurements](batches.csv) include host time from decision
  through submission, the request call alone, the interval between
  successive post-draw signals, viewport time and both predicted and
  observed queue delays. All times are microseconds. The interval
  includes pacing and other scene work. It excludes display scanout.
  Host work overlaps device work. Peak FPS cannot be inferred by
  inverting the host column.
- The independent [reporter](../../rust/scripts/physics/scheduler_report.py)
  recomputes every decision from earlier observations and the logged
  queue and viewport inputs. It checks revision ownership, transitions
  and coverage. Within each device, grid and policy there are 144
  samples. P95 uses nearest rank. Short sequences can be sensitive to
  warm-up, display cadence and thermal state.
- After timing, six [pressure probes](pressure.csv) per grid and process
  alternate synthetic 50 ms GPU and CPU queue estimates. These exercise
  actual switches without sleeping or adding synthetic time to the
  frame statistics. Separate guards supersede a pending ticket, reject
  stale work, force a CPU fallback with the availability flag off and
  check a fresh upload against every CPU face after recovery. They test
  the routing contract without provoking device loss.
- The movie replays the three ABC decisions for each tick after all
  measurements. It shows every second camera tick and labels the route
  for each request. The [image check](geometry.csv) compares 24 frames
  of each GPU and automatic replay to the matched CPU frames per grid
  and device. The two error columns are the worst mean absolute RGB
  differences over a central 420 × 380 crop on a 0–255 scale. JPEG and
  animated water can change pixels. The frame labels in the movie use
  the medians across all three orders.

## Reproduce

From `rust/`, verify the rules and replay the recorded choices.

```sh
cargo test --locked -p voxel-core --lib destruction::scheduler
python3 -m unittest discover -s scripts/tests -p test_scheduler_report.py
python3 scripts/physics/scheduler_report.py ../research/rd01-10-scheduler
```

For fresh runs use the [release build setup](../rd01-1-adaptive/README.md#reproduce).
The experiment used Godot 4.8 on Mac and the 4.7.1 Android exporter.
Keep the display awake and free of competing GPU work. Set `GLSLC`
or put `glslc` on PATH. The runner injects the same shader compiled
with `-O0` into disposable projects. Set `GODOT_ANDROID`,
`A16_DEVICE` and `S26_DEVICE` locally. Use fresh test installs.
The reporter needs Pillow for captures, plus FFmpeg and Arial or font
paths in `RV_FONT` and `RV_BOLD` for the movie.

```bash
set -e
out=$(mktemp -d)
lab=scripts/physics/scheduler_lab.py
scheduler_trials() {
    local folder="$out/$1"
    shift
    python3 "$lab" "$folder/abc" "$@" --trial abc --film
    for order in bca cab; do
        python3 "$lab" "$folder/$order" "$@" --trial "$order"
    done
}
scheduler_trials Mac
python3 "$lab" "$out/probe.apk" --export --godot "$GODOT_ANDROID"
scheduler_phone() (
    set -e
    local device="$2"
    adb -s "$device" install "$out/probe.apk"
    trap 'adb -s "$device" uninstall org.rivenfjord.schedulerlab' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall org.rivenfjord.schedulerlab' EXIT
    scheduler_trials "$1" --device "$device"
)
scheduler_phone A16 "$A16_DEVICE"
scheduler_phone S26 "$S26_DEVICE"
python3 scripts/physics/scheduler_report.py "$out" --save "$out/tables" \
    --movie "$out/comparison.mp4"
```
