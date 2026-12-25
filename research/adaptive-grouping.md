# Adaptive grouping across a changing voxel world

**Paper hypothesis.** Can geometry, physics, fracture and water share
information about where a world is changing, so their combined cost
tracks independent changes more closely than total voxel count?
A useful result would preserve the same gameplay outcomes and visual
detail while reducing end-to-end frame time or memory use.

A tower can move as one body while its faces still need many materials.
An intact wall may separate two pools at different levels. A small hole
in it can change a distant water route. Each subsystem needs its own
rule for when a group is valid. Test sharing dirty regions and revision
numbers first. Never infer structural support from a visual mesh.

| Subsystem | Group while | Split or invalidate when | Compare with the reference |
| --- | --- | --- | --- |
| Geometry | Adjacent faces share a plane and finish | A cut changes exposure or material | Coverage, normals, seams and colours |
| Physics | Pieces follow one rigid motion | A local impulse or lost contact requires relative motion | Momentum, energy change, penetration and trajectory error |
| Fracture | Load paths remain connected | A cut or overload changes a supporting link | Detached mass, ownership and surviving supports |
| Water | Connected cells can share a level within tolerance | A breach, obstruction or pressure difference changes flow | Volume balance, wet cells, arrival times and reachable routes |

## Experiment

Replay one fixed sequence from an intact castle through a falling tower,
two overlapping impacts, a cellar breach, settling and a second hit.
Save and restore during the collapse. Repeat with a mine bypass and
a blocked drain. Include a quiet world and a worst case with frequent
splits and merges. Vary total volume and active area independently.

1. Establish a detailed reference, then run each optimisation alone.
2. Enable all four with independent decisions. Repeat with shared
   change tracking. The difference between these two runs isolates
   the benefit of coordination.
3. Alternate run order on Mac, A16 and S26 Ultra. Hold the camera,
   inputs and visible quality fixed. Report cold setup separately.
   Set acceptable visual and physical errors before timed trials.
4. Record p50, p95 and worst frame time, peak live bytes, bytes moved,
   contact count and time spent detecting, splitting and merging groups.
   Separate represented cells, visible pieces and active bodies.
   Check server damage, cover, flood routes and restored ownership.

Reject the speedup claim if coordination only reduces counters, changes
the agreed outcomes or loses the gain to regrouping. Publish the
break-even workloads even if a simpler implementation wins.

## Adaptive selection

The [4.1 cost model](adaptive-cost-model.md)
includes the journal, dependency expansion, dense publication, risk of
stale jobs and amortised switching cost. The [shared update replay](rd04-2-shared/README.md)
measures tracking and reuse on one fixed wall. For 4.3 fit full and local costs separately
per consumer. Compare the selected policy against always-full,
always-local and an offline best choice on held-out traces. Charge each
switch and report the gap to the offline choice as well as total time.
The [model checks](rd04-models/README.md) show that the same geometric
edit size can yield different primitive counts and support outcomes.
Keep separate validity checks per consumer. In [4.3a](rd04-models/hybrid.md)
compare prepared pieces with local cuts under the same break rule before
testing a different stress model. In 4.7 keep the representation, physics
rule and input trace fixed when measuring coordination.

## Existing evidence

The [C1–C5 research note](c5-combined/findings.md) records the current
decision. The [rendered comparison](c5-combined/README.md) did not
establish an additional end-to-end gain from shared tracking across
the tested scenes and devices. Keep the hypothesis open for delayed
readers and different publication costs.


[C1](c1-mine/README.md) tested separate and fused readers of a temporary
column list under identical hydraulic and support rules. Locality avoided
155 page publications in both cases. The direction of the additional
dispatch saving changed with order on each device. Keep the distinction
between local recomputation and coordination in future experiments.


[Shared convex blocks](rd01-4-blocks/README.md) sped up one combined
operation with little change to total cost. [Group motion](rd02-2-groups/README.md)
tests the same risk for GPU debris. [Mine routes](rd03-mine/README.md)
tests how one local edit changes connectivity elsewhere. These studies
do not establish the combined hypothesis.

[Water parcels](adaptive-water/README.md) reduced live counts and
[active uploads](water-transfers/README.md) reduced submitted bytes.
The [adaptive grid](water-grid/README.md) preserved arrival time but
increased CPU cost even on a large still pool. Keep the uniform grid
in the reference. Charge classification, redistribution and conversion
back to host arrays to the coordinated run as well as the independent
one. Compare the cost of sharing change information separately from
the effect of grouping itself.

The [4.0 pilot](rd04-method/README.md) separates the cost of a strike
from the rebuild within it. In the [protocol](rd04-method/protocol.md)
a collection-only arm isolates the cost of the journal. The dry and
submerged gate controls agree by construction. Testing pore pressure,
displacement and granular motion together remains open.

The [4.7 comparison](rd04-7-grouping/README.md) measured eight policies
on a castle and a mine. Independent local updates cut CPU time compared
with full rebuilds. Adding the retained revision journal increased CPU
time in both scenes on all three devices. No rendered comparison met
the prespecified threshold.

[4.7a](rd04-7a-transient/README.md) used the same dispatch loop on a
transient batch. It saved CPU time relative to the journal. Against
independent readers the change in rendered time varied by scene and
device. No comparison passed the gate.

[4.7b](rd04-7b-faces/README.md) held tracking fixed and changed how
face records reach a GPU buffer. Sending ranges reduced payload at
the cost of more writes and an extra CPU index. The test separated
record generation, post-draw timing and visual equality.

The [research plan](PLAN.md) tracks that question and the gap between
the synchronous lattice model and a streamed Jolt world. A literature
review and independent reproduction should precede any claim of novelty.
