# Flow through an edited voxel wall

## Decision

Keep the live basin solver unchanged. The [experiment](../voxel-jolt/src/bin/castle_server/water_study.rs)
found a faster, more accurate discharge calculation for the seven cellar
openings. The saving is about six nanoseconds per evaluation on this Mac.
For one cellar at 60 Hz that is under half a microsecond per second of
simulation. It gives us a test for a larger connected district.

## From cells to width changes

The [current implementation](../voxel-core/src/destruction/flood.rs)
checks which voxel columns go all the way through the wall after an edit.
At each water step it evaluates the head at the midpoint of each wet row.
The server precomputes the eight possible masks for the three seals,
including the intact wall. A blind cut never enters the opening profile.

For a vertical opening the discharge law treats the part below the
downstream level as submerged and the rest as free flow. See
[IGNOU, Unit 3, large orifices](https://egyankosh.ac.in/bitstream/123456789/29677/1/Unit-3.pdf)
and the [HEC-RAS hydraulic reference, gate flow](https://www.hec.usace.army.mil/software/hec-ras/documentation/HEC-RAS%20Hydraulic%20Reference%20Manual-v6.4.1.pdf#page=265).
The following representation adapts those existing equations to a
voxel mask. We have not established priority for this representation.

Let $H$ and $L$ be the higher and lower water levels above a shared
datum. The open width $w(z)$ changes at row boundaries. Define
$A(L)=\int_0^L w(z)\,dz$ and $d=H-L$. Using the same coefficient 0.62
as the demo, the magnitude of the instantaneous discharge is

$$
Q=0.62\sqrt{2g}\left[
 A(L)\sqrt d+
 \frac23\left(w(L)d^{3/2}+
 \sum_{L<z_i<H}\Delta w_i(H-z_i)^{3/2}\right)
\right].
$$

A row contributes a positive change at its bottom and a negative one at
its top. Combine coincident edges and discard zero changes. Store the
cumulative area and width after each change. Binary search finds the
last edge at or below the lower waterline. One square root covers the
whole submerged portion. Only changes between the two levels need
individual evaluation. This integrates the square-root head exactly
under the piecewise-constant width model, up to numerical precision.

## Results on the Mac

The experiment divides the 81.6 m³ water inventory between the 32 m² and
24 m² basins in 257 ways. Seven nonempty masks give 1,799 cases. The
reference uses 1,024 horizontal slices per wet voxel row. Values below
measure disagreement with numerical integration before rounding, transfer
limits or item displacement. They do not measure error against real water.

| Kernel | Mean absolute difference per 60 Hz step | Maximum |
|---|---:|---:|
| Row midpoints | 20.722 mL | 100.395 mL |
| Width changes | 0.00033 mL | 0.00243 mL |

| Profile | Midpoint | Width changes | Speed ratio |
|---|---:|---:|---:|
| Seven actual breaches | 18.32 ns | 12.19 ns | 1.50× |
| 56 contiguous rows of equal width | 33.81 ns | 1.26 ns | 26.83× |
| 56 isolated horizontal slots | 33.77 ns | 42.57 ns | 0.79× |

These are median times over seven batches of 269,850 evaluations in a
release build. Both kernels use prepared, sorted inputs. Times exclude
validation, profile construction, integer accounting, Jolt and rendering.
A rectangle has only two changes. A grate can have twice as many edges
as rows. For the real masks, 14–43 rows became 12–32 edges.

From `rust/` run

```sh
cargo test --locked --release --manifest-path voxel-jolt/Cargo.toml --bin castle_server water_study -- --include-ignored --nocapture --test-threads=1
```

## Next voxel experiment

Test whether the engine can maintain small summaries for edited regions
without rescanning all their cells. [OpenVDB's tree and tiles](https://www.openvdb.org/documentation/doxygen/overview.html)
are a useful reference for sharing uniform regions. Our proposed unit of
work is an edited column and its two neighbouring height boundaries.

1. For a thin seal keep a count of remaining solid samples per column.
   On a transition to or from zero, adjust the row width and its two
   boundary changes. Check the original solid mask so empty space outside
   the seal never counts as a hole.
2. Keep the exact spatial mask for jet location and pressure on objects.
   Two openings with identical widths can be on opposite sides of a room.
   Their net flow can match while their forces differ.
3. For load-bearing walls try adding first and second moments of the
   surviving area. Use them only to shortlist changed sections. Disconnected
   fragments can share the same moments, so connectivity still needs a
   separate check.
4. Replay cuts, overlapping holes, repairs and a restart at 1, 100 and
   1,000 openings. Compare a full rescan, dirty rows and width changes on
   the same inputs. Count bytes per active wall, rebuild time, physics p99,
   flow error and conservation after integer rounding. Reject the shortcut
   if a blocked passage opens or a detached wall remains load-bearing.

A runtime change would also need versioned flood replay and saved-world
checks. Existing saves rely on the current transfer sequence.
