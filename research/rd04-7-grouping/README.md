# R&D 4.7 · Shared updates in a castle and a mine

Keep independent readers for these synchronous edits. In both scenes on
all three devices the four local optimisations together reduced CPU time
relative to a full rebuild. Retaining and reading a shared journal then
increased CPU time. None of the six rendered comparisons met the
[decision rule](protocol.md#acceptance).

## Rendered comparison

The primary result is the elapsed time for 24 updates through the last
post-draw. A reads the writer's exact changes independently. B also
collects the revision journal. C dispatches from that journal. Each row
reports medians over 12 matched groups. Savings are positive when C is
faster. Each percentage comes from the within-group ratios.

| Device | Scene | A ms | B ms | C ms | Savings | Range | C wins | Frame p95 change | Opening time change |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Mac M5 Pro | Castle | 24.35 | 24.83 | 24.73 | −1.53% | −6.51 to +0.11% | 1 | +3.41% | +4.71% |
| Mac M5 Pro | Mine | 20.83 | 20.74 | 20.79 | +0.23% | −22.76 to +20.05% | 8 | +0.61% | −0.29% |
| Galaxy A16 | Castle | 867.35 | 830.99 | 843.18 | +1.23% | −24.35 to +35.86% | 8 | +0.31% | +8.26% |
| Galaxy A16 | Mine | 535.60 | 533.85 | 544.25 | +0.01% | −11.70 to +10.71% | 7 | +4.72% | +0.75% |
| Galaxy S26 Ultra | Castle | 198.31 | 197.93 | 204.84 | −0.59% | −4.40 to +3.16% | 4 | +1.16% | +2.45% |
| Galaxy S26 Ultra | Mine | 210.39 | 214.71 | 204.23 | +0.83% | −8.08 to +10.04% | 9 | −1.35% | −0.46% |

The [A16 castle pairs](paired.csv) illustrate why the [summary](summary.csv)
uses a median of paired savings. An individual run saved 35.86%.
The typical saving was 1.23%, below 5%. Eight wins fell short of ten,
and opening latency rose by more than the allowed 5%. A difference in
separate medians can even have the opposite sign from the paired gain.

The [frame table](frames.csv) records p50, nearest-rank p95, worst
interval, response time and face bytes for every group. Intervals run
between completed draws, including the wait for the next process frame.
Opening latency starts at the update that first admits water after a
closed gate and ends at post-draw on that step. Mac forces a draw with
VSync off. Android waits for frame post-draw with normal display pacing.
The timing includes publication and waits. It does not fence the display
or isolate GPU time. Compare policies on one device at a time.

## CPU isolation

These [CPU replays](cpu.csv) include edits, state reconstruction and all
four consumers, without face instance emission, camera or presentation.
Values are median milliseconds for 24 steps. G, P, F and W enable only
geometry, collision, support or water reuse respectively. R recomputes
all four. The last column is the median paired ratio of R to A.

| Device | Scene | R | G | P | F | W | A | B | C | R / A |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Mac | Castle | 13.79 | 6.68 | 12.73 | 9.75 | 13.75 | 1.47 | 1.93 | 1.90 | 9.31× |
| Mac | Mine | 7.92 | 1.93 | 6.75 | 7.68 | 7.88 | 0.50 | 0.54 | 0.52 | 15.68× |
| A16 | Castle | 49.29 | 28.49 | 45.36 | 31.37 | 49.51 | 5.65 | 7.21 | 7.18 | 8.74× |
| A16 | Mine | 25.87 | 8.62 | 20.95 | 24.40 | 25.84 | 2.34 | 2.47 | 2.50 | 11.07× |
| S26 Ultra | Castle | 17.32 | 8.17 | 15.79 | 11.45 | 16.97 | 1.73 | 2.39 | 2.33 | 9.84× |
| S26 Ultra | Mine | 10.23 | 2.04 | 9.05 | 9.92 | 10.16 | 0.67 | 0.70 | 0.69 | 15.33× |

Local face updates gave the largest standalone saving in every scene.
The four isolated comparisons use a deliberately expensive reference.
These ratios do not estimate frame-rate gains over the current engine.

### What the journal costs

Each row gives paired CPU differences in microseconds. The medians
are taken independently, so the three columns need not sum exactly.

| Device | Scene | Collection B−A | Avoided B−C | Net A−C |
| --- | --- | ---: | ---: | ---: |
| Mac | Castle | 475 | 49 | −403 |
| Mac | Mine | 37.5 | 19.5 | −21 |
| A16 | Castle | 1,758 | 98 | −1,521.5 |
| A16 | Mine | 143.5 | −53.5 | −149.5 |
| S26 Ultra | Castle | 610.5 | 2 | −555.5 |
| S26 Ultra | Mine | 35 | 10.5 | −25.5 |

A already has the before and after values. Its readers filter a compact
batch. B copies the batch so the original readers still see it. C moves
it into the [journal](../../rust/voxel-core/src/edition/journal.rs),
which sorts changes, updates regional revisions and retains history.
One pass over the newest entry updates the mask halo, collision bits
and dirty flags. C avoids the extra copy in B. Neither B nor C saves
enough work to cover collection on these traces.

On the A16 castle the median time inside C's journal call was 1.413 ms.
The replay submitted 26,931,328 bytes of face records under all three
policies. The mine submitted 2,015,488 bytes. The peak retained array
capacity counted for the castle was 2,195,456 bytes in A and 2,854,112
in C. The counter covers palette cells, face masks, collision and support
columns, free cell indices and retained journal change and revision arrays.
It excludes map overhead, temporary queues, allocator overhead, Godot
and driver allocations. It is a lower bound on live memory.

### Scale control

Eight CPU updates alternate six cuts and repairs of 64 cells, then
hold for two quiet updates. The first three rows vary resident volume.
The final three 64-block cases keep the same material layout and vary
spread. Each entry is the median paired percentage **extra CPU time**
in C relative to A.

| Resident blocks | Edited blocks | Mac | A16 | S26 Ultra |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 1 | 18.18% | 20.19% | 20.87% |
| 8 | 1 | 5.77% | 11.88% | 7.88% |
| 64 | 1 | 1.72% | 4.29% | 1.25% |
| 64 | 8 | 2.34% | 2.78% | 3.79% |
| 64 | 64 | 8.21% | 17.85% | 8.72% |

No measured scale crossed into a median CPU gain. The eight updates
are short. The test does not locate a universal break-even point.

## What the simulation checks

The [commands](../../rust/demo/tools/grouping_trace.gd) start from
the [4.3 keep](../../rust/demo/tools/selection_trace.gd) and a separate
mine sluice in the [4.4 chamber](../../rust/demo/tools/wet_deck_stage.gd).
Both use 64³ cells. The [core replay](../../rust/voxel-core/src/edition/grouping.rs)
keeps material and position in the same representation across all arms.

- Geometry uses the original face masks. The local path expands a
  change to its six neighbours, switching to a full scan above one
  eighth of the grid. A finish change updates material without altering
  coverage. The renderer emits a full set of instances after changes
  and reloads. That publication cost remains in the primary endpoint.
- Collision columns store one bit per occupied height. The reader
  rebuilds them or toggles only changed bits. A four-cell-wide,
  five-cell-high probe must clear all five layers of the gate.
- Fracture uses six-connected floor support. The reference visits
  individual cells. The grouped version floods connected vertical
  runs and propagates the new heights across faces. Free cells move
  down one level per update before the next edit. A contact counts
  a landing on the floor or above grounded material. Side connections
  can also reattach an assembly. This is a grid motion rule with no
  spin, continuous momentum, Jolt integration or individual body IDs.
- The hydraulic reader scans the open width at eight heights, or
  reuses its previous result outside the gate's read set. The
  [two-basin law](../../rust/voxel-core/src/destruction/flood.rs)
  still runs every update. The 0.25 s hydraulic step transfers integer
  millilitres between two 20 m² reservoirs holding 33,000,000 ml in
  total. A blocked passage can still pass water.

In the [event trace](events.csv), the castle releases 3,535 cells
on step 5. The overlapping gate cut opens 42 cells on step 10.
The tower lands on step 15 and the second hit releases 3,151 cells.
In the mine a blocked drain stops flow on step 3. The span releases
264 cells. The bypass opens 15 cells on step 11, while the probe
remains blocked until step 19. Partial repair closes the probe route
again in both scenes without stopping all flow.

Before step 7, each policy rebuilds the derived state in memory from
the palette, clock and reservoir volumes. No support cache or journal
entry survives. The [separate recovery study](../rd04-6-recovery/README.md)
covers disk, continuous body poses and process death. This trial has a
single synchronous writer and no outstanding worker jobs. A stale
revision is rejected before motion. The [tests](../../rust/voxel-core/tests/grouping.rs)
also cover a blind or repeated change, a through-opening, a repaired
gate and random changes at all three volumes.

The [lab](../../rust/demo/tools/grouping_lab.gd) audits all eight
policies against R after each update, including full masks, materials,
collision and support columns, free cells, openings and volumes.
Every timed replay also matches the reference event counters.
The [validator](../../rust/scripts/physics/grouping_lab.py) checks
the water ledger, gate sequence and equal publication sizes. The
[movie builder](../../rust/scripts/physics/grouping_movie.py) checks
each JPEG pair before encoding. All 432 A/C pairs were byte-identical
within devices. Three camera samples per step show the same discrete
state. Playback speed is independent of the benchmark clocks.

## Procedure and limits

A preliminary Mac screen checked all six orders. A second screen used
the final pool material, recorded frame intervals and additional camera
samples for the film. Both are excluded. The confirmation ran on a
Mac M5 Pro with Godot 4.8 and on Galaxy A16 and S26 Ultra with one
Godot 4.7.1 Android APK. All used release extensions. The A16 run
started first. Some runs overlapped on separate devices. Both phones
reported thermal status 0 before measurement and before capture.
Mac reported nominal thermal state before and after timing. We did
not measure power draw, temperature over time or GPU timestamps.

Each device started two timing processes. The labels independent and
coordinated select seeds 47031 and 47032 for these processes. Each runs
all eight CPU policies and all three rendered policies. The first
[fixture construction](cold.csv) per arm precedes its untimed audit.
The five CPU reference and isolation positions rotate ahead of the
shuffled A/B/C sequence. The rendered phase warms each arm once per
scene. It recreates the initial mesh outside the timed interval. The
[report](../../rust/scripts/physics/grouping_report.py) retains every
group. The frame p95 uses the 23rd sorted interval of 24. A boundary
test caught a percentage rounding issue at exactly 5% regression.
The final calculation subtracts times before division.

This screen tests the cost of retaining a sorted regional history for
synchronous readers. It does not settle the [broader hypothesis](../adaptive-grouping.md)
for overlapping worker jobs or streaming. For 4.7a, compare a shared
one-step change set against A and C before adding a retained history
for delayed readers. Keep the same edit order and validity rules.
No production default changed.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-support/README.md#reproduce).
Build both release extensions first. The captures use Godot 4.8 on Mac
and one Godot 4.7.1 Android APK. We ran the two phones concurrently via
different local ports. These commands reuse a single port sequentially.
Use disposable installs, Pillow and FFmpeg on PATH. Keep the movie, logs, ADB
selectors and raw traces local.

```bash
set -e
cargo test --locked -p voxel-core --lib --test grouping
python3 -m unittest discover -s scripts/tests -p test_grouping_lab.py
out=$(mktemp -d)
lab=scripts/physics/grouping_lab.py
capture_grouping() (
    local name="$1"
    shift
    python3 "$lab" "$out/${name}Timing" "$@"
    python3 "$lab" "$out/$name" "$@" --film
)
python3 "$lab" "$out/screen" --trial independent
python3 "$lab" "$out/grouping.apk" --export --godot "$GODOT_ANDROID"
device_grouping() (
    local device="$2" pkg=org.rivenfjord.grouping
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/grouping.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    capture_grouping "$1" --device "$device"
)
device_grouping A16 "$A16_DEVICE"
capture_grouping Mac
device_grouping S26 "$S26_DEVICE"
python3 scripts/physics/grouping_report.py "$out" --save "$out/tables" --movie "$out/comparison.mp4"
```
