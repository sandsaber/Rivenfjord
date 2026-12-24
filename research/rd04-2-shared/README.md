# R&D 4.2 · Shared mesh, collision and support updates

The [rail wall](../../rust/demo/tools/patch_wall.gd) uses one journal
cursor to select work for three consumers. The [playable ore vein](../../rust/demo/mine/vein.gd)
uses the same path under `--edit-journal`. Default mining is unchanged.

## What the journal controls

For a fixed padded volume, [plan_patch](../../rust/voxel-core/src/edition/patch.rs)
reads changes since the last accepted publication and returns a ticket,
a candidate cursor and a work mask. The first call uses cursor −1.
The [owner](../../rust/demo/mine/patch.gd) takes the ticket and builds
from the current buffer without yielding. It checks the ticket before
installing any output. Superseded jobs cannot move the cursor. A
history gap or a new lifetime in the read footprint forces a full build.

| Change | Mesh (1) | Collider (2) | Support (4) |
| --- | --- | --- | --- |
| Interior occupancy | Yes | Yes | Yes |
| Border occupancy | Yes | Yes | No |
| Finish only | Yes | No | No |
| Interior physical material | Yes | No | Yes |
| Interior state only | No | No | Yes |
| Outside the padded box | No | No | No |

The palette uses opaque colours and zero for air. Each slot covers one
object and its one-cell border. All four input channels in the padded
regions guard publication, including outputs carried over from the
previous result. A concurrent change elsewhere in a read region can
therefore conservatively reject work. An accepted cursor belongs to
that slot, buffer and journal lifetime. Reset it on replacement.
The material and state rows cover Rust change records. The Godot
palette replay generates occupancy and finish edits.

Floor support follows six-connected cells inside the object. A local
cut can affect a remote region, so the support reader checks the whole
connected domain and excludes the mesh border. It reports anchored
cells, unsupported cells and unsupported components. It does not
simulate load capacity, remove islands or change the mine's roof rules.

## Correctness

The [4.1 replay](../rd04-1-journal/README.md) checks palette bytes,
mesh faces, collider faces and a Jolt box sweep. The first result waits
until the second cut opens the tunnel. Releasing it leaves 328 cells
anchored and the path open. Repeating the stroke produces no work.
Restoring one isolated cell blocks the swept box. The support report
then gives 328 anchored cells and one free cell. The late repair and
pre-reload results are rejected.

In a separate untimed test, removing the remaining 22 bottom cells
leaves 307 unsupported cells in two islands. Restoring one foot
connects 307 cells to the floor and leaves the isolated repair free.
The orange tint marks total loss of support. Gravity stays off for
the wall and the animated cart illustrates the independently tested
sweep. All 260 corresponding JPEG frames per device were byte-identical
between A and C, 780 pairs overall.

The [Rust tests](../../rust/voxel-core/tests/patch_updates.rs) also
exercise gaps, invalid boxes, delayed jobs, a 52-cell span and
1, 8 and 64 resident blocks with varying active counts. These are
selection checks. Timing below covers one wall. On Mac the playable
vein still yielded 277 removals and 206 gold cells in seven strokes.

## Timing

The [protocol](../rd04-method/protocol.md#gates-and-measurements)
uses elapsed time through the last post-draw wait as the primary
endpoint. Cart latency starts before accepting the second cut and
ends on the first successful sweep after installation. Timed work
runs synchronously on the owner thread. The forced delay, reload
and extra footing test run separately. No GPU completion time is
inferred from post-draw.

| Five commands after setup | Mesh builds | Shape builds | Support checks |
| --- | ---: | ---: | ---: |
| A · Independent wall version | 4 | 4 | 3 |
| B · A plus journal collection | 4 | 4 | 3 |
| C · Journal selects work | 4 | 3 | 3 |

A and B use the previous paired cube builder and discard the extra
shape on a finish change. Their independent support reader knows
which commands change occupancy ahead of time. C reads the journal
instead and requests the same cube mesh without a shape on recolour.
The skipped shape is also avoidable with an independent finish flag.
This comparison cannot attribute a unique advantage to sharing.

| Device | Median elapsed A → C (ms) | Paired gain | C faster | Paired cart change | Paired p95 change |
| --- | ---: | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 48.759 → 48.800 | +0.04% | 6/12 | +0.76% | +0.38% |
| Galaxy A16 | 93.695 → 93.890 | +0.65% | 7/12 | −1.95% | +0.13% |
| Galaxy S26 Ultra | 47.117 → 47.210 | +0.63% | 7/12 | −0.42% | −0.19% |

**Decision.** Keep the journal optional. No device met both the 5%
median paired gain and 10 wins out of 12. All passed the two 5%
regression limits. The median of ratios and the ratio of separate
medians can differ in sign. On A16 the sweep timer clustered near
10–12 and 22–23 ms. The separate A and C medians of 22.024 and
15.462 ms overstate the improvement seen in matched pairs. Keep the
large outliers, including the 38.75% Mac gain and 21.95% A16 loss.

Each device ran two processes without capture. Each process warmed
A, B and C once, then ran six matched groups in shuffled order
(seed 73191). Each order occurs twice overall. The first Mac screen
exposed an incorrect expected support count on a held no-op job.
The checker was corrected and the screen repeated. Neither screen
is in the confirmation data. Mac used Godot 4.8 and both phones used
the same Godot 4.7.1 APK. Both phones reported thermal status 0
before the test. The two sets of phone runs overlapped on separate
devices. The Mac confirmation followed workspace verification.

[Raw rows](measurements.csv) include the five physics intervals.
[Pairs](pairs.csv) preserve order, B−A collection cost, B−C savings,
A−C net savings, percentage gains and regressions. [Summary](summary.csv)
reports medians and ranges. Calculate differences within each group
before taking medians. A positive elapsed gain favours C. A positive
latency or p95 regression favours A. The paired nearest-rank p95
uses five intervals per arm, so it equals the slowest interval.
The pooled p95 across 60 intervals is descriptive only. Repeated
groups in one process share state and cannot establish sustained
performance or statistical significance.

## Exploratory surface control

After the timed comparison we counted oriented faces on the same
two-layer wall. The [small independent check](../../rust/scripts/physics/patch_faces.py)
compares solid cells against their six neighbours before and after the
edit. The scattered control removes every other cell along X and Y in
a 6 × 6 pattern on the front layer. It does not enter the timing data.

| Operation | Changed cells | Faces lost | Faces gained | Faces changed |
| --- | ---: | ---: | ---: | ---: |
| First cut | 36 | 42 | 54 | 96 |
| Scattered control on intact wall | 36 | 42 | 174 | 216 |
| Overlapping second cut | 20 | 44 | 14 | 58 |
| Repeat | 0 | 0 | 0 | 0 |
| Repair | 1 | 0 | 6 | 6 |

The same change in solid volume produced 2.25 times as many face
changes in the scattered control. These counts precede greedy merging.
Test their predictive value and collection cost in the [4.3 model](../adaptive-cost-model.md#surface-change-candidate).

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-support/README.md#reproduce).
Keep test installs disposable and captures outside Git.

```bash
set -e
cargo test --locked -p voxel-core --test edit_journal --test patch_updates
python3 scripts/physics/patch_faces.py
python3 -m unittest discover -s scripts/tests -p test_patch_report.py
out=$(mktemp -d)
lab=scripts/physics/patch_lab.py
RV_EDIT_JOURNAL=1 python3 scripts/physics/ore_lab.py "$out/ore" --trial ore
capture_patch() (
    local name="$1"
    shift
    python3 "$lab" "$out/${name}Timing" "$@"
    python3 "$lab" "$out/$name" "$@" --film
)
python3 "$lab" "$out/screen"
python3 "$lab" "$out/patch.apk" --export --godot "$GODOT_ANDROID"
device_patch() (
    local device="$2" pkg=org.rivenfjord.patchlab
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/patch.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    capture_patch "$1" --device "$device"
)
device_patch A16 "$A16_DEVICE"
capture_patch Mac
device_patch S26 "$S26_DEVICE"
python3 scripts/physics/patch_report.py "$out" --save "$out/tables" --movie "$out/comparison.mp4"
```
