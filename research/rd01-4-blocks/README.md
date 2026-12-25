# R&D 1.4 · Shared convex blocks for support and collision

**Decision.** Keep this mode optional. It pays for repeated compound
box requests on the tested structures. A support-only workload would
pay more to build the block graph than to use adaptive support.

## Results

Median milliseconds for support plus collision box preparation over
68 edits. The last two columns include CPU mesh rebuilds and brush
work as well. A ratio above one favours shared blocks.

| Device | Separate | Shared | Speedup | Wider cost, separate | Wider cost, shared |
| --- | ---: | ---: | ---: | ---: | ---: |
| Mac | 31.376 | 18.259 | 1.72× | 623.045 | 605.263 |
| Galaxy A16 | 106.373 | 68.420 | 1.55× | 2,454.637 | 2,457.213 |
| Galaxy S26 Ultra | 61.159 | 32.646 | 1.87× | 810.401 | 785.207 |

The wider cost fell by 2.9% on Mac and 3.1% on S26 Ultra. It rose
by 0.1% on A16. In particular, A16's solid-block sequence went from
35.18 to 53.18 ms in that wider measurement. The first six shared
runs spent 51–58 ms on the CPU rebuild. Five of the next six took
31–34 ms. We retained both groups. The cause of the variation is
unknown.

Support alone became more expensive. On Mac it took 5.15 ms before
and 12.21 ms after. Preparing boxes fell from 26.18 to 6.05 ms.
These separate medians need not sum to the median of the paired total.

### Per structure

Each pair shows separate → shared, in milliseconds for support and
box preparation over 17 edits. The final column counts installed boxes
across the released bodies, including small pieces already in flight.

| Structure | Mac | Galaxy A16 | Galaxy S26 Ultra | Moving boxes |
| --- | ---: | ---: | ---: | ---: |
| Raven tower | 12.008 → 9.847 | 50.953 → 36.344 | 26.922 → 20.238 | 27 |
| Bridge | 6.406 → 2.764 | 17.745 → 8.816 | 13.079 → 5.266 | 113 |
| House | 10.604 → 4.750 | 29.136 → 16.316 | 13.573 → 4.900 | 128 |
| Solid block | 2.373 → 0.886 | 6.585 → 4.869 | 6.283 → 2.554 | 28 |

All 4,896 timed edit states matched the corresponding Mac control
for mesh attributes, fragment ownership, box geometry, centre and
inertia. Across the 408 recorded states, installed moving box sizes
and local transforms matched. Of 300 JPEG pairs per device, 300 on
Mac, 289 on A16 and 296 on S26 Ultra were byte-identical. The largest
mean absolute differences over 8-bit RGB channels were 0, 0.040
and 0.0008 respectively. These checks cover separate local physics
runs. They do not establish lockstep network simulation.

## What the two builds do

The baseline is R&D 1.3 at `b40f9c95a` with adaptive support enabled.
After each edit the test requests compound boxes separately. The new
path uses `RivenVolume.set_block_support(true)` on the prepared volume.
It shares the exact partition between these two operations. The
[add-on guide](../../doc/source/fracture.md#share-convex-blocks-with-collision)
covers the opt-in API. Both builds use the same test scenes and the
same limit of 256 shapes per volume, raised from the demo default of 32.

1. The existing [greedy decomposition](../../rust/voxel-core/src/destruction/debris.rs)
   grows disjoint solid boxes in Y, X, Z order. These axis-aligned
   cuboids are the convex blocks in this experiment.
2. The [support graph](../../rust/voxel-core/src/destruction/support/blocks.rs)
   groups opposing faces by their integer plane. Two boxes link only
   when their intervals overlap with positive length on both remaining
   axes. Contact at an edge or a corner cannot carry support.
3. Connected components inherit face or box anchors. Moving fragments
   retain the largest component. The existing budget and centroid
   policy groups the remaining islands into bodies.
4. Extraction transfers whole blocks into each child's grid coordinates.
   The owner can derive the same box colliders and integer mass moments
   without another occupancy scan. The contact skin only affects the
   physical shapes. A fork shares the immutable partition until a sign
   change invalidates it. Saved deltas omit it.

**Why it works.** Each greedy box is a six-connected set. Every pair
of adjacent solid samples either lies inside one box or crosses a
positive-area joint. Conversely each such joint contains a pair of
face-adjacent samples. Contracting boxes therefore preserves components
and no box can straddle two owners after separation.

**Limits.** The graph rebuilds after a cut and its plane buckets can
require quadratic work on many coplanar faces. Above 1,024 boxes the
engine uses the run flood. Terrain contact keeps its existing path.
Collision requests with an insufficient shape budget can still coarsen
the field. The graph never reads these coarsened shapes. The study
keeps the original static triangles when a box set would cover air.
In the tower, 10 of 17 parent requests exceeded the shape budget.
The other structures fit throughout. Every detached body fit.

## What we verified

[Core tests](../../rust/voxel-core/tests/destruction_incremental.rs)
cover all 65,536 pairs of starting and ending occupancy masks on a
2×2×2 grid with opposite anchors, including edge and corner contacts.
The initial detach normalizes unsupported starts. A larger test compares
180 seeded edit batches with the original flood across different
anchor sets, fragment limits and keep-largest requests. Tests also
check a doorway, a second cut on the moving arch, fork isolation,
reload, mass properties, tight collision budgets and an over-limit
checkerboard.

The [probe](../../rust/demo/tools/block_probe.gd) fingerprints the
ordered boxes, centre and inertia from the native call. During capture
it reads the actual box sizes and transforms back from the moving
bodies and draws their edges in turquoise after the last cut.
The [reporter](../../rust/scripts/physics/block_report.py) checks that
each body's installed shape count matches the corresponding released
partition. It compares geometry, material slots, vertex streams, parent
and ordered fragment deltas, and checks when static triangles take over.
The film plays at half speed with short holds. Overlays use per-edit
medians or totals from separate timed processes.

## Timing

We ran the same 17 strokes in each of four scenes on an Apple M5 Pro
with Godot 4.8 and on two Android devices with the 4.7.1 exporter.
Each device runs both release builds in AB then BA order, six fresh
forks per process and scene. For each device and build we sum sequences
at the same repeat index before taking the median across 12 totals.
The [numeric data](measurements.csv) holds one row per sequence.

* `support_ns` includes the support pass and fragment extraction.
* `collision_us` covers the separate box requests for the parent and
  each newly released fragment, including conversion to Godot arrays.
* `rebuild_us` includes the edit, support, extraction, CPU meshing and
  poll. The wider total adds only `collision_us` to this value.
* `static_fallbacks` counts parent partitions over budget on the shared
  path, checked against the installed scene. `moving_boxes` counts all
  active fragment boxes at the end of the sequence.

Timers exclude surface readback, verification, shape node creation,
physics stepping, drawing and networking. The ordinary add-on retains
static triangle collision. Applying these results to that configuration
would overstate the benefit since it need not request parent boxes.
Repeats share a process and thermal conditions. These measurements
describe the four scenes and do not establish frame-rate changes.

## Reproduce

From `rust/`, summarize the published data and run the focused tests.

```sh
python3 scripts/physics/block_report.py ../research/rd01-4-blocks/measurements.csv
cargo test --locked -p voxel-core --test destruction_incremental
python3 -m unittest discover -s scripts/tests -p test_block_report.py
```

For fresh data, use the [R&D 1.2 build and capture instructions](../rd01-2-projection/README.md#reproduce).
Change the archive revision to `b40f9c95a` and keep this checkout's
scripts for both binaries. Add `--blocks` to every call of
`projection_lab.py`, including export and device runs. The extra
repeat film is optional. Replace the final reporting command with

```sh
python3 scripts/physics/block_report.py "$out" --csv "$out/measurements.csv" \
    --movie "$out/comparison.mp4"
```
