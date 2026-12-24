# Edit geometry, structural reach and inertia

[Plan](../rd04-plan.md) · [Cost model](../adaptive-cost-model.md) · [Baked fracture](hybrid.md)

The [Rust controls](../../rust/voxel-core/tests/edit_models.rs) compare
two face counts with explicit geometry, then exercise the greedy mesher
and the support solver. These checks extend the [4.2 wall experiment](../rd04-2-shared/README.md)
before the performance trials. They establish correctness and limits
of the proposed inputs. They provide no timing or device comparison.

## 1. One edit log, distinct tests for reuse

A change of occupancy may affect the boundary of a solid, the number of
greedy rectangles and the route to a structural anchor in different ways.
The [4.2 implementation](../../rust/voxel-core/src/edition/patch.rs)
already separates consumer masks. Test whether a small set of features
per consumer improves scheduling on held-out scenes. A missed geometric
or structural dependency invalidates the result regardless of speed.

### Counting oriented unit faces from an edit alone

Let $o_x$ be 0 for air or 1 for an opaque solid. Let $d_x$ be final minus
initial occupancy at $x$. Count each unoriented face-neighbour pair
including seams and the exterior once. Then

$$
D_F = \sum_{\{x,y\}} |d_x-d_y| = 6m-2(E_+ + E_-).
$$

Here $m$ counts cells with nonzero net changes. $E_+$ and $E_-$ count
adjacent pairs added together and removed together, respectively.

**Proof.** Fix an ordering of the endpoints of each grid edge. The old
signed jump $o_x-o_y$ is −1, 0 or 1. These states encode the two possible
face orientations and no face. Its absolute change counts zero for an
unchanged face, one for appearance or disappearance and two for reversal.
Summing gives the first equality. Allocating six incidences to each
changed cell counts each equal-sign internal pair twice instead of zero.
An opposite-sign pair contributes two, exactly as required.

In [the journal](../../rust/voxel-core/src/edition/journal.rs) an accepted
palette change includes cell, channels, before and after. Use the first
and last occupancy in the interval. Discard cancellations and colour-only
edits for this **geometric** metric. Preserve the separate finish channel.
The 4.2 square has 36 cells and 60 internal adjacencies, giving 96.
Its scattered control has none, giving 216. The tests checked both
equalities against explicitly enumerated faces for all 65,536 ordered pairs
on a 2³ grid embedded in air. The count excludes smooth isosurfaces,
material boundaries, transparency and per-face shading.

**Bitset control.** The test packs separate added and removed Y columns
in 64-bit words. Shift and AND along Y, compare matching bits in adjacent
X and Z columns and count each pair once. Carry across the 63/0 seam,
including negative coordinates. A second check spans 131 rows. The
test uses ordered maps for clarity. [4.2b](../rd04-2b-packed/README.md) compared reusable scratch masks
with a sorted sparse list and rebuilt the mesher masks on each call.
Persistent masks across edits remain untested. Bit-packed
[face culling](https://github.com/cgerikj/binary-greedy-meshing) is an
existing technique. Include conversion, neighbour reads and maintenance
when comparing total cost.

### Same edit, different mesh

The [greedy mesher](../../rust/voxel-core/src/meshers/cubes/greedy.rs)
compares both raw colour and orientation. Two 10 × 10 × 3 walls had
identical initial geometry, indices, normals and colours. Remove the same
6 × 6 patch from the front layer to reveal the middle layer.

| Hidden surface | Removed | Changed faces | Recess floor quads | Whole wall quads |
| --- | ---: | ---: | ---: | ---: |
| Solid colour | 36 | 96 | 1 | 6 → 14 |
| Two opaque colours in a checkerboard | 36 | 96 | 36 | 6 → 49 |

This is a counterexample to predicting output size from the geometry of
the edit alone. It does not show a runtime ratio. For 4.3 try a count of
colour and orientation runs in affected slices, including their edges.
Capture it during classification if possible. Count the cost of obtaining
the feature. Avoid using the final quad count to choose a path before
meshing. Fit and test on different materials, cut sizes and structures.

### Same edit, different support

The fixture spans three 16-cell blocks along X. A 48-cell walkway has one
foot at X=0 and a bypass from X=2 through X=8. Both cuts remove one cell
inside the first block and leave occupancy on all block boundaries intact.

| Cut | Changed faces | Anchored after cut | Unsupported after cut |
| --- | ---: | ---: | ---: |
| X=5, inside the bypass | 6 | 60 | 0 |
| X=11, past the bypass | 6 | 24 | 36 |

A boundary occupancy mask cannot certify unchanged reachability.
For six-connected support, label each occupied boundary cell by local
component. Compare **the partition** of boundary cells into components,
independent of label numbering, together with anchor membership per
component. If both remain unchanged, the exterior connectivity graph
can reuse those relations. Still handle internal islands, changed
membership and mass locally. Update weights and loads separately.
A changed relation can require a global traversal. Use full reachability
as a control. The [two-level approach](https://stb.handmade.network/blog/p/1136-connected_components_algorithm)
has prior art. Compare with [existing path repair](../../rust/voxel-core/src/destruction/support/incremental.rs)
and [exact block links](../../rust/voxel-core/src/destruction/support/blocks.rs)
before adding persistent state. [4.2c](../rd04-2c-room/README.md) now
replays both cuts through the tile graph and checks the retained and
released samples against the full scan.

## 2. Dry grain controls for 4.2a

- Compare the final radius along the axes and diagonals, in equal angular
  sectors around the original centre. A pile with radius
  $r(θ)=r_0(1+ε\cos 4θ)$ has equal radii on the four axes, even when
  its diagonal radius differs. Compare with the rasterised initial
  cylinder at both resolutions. Track the fourth harmonic across
  rotations of the fixture. The dense and sleeping implementations
  can share the same directional bias.
- In a closed grid with equal grains and only unit downward moves,
  $H=\sum_i(y_i-y_{min})$ must decrease by the number of accepted moves
  each tick. For different masses use the mass-weighted height change.
  Check inventory, per-tick equality, conflicts and wake-up separately.
  Use the angle of repose as a measured outcome. A height rule alone
  cannot represent two galleries separated by an overhang.

## 3. Mass properties and later candidates

**Section and fragment moments.** [4.2d](../rd04-2d-inertia/README.md)
implemented the full tensor and tested the principal frame with Godot
Jolt. The opt-in solver caches raw moments per field page. The default [material pass](../../rust/voxel-core/src/destruction/damage.rs)
uses mass-weighted sums and squares. It returns diagonal inertia.
The [Jolt fracture path](../../rust/voxel-jolt/src/fracture.rs)
also retains the diagonal in the host frame. Cache block sums of mass,
first moments and all six independent second moments. Use one coordinate
frame or translate moments before combining. Computing the tensor from
ready sums is constant work. Updating k changed cells takes O(k) unless
their sums already exist. Splitting also requires identifying fragment
membership. For mixed voxel sizes retain the sum of each cube's own
inertia. Compare with full recomputation across cuts and reloads.

For cubes of mass $m_i$, side $a_i$ and centres $x_i$, accumulate
$M=\sum m_i$, $P=\sum m_i x_i$, $J=\sum m_i x_i x_i^T$ and
$Q=\sum m_i a_i^2/6$. For positive mass the centre is $c=P/M$.
The central second moment and inertia tensor are

$$
S=J-Mcc^T,\qquad I=(Q+\mathrm{tr}(S))\,\mathrm{Id}-S.
$$

A useful analytic control has three unit cubes of mass one centred at
(0,0,0), (1,0,0) and (0,1,0). About their centre of mass the diagonal is
(7/6, 7/6, 11/6), with Ixy = Iyx = 1/3. Principal values are 5/6, 3/2
and 11/6. Verify the principal basis as well as the eigenvalues before
changing rigid-body handoff. See [Baraff's rigid-body notes](https://www.cs.cmu.edu/~baraff/sigcourse/notesd1.pdf).

**Smooth fields.** Min and max preserve the intended Boolean sign under
the chosen inside convention. Before using a field for ray steps, verify
a safe distance bound. Before using it for penetration depth, verify
metric accuracy. A narrow-band representation also needs a storage scheme
for inactive regions. See [Hart](https://graphics.stanford.edu/courses/cs348b-20-spring-content/uploads/hart.pdf)
and [OpenVDB](https://www.openvdb.org/documentation/doxygen/SignedFloodFill_8h.html).

**Existing controls.** Keep greedy cuboids, DDA, Transvoxel and graph
Voronoi as controls. Revisit Morton layout, sparse trees, a new contourer,
peridynamics and structural finite elements only for an identified cost
or fidelity gap. For 4.6 test replay plus periodic snapshots against
changed-block storage. Include generator and material versions and test
recovery from a history gap.

## Where the other candidates belong

| Candidate | First experiment | Condition to proceed |
| --- | --- | --- |
| Angle of repose | 4.2a, compare dry sand and gravel in a free pile, a tunnel and across a seam | Check both physical plausibility and equality with the dense discrete rule. |
| Binary greedy meshing | 4.2b, face masks before colour-aware merging | Preserve material, side, transparency and seam rules. Time the entire edit through publication. |
| Component graph | 4.2c, relabel changed blocks and repair cross-block links | Preserve alternate paths, detached ownership and reload results. Count worst-case graph traversal. |
| Incremental inertia | [4.2d](../rd04-2d-inertia/README.md), cached and direct mass frames | Test rotated fragments, zero mass, repeated cuts, near-symmetric axes and a save between cuts. |
| SDF repair | After 4.3, a narrow-band trial if repeated cuts move the surface or distort gradients | Measure zero-set displacement, contact error and cost against rebuilding the field. |
| Dual Contouring and QEF | After 4.3, optional sharp-cut study on masonry and crystals against Transvoxel | Check cracks, degenerate normals, feature error and transitions at LOD boundaries before timing. |
| Screen-space error | 4.5, optional client LOD experiment | Use a bound on geometric deviation. Keep collision, support and authoritative cuts independent of the camera. |
| Morton order, VDB, SVO and DAG | After 4.7 if storage or traversal dominates | Compare with current Y-contiguous storage and [shared templates](../../rust/docs/TOWER_STORAGE.md). Include edit amplification, streaming, conversion, memory and empty-space traversal. |
| Peridynamics or FEM | After 4.7 if the room test misses a specified physical outcome | Use one beam or joint as an offline reference, document assumptions, discretisation and error before considering runtime use. |

## Decision criterion

Measure how much slower the chosen path is than the better valid path
on unseen traces. Charge feature work, switching, memory, stale builds
and time until the player can use the result. Compare fixed strategies,
the existing cost model and each new feature in isolation before combining
them. The candidate contribution is the measured benefit of coordination
under correctness constraints. The identities and the components above
do not by themselves establish novelty.

## Reproduce

From the Rust workspace run the following command. The five tests include
the [last-joint control](hybrid.md#one-joint-control).

```sh
cargo test --locked -p voxel-core --test edit_models -- --nocapture
```
