# Adaptive change tracking in a destructible voxel world

## Research question

When does sharing one set of changes between geometry, collision,
support and water reduce the time players wait for the next frame?
We tested two separate effects. The first is doing less work within
each system. The second is coordinating the remaining work across
systems. Only the second comparison can establish the benefit of a
common update policy.

## Evidence by mechanism

| Experiment | Observation | Engineering decision |
| --- | --- | --- |
| [C1 · Flooded gallery](../c1-mine/README.md) | Local invalidation reduced page rebuilds from 176 to 21. Signs of the additional dispatch saving varied with order. | Keep direct dig in play. Preserve the shared and independent paths for new workloads. |
| [C2 · Stepped arch](../c2-arch/README.md) | Expanding one bearing preserved the 20,448-cell partition with 1,920 expanded cells. A moving piece could still stop the cart after a clear sweep. | Keep separate checks for structural continuity, geometry and dynamic clearance. |
| [C3 · Sluice](../c3-sluice/README.md) | Active queues reduced visits but usually increased cost. Water diverged by up to 22 ml between devices despite exact per-device balance. | Keep dense wet stepping here. Record cross-platform numerical drift separately from conservation. |
| [C4 · Selection](../c4-policy/README.md) | Adaptive updates beat full scans on two held-out CPU workloads but failed against fixed local choices. | Freeze the model for confirmation. Include fit cost when deciding whether to deploy it. |
| [C5 · Rendered confirmation](README.md) | Shared dispatch changed median paired elapsed time by less than 0.7% in each scene and device pair. | Keep independent local updates. Neither candidate passed the predeclared test. |

## Interpretation

Cells touched, pages published, solver time, time through post-draw
and actual presentation are different observations. A reduction in one
does not imply a reduction in the next. In particular, both local C1
policies submit the same geometry. Their only opportunity for a further
gain is in dispatch. C2 isolates support traversal and separately times
fragment production. C3 exposes a case where scheduling overhead can
exceed saved cell work.

C5 tests discrete free fall, a local Jolt passage query and transfer
between two basins. It does not simulate the C2 fragments and C3 wet
sediment simultaneously with a streaming city. The scenes were held
out of the C4 fit, but their prefixes were already used in R&D 4.7.
They are regression fixtures, not a random sample of game worlds.
Repeated orders within each launch share caches and calibration. The
three hardware profiles do not establish device-family guarantees.

## Next discriminating experiment

Hold changed volume constant while varying the number of readers,
their scheduling lag and the fraction of unchanged geometry reissued
to the renderer. Compare the same physical outcomes with (a) exact
independent updates, (b) a transient shared list, and (c) a retained
journal for delayed readers. Keep output volume identical for the first
comparison. Then vary partial publication as a separate factor. Measure
both CPU work and actual presentation, with cold trials separated from
steady state. Repeat on new maps and on independent machines before
making any broader performance claim.

The project can support a reproducible engineering report on these
trade-offs. A novelty claim or a general speedup claim needs independent
replication and a comparison with prior work.
