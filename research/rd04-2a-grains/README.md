# R&D 4.2a · Dry sand and gravel

**Decision.** Keep both schedules in the opt-in lab. The full scan
finished every paired release sooner. The active queue won
the idle and local wake tests. The two schedules produced the same
deposits and the same directional bias. Correct the bias before treating
these game profiles as calibrated materials.

## What moved

The [Rust model](../../rust/voxel-core/src/destruction/grains.rs) stores
sand, gravel and rock in three 64-bit masks per vertical column. A
grain represents one unit of dry material. The model omits moisture,
inertia, compaction, pressure, friction forces and grain rotation.
Each tick reads one snapshot and each accepted move drops one cell.

1. Try the cell directly below. If blocked, gravel can move to the
   eight neighbouring columns. Sand also checks the four axial columns
   two cells away. The longer reach lets sand travel farther for the
   same loss of height. A path through empty cells at the source height
   must exist, then the destination below must be empty. Edges are
   closed. An intermediate cell is a clearance check, not a reservation.
2. Seed, tick and cell index select the starting direction. Each source
   proposes at most one move. For each contested destination a straight
   fall wins first, followed by a deterministic integer key and source
   index. Commit only after all proposals. Both schedules run on one
   CPU thread. They traverse sources in different orders.
3. The dense control scans every column and visits each occupied grain
   every tick. The active version keeps a queue of 16³ blocks. Each
   block lists unique sources. A change at height y wakes grains at
   y and y+1 within the reverse movement stencil. This includes losers
   at contested destinations and cells across seams. An empty queue
   does no cell or block traversal. The full backing grid and winner
   slots remain allocated.

The [Godot adapter](../../rust/voxel-gdext/src/grains.rs) exposes
`RivenGrains.release_pile(side, seed, active, material, radius, height, deck)`.
Sides range from 16 to 128 in multiples of 16. The grid is 64 cells high.
Material 1 selects sand and 2 gravel. `step()` returns moves, grains
visited, blocks visited and conflicts. `set_rock` changes the specified
half-open box and refuses to overwrite a grain. `inventory()` returns
both counts and the sum of Y coordinates. `profile()` counts grains per
column. It represents the height only for a contiguous deposit on a
level deck. `instance_buffer()` returns transforms in cell units.

## Deposit measurements

The [replay](../../rust/demo/tools/grain_lab.gd) releases a cylinder on
a deck at y = 12 in a 96 × 64 × 96 grid centred at a four-block junction.
Seed 73191 is fixed. Each step compares the entire dense and active
grids, accepted move count, conflicts, inventory and loss of height.
Each material count stays constant. The sum of grain heights drops by
exactly the number of transfers. The [Rust tests](../../rust/voxel-core/tests/dry_grains.rs)
also cover competing grains, a moving blocker, a sealed corner,
invalid writes and a mixed bed under repeated edits.

Rest requires 60 consecutive quiet ticks. Keep the bed for 120 more
ticks. Then remove a 4 × 4 square of deck under the centre. All 12 cases
woke four blocks and moved 16 grains on the first step. Continue until
the second rest, with a 3,600-tick timeout per phase. These runs
exclude rendering. The [film](../../rust/demo/tools/grain_stage.gd)
uses the largest columns and a wider 16 × 16 hatch at zero-based tick
480, after at least 180 quiet steps. A cutaway hides the near half
of the bed while the solver retains every cell. Each recording compares
both grids and renders the active one. The two materials run separately.

| Radius × height (cells) | Grains | Sand slope | Gravel slope | Rest tick, sand / gravel |
| --- | ---: | ---: | ---: | ---: |
| 8 × 4 | 832 | 26.53° | 33.05° | 68 / 67 |
| 8 × 8 | 1,664 | 27.31° | 35.72° | 81 / 80 |
| 8 × 24 | 4,992 | 29.20° | 38.27° | 127 / 134 |
| 16 × 8 | 6,496 | 27.63° | 36.87° | 84 / 81 |
| 16 × 16 | 12,992 | 29.34° | 38.07° | 133 / 127 |
| 16 × 48 | 38,976 | 30.44° | 39.37° | 310 / 351 |

The [analysis](../../rust/scripts/physics/grain_report.py) averages
height in concentric one-cell rings, interpolates the 75% and 25%
peak-height crossings and fits a straight line between them. The slope
angle is the arctangent of the magnitude of that fitted gradient.
These are measured final slopes. The initial cylinder aspect ratio
and lattice direction both affect them.

[Deposits](deposits.csv) include the 99% mass radius, maximum reach,
normalised runout, and eight sector radii. [Profiles](profiles.csv)
store nonempty rows in increasing X from the recorded start. Unlisted
cells are empty. All three devices matched the integer profiles, rest
times and wake records. The cross-device check compares these records
and sampled film counters. Only the within-device comparison checks
every cell each tick.

**Grid bias.** Compare mean axial and diagonal sector radii as a
percentage of the eight-sector mean. At radius 16 and height 48 the
initial cylinder scored −0.39%. Sand ended at +15.70% and gravel at
−14.97%. The axial reach of sand and the diagonal reach of gravel leave
visible edges. Measure more directions and seeds in the next physical
comparison. Keep sealed corners, exact inventory and the same slope
measurement as controls.

## CPU timings

On each device and for each material, warm both schedules once and
alternate their order over 12 paired releases of the 8 × 24 column.
The [pairs](pairs.csv) show microseconds. The [summary](summary.csv)
reports medians and within-pair changes. Time the solver calls through
the first quiet tick, then skip the remaining 59 confirmation steps
in the timer. Measure 120 quiet ticks together and time the first
step after opening the 4 × 4 gate separately. The calls include
queue processing and returning counters through the binding. Exclude
grid construction, gate edits, equality checks and rendering. Single
wake calls are close to timer resolution. No FPS or battery claim
follows from these measurements.

| Device | Material | Release, dense → active (µs) | 120 idle ticks (µs) | Wake (µs) | Quiet ticks to repay |
| --- | --- | ---: | ---: | ---: | ---: |
| Mac M5 Pro | Sand | 3,816.5 → 4,105.5 | 4,488 → 9 | 38 → 1 | 7.9 |
| Mac M5 Pro | Gravel | 3,790.5 → 4,103.5 | 4,290.5 → 8 | 37 → 1 | 8.3 |
| Galaxy A16 | Sand | 9,819 → 10,398 | 12,891 → 32.5 | 112 → 6 | 5.8 |
| Galaxy A16 | Gravel | 9,668 → 10,170 | 12,359 → 33.5 | 107 → 6 | 5.2 |
| Galaxy S26 Ultra | Sand | 4,181.5 → 4,564.5 | 4,773 → 14 | 40 → 2 | 9.0 |
| Galaxy S26 Ultra | Gravel | 4,154 → 4,490.5 | 4,702 → 14 | 39 → 1 | 8.6 |

The dense scan won all 72 release pairs. Tracking active cells added
5.6–8.5% to the median paired release cost across the six combinations.
During the 120 idle steps the active queue cut solver time by over 99.7%.
It won every first wake tick. These are repeated measurements within
one timing process per material and device, with no switch between
schedules during a run.

The [payback estimate](../adaptive-cost-model.md#dry-grain-scheduling)
uses each pair's release premium and idle saving. It excludes any cost
of switching between schedules. A dense grid that sleeps as a whole
could also avoid idle scans. Test that control in 4.3. Measure the
crossover on sparse wake-ups, repeated excavation and sustained flow.
This isolated experiment does not yet couple the dry grid to Jolt, the
shared edit journal, water, saves or the playable mine.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-support/README.md#reproduce).
The Mac used Godot 4.8 and both phones used the same Godot 4.7.1 APK.
The phones reported thermal status 0 before launch and ran concurrently
on separate connections. Run them sequentially below to reuse one port.
Keep raw traces and the comparison film outside Git.

```bash
set -e
cargo test --locked -p voxel-core --test dry_grains
python3 -m unittest discover -s scripts/tests -p test_grain_report.py
out=$(mktemp -d)
lab=scripts/physics/grain_lab.py
capture_grains() (
    local name="$1"
    shift
    python3 "$lab" "$out/${name}Timing" "$@"
    python3 "$lab" "$out/$name" "$@" --film
)
capture_grains Mac
python3 "$lab" "$out/grains.apk" --export --godot "$GODOT_ANDROID"
device_grains() (
    local device="$2" pkg=org.rivenfjord.grainlab
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/grains.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    capture_grains "$1" --device "$device"
)
device_grains A16 "$A16_DEVICE"
device_grains S26 "$S26_DEVICE"
python3 scripts/physics/grain_report.py "$out" --save "$out/tables" --movie "$out/comparison.mp4"
```
