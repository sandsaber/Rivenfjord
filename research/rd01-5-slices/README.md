# R&D 1.5 · Profile cuts and graph Voronoi fracture

**Decision.** Expose planar profile cuts and a seeded partition for
connected debris. Leave interior simplification off by default. It
removed 10.1% of the cut triangles in this test and increased CPU time
on every device. A useful next experiment is to simplify once after
editing stops, then measure how many rendered frames repay that cost.

## Results

Median milliseconds for four cuts and full CPU rebuilds. All three
policies run in the same release binary and use the new profile cutter.
A uses the existing oblique partition, B adds interior simplification,
and C keeps simplification and switches to graph Voronoi. Compare A
with B for the cost of simplification and B with C for the change in
partition. There is no unsimplified Voronoi timing in this study.

| Device | A · Oblique | B · Simplified | C · Voronoi + simplified |
| --- | ---: | ---: | ---: |
| Mac, Apple M5 Pro | 11.240 | 14.780 | 14.559 |
| Galaxy A16 | 76.228 | 91.722 | 92.484 |
| Galaxy S26 Ultra | 44.767 | 51.881 | 47.504 |

The simplified oblique mesh saved 7,024 triangles across the four
outputs, or 4.6% of the total. The second inclined stroke remeshes the
same wall, so this sum counts work across edits. It is not a count of
triangles visible in a single frame.

| Cut | Oblique interior | Simplified interior | Voronoi interior | Cut pieces |
| --- | ---: | ---: | ---: | ---: |
| Concave star | 20,180 | 16,232 | 16,304 | 8 |
| Inclined blade, first | 12,916 | 11,730 | 12,254 | 6 |
| Inclined blade, second | 17,568 | 15,678 | 16,432 | 6 |
| Zigzag through a wooden panel | 18,898 | 18,898 | 19,148 | 6 |
| All cut triangles | 69,562 | 62,538 | 64,138 | 26 |
| All triangles | 152,256 | 145,232 | 146,826 | — |

The wooden panel also released one unsupported upper section of 26,928
samples in every policy. None of its smooth oblique interior qualified
for reduction in the A/B comparison. The star lost 19.6% of its cut
triangles. Cube geometry exposes more flat patches in these fixtures.

## Method

The [cut operation](../../rust/voxel-core/src/destruction/slice.rs)
takes a planar contour in model coordinates and a finite half-depth.
It tests sample centres inside the extrusion, using an even-odd test
in the dominant projection. The existing extraction path transfers
selected material, including paint, into editable crops and tests
the surviving field for support. Thin cuts can miss the lattice.
This is a finite polygon sweep along its normal. A curved trajectory
of a moving blade would require additional sweeps.

**Partition.** The Voronoi distance is the number of six-neighbour
steps through selected solid samples. It can show grid-aligned bias.
A hash of the seed chooses the first site. Subsequent sites cover
unreached components first, then use a farthest sample from the
previous breadth-first traversal. A multi-source traversal assigns
a sample once, with ties determined by site and neighbour order.
Each assigned sample has a path to its site through that same region.
Retiring a small site triggers reassignment. A request that cannot
cover all components fails before extraction. Work grows with the
number of sites and selected samples. A temporary owner byte per
volume sample is additional to the queue and crop lists.

**Simplification.** The [mesher](../../rust/voxel-core/src/destruction/mesh/collision.rs)
reuses the planar collision reduction logic for eligible visible cut
faces. Only complete axis-aligned rectangular grids with constant
normals and tangents qualify. The new fan preserves each perimeter
edge. A vertex from another surface in a patch interior disqualifies
that patch. The pass preserves affine interior UVs and leaves the
authored surfaces alone. The extra search, sorting and validation
cost CPU time. We did not measure a GPU speedup.

## Checks and limits

The [Rust tests](../../rust/voxel-core/tests/destruction_slice.rs)
check exact occupancy and ownership of a concave cut, winding reversal,
finite depth, a tilted plane, malformed input, an insufficient budget
on disconnected material, area and directed boundary edges. They also
compare authored attributes and secondary UV arrays. A separate Mac
check repeated the three policies on a worker and matched all 72
synchronous observations outside the timer.

The [scene](../../rust/demo/tools/slice_lab.gd) uses a 6.375 × 4.5 ×
1.5 m panel at 0.09375 m pitch. Stone uses cube meshing and wood uses
smooth meshing. Each benchmark orders processes ABC then CBA, with
six sequences per process. Cut indices 0–3 follow the table. Seeds
are 731 for each first stroke and 732 for the second inclined cut.
The [CSV](measurements.csv) holds 432 timed observations. Each median
sums the four times for one repeat before pooling 12 repeats. Timing
starts after invalidating the mesh and covers the slice, partition,
support and full native remesh through poll. It excludes readback,
collision installation, drawing and rigid-body stepping. Repeats
share caches and thermal state. Timings are local to the devices.

The [reporter](../../rust/scripts/physics/slice_report.py) verifies
the same parent delta and unsupported pieces for each cut in all
policies. Within each policy the fragment deltas, counts, triangle
totals and exterior hashes match across devices, runs and 36 filmed
cut events. A and B have identical fragment ownership and exterior
arrays. C changes the partition, so its ordered exterior arrays can
differ. The reporter checks that parent and fragment counts sum
to the original occupancy after each cut.
The Rust fixture separately checks that occupied positions are unique.

**Playback.** All captures use Jolt at a fixed 60 Hz. The film shows
every second frame at half speed with brief holds. Colours identify
pieces. Chips are initially frozen to show the partition. In a pilot
the zero-width cut locked them against the wall. The demo gives them
outward velocity and enables contact with the quay immediately.
Contacts with the wall and sibling pieces resume once a piece moves
two metres forward. The unsupported panel can hit the remaining wall.
This staging is specific to the comparison scene. The native cutter
returns geometry and ownership without imposing velocities or collision
filters. The film illustrates shape and motion, not physical accuracy
at the instant of separation.

## Reproduce

Run from `rust/`. The [API guide](../../doc/source/fracture.md#cut-a-planar-profile-into-pieces)
shows how to request a cut. To recompute the table and test the core,

```sh
python3 scripts/physics/slice_report.py ../research/rd01-5-slices/measurements.csv
cargo test --locked -p voxel-core --test destruction_slice
python3 -m unittest discover -s scripts/tests -p test_slice_report.py
```

For fresh data, follow the [build setup](../rd01-1-adaptive/README.md#reproduce)
through the two release extension builds. This study used Godot 4.8 on
Mac and the 4.7.1 Android exporter. Set `GODOT_ANDROID` and the two
local adb selectors, and use disposable installs. The movie needs
Pillow, FFmpeg and Arial or `RV_FONT` and `RV_BOLD` paths.

```bash
set -e
out=$(mktemp -d)
lab=scripts/physics/slice_lab.py
run_slice_trials() {
    local folder="$out/$1"
    shift
    python3 "$lab" "$folder/ABC" "$@"
    for policy in voronoi compact oblique; do
        python3 "$lab" "$folder/CBA" "$@" --trial "$policy"
    done
    python3 "$lab" "$folder/film" "$@" --film
}
run_slice_trials Mac
python3 "$lab" "$out/probe.apk" --export --godot "$GODOT_ANDROID"
run_slice_phone() {
    adb -s "$2" install "$out/probe.apk"
    adb -s "$2" reverse --no-rebind tcp:42910 tcp:42910
    run_slice_trials "$1" --device "$2"
    adb -s "$2" reverse --remove tcp:42910
    adb -s "$2" uninstall org.rivenfjord.slicelab
}
run_slice_phone A16 "$A16_DEVICE"
run_slice_phone S26 "$S26_DEVICE"
python3 scripts/physics/slice_report.py "$out" --csv "$out/measurements.csv" \
    --movie "$out/comparison.mp4"
```
