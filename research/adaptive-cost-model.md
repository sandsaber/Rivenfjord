# When should a voxel system switch to local updates?

[R&D 4](rd04-plan.md) tests whether geometry, collision, fracture and
water can share change tracking while choosing their own update scale.
This is the working model for the [adaptive grouping study](adaptive-grouping.md).
The [journal experiment](rd04-1-journal/README.md#adaptive-grouping-hypothesis)
measured the write cost. The [4.2 replay](rd04-2-shared/README.md)
measured a policy that skips one collider build on a single wall.
[4.3](rd04-3-selection/README.md) fitted the first
[coefficients](rd04-3-selection/fit.csv) for synchronous face masks
and occupancy columns. The basic model beat the full scan but failed
against the fixed local path on A16. The terms below describe the
general hypothesis. A new consumer needs its own calibration.

The [rollout](rd04-rollout/README.md) uses batch length for bounded
palette edits and a 64-cell alpha sample for greedy meshes. It also
tests whole-bed sleep and the cost of retaining page sums. The fitted
4.3 policy remains available for comparison.

[C4](c4-policy/README.md) uses the submitted batch and prior loose-cell
count to estimate cost before the write. It includes a charge for changing
policy. Neither held-out trace justified adapting over fixed local work.

## Decision rule

Reject stale inputs first. Expand an edit to include every dependency
the consumer needs. A cut through one cell can disconnect a whole room.
If the affected region cannot be bounded safely, run a full update.

For a consumer currently running full updates, compare the expected
time per update over the next $H$ updates, in microseconds.

$$
T_{\mathrm{full}} = aN
$$

$$
T_{\mathrm{local}} = J + b + cK + dB + eN + pR + S/H
$$

For $c>0$, the two costs meet at

$$
K_{\mathrm{limit}} = \frac{(a-e)N-J-b-dB-pR-S/H}{c}.
$$

| Term | What to measure |
| --- | --- |
| $N$, $K$ | Candidate cells for a full pass and affected cells after dependency expansion |
| $B$ | Boundaries crossed by the affected set |
| $a$, $c$, $e$ | Microseconds per cell for a full pass, local work and any dense output left on the local path |
| $J$, $b$ | Extra journal cost and fixed local dispatch cost per update |
| $d$ | Microseconds per crossed boundary |
| $p$, $R$ | Probability of discarded work and mean extra cost conditional on a discard |
| $S$, $H$ | One-off conversion cost and expected number of updates in the new mode, with $H\geq1$ |

Switch to local work only when $K<K_{\mathrm{limit}}$ and the predicted
saving exceeds the measured prediction error. A nonpositive limit
rules out the switch. With no reliable positive slope, compare costs
directly. Bound the horizon by the next disruptive edit. If the
workload changes during that horizon, compare the sum of predicted
costs for each update and charge the switch once.

In local mode remove the entry cost from the local estimate and add
the measured reverse conversion cost to the full estimate. Keep the
current mode when the estimates overlap. Charge a shared journal once
across consumers. Its cost cancels when both paths already collect it.
Use critical-path time for overlapping jobs and avoid charging a
discard twice if its cost is already present in observed timings.

## Surface change candidate

For a binary occupancy field, define $F$ as the set of exposed oriented
unit faces, identified by their solid cell and outward direction. A
face belongs to $F$ when its neighbouring cell is empty. Include the
neighbouring block at a seam. Count introductions and removals together.

$$
D_F = |F_{\mathrm{before}} \triangle F_{\mathrm{after}}|
$$

For a binary occupancy change $d_x=o_x^{after}-o_x^{before}$, the
[face identity and proof](rd04-models/README.md#counting-oriented-unit-faces-from-an-edit-alone)
give an equivalent expression using only the net change set.

$$
D_F = \sum_{\{x,y\}} |d_x-d_y| = 6m - 2(E_+ + E_-)
$$

Here $m$ counts changed cells. Count face-neighbour pairs added together
in $E_+$ and removed together in $E_-$. Cancel repeated edits before
counting. Include seams and count each pair once.

An edit can replace a surface while leaving its area unchanged. On the
[rail wall](rd04-2-shared/README.md#exploratory-surface-control) removing
36 cells changed 96 faces in one cut and 216 in a scattered pattern.
This comparison was exploratory and took place after the timed trial.

The 4.3 [feature comparison](rd04-3-selection/errors.csv) tested
adding $f D_F$ to the local face-mask cost. On A16 the median group
error rose from 131 to 539 µs on rapid reversals and fell from 150 to
143 µs on the bridge. Keep the simpler fit as the baseline for further
experiments. The count excludes material-only
changes and does not predict greedy quad counts or remote support loss
by itself. Keep finish invalidation and structural checks independent.

The [hidden finish and bypass controls](rd04-models/README.md)
show two failure cases. Test a cheap colour-run count on affected slices
before mesh construction. For support, compare the connectivity of
boundary cells and their anchor labels before allowing reuse. A change
of load or joint capacity still requires a mechanical check even when
the connected components agree. The [bonded wall control](rd04-models/hybrid.md#one-joint-control)
holds topology constant and varies damage. Never feed an outcome that
only becomes available after an operation into its dispatch decision.

## Surface selection

[4.2b](rd04-2b-packed/README.md) separated counting changed faces from
building the coloured surface. The 36-cell edits both gave $D_F=96$.
Their final meshes had 14 and 49 quads. Test whether a sampled fraction
of neighbour pairs with different opacity classes predicts the cost of
collecting visible faces. Measure raw colour runs separately for merging.
Charge for both samples and any mask allocation. Include fragmented
blocks, where a packed pass can add work, and measure through final draw.

## Support selection

The [baked room](rd04-2c-room/README.md) illustrates two costs of
hierarchy. Relabelling a notch visits only 3,584 samples, yet connecting
the resulting components checks 15,496 neighbour pairs on seams.
A change to the anchor list invalidates every tile in this implementation.
For 4.3 distinguish the volume of affected tiles from the number of
active seams. Compare maintaining the graph with rebuilding all links.
Include cold construction, repeated small cuts and the final extraction.

## Page sharing

[4.2e](rd04-2e-purr/README.md) exposes the difference between live
pages and distinct candidates. Compare private storage, a small
direct list and a temporary index. Predict reuse from previous
batches, the number of dirty stripes and expected time to the next
write. Include the copy cost when a shared page changes, retained
keys and peak index storage. A fast miss saves no memory. Test
changing patterns with no lookahead before choosing a promotion
threshold or an engine default.

## Mass frame selection

[4.2d](rd04-2d-inertia/README.md) compares two ways to compute the
same full tensor. Estimate the number of dirty storage pages, the
number of occupied samples in them and the cost of combining the
remaining sums. A new crop or a reloaded volume has no warm pages.
Include the cost of invalidation, private copies on write and the
probability of another query before choosing to retain the cache.
The diagonal-only control changes angular response on this fixture
and must stay outside the equal-quality timing comparison.

## Dry grain scheduling

The [4.2a release and wake experiment](rd04-2a-grains/README.md)
measures two fixed schedules. Let $A$ and $D$ be the active and dense
release times, and $a$ and $d$ the corresponding times per quiet tick.
If $d>a$, an estimated $\max(0,A-D)/(d-a)$ quiet ticks repay the
initial active overhead. For $d\le a$ there is no idle saving to count.
Use this as a check on a forecast, with switching cost measured separately.
A dense implementation can also sleep a whole stationary grid. Include
that third control before crediting a per-block scheduler with all the gain.

## How to test the rule

For the next comparison, keep the same algorithms and vary the size
of the structure, changed region and boundary count
independently. Fit on training traces per device and consumer.
Test unseen structures, quiet intervals and rapidly alternating edits.
Compare always-full, always-local and adaptive runs against an offline
choice that pays the same switching costs. Report failed predictions,
latency tails, memory and any change in physical or visual outcomes.

The combined test in 4.7 must beat independent optimisations together
at the agreed quality. A smaller cell count alone cannot establish that.
