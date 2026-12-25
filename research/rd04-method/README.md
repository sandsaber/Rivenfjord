# R&D 4.0 · What should a world edit invalidate?

**Decision.** Start 4.1 with the cost of rebuilding geometry and
collision after two overlapping edits. Log the inputs each result
actually read, including neighbours. Keep a full rebuild as the
correctness reference. A journal that only speeds up the bookkeeping
has little room to help the measured mining route.

This study contains a current Mac profile, a small numerical control
and a focused review of prior work. The [experiment protocol](protocol.md)
defines future comparisons. The [R&D 4 plan](../rd04-plan.md) tracks
implementation. This stage leaves the runtime, saves and defaults alone.

## Where the time went

Three fresh Godot 4.8 processes ran the existing [ore route](../../rust/demo/tools/ore_lab.gd)
on an M5 Pro, release extension at `0fca5dd7b`, high profile, 1280 × 720,
one 60 Hz simulation tick per frame, no recording. Each run removed 277
cells, credited 206 gold cells and released 25 bodies after the last post
broke. All 18 rocks fell and the passage ended blocked. The independent
[material replay](../../rust/voxel-core/examples/material_replay.rs) also
restored a detached panel and completed its heat reaction on 64 samples.

| Process | Seven strikes (ms) | Mesh and shape within strikes (ms) | Other work within strikes (ms) | Worst four-frame window (ms) |
| --- | ---: | ---: | ---: | ---: |
| 1 | 34.405 | 32.767 | 1.638 | 11.322 |
| 2 | 37.932 | 36.119 | 1.813 | 9.004 |
| 3 | 36.638 | 34.834 | 1.804 | 8.891 |

The [21 observations](ore.csv) cover the first seven strikes per process.
The last column is the longest individual frame among the strike frames
and their next three frames. The median of the three ratios of summed
rebuild time to summed pick time was **95.22%**. The fifth cut removed
five cells and took 5.302 ms to rebuild at the median. The third removed
63 and took 5.395 ms. These are different locations and histories. The
comparison motivates varying edit size under controlled conditions.

The [vein](../../rust/demo/mine/vein.gd) already shares triangles between
the mesh and collider. It still rebuilds the whole 28 × 15 × 13 work face
after each successful cut. The timer includes both outputs and assigning
them to the scene. It cannot isolate duplicate scans, collider cooking,
delayed physics work or GPU execution. With the rebuild unchanged, even
removing all other synchronous pick work would give only about 1.05×
on this ratio. That bound applies to the pick call alone.

Earlier [shared box measurements](../rd01-4-blocks/README.md) reinforce
the distinction. Recomputing the 68-edit totals from the archived CSV
gave 1.55× for support plus boxes on A16, while the wider time went from
2,454.637 to 2,457.213 ms. The [adaptive grid](../water-grid/README.md)
also reduced the work count while increasing CPU cost. Those device
results are historical controls. Only the Mac profile above is new.

## Sand and water behind the same gate

[Gate preflight](gate.py) is a dimensionless-time test of scheduling and
volume accounting. It starts with eight filled columns on a level bed,
each 0.1 m long, 1 m wide and 0.6 m high, followed by 24 empty columns.
For a submerged bed the whole channel also contains water up to 0.8 m.
There is no external source or sink. Each height unit is 0.1 mm, so a
unit of bulk volume is 10 ml.

For adjacent heights let `d = h_left − h_right`. All faces read the
same snapshot. Transfer the following signed number of height units
from left to right, then commit both sides together.

```text
q = sign(d) × floor((max(0, |d| − T) + 2) / 4)
hᵢ(next) = hᵢ + qᵢ₋₁ − qᵢ
```

Water uses T = 0. The dry and submerged beds use T = 600 units, a
60 mm drop over 100 mm, equivalent to a chosen slope of 0.6. Integer
rounding leaves up to one extra unit of difference per face. The
coefficient and slope are test inputs, with no calibrated time scale.
This relaxation omits inertia, pressure waves and grain contacts.

Compare a complete scan with a reverse-order pass over active faces.
Initially every face is active. After a transfer only the changed face
and its two neighbours need another check because the rule reads only
two heights. Every intermediate column and both inventories must match
exactly. A nonlocal rule would need a different wake set.

| Case | Updates to rest | Full / active face visits | Solid volume (L) | Water (L) | Final extent (m) | Height range (mm) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Water | 2,122 | 65,782 / 61,536 | 0 | 480 | 3.2 | 3.0 |
| Dry grains | 214 | 6,634 / 2,102 | 288 | 0 | 1.3 | 600 |
| Submerged grains | 214 | 6,634 / 2,102 | 288 | 2,272 | 1.3 | 600 |

The [results](gate.csv) count the extent of the moving phase, measured
from the left wall. The two grain cases keep a solid fraction of 0.6.
Each transferred bulk unit moves 6 ml of solids. Underwater, exactly
6 ml of water moves back. That enforces a level free surface with one
water inventory. The two grain runs coincide **by construction** because
the toy has no feedback from pore pressure or drag. Their equality is a
negative control for a future two-way model. No conclusion about real
wet sand follows from it.

Active scheduling skipped 68.3% of grain face visits and 6.5% of water
face visits. Neither figure measures runtime. The difference suggests
testing distinct wake policies on the same change log. The 3D benchmark
must charge the cost of constructing those sets.

## Reproduce

From `rust/`, the first commands require only Python 3 and the checkout.
The Rust replay uses a loopback socket. Keep the raw traces local.

```sh
set -e
study=../research/rd04-method
out=$(mktemp -d)
python3 "$study/gate.py" > "$out/gate.csv"
diff -u "$study/gate.csv" "$out/gate.csv"
python3 scripts/physics/rd04_baseline.py --csv "$study/ore.csv"
python3 scripts/physics/block_report.py ../research/rd01-4-blocks/measurements.csv
python3 -m unittest discover -s scripts/tests -p test_rd04_baseline.py
cargo test --locked -p voxel-core --test destruction_elements --test destruction_incremental --test destruction_support
cargo run --locked --release -p voxel-core --example material_replay
```

For a new Mac profile use the same shell and a graphical session with
Godot 4.8 on PATH. The runner launches a new process per route. Compare
the events, nested costs and frame tails. Timings vary with the machine.

```sh
cargo build --locked --release -p voxel-gdext
mkdir -p demo/bin
cp target/release/libvoxel_gdext.dylib demo/bin/
for i in 1 2 3; do
    python3 scripts/physics/ore_lab.py "$out/run$i" --trial ore --listen-port 42911
done
python3 scripts/physics/rd04_baseline.py --traces "$out" --save "$out/ore.csv"
```

Read the [model comparison](models.md) for the limits of each method and
the [protocol](protocol.md) for the next experiment.
