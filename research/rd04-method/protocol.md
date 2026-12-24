# R&D 4 · Experimental protocol v1

The [4.0 pilot](README.md) informs these choices. It is exploratory and
does not count toward later confirmation. The following limits are
proposed engineering decisions for this series. Freeze them, the workload
and the primary endpoint before running a candidate. Version any change
and use fresh confirmation runs.

## Separate tracking cost from useful work

| Arm | Tracking | Consumers |
| --- | --- | --- |
| R | Recompute from the authoritative snapshot | Detailed reference, checked outside timed comparisons |
| A | Existing independent tracking | Original algorithms and work queues |
| B | A plus collection of the shared journal | Ignore the journal, including its wake decisions |
| C | The same journal as B | Use shared changes to select work, keeping A's algorithms and accuracy |

Within each matched run group compute `B−A` for journal overhead,
`B−C` for work avoided after paying for collection and `A−C` for net
time saved. Compute these differences before taking medians. A faster
C than B alone does not demonstrate a win. Do not silently give C a
different mesher, a looser tolerance or fewer grains. For 4.7 add the
isolated optimisations in the [paper design](../adaptive-grouping.md)
before comparing independent and coordinated versions together.

## First replay for 4.1

Use integer cell coordinates, Y up, 0.2 m pitch and 16³ blocks. Bounds
are half-open. Empty space surrounds a fixed wall at
`x=[8,24), y=[0,12), z=[15,17)`. Treat y=0 as the floor plane below
the opening. Disable gravity and automatic fracture for this fixture.
A cart probe sweeps a 4-cell-wide, 5-cell-high box along +Z with
`x=[14,18), y=[0,5)`. Test occupancy and the installed collider.

1. Tick 0 sets up the wall and checks the cart is blocked.
2. Tick 1 changes only the visible finish at (15,2,15). The render
   update must not change mass, wake grains or invalidate support.
3. Tick 2 cuts `x=[13,19), y=[0,6), z=[15,16)`. Capture the pending
   build and hold its publication. The remaining layer blocks the cart.
4. Tick 3 cuts `x=[14,18), y=[0,5), z=[15,17)`. Submit its result before
   releasing the old one. Only the 20 newly removed cells may generate
   material or loot. The opening must stay clear after both completions.
5. Tick 4 repeats the second cut. Expect zero additional removals. Tick 5
   restores (15,2,16), which must block the cart. Unload and reload the
   neighbouring block before accepting a delayed result from its old
   lifetime. Reject the old result even if the numeric revision matches.

The wall starts with 384 cells. Expect 348, 328, 328 and 329 after
ticks 2–5. The first cut crosses X and the second also crosses Z.
The cart fits exactly in the discrete opening. Use a smaller physical
probe inset by 0.01 m on each side to avoid classifying a grazing
contact as a closed path. Keep the probe kinematic.

The forced completion order is a correctness test. In the timing pass
use normal scheduling and record actual overlap. Start the clock on
acceptance of the second stroke. Stop when a matching surface and
collision are installed, the probe can pass and no outstanding earlier
job can overwrite them. Also time the whole sequence through the last
publication and queue drain. Never credit work left over at the boundary.

Each trace stores the seed, input tick, ordered edit ID, region and
lifetime, changed channels, old and new revisions and actual read set.
Record request generation, publication or rejection, affected cells,
bytes and phase times. Compare serial, two-worker and normal scheduling.
Replay the inputs, not recorded solver outputs. Repeat on an interior
copy, translated away from block seams, and after a save at tick 3.
Keep visual results, collision, material ownership and route checks
separate. A deterministic trace is not proof of deterministic Jolt poses.

## Controls for materials and grains

| Fixture | Vary | Required observation |
| --- | --- | --- |
| Timber, 4.1a | Pine and oak profiles, dry and wet state, grain parallel and transverse, identical geometry | Check manifest round trip, mass, direction and failure order. Calibrate profiles separately. A finish-only swap leaves physical outputs identical. |
| Beam check | Span 2 m, rectangular section 0.1 × 0.2 m, central 1 kN test load, self-weight off | The [simple bending model](models.md#4-wood-damage-and-load-paths) gives 500 N m and 0.75 MPa. At 0.4 m depth expect 0.1875 MPa. Require relative error ≤ 10⁻⁴ for this analytic check. |
| Dry grains, 4.2a | Cylinders of radius 8 and 16 cells at height/radius 0.5, 1 and 3. Include a heap straddling a chunk seam. | Release from rest, compare normalized final radius, four-direction spread, pile profile and ticks to rest. Remove one support under the sleeping heap and check the first affected tick. |
| Conflict controls | Two sources target one cell, a diagonal behind sealed corners, a moving blocker, reversed worker order | No tunnelling, duplication or lost moves. Identical accepted moves, per-cell state and inventories for the same rules and seed. |
| Wet gate, 4.4 | Water alone, dry grains, fully submerged loose and dense beds. Match the gate and solid inventory, record initial bed height and free-water head separately. | Measure water and solid fronts separately, pore pressure if modelled, settled profile and flow through the bed. The displacement-only control must not be used to claim wet-flow accuracy. |
| Timber deck, 4.4–4.6 | Intact, broken and repaired support, then excavate a bypass. Save once mid-fall. | Count each released solid once, verify the jam reduces discharge at equal head and reopening restores a route. Compare cover, support, mass and ownership after rejoin. |

For a column of initial radius r₀ and height h₀, report
`(r₉₉−r₀)/r₀` where r₉₉ encloses 99% of final solid mass about the
original axis. Record maximum reach separately. Fit the slope over
the middle half of the deposited flank, excluding the crest and toe.
Declare rest after 60 ticks with no transfers or pending events.
Record a timeout at 3,600 ticks. Keep the sleeping region alive in
the trace for another 120 ticks before removing support.

## Gates and measurements

- **Correctness first.** A/B/C must agree with the reference on integer
  inventories, per-tick discrete grain state, occupancy, ownership and
  accepted gameplay outcomes. Reject a stale publication, changed path,
  missing support, unreported flux or ledger error of even 1 ml. Compare
  named gauges and sections separately from global totals.
- **Approximate models only.** For a new water approximation on the
  current route, propose mean absolute depth error ≤ 1 mm over the wet
  union, sampled maximum ≤ 10 mm and arrival within two 60 Hz ticks at
  the 5 cm gauge. For an approximate grain solver versus the dense
  automaton, propose r₉₉ within one fine cell and slope within 3°.
  These test agreement with a chosen reference. Validation against
  physical observations requires separate material calibration.
- **Scale independently.** Use 1, 8 and 64 resident blocks with the
  same edit, then a fixed 64-block world with 1, 8 and 64 changed blocks.
  Also measure quiet frames and a sustained avalanche. Record inactive
  scans, queue waits, rejected jobs, wake propagation, contact count,
  peak memory, bytes submitted, CPU and GPU time and p50/p95/worst
  frame time. Never sum overlapping phase timers into wall time.
- **Repetitions.** Screen on Mac with one group per order. Confirm the
  selected workload on A16 as the primary device, then Mac and S26 Ultra.
  Use 12 fresh matched groups per device, all six A/B/C orders twice,
  shuffled with a recorded seed. Keep camera, quality, clock, worker
  policy, power mode and input trace fixed. Record thermal state and
  cold preparation separately. Define warm-up and cache state before
  running. Keep failed attempts and reasons. A crash or timeout is a
  result. Record video separately.
- **Decision.** For 4.2 use total elapsed time from the first edit
  through final queue drain as primary. Require median paired reduction
  `1−C/A` of at least 5%, C faster than A in at least 10 of 12 groups,
  no more than 5% median paired regression in p95 frame time or cart
  latency, and all correctness gates. Report all paired values, their
  median and range, and costs by order and device. This is a practical
  promotion rule, not a significance test. Keep negative outcomes.
  For publication, estimate uncertainty at the process or session
  level following [Kalibera and Jones](https://kar.kent.ac.uk/33611/).
  Frames from one process are not independent replications.
