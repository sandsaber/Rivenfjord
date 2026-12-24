# R&D 4.1 · Edit journal and spatial revisions

**Decision.** Use the journal for replay and stale-result checks in
the experiment. Keep it optional in the playable mine. The [4.0
protocol](../rd04-method/protocol.md) called for a journal-only control.
We can now measure that cost separately. This trial still builds the
whole wall and does not establish a coordinated speedup.

## What ran

The [wall](../../rust/demo/tools/journal_wall.gd) crosses X and Z block
boundaries. Each occupied cell spans 20 cm. The two layers occupy four
16³ regions. The padded mesh reads another four regions below the floor.
The [lab](../../rust/demo/tools/journal_lab.gd) runs a kinematic box
sweep through the installed Jolt collider. The animated cart illustrates
the route. The sweep determines the result independently of its position.

| Command | New changes | Occupied cells | Route |
| --- | ---: | ---: | --- |
| Create wall | 384 | 384 | Blocked |
| Recolour one cell | 1 | 384 | Blocked, support read still valid |
| Hold first cut result | 36 | 348 | Blocked |
| Publish overlapping cut | 20 | 328 | Open |
| Deliver the first result late | 0 | 328 | Open |
| Repeat second cut | 0 | 328 | Open |
| Restore one cell | 1 | 329 | Blocked |
| Reload checkpoint and replay | 0 additional | 329 | Blocked |

All three devices passed. The amber outline marks a cut whose geometry
is waiting for publication. The older pair cannot cover the opening
after the new one arrives. Outside the forced delay the dense reference
checks palette bytes and the faces of the mesh and collider. The test
writes a 1,008-byte colour snapshot after the second cut, reads it back
into a new buffer, repeats the no-op and repair, and cycles the neighbour
lifetime. This exercises a local checkpoint. Streaming, server recovery
and persistent journal formats are still open.

The [Rust tests](../../rust/voxel-core/tests/edit_journal.rs) also move
the cuts inside one block, reconstruct from the log, test negative
coordinates, reject a partially invalid transaction and exercise a
lagging reader. Two immutable mesh snapshots run with a worker limit
of one, two or the host's available parallelism. There are only two jobs.
A separate barrier test changes a neighbour while the owner's revision
stays fixed. The previous request must fail even without a replacement
request. The Godot scene builds synchronously on the owner thread and
delays publication only in the correctness replay.

The [playable ore vein](../../rust/demo/mine/vein.gd) uses the same
transaction path with `--edit-journal`. On Mac seven real pick strikes
produced seven records, 277 removals and 206 gold cells. This integration
uses one journal for the vein. Other world systems have not migrated.

## Cost of collecting and checking changes

Each device ran two processes without recording. Each process warmed
each arm once, then ran all six orders of A/B/C. The second launch
reversed the order of the groups. These are **12 paired groups in two
processes**, not 12 independent sessions. Treat this as a screen.

- **A** applies the same checked palette transaction without a journal
  and guards publication with a wall version.
- **B** also records the journal. Publication still uses the wall version.
- **C** records the journal and checks a ticket for all eight read
  regions. It still runs the same cube mesher and creates the same shapes.

Medians below cover five commands including the repeated cut. The
initial wall build is outside the timer. The write premium is the
median of paired B minus A edit times. Owner time covers the edit,
build, guard and scene installation. Total time also includes frame
pacing, the sweeps and the final post-draw wait. Timing has no
deliberate overlap. No GPU completion time is inferred from post-draw.

| Device | Write premium | A → C owner (ms) | A → C elapsed (ms) | A → C second cut to sweep (ms) | C faster on elapsed |
| --- | ---: | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 10 µs | 1.854 → 2.240 | 49.480 → 49.269 | 8.318 → 8.334 | 10/12 |
| Galaxy A16 | 14 µs | 13.280 → 13.486 | 95.035 → 94.191 | 11.112 → 10.996 | 8/12 |
| Galaxy S26 Ultra | 12.5 µs | 9.696 → 8.934 | 46.209 → 47.167 | 8.220 → 8.466 | 4/12 |

[Measurements](measurements.csv) record each timing arm. The [summary](summary.csv)
uses within-group differences before aggregation. Positive paired elapsed
gains favour C. They were +0.46%, +0.66% and −1.36% respectively, below
the 5% target. The reported p95 covers the 60 physics intervals per arm.
One paced five-command pass cannot establish a frame-tail or heat trend.
The device builds used Godot 4.8 on Mac and 4.7.1 on Android. For this
run the S26 test activity had Android's `showWhenLocked` and `turnScreenOn`
flags. Its scene, native code and algorithms matched the A16 build.
Treat device differences separately from within-device comparisons.

### S26 Ultra repeat with the standard APK

After the phone was unlocked, we repeated the same two launches and
12 matched groups using the APK installed on the A16. All correctness
checks passed again. The median paired write premium was 6 µs per five
commands. Median owner time went from 9.202 to 8.784 ms and elapsed
time from 46.376 to 47.293 ms. C won 5 of 12 pairs with a median paired
gain of −1.27%. Neither run shows a 5% elapsed gain. We cannot attribute
the change in write cost to the lock screen because the two sessions
ran at different times in a fixed order. Keep the [repeat measurements](unlocked/measurements.csv)
and [summary](unlocked/summary.csv) separate from the first session.

## Adaptive grouping hypothesis

For each consumer, first reject invalid snapshots. A stale input is
never an acceptable approximation. Then compare expected cost over a
horizon of H updates, with all times in microseconds.

```text
T_full  = a N
T_local = J + b + c K + d B + e N + p R + S/H
K_limit = ((a − e) N − J − b − d B − p R − S/H) / c
```

N counts candidate cells, K counts cells after expanding dependencies,
B counts crossed boundaries, J is the incremental journal cost and b is
fixed dispatch cost. The coefficients a, c, d and e price a full scan,
local work, boundaries and remaining dense output. A stale job costs R
with probability p. S is the one-off cost of switching modes. Charge a
shared journal once when comparing the whole pipeline. If both choices
already pay J, it cancels in that decision.

For positive c, prefer local work only below the limit and with a margin
larger than prediction error. A negative limit rules out switching to
local work under those assumptions. Measure the reverse switch
separately. Bound H by the predicted time until the next disruptive edit.
Use measured critical-path time for overlapping jobs.

As a scale check, the paired write premium divided by A's median rebuild
time was 2.12% on Mac, 0.42% on A16 and 0.54% on S26 Ultra. These fractions
cover writing alone. They are **not switching thresholds**. One wall size
cannot identify the coefficients. In 4.2 vary the read footprint and
active area independently. In 4.3 fit on training traces and test unseen
structures, frequent reversals and quiet periods. The [paper experiment](../adaptive-grouping.md)
still needs all four consumers and an independent tracking control.

## Journal contract

The [Rust API](../../rust/voxel-core/src/edition/journal.rs) has one owner.
Record only validated changes and take the read ticket and immutable
input copy in one critical section. Include the owner, absent neighbours
and every input region. Check the ticket and install the output without
yielding. The journal cannot detect unreported edits. Use separate slots
for independent consumers. Process-local tickets are single-use and
must never be restored from disk. A superseding request replaces the
previous one for that slot.

The [binding](../../rust/voxel-gdext/src/edit_journal.rs) exposes
`RivenEditJournal`. Coordinates use floor division by 16. Region masks
use occupancy 1, finish 2, physical material 4 and local state 8.

- `apply_palette` takes global x, y, z, expected colour and new colour
  per row. Origin is the global position of buffer index zero. Zero
  means air. Nonzero recolouring here is purely visual. Real substrate
  changes must declare their physical mask through Rust. A failed
  palette transaction returns −1 before any write. A no-op returns
  zero and consumes no revision.
- `request` takes a slot and rows of region x, y, z and channel mask.
  Reject negative return values. `accept` consumes a matching ticket.
  `residency` marks unloading or a new lifetime and cancels dependent
  work. The host must report these transitions.
- `since(cursor)` returns a new cursor, changed cells in rows of seven
  integers (ID, xyz, mask, old, new) and region updates in rows of 16
  (ID, tick, xyz, mask, two stamps). A stamp is the lifetime followed
  by four channel revisions in bit order. Consumers have independent
  cursors. An empty dictionary means resnapshot. History holds at most
  256 events and 65,536 changed values. Resident stamps live until
  eviction. At most 1,024 outstanding slots each read up to 4,096 regions.

## Reproduce

From `rust/`, follow the [device setup](../rd01-11-endurance/README.md#reproduce).
Use a current release extension on both platforms. Keep the phones
unlocked for standard launches and the captures outside Git.

```bash
set -e
cargo test --locked -p voxel-core --test edit_journal
python3 -m unittest discover -s scripts/tests -p test_journal_report.py
out=$(mktemp -d)
lab=scripts/physics/journal_lab.py
RV_EDIT_JOURNAL=1 python3 scripts/physics/ore_lab.py "$out/mining" --trial ore
capture_wall() (
    set -e
    local name="$1"
    shift
    python3 "$lab" "$out/${name}Timing" "$@"
    python3 "$lab" "$out/$name" "$@" --film
)
capture_wall Mac
python3 "$lab" "$out/journal.apk" --export --godot "$GODOT_ANDROID"
run_wall() (
    set -e
    local device="$2" pkg=org.rivenfjord.journal
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/journal.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    capture_wall "$1" --device "$device"
)
run_wall A16 "$A16_DEVICE"
run_wall S26 "$S26_DEVICE"
python3 scripts/physics/journal_report.py "$out" --save "$out/measurements.csv" --movie "$out/comparison.mp4"
```
