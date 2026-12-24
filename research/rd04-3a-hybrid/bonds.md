# Bearing load control

The [Rust control](../../rust/voxel-core/src/destruction/bond_trial.rs) runs
the last-wall rule and two bonded models against the same patches. It uses
the [4.2c bake's](../../rust/demo/tools/room_bake.gd) front, east, back and
west wall/deck joints and the [4.2c motion fixture's](../../rust/demo/tools/room_stage.gd)
1,500 kg upper mass. The gravity load is 14,715 N in all 28 cases. The
front and back patch spans are 4.0 × 0.375 m in X/Z. The east and west
spans are 0.375 × 3.0 m. Front and back lie 2.1875 m from the room
centre. East and west lie 2.6875 m away.

## Models

The 11.3 rule holds while a wall connects the upper room to ground. Its
load limit is unbounded while that path exists. Ground withdrawal releases
the upper room under all three rules.

The bonded limit evaluates compression, tension and shear independently.
The synthetic compression and tension limits are 300 and 100 kPa, as in
the bake. This control adds a 30 kPa shear limit. Health scales all three
capacities. Normal stress is positive in compression. With normal force
$N$, bearing area $A$, spans $s_x,s_z$ and eccentricity $e_x,e_z$, the
two corner extremes are

```text
average = N / A
bending = 6 * average * (abs(e_x)/s_x + abs(e_z)/s_z)
compression = max(average + bending, 0)
tension = max(bending - average, 0)
shear = lateral_force / A
ratio = max(compression/300kPa, tension/100kPa, shear/30kPa) / health
```

A joint exceeds its limit at a ratio above one. The reported failure load
is the vertical load at which the ratio reaches one if both force components
scale together at fixed eccentricity. The shear load acts in the patch
plane, so it adds no bending moment. The repair case restores the joint
to full strength with the other inputs held fixed.

The iterative model solves a rigid deck on elastic patches. It integrates
an affine normal traction over each rectangle, with stiffness proportional
to health. Force and two moments determine three traction coefficients
through diagonally preconditioned conjugate gradient, capped at eight
iterations. It allocates in-plane shear in proportion to health times
area. It checks the resulting extreme tractions against the same three
limits. The residual is the Euclidean norm of the remaining wrench
divided by the applied wrench norm, with moments divided by a 1 m
reference length. Values above $10^{-10}$ are unresolved. A separate
test removes one bearing from an eccentric four-bearing case, checks that
the remaining springs redistribute their reactions, then exercises the
unresolved result by limiting the solve to one iteration.

## Results

Both bonded methods give the failure loads below. The wall with a ground
path holds in all cases under the binary rule. At 14.715 kN the bonded
methods hold the centred, eccentric intact and repaired cases. A 40%
strength bearing fails at the same eccentricity. The offset from the
actual room centre also exceeds the limit of every single bearing.

| Case | Offset, health and load | Front/back threshold (kN) | East/west threshold (kN) |
| --- | --- | ---: | ---: |
| 0 | Centred | 450.000 | 337.500 |
| 1 | 0.50 m inward | 21.429 | 16.071 |
| 2 | 0.50 m inward, 40% health | 8.571 | 6.429 |
| 3 | 0.50 m inward, repaired to 100% | 21.429 | 16.071 |
| 4 | Centred, lateral force equal to five times weight | 9.000 | 6.750 |
| 5 | Ground withdrawn | 0 | 0 |
| 6 | Load through the room centre | 4.412 | 2.679 |

The 24 grounded solves took one iteration each, with a maximum relative
imbalance of $2.28\times10^{-16}$ and zero unresolved cases. The four
ground withdrawals resolved without calling the solver. The deliberately
truncated redistribution test produces one unresolved solve.

On arm64 macOS with Rust 1.96.1 and optimization enabled, median CPU time
per evaluation was 1.0 ns for binary reachability, 1.6 ns for the
analytical limit and 13.3 ns for the iterative model. Each sample batch
ran all 24 grounded cases 5,000 times. The probe takes the median of
nine batches and includes iteration over the input and the benchmark
barriers. These times measure tiny cached calculations. Frame time and
Jolt contact and integration costs belong to the moving-room trial.

The fixture uses synthetic strength and stiffness. The load thresholds
describe this game model. Dynamic impacts and changing contact geometry
are outside this equilibrium calculation.

## Reproduce

From `rust/`:

```sh
cargo test --locked -p voxel-core destruction::bond_trial
cargo test --locked --release -p voxel-core destruction::bond_trial::tests::measure_solves -- --ignored --nocapture
```

`trial()` returns 28 rows of 17 numbers, ordered by wall (front, east,
back, west) and then by case (0–6). Coordinates are in the room axes,
relative to the patch centroid. Flags are one for true and zero for
false.

| Index | Value |
| ---: | --- |
| 0, 1 | Wall and case indices |
| 2 | Upper mass in kg |
| 3, 4 | X and Z load offsets in m |
| 5 | Remaining health fraction |
| 6 | Lateral force divided by weight |
| 7 | Ground path flag |
| 8–10 | Held flags for the binary, analytical and iterative rules |
| 11, 12 | Analytical and iterative vertical failure thresholds in N |
| 13, 14 | Analytical and iterative peak ratios |
| 15 | Relative equilibrium residual |
| 16 | Iterative solver iterations |

A missing ground path has zero thresholds, ratios, residual and iterations.
Use the residual to distinguish an unresolved iterative solve from a
resolved release. An unresolved row has a zero iterative threshold and
held flag.
