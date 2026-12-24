# R&D 4.0 · Candidate models and limits

This is a focused review for the [experiment protocol](protocol.md).
The equations below define proposed game controls. Values used in the
[gate preflight](README.md#sand-and-water-behind-the-same-gate) are
illustrative. No species, grain or soil parameters have been calibrated.

## 1. Share evidence of change

[Acar, Blelloch and Harper](https://www.cs.cmu.edu/~rwh/papers/afp/toplas06.pdf)
record dependencies during evaluation and propagate changes through
them. [Mokhov, Mitchell and Peyton Jones](https://doi.org/10.1145/3236774)
separate dependency scheduling from the decision to rebuild. Apply both
ideas at block and channel granularity before considering per-voxel graphs.

For one edit, let D be the changed (region, channel) pairs. Consumer j
reads a dependency set Rⱼ and expands changes through its own rule Fⱼ.
A local stencil may need only a halo. A cut through the last bearing or
a newly connected drain can affect distant components. Start with D,
add Fⱼ(D) and continue until no further dependencies change, or fall back
to full traversal when a work budget is exceeded. Physical propagation
still advances at the solver's time step.

An output can publish only if its owner still exists, its request
generation is current and **every input revision it read** still matches.
Include absent neighbours, changes to the dependency set itself, material
profiles, and unload/reload epochs. An output that is unchanged can stop
propagation only for consumers that observe that same output. A matching
render mesh says nothing about a charred beam's remaining strength.

| Consumer | Existing starting point | First test |
| --- | --- | --- |
| Mesh and collision | [Terrain request generations](../../rust/voxel-core/src/terrain/voxel_terrain_core.rs) and [object tile marking](../../rust/voxel-core/src/destruction/volume.rs) already track different kinds of change. | Update one neighbour while a mesh is pending. Reuse an accepted surface for collision only when the required geometry and revisions still match. |
| Support | [Adaptive repair](../rd01-1-adaptive/README.md) already has a full-scan fallback. | Delete the last bridge edge, then repair it. A union-only index cannot split a component. Compare bounded search with full flood fill before a [fully dynamic graph](https://www.cs.princeton.edu/courses/archive/fall07/cos521/handouts/poly.pdf). |
| Grains and water | [Existing water grid](../../rust/voxel-core/src/destruction/flood.rs) exports dense fields. | Removing the floor wakes grains above it. A disconnected pool stays asleep. A new opening must update connectivity beyond the edited block. |

For a serial pass on N entries, a useful first estimate is
`T_full = aN` and `T_local = b + cK + dB + eN`. K counts work after
dependency expansion, B counts crossed boundaries, b includes dispatch
and eN captures remaining dense output. Local work can win only when
`cK < (a−e)N − b − dB` under this model. Fit costs per consumer and
device on training scenes. Test unseen scenes and report residuals.
Use observed wall time on concurrent paths because overlapping timers
cannot be added. In particular, the [still-pool result](../water-grid/README.md#still-water-without-godot)
suggests testing the cost of writing a dense result even when K is small.

## 2. Sand can flow and hold a slope

Water and grains can share a conservative transport interface. For a
quantity V in a cell, update it by external sources minus the signed
outgoing face transfers. Each shared face has one owner. Its neighbour
receives exactly the integer amount debited, including rounding.
The rule that chooses a transfer depends on the medium.

| Model | What it represents | Decision for this series |
| --- | --- | --- |
| Local cellular automaton | A parcel selects a legal downhill destination. [Devlin and Schuster](https://arxiv.org/abs/2008.06341) study probabilistic transitions in a side-view hourglass. | First dry 3D reference. Keep discrete occupancy, explicit conflict resolution and a cheap sleep rule. Check lattice bias and arching. |
| Discrete element method (DEM) | [Cundall and Strack](https://experts.umn.edu/en/publications/discrete-numerical-model-for-granular-assemblies/) compute particle motion from contacts. | Use a small calibration case if impact forces or grain contacts decide a jam. [Hidaka and Katsura](https://doi.org/10.4164/sptj.44.162) illustrate using DEM information to derive automaton interactions. |
| Dense granular flow | [Jop, Forterre and Pouliquen](https://www.nature.com/articles/nature04801) describe a pressure-dependent friction law for dense flow. | Test thin, broad deposits with a height model where a single free surface is valid. Separate the constitutive law from the spatial discretisation. |
| Material point method (MPM) | [Klár et al.](https://www.math.ucla.edu/~cffjiang/research/sand/paper.pdf) use a background grid and material points with Drucker–Prager elastoplasticity. | Consider an offline reference for large deformation, yielding and history if simpler models miss the target. No runtime cost assumption. |

In simple shear the dense-flow model uses the inertial number
`I = d |γ̇| / sqrt(P/ρₛ)` and
`μ(I) = μₛ + (μ₂−μₛ) I/(I₀+I)`. Here d is a physical grain diameter,
γ̇ a shear rate, P the positive confining pressure and ρₛ the solid
density. The flowing stress magnitude is `μ(I) P`. At rest a material
can sustain sub-threshold shear. This is why a change to water viscosity
alone misses the final slope. Avoid extrapolating this dense law to
free flight or zero pressure. A voxel can represent many grains.

For the first 3D test, prefer a snapshot, one proposed move per source,
a deterministic destination winner and a separate commit. Break ties
using tick, seed and global coordinates. Require an open path through
face neighbours for diagonal moves. A rejected mobile source must be
reconsidered after a conflict. A resting cell must wake on a support or
neighbour change. The [sand-slide rule](https://github.com/sandsaber/sand-slide/blob/060e7c0baae585ea9fcdffb73b99c46a6d3d503a/extension/elements/basic/sand.h)
and [sand-spoon scheduler](https://github.com/sandsaber/sand-spoon/blob/bc5d387b037d7b3d9b058cbd1617810741e305aa/main/simulation/simulation.gd)
give useful 2D controls. Compare chunk colouring only after bounding
the write radius. The separation argument in [GPU Gems 3, chapter 32](https://developer.nvidia.com/gpugems/gpugems3/part-v-physics-simulation/chapter-32-broad-phase-collision-detection-cuda)
depends on which cells can interact. A long jump or explosion changes
that bound.

## 3. Water inside a moving bed

[Tampubolon et al.](https://doi.org/10.1145/3072959.3073651) couple
two separately conserved phases through momentum exchange. The first
Rivenfjord experiment should isolate displacement before adding drag.
In a bulk region of volume V, porosity n and saturation S, the solid
volume is `(1−n)V` and pore water occupies `SnV`. Free water outside
the bed and water in flight have distinct owners. When a submerged
bed grows, displace the newly occupied solid volume. If water cannot
move, retain the unresolved volume or reject the transfer atomically.

For a fixed saturated bed under a small head gradient, use the
[USGS conductance relation](https://pubs.usgs.gov/of/1983/0875/report.pdf#page=139)
as a check. `Q = K A (h₁−h₂)/L` is positive from side 1 to 2, in m³/s,
with hydraulic conductivity K in m/s, cross section A in m² and bed
length L in m. Keep overtopping separate. The [mine's current pore fraction](../../rust/voxel-core/src/destruction/flood.rs)
is a gameplay approximation. Moving grains, pressure transients and
erosion need their own tests.

For dry columns vary the initial height/radius ratio as in
[Lube et al.](https://doi.org/10.1017/S0022112004009036). For submerged
columns also vary initial packing. [Rondon, Pouliquen and Aussillous](https://doi.org/10.1063/1.3594200)
observed different runout and pore pressures for loose and dense
packings in a viscous liquid. This motivates a discriminating test.
Their measurements do not calibrate our water or grain types.

## 4. Wood, damage and load paths

The [Wood Handbook, chapters 5 and 9](https://www.fpl.fs.usda.gov/documnts/fplgtr/fplgtr282/fpl_gtr282.pdf)
describes direction, moisture, variability and beam mechanics.
Use named profiles with declared units and reference moisture. Store
the local grain basis on the part and sparse damage on changed samples.
Keep appearance separate. Reuse [catalogue validation](../../rust/docs/MATERIALS.md)
and version the manifest before adding fields. Today the [bond pattern](../../rust/voxel-core/src/destruction/impact.rs)
recognises two numeric wood IDs. Another density entry alone will not
give a new species directional behaviour.

A simple regression fixture is a rectangular, simply supported beam
with a central point load F, span L, width b and vertical thickness h.
With self-weight disabled, `M_max = FL/4`, `Z = bh²/6` and
`σ_max = M_max/Z`. Doubling thickness should quarter bending stress.
With self-weight enabled add `wL²/8` to the moment for uniform load
w in N/m. Compare bending strength with bending stress. The current
compression capacity cannot stand in for every failure mode.

For a first joint screen, compare separate tension, compression and
shear demands against capacities, following the distinction in
[NVIDIA Blast's stress solver](https://docs.omniverse.nvidia.com/kit/docs/blast-sdk/latest/docs/api/extensions/ext_stress.html).
A connected joint can still be overloaded. For the trial use the largest
demand/capacity ratio and report the failing mode. This deliberately
omits mixed-mode failure, fatigue and crack propagation. These are game
experiments, unsuitable for structural design.
