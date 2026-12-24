# R&D 4.2d · Mass frames for rotating fragments

**Keep the page cache opt-in.** It reduced the cost of the nine mass
queries on the loaded room. Cutting, rebuilding and reopening fragments
still dominate this replay. Use the full tensor for asymmetric pieces
in the lab. The existing debris defaults and the separate native Jolt
castle server retain their previous diagonal handoff.

The intact room had **22.70% relative inverse inertia error** with the
diagonal-only control. Applying the principal basis brought the worst
readback error across all bodies and devices below 0.00004%. This
measures agreement with a tensor derived from the voxel model.
It does not measure agreement with real materials.

Direct and cached outputs agreed exactly at all nine stages on Mac,
A16 and S26 Ultra. Against independent rectangular solids the maximum
centre discrepancy was 0.000000211 m and the largest tensor entry
difference was 0.0037 kg·m². Across the six full-tensor splits, the
largest relative errors in linear momentum, angular momentum and energy
were below 0.0000005 before impulses.

## Query and sequence times

Each cell gives the direct and cached medians in milliseconds.
Only the direct and cached full tensor paths enter this comparison.

| Device | Small cut | Nine queries | Full sequence |
| --- | ---: | ---: | ---: |
| Mac M5 Pro | 0.054 → 0.006 | 0.367 → 0.2065 | 10.473 → 10.2585 |
| Galaxy A16 | 0.175 → 0.0195 | 1.2475 → 0.732 | 57.896 → 57.0875 |
| Galaxy S26 Ultra | 0.056 → 0.006 | 0.3775 → 0.2065 | 15.9565 → 16.154 |

Caching won all 36 paired sums of the nine queries. Median paired
savings were 43.96%, 42.46% and 45.19%. For the complete sequence,
savings were 1.17%, approximately zero and 1.31%. S26 had a higher
cached median despite winning 10 pairs. Marginal medians and the
median of within-pair changes answer different questions. These
short sessions do not establish an FPS improvement.

A small cut changed eight metal samples. The next query read 4,096
of 59,488 grid entries. The repeated query with no edit read none.
After splitting at x = 0, the retained piece required 55,296 entries
and the new crop required all 32,032 of its entries. The reopened crop
also started cold. This is page reuse within a surviving field. It
does not transfer cached sums to a child with a new grid origin.
The intact cache stores 2,640 bytes for 30 optional page records,
excluding allocation overhead. Combining the page records costs time
even when every page is warm.

## Mass and the change of frame

The [4.2c bake](../rd04-2c-room/README.md) supplies a hollow loft. The
front wall comes off for a cutaway view. A 1.5 × 1.5 × 1.25 m iron load
sits near one corner. Timber and metal use the existing game densities
of 650 and 5,500 kg/m³. The exposed deck, cap and three walls hold
12,000 wood samples. The load adds 1,440 metal samples at 12.5 cm pitch.
Decorative trim and windows add no mass. These are game parameters.

| Piece | Occupied samples | Mass (kg) | Model-space centre (m) |
| --- | ---: | ---: | --- |
| Loft | 13,440 | 30,703.125 | (0.882, 3.686, 0.523) |
| Left | 6,000 | 7,617.1875 | (−1.797, 3.875, −0.342) |
| Right before its second cut | 7,440 | 23,085.9375 | (1.766, 3.624, 0.808) |
| Right back | 3,432 | 4,357.03125 | (1.760, 3.875, −1.510) |
| Right front with cargo | 4,008 | 18,728.90625 | (1.767, 3.565, 1.348) |

The [core](../../rust/voxel-core/src/destruction/inertia.rs) sums density,
three first moments, three squared coordinates and three products in
integer grid coordinates. Each page uses the volume origin. The
[central tensor](../rd04-models/README.md#3-mass-properties-and-later-candidates)
includes each cube's own inertia. A crop has its own pitch-aligned
origin in the original model. Jacobi rotations produce a right-handed
basis of principal axes. Near repeated eigenvalues, compare the
reconstructed tensor instead of assigning meaning to any one axis.

Call `Volume::mass_frame(substrate, reference_density, cached)` in Rust
or `RivenVolume.mass_frame(material, density, cached)` in Godot. A valid
result reports mass in kg, model centre in metres, central tensor and
principal moments in kg·m², the principal-to-model basis, scanned sample
count and cache payload bytes. Empty volumes and invalid requests yield
no frame. The binding returns an empty dictionary for pending work.
Direct mode ignores existing sums. The cache is optional and stays
local to a field. Forks share it until a change to occupancy or the
material of a solid sample. Changing the substrate requires new sums.
Changing only the common reference density rescales the result.

The [Jolt adapter](../../rust/demo/tools/inertia_body.gd) places the
body origin at the centre of mass and rotates it by the principal basis.
The visual and exact box colliders receive the inverse local transform.
For each child, the angular velocity is the parent's and the centre
velocity is $v_i=v+\omega\times(c_i-c)$ in world coordinates.
The [handoff check](splits.csv) compares poses, linear momentum, angular
momentum including the orbital term, and kinetic energy before any
separation impulses. Its reference uses the full tensor in both arms.
The diagonal control can therefore pass the transfer check while still
applying the wrong inertia in the physics solver.

## What the recording checks

The same local inputs run on all three devices. At tick 90 the hoist
releases the body with spin. At tick 132 the model splits at x = 0.
At tick 177 its right piece splits at z = 0. Each split adds opposing
central impulses and an explicit torque impulse on the new child after
the conservation check. Gravity is scaled to 35% and colliders interact
only with the quay. The video plays at half speed. Rings show the
projected body centres. The experiment excludes fragment-to-fragment
contact, multiplayer, server saves and native castle replication.

The [readback](readback.csv) compares Jolt's world inverse inertia
with the inverse of the rotated reference tensor. The relative error
is the Frobenius norm of the difference divided by the reference norm.
We check the whole at tick 60, both pieces at 138 and all three at 183.
Each analytic [box control](../../rust/scripts/physics/inertia_lab.py)
integrates the timber panels and cargo independently and checks all
nine [mass frames](frames.csv), including the eight-sample notch.
The Python check also reconstructs each tensor from the axes and values.

[Projected centre differences](motion.csv) report the maximum over
pieces per sample at 1280 × 720. A16 and S26 Ultra agreed at every
sample. With the full tensor the largest Mac-to-A16 separation was
19.46 px, with a final gap of 12.82 px. The diagonal run reached
84.25 px. These are observations from one pair of recordings per
device. They do not establish deterministic contact response or a
general improvement in trajectory accuracy.

## Controls and measurement boundaries

The [Rust tests](../../rust/voxel-core/tests/fragment_inertia.rs)
check mirrored three-cube elbows with opposite products of inertia,
empty and nearly symmetric fields, material replacement, fork isolation
and a repeated split across reload. They verify unique sample ownership
and recombine the child tensors with the parallel-axis theorem.
A separate signed tetrahedron integral checks a closed box at 25,
12.5 and 6.25 cm pitch. It rejects missing and reversed triangles
before import can repair the winding. This control covers one uniform
box, not general overlapping meshes or variable-pitch mixtures.

The [timing replay](../../rust/demo/tools/inertia_lab.gd) uses two
fresh processes per device. Both compute full tensors by both methods,
with six alternating pairs per launch and reversed initial order.
Each pair starts from equivalent forks. The [nine calls](timings.csv)
cover initial calculation, repeat, notch, refill, both pieces after
the first cut, a reload of the right piece and its two children after
the second cut. The [summary](summary.csv) sums each run before taking
medians. Paired savings use the median of $100(1-t_{cached}/t_{direct})$.
A tie counts as zero wins.

Timers include binding conversion. Single calls have microsecond
resolution. A zero reading is below resolution. The full sequence
includes edits, cuts, mesh work, tile draining, encoding and reopening
the child delta. It excludes initial baking, creation of the starting
fork, Jolt integration, rendering and recording. Sequence time repeats
on each step row. Count it once per run. Separate capture launches
compare diagonal and full inertia. Their flight times do not enter
the cache benchmark.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-support/README.md#reproduce).
Build both release extensions first. The captures use Godot 4.8 on Mac
and one Godot 4.7.1 Android APK. We ran the two phones concurrently via
different local ports. These commands reuse a single port sequentially.
Use disposable installs, Pillow and FFmpeg. Keep the movie, logs, ADB
selectors and raw traces local.

```bash
set -e
cargo test --locked -p voxel-core --test fragment_inertia
python3 -m unittest discover -s scripts/tests -p test_inertia_report.py
out=$(mktemp -d)
lab=scripts/physics/inertia_lab.py
capture_inertia() (
    local name="$1"
    shift
    python3 "$lab" "$out/${name}Timing" "$@"
    python3 "$lab" "$out/$name" "$@" --film
)
capture_inertia Mac
python3 "$lab" "$out/inertia.apk" --export --godot "$GODOT_ANDROID"
device_inertia() (
    local device="$2" pkg=org.rivenfjord.inertialab
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/inertia.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    capture_inertia "$1" --device "$device"
)
device_inertia A16 "$A16_DEVICE"
device_inertia S26 "$S26_DEVICE"
python3 scripts/physics/inertia_report.py "$out" --save "$out/tables" --movie "$out/comparison.mp4"
```
