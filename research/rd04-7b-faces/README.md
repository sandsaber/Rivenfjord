# R&D 4.7b · Partial face publication

The renderer now has two opt-in alternatives to regenerating every
visible face. P sends merged ranges. H keeps the same incremental
geometry but switches to one full-prefix upload on large or fragmented
updates. This is a bounded experiment. The default renderer is unchanged.

## What reached the device

The [step table](steps.csv) records a single publication schedule
per arm and scene. The [report](../../rust/scripts/physics/face_report.py)
checks those commands across timing groups, devices and recordings.
Each count covers 24 steps, including the mid-fall reload.

| Scene | Arm | Generated | Tail moves | Writes | Bytes | Saved vs F |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Castle | F | 420,802 | 0 | 19 | 26,931,328 | — |
| Castle | P | 41,786 | 19,071 | 413 | 5,683,200 | 78.9% |
| Castle | H | 41,786 | 19,071 | 19 | 25,458,752 | 5.5% |
| Mine | F | 31,492 | 0 | 16 | 2,015,488 | — |
| Mine | P | 5,349 | 3,396 | 42 | 604,032 | 70.0% |
| Mine | H | 5,349 | 3,396 | 42 | 604,032 | 70.0% |

H selected the full prefix on 16 castle updates in addition to
mandatory growth and reload. It never triggered in the mine, so H
and P issued the same writes there. Differences between those mine
timings indicate run-to-run variation and selection overhead.

## Timing and decision

Keep F as the reference. No rendered comparison reached the
[prespecified gate](protocol.md). In the A16 castle H won 11 of
12 groups and reduced frame p95 by 7.17%. The median total saving
of 4.11% missed the required 5%. On S26 Ultra both alternatives
increased castle p95. The other scene showed little elapsed change.

The [summary](summary.csv) reports separate medians in milliseconds
and the median percentage saved within the [12 matched groups](paired.csv).
Positive savings favour the candidate. Positive changes in frame
p95 or opening time indicate regressions. Each timing process ran all
six orders once. Two processes per device give an engineering screen,
not a confidence interval. The phones reported thermal status 0 before
timing and capture. Mac thermal state was nominal before and after timing.

| Device | Scene | Arm | F ms | Arm ms | Saved | Wins | p95 change | Opening change |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Mac | castle | P | 196.76 | 196.77 | +0.06% | 9 | +0.35% | +0.28% |
| Mac | castle | H | 196.76 | 196.76 | -0.01% | 6 | +0.18% | +2.09% |
| Mac | mine | P | 197.58 | 197.62 | -0.02% | 6 | -1.65% | -0.11% |
| Mac | mine | H | 197.58 | 197.57 | -0.03% | 3 | -0.36% | -0.07% |
| A16 | castle | P | 649.53 | 609.82 | +4.08% | 9 | -7.90% | -1.34% |
| A16 | castle | H | 649.53 | 588.08 | +4.11% | 11 | -7.17% | +1.08% |
| A16 | mine | P | 452.16 | 452.65 | -0.50% | 4 | -4.48% | -0.07% |
| A16 | mine | H | 452.16 | 452.11 | +0.01% | 6 | -3.60% | -0.98% |
| S26 | castle | P | 195.29 | 197.77 | -1.97% | 4 | +10.65% | +0.59% |
| S26 | castle | H | 195.29 | 197.81 | -3.16% | 2 | +7.78% | -0.01% |
| S26 | mine | P | 193.62 | 193.63 | +0.04% | 6 | +0.41% | +2.37% |
| S26 | mine | H | 193.62 | 193.34 | -0.04% | 6 | +0.28% | +2.59% |

Median CPU durations in milliseconds for the whole replay, in F / P / H
order. The build column includes the Godot binding. The last column
measures CPU time in the render-thread callback. Do not add these
nested or overlapping clocks to the elapsed time.

| Device | Scene | Build and bridge | Pack and allocate | Enqueue | Buffer updates |
| --- | --- | ---: | ---: | ---: | ---: |
| Mac | castle | 11.00 / 4.69 / 5.03 | 8.05 / 8.29 / 8.52 | 0.59 / 0.34 / 0.56 | 0.47 / 0.24 / 0.44 |
| Mac | mine | 7.49 / 0.99 / 1.00 | 7.81 / 8.22 / 8.19 | 0.13 / 0.12 / 0.12 | 0.07 / 0.06 / 0.06 |
| A16 | castle | 86.48 / 40.95 / 45.92 | 35.37 / 32.04 / 37.48 | 10.69 / 4.59 / 10.18 | 8.93 / 3.20 / 8.50 |
| A16 | mine | 49.23 / 8.54 / 8.45 | 10.67 / 14.12 / 12.97 | 2.08 / 1.66 / 1.67 | 1.06 / 0.80 / 0.78 |
| S26 | castle | 40.78 / 20.80 / 22.28 | 3.46 / 2.82 / 3.93 | 2.56 / 1.30 / 2.71 | 2.29 / 1.02 / 2.40 |
| S26 | mine | 29.52 / 4.85 / 4.66 | 1.47 / 4.39 / 3.81 | 0.51 / 0.50 / 0.50 | 0.29 / 0.25 / 0.24 |

The castle cache reached about 3.21 MB of counted CPU storage and
the mine cache about 0.30 MB. In each scene the buffer grew once.
At most 7,212 castle slots and 793 mine slots were unused after a
publication. The live prefix had no holes.

## Visual and physical evidence

All three paths passed exact readback on Mac M5 Pro, Galaxy A16 and
Galaxy S26 Ultra. The physics state, exposure, material, water ledger,
gate and contact checks passed through both the collapse and reload.

Of [864 JPEG pairs](images.csv) against F, 854 were byte-identical.
Every castle pair matched. In the mine each alternative differed from
F in three A16 frames (400 decoded pixels in total per comparison,
maximum channel difference 13/255) and two S26 frames (67 pixels,
maximum 4/255). P and H matched each other throughout. A changed
slot order is one possible explanation. These captures do not identify
the cause. Keep the failed image checks in the decision.

## Implementation

Every [scene](../../rust/demo/tools/face_lab.gd) uses the [same commands](../../rust/demo/tools/grouping_trace.gd)
and independent change readers from [4.7](../rd04-7-grouping/README.md).
The two reservoirs and vertical grid motion keep the workload deterministic.
This experiment does not run Jolt or measure an entire streamed world.

The [face cache](../../rust/voxel-core/src/edition/grouping/publication.rs)
keeps the active prefix dense. A key combines the cell index with one
of six directions. A reverse map gives its slot. When a face disappears,
the last live record takes its slot and the reverse map changes before
processing the next edit. A shrink reduces the visible count. Unused
tail capacity holds no visible geometry. A finish-only edit can change
a record without changing its exposure.

A partial build visits cells whose masks changed and cells whose finish
changed. The cache sorts and deduplicates dirty slots after relocation.
It joins writes separated by up to 16 unchanged records. The adaptive
path sends the entire active prefix above 12 spans or at 60% coverage.
The same thresholds apply on every device. Growth creates a new
MultiMesh with at least the required capacity and 25% headroom over the
old capacity. Growth always writes the entire active prefix. Reload
discards the cache. An unconsumed dirty batch also forces reconstruction.
An idle step can leave a valid cache in place.

The [binding](../../rust/voxel-gdext/src/edit_journal.rs) copies the chosen
slices to Godot. The owner packs them into bytes, retains the MultiMesh
until the render-thread callback runs and resolves the buffer RID on
that thread. All three paths use the same draw resource policy, shader
and 64-byte layout. F regenerates all records and makes one active-prefix
write. The 4.7a baseline recreated the MultiMesh at each publication.
Compare the three arms within this experiment.

### How to interpret the clocks

Each process first reads back the active prefix after each step in a
separate audit. Each measured replay also verifies the initial buffer
outside its timer. The frame clock begins with the first world update
and ends after the final post-draw. It includes the mid-fall reload.
The opening response runs from edit acceptance to post-draw on castle
step 10 and mine step 11. Mac forces draws with VSync off. Android
waits for frame post-draw with display pacing.

The [runs](runs.csv) include these measurements.

- Build and bridge time includes record generation, cache maintenance
  and copying slices into Godot arrays. World step time also includes
  discovering affected masks for the incremental paths.
- Packing includes any MultiMesh allocation. Enqueue time includes
  changing the visible count. Render-thread time measures the CPU
  calls to update the device buffer. These timers can overlap.
- The [per-step counts](steps.csv) include submitted bytes and writes,
  regenerated records, tail moves, merged spans, growth and fallback.
  They exclude the initial upload, which has its own column in the
  runs. The peak cache estimate uses array capacities and the map's
  reported capacity times eight bytes per key/value pair. It omits
  control bytes, temporary storage, bindings, allocator and driver
  overhead. Map capacity can vary between otherwise identical runs.
- The GPU upload counters must equal the submitted ranges. They measure
  requested writes. No GPU timestamps or physical bus counters were
  collected. Post-draw does not imply a display fence.

### Correctness controls

The [Rust tests](../../rust/voxel-core/tests/face_publication.rs) check
removal, recolouring the relocated record, duplicate keys, growth,
empty prefixes, refill, stale requests, skipped publication, motion,
reload and dense rebuild. All 16 floats of every visible record must
match the reference by cell and direction. An exact match does not
require identical slot order. The GPU audit also checks the actual
visible count and compares the world with a dense solver that continues
through the reload. The [validator](../../rust/scripts/physics/face_lab.py)
rejects altered events, different remapping between P and H, incorrect
threshold decisions and missing writes.

The first Mac pilot exposed a redundant rebuild after idle steps. The
cache now tracks pending changes instead of treating every skipped
publication as stale. A regression test covers five quiet steps followed
by one recolour. That pilot and the final screen are outside confirmation.

### When should the renderer merge more writes?

A candidate cost rule for a future measurement uses N live records,
D records in k ranges after coalescing, a marginal call cost p and
a marginal record cost q. Prefer ranges when

$$
(k-1)p < (N-D)q.
$$

This rule assumes both choices already paid for coalescing, as in H.
Charge any extra preparation cost on the left if a selector can skip
it for the full upload. The switch is only a prediction under a linear
cost model. Replay totals confound record count, draw cost, call count,
allocation and driver pacing. They cannot identify p and q separately.
Vary one of N, D and k at a time, keeping the others fixed, then check
the rule on held-out scenes. Do not fit the promotion gate to this run.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-support/README.md#reproduce).
Build both release extensions first. The original runs used Godot 4.8
on Mac and the same Godot 4.7.1 Android APK on both phones. Install
Pillow and FFmpeg for the comparison. The commands below use one
local port sequentially. Run the Android commands on disposable test
installs. Keep captures, device selectors, APKs and raw logs local.

```bash
set -e
cargo test --locked -p voxel-core --test grouping --test face_publication
python3 -m unittest discover -s scripts/tests -p test_face_lab.py
out=$(mktemp -d)
lab=scripts/physics/face_lab.py
capture_faces() (
    local name="$1"
    shift
    python3 "$lab" "$out/${name}Timing" "$@"
    python3 "$lab" "$out/$name" "$@" --film
)
phone_faces() (
    local device="$2" pkg=org.rivenfjord.faces
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/faces.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    capture_faces "$1" --device "$device"
)
python3 "$lab" "$out/screen" --trial full
python3 "$lab" "$out/faces.apk" --export --godot "$GODOT_ANDROID"
phone_faces A16 "$A16_DEVICE"
capture_faces Mac
phone_faces S26 "$S26_DEVICE"
python3 scripts/physics/face_report.py "$out" --save "$out/tables" --movie "$out/comparison.mp4"
```
