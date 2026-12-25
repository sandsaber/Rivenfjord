# R&D 1.3 · Surface queries on overlapping shells

**Decision.** Use a bounded XZ index for vertical rays through
potentially overlapping shells. Keep the existing tree for nearest-face
selection, small meshes and cases that exceed the memory budget.

## Results

On the Mac, 16,900 surface queries across 56 intersecting beams took
45.770 ms with the previous build and 35.420 ms with indexed columns
(1.29×). Preparing the source took 173.0 µs and 208.0 µs,
respectively. These are separate medians from 12 runs per build.

Median edit and CPU rebuild time in milliseconds follows. Each structure
receives 17 edits. The combined workload has 68 edits. Ratios divide
the R&D 1.2 median by the R&D 1.3 median.

| Device | Structure | R&D 1.2 | R&D 1.3 | Speedup |
| --- | --- | ---: | ---: | ---: |
| Mac | Tower | 18.088 | 17.908 | 1.01× |
| Mac | Bridge | 141.766 | 97.258 | 1.46× |
| Mac | House | 768.385 | 460.834 | 1.67× |
| Mac | Solid | 6.388 | 6.307 | 1.01× |
| Mac | All | 935.156 | 583.215 | 1.60× |
| Galaxy A16 | Tower | 86.192 | 87.207 | 0.99× |
| Galaxy A16 | Bridge | 556.340 | 345.402 | 1.61× |
| Galaxy A16 | House | 3,373.486 | 1,905.286 | 1.77× |
| Galaxy A16 | Solid | 31.704 | 32.516 | 0.98× |
| Galaxy A16 | All | 4,056.782 | 2,377.108 | 1.71× |
| Galaxy S26 Ultra | Tower | 39.196 | 42.224 | 0.93× |
| Galaxy S26 Ultra | Bridge | 183.651 | 167.794 | 1.09× |
| Galaxy S26 Ultra | House | 1,031.432 | 556.068 | 1.85× |
| Galaxy S26 Ultra | Solid | 18.581 | 18.726 | 0.99× |
| Galaxy S26 Ultra | All | 1,257.601 | 793.409 | 1.59× |

The house gained the most on all three devices. Bridge results varied
with the run order on S26 Ultra. The first pair went from 167 to 181 ms,
the second from 215 to 166 ms. The tower and solid block showed no
consistent benefit. On S26 Ultra the tower took about 3 ms more over
17 edits. These timings do not establish a general speedup on scenes
without overlapping surfaces.

## Visual checks

All 4,896 timed edit states matched the 68 reference signatures
from the R&D 1.2 Mac build, including the parent, detached pieces,
material slots and vertex arrays. Each video pair has 300 frames.
The repeat uses two captures from the same baseline build.
The last columns give the highest frame mean of absolute differences
in decoded 8-bit RGB channels, on a scale from 0 to 255.

| Device | Identical JPEGs | Identical on repeat | Worst mean | Worst mean on repeat |
| --- | ---: | ---: | ---: | ---: |
| Mac | 300 | — | 0 | — |
| Galaxy A16 | 292 | 283 | 0.073426 | 0.128119 |
| Galaxy S26 Ultra | 296 | 283 | 0.004213 | 0.244041 |

Both phones had fewer changed frames and a lower worst frame mean
than in the control repeat. Individual channel peaks were 48 on A16
and 39 on S26 Ultra, versus 40 and 70 in the respective controls.
The A16 peak occurred in a small patch of background on the solid
block shot. The recordings support unchanged surface quality on this
workload. They do not establish pixel identity on Android.

Two early Mac recordings ended before all 300 images arrived. We used
a complete new run with frame counters and a higher exit limit. It
finished at engine frame 608, inside the original limit of 650. The
cause of those interrupted capture streams remains unknown.

## Why a second index helps

The [source mesh](../../rust/voxel-core/src/destruction/source.rs)
uses a bounding volume hierarchy (BVH) for proximity and ray queries.
Two beams can overlap. A nearby triangle may then lie entirely inside
the union. To distinguish an exposed surface from a buried one, the
engine checks the winding number on both sides of the candidate point.
Each check needs crossings of a vertical line with the mesh.

The [column index](../../rust/voxel-core/src/destruction/source/bvh.rs)
maps an XZ cell to the BVH leaves whose projected bounds touch it.
Each entry uses one 32-bit word for a leaf ID and a four-bit triangle
mask. A count pass builds the offsets and a second pass fills one flat
array. Each query visits the candidates in that cell and retests the
exact leaf bounds. The index lives on the immutable source mesh, so an
edit or fragment that still references it can reuse the same storage.

**Why the answer is preserved.** The same monotone coordinate mapping
assigns points and both ends of each inclusive leaf interval to bins.
Every leaf that contains the point is therefore a candidate. Ordering
by the original depth-first layout and visiting face slots from low to
high preserves the order of the old traversal. When two projected
vertices coincide, one edge function is zero and the other two cancel.
The mask can omit that face. The remaining candidates use the original
double-precision intersection test and half-open edge rule. The nearest
triangle search, source-order ties and per-face attributes are unchanged.

**Limits.** Only sources flagged for possible overlap with at least
32 triangles and two nonzero projected extents qualify. The side length
is the integer square root of the triangle count clamped to 16–48.
A mesh can use at most 64 entries per triangle on average and 262,144
entries in total. The maximum payload is 1 MiB of entries plus 2,305
offsets of four bytes each. Allocation failure or exceeding either
budget leaves the BVH traversal in place. The index adds setup time.
Meshes with many layers in the same column can still require many
intersection tests.

## Measurement and correctness

The [direct probe](../../rust/voxel-core/examples/surface_queries.rs)
builds 56 intersecting beams in four levels and samples a 65 × 65 × 4
grid in object space. Its binary output includes material ID, signed
distance, normal, UV, secondary UV and colour. All 845,000 bytes must
match. After a warm-up pair, we alternate which build runs first in
12 pairs of fresh processes. [Query timings](queries.csv) separate
source preparation and lookup. Serialization happens after the timer.
The BVH unit tests also compare the ordered crossing heights bit for
bit and their directions at three scales, on and next to bin boundaries.
A separate case forces the fallback with coincident projected bounds.

The game test repeats the [R&D 1.2 protocol](../rd01-2-projection/README.md#method)
with `51672edc7` as the baseline. Both builds keep the corner cache.
The [measurements](measurements.csv) cover 17 edits on each of four
structures, with six fresh instances per process in AB then BA order.
For each build, sum the four edit sequences at the same repeat index
and take the median over 12 sums. The timer includes the brush, support
and CPU mesh rebuild. It excludes source preparation, GPU upload,
attribute hashing and rendering. Values describe this workload on one
Mac M5 Pro, one Galaxy A16 and one Galaxy S26 Ultra. Clock speeds and
temperature were uncontrolled. The fixed-tick captures show the visual
result independently of the timed runs.

## Reproduce

Run from `rust/`. To read the published edit data and run the core checks,

```sh
python3 scripts/physics/projection_report.py ../research/rd01-3-surface/measurements.csv
cargo test --locked -p voxel-core --lib destruction::source::bvh::
cargo test --locked -p voxel-core --test destruction_unions --test destruction_finish
```

For the direct probe, build the same example against both revisions
and compare its complete output. Run each pair with other builds idle.

```bash
set -e
out=$(mktemp -d)
git -C .. archive 51672edc7 rust | tar -xf - -C "$out"
cp voxel-core/examples/surface_queries.rs "$out/rust/voxel-core/examples/"
(cd "$out/rust" && cargo build --locked --release -p voxel-core --example surface_queries)
cargo build --locked --release -p voxel-core --example surface_queries
before="$out/rust/target/release/examples/surface_queries"
after=target/release/examples/surface_queries
for i in {0..12}; do
    if (( i % 2 )); then
        "$before" >"$out/a"
        "$after" >"$out/b"
    else
        "$after" >"$out/b"
        "$before" >"$out/a"
    fi
    cmp "$out/a" "$out/b"
done
```

For fresh device captures, use the [two-build instructions](../rd01-2-projection/README.md#reproduce)
in a fresh directory. Replace the archive revision there with `51672edc7`
and add `--study 1.3` to the final `projection_report.py` invocation
to label the movie. Keep the current scripts for both native builds.
