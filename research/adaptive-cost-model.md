# When should a voxel system switch to local updates?

[R&D 4](rd04-plan.md) tests whether geometry, collision, fracture and
water can share change tracking while choosing their own update scale.
This is the working model for the [adaptive grouping study](adaptive-grouping.md).
The [journal experiment](rd04-1-journal/README.md#adaptive-grouping-hypothesis)
measured the write cost. The [4.2 replay](rd04-2-shared/README.md)
measured a policy that skips one collider build on a single wall.
The other coefficients still need fitting.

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

An edit can replace a surface while leaving its area unchanged. On the
[rail wall](rd04-2-shared/README.md#exploratory-surface-control) removing
36 cells changed 96 faces in one cut and 216 in a scattered pattern.
This comparison was exploratory and took place after the timed trial.

In 4.3 test adding $f D_F$ to the local mesh cost on held-out traces.
Evaluate only faces incident to changed cells, deduplicating shared
interfaces. Account for the cost of obtaining the feature. Compare
against a fit using $K$ and $B$ alone. The count excludes material-only
changes and does not predict greedy quad counts or remote support loss
by itself. Keep finish invalidation and structural checks independent.

## How to test the rule

For the next comparison, keep the same algorithms and vary the size
of the structure, changed region and boundary count
independently. In 4.3 fit on training traces per device and consumer.
Test unseen structures, quiet intervals and rapidly alternating edits.
Compare always-full, always-local and adaptive runs against an offline
choice that pays the same switching costs. Report failed predictions,
latency tails, memory and any change in physical or visual outcomes.

The combined test in 4.7 must beat independent optimisations together
at the agreed quality. A smaller cell count alone cannot establish that.
