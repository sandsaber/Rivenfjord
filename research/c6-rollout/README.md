# C6 · Engine defaults

Two game paths changed. Repeated support queries on sparse structures
can repair paths to anchors. Normal mine ticks compute the water surface
without collecting diagnostics. The control is the previous engine
commit `5f07dce66`, with its own scripts and native libraries.

## Results

Median CPU time in milliseconds per sequence, before → after.
The tower columns include 17 edits. The mine column includes 480
simulation calls. [Raw timing totals](measurements.csv) separate the
468 ordinary ticks from 12 brush ticks, including one repeated cut.

| Device | Tower support | Tower edit and rebuild | Mine ticks |
| --- | ---: | ---: | ---: |
| Mac M5 Pro | 2.737 → 1.231 | 19.562 → 18.130 | 57.851 → 7.888 |
| Galaxy A16 | 7.568 → 4.671 | 70.921 → 69.939 | 119.304 → 30.709 |
| Galaxy S26 Ultra | 7.941 → 3.411 | 50.505 → 45.205 | 58.336 → 8.877 |

On A16 the wider tower result changed sign. The first order took
69.68 → 70.84 ms and the reverse order took 72.08 → 69.19 ms.
Mesh work dominates that timer. S26 Ultra improved in both orders,
with considerable variation between launches. The Mac took 7.3% less
time for the wider update. The Mac timing series overlapped headless
regression checks. A separate repeat after those checks finished
confirmed the same 7.3% reduction (19.660 → 18.227 ms). In that repeat
support took 2.772 → 1.232 ms and mine ticks took 58.078 → 7.872 ms.
The table and video retain the first series.

All 1,224 timed tower states agreed on geometry and ownership.
All 720 pairs of mine frames matched on their respective devices.
The old and new builds rebuilt the same 21 mine pages.

The tower support timer includes extraction. The wider timer includes
the brush, support and CPU rebuild through completion. It excludes
draining tiles and drawing. The mine timer starts after each brush and
ends when the step returns to GDScript. Publication, image readback,
navigation and rendering are outside it. These figures cannot predict
FPS. A 480-tick sequence spans 16 seconds of game time.

Each device ran the old build, the new build, the new build again
and finally the old build. Each launch measured six fresh tower
sequences and six mine sequences after a mine warmup. We took the
median across all 12 samples per build. Both phones used the Godot
mobile renderer. The Mac used Metal. We did not lock clock frequencies.
Recordings ran separately on each device at a 1280 × 720 viewport.
The movie aligns simulation ticks, with 15 captured frames per second
of playback.

## Image comparison

Every decoded mine frame matched its counterpart on the same device
(240 pairs per device). Tower frames differed slightly despite matching
mesh attributes, wall deltas and ownership. Mean absolute differences
per RGB channel over 150 pairs were 0.279 on Mac, 0.252 on A16 and
0.271 on S26 Ultra on a 0–255 scale. The largest single-frame mean
was 0.762. The comparison includes lighting, debris and JPEG encoding.
It cannot isolate the cause of the residual differences.

## Adoption audit

The [register](../ADOPTION.md) covers all 67 earlier research directories
on master. The inventory test requires one entry per directory and
checks the consumer path. The earlier reports supply the evidence for
unchanged choices. C6 timed two workloads and checked the following
boundaries before deciding where to enable each optimization.

| Area | Decision and cost |
| --- | --- |
| [Anchor repair](../rd01-1-adaptive/README.md) | [Volume](../../rust/voxel-core/src/destruction/volume.rs) scans once. Repeated anchored queries on grids up to 524,288 samples use bounded repair. Raven stores 239,580 parent bytes plus page and queue overhead. The cap applies to each automatic index. Many volumes can still add up. |
| [Direct excavation](../c1-mine/README.md) | [Dig](../../rust/voxel-core/src/destruction/mine.rs) already invalidated the page halo and updated the bed locally. It now queues only spans with touched posts. The C1 reduction from 176 to 21 page rebuilds predates C6. Both builds rebuild 21 here. |
| [Water outputs](../stage-a/README.md) | [Deep Shift](../../rust/demo/mine/shift.gd) and [Haul Road](../../rust/demo/mine/haul.gd) use `advance_play`. The simulation checks water balance and publishes six values and the surface. It skips a 131,072-byte face buffer, regional sums and hashing 98,304 bytes each tick. `advance` retains all 14 values for diagnostics. Underflow already skips inactive pools. |
| [Baked structures](../c2-arch/README.md) | [RivenHybridRoom.instance()](../../rust/voxel-gdext/src/hybrid.rs) defaults to hybrid expansion. Explicit authored and dense controls remain. Arbitrary meshes cannot supply the member graph. Keep checking moving fragments after a passage opens. |
| [Wet sediment](../c3-sluice/README.md) | [RivenWetDeck.configure](../../rust/voxel-gdext/src/wet_deck.rs) defaults to dense stepping. Active queues lost time on the tested wet field. The 22 ml cross-device discrepancy in C3 is still open. Dry beds already sleep. |
| [Coupled updates](../c5-combined/findings.md) | [RivenEditJournal.coupled_step](../../rust/voxel-gdext/src/edit_journal.rs) defaults to independent local readers (5) and no reload. Explicit modes still reproduce the shared and adaptive trials. Delayed consumers may still need history. |

These three API defaults apply only to callers that omit the corresponding
arguments. Existing explicit callers keep their choices. Their costs
are outside the C6 tower and mine numbers.

- [Earlier defaults](../rd04-rollout/README.md) cover sampled greedy
  meshing, cached mass integrals, dry grain sleep and batched edits.
  Projection reuse, overlapping-shell lookups, shared tile triangles
  and active water uploads already have callers. PurrHash stays behind
  explicit page sharing with equality checks.
- [Convex blocks](../rd01-4-blocks/README.md) pay off when clients
  repeatedly request exact compound boxes. Static terrain uses triangles.
  The hierarchy lost on small cuts. [Box carving](../rd03-mine/README.md)
  accelerated a generator that tested every box at every cell. Rift
  already carves columns and Deep Shift reads page-local edits. Neither
  has that full list to replace.
- Keep GPU effects, thermal switching, partial face uploads and adaptive
  water grids scoped to their tested consumers. Their memory, timing or
  image trade-offs remain in the register. Crowd behaviour, mine lighting
  and authoring rules stay with the application. Server eviction and
  rejoin experiments retain their protocol and recovery checks.
- R&D 5 belongs to a separate branch. The [next goal](../PLAN.md#next-goal)
  remains an independent Rust host. Release stays on hold.

## What the tests distinguish

A single cut pays no indexing cost. The first sparse pass after admission
builds the index below one third occupancy. Once dense, the solver waits
until occupancy falls below one quarter. On the solid fixture a preliminary
implementation built the index on stroke 16 at 16,093 of 48,552 samples
and discarded it on the next stroke. Preserving the dense state avoids
both costs. A broad repair can abort and fall back to a scan with four
passes of cooldown. Ground contacts and moving fragments keep full scans.
Call `set_incremental_support(false)` to force the reference.

[The Godot regression](../../rust/demo/tools/rollin_check.gd) compares
six fresh forks per mode on Raven, a bridge, a house and a solid block.
It checks all 17 edits per fork, including mesh arrays and ownership,
and verifies which fixtures actually build an index. It also checks
200 wet deck steps against explicit dense mode, a seven-command arch
cut against full expansion and 40 steps in each of two coupled scenes
against full recalculation. [The Rust replay](../../rust/voxel-core/tests/mine_updates.rs)
checks the six events and every surface bit on all 480 ticks against a
full rebuild. It compares pages and periodic snapshots and reloads at
tick 312 during the first fall.

[The device driver](../../rust/demo/tools/rollin_lab.gd) leaves the tower
support mode untouched and calls the inherited mine step. Both builds
use the same test scripts. Timed tower runs start from fresh forks and
include cold index construction. Checksums run outside the timers. The
live actor retains previous fragments, so the [report](../../rust/scripts/physics/rollin_report.py)
compares its list with all pieces released so far. The first six mine
outputs, final save, 18 Jolt clearance probes and 17 mesh, collision and
save checkpoints must match. Roof releases occur at ticks 300 and 422.

## Reproduce

From `rust/`, build the baseline in a separate clean checkout with the
same pinned toolchain and optimization flags. Use Godot 4.8 on macOS
and the matching 4.7.1 Android editor and export templates. Copy its demo tree to
`$BASE` and place that build's macOS dylib and Android arm64 shared
library in `$BASE/bin`. Install the current dylib in `demo/bin` and leave
the Android build in Cargo's release directory. Use a fresh `$OUT`.

```bash
cargo test --locked -p voxel-core --test mine_updates --test destruction_incremental
godot --headless --path demo --script res://tools/rollin_check.gd
for build in old new; do
    mkdir -p "$OUT/$build"
    flags=()
    if [ "$build" = old ]; then flags=(--baseline "$BASE"); fi
    python3 scripts/physics/rollin_lab.py "$OUT/$build/app.apk" --export "${flags[@]}"
    python3 scripts/physics/rollin_lab.py "$OUT/$build/Mac" --film "${flags[@]}"
done
for pass in Timing Repeat; do
    order=(old new)
    if [ "$pass" = Repeat ]; then order=(new old); fi
    for build in "${order[@]}"; do
        flags=()
        if [ "$build" = old ]; then flags=(--baseline "$BASE"); fi
        python3 scripts/physics/rollin_lab.py "$OUT/$build/Mac$pass" "${flags[@]}"
    done
done
```

For each phone use the matching exported APK, reverse device TCP port
42910 to the host listener and run the same driver with `--device` and
the device selector. The APK already contains the chosen build.
Select the Android editor with `--godot` at export time if it differs
from the desktop executable.
Replace Mac with A16 or S26 in the output directory names. Run
`python3 scripts/physics/rollin_report.py "$OUT" --save "$OUT/report" --movie "$OUT/three-devices.mp4"`
after both orders and the separate recordings. Keep APKs, traces and
footage local.
