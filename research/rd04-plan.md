# R&D 4 · Shared change tracking and material behaviour

[R&D 4.0](rd04-method/README.md) established the baseline, model
choices and [experiment protocol](rd04-method/protocol.md).
[R&D 4.1](rd04-1-journal/README.md) added a shared journal and
spatial revisions. [R&D 4.1a](rd04-1a-timber/README.md) tested separate
pine and oak profiles. [R&D 4.2](rd04-2-shared/README.md) used the same
journal for mesh, collision and support. Its elapsed gains were below
1% on every device. Keep it optional.

[R&D 4.2a](rd04-2a-grains/README.md) measured dry columns. Active cells
saved idle work. The stencil still produces directional bias. Keep the
dense control and revisit the movement rule before coupling grains to water.

[R&D 4.2b](rd04-2b-packed/README.md) compared packed surface masks with
scalar greedy meshing. The arch benefited more than the isolated shards.
Select packed masks on sampled low-transition blocks. Keep fingerprints out of the mesh path.

[R&D 4.2c](rd04-2c-room/README.md) tested two instances of one baked
room. The tile graph reconciles local components across block faces.
Changing the live anchors alone can release an entire structure.

[R&D 4.2d](rd04-2d-inertia/README.md) measured page sums and direct
integration. The full tensor reached Godot Jolt through principal axes.
The standalone server and default debris path still use their current frames.

[R&D 4.2e](rd04-2e-purr/README.md) compared direct page search,
DefaultHasher, MurmurHash3, XXH3, scalar and SIMD PurrHash, and an
adaptive policy. The [PurrHash proposal](PURRHASH.md) records the
primary edit-page hash, benchmarks and conditions for a separate
Rust crate and repository.

[R&D 4.3](rd04-3-selection/README.md) calibrated two consumers on
small grids. The basic selector lost to fixed local updates on A16.
Keep it experimental and retain the reference paths.

**Order of work.** The [engine rollout](rd04-rollout/README.md)
and [hybrid room comparison](rd04-3a-hybrid/README.md) are complete.
[4.4](rd04-4-deck/README.md) coupled timber, sediment and water.
[4.5](rd04-5-dispatch/README.md) compared three schedules for that
scene. [4.6](rd04-6-recovery/README.md) recovered the same scene
mid-fall. [4.7](rd04-7-grouping/README.md) tested the combined
[paper hypothesis](adaptive-grouping.md) in a bounded grid replay.
[4.7a](rd04-7a-transient/README.md) tested transient dispatch.
[4.7b](rd04-7b-faces/README.md) measured partial face publication
and checked the live GPU prefix after every update.
All scheduled trials are measured. The [series review](rd04-results/README.md)
separates changes to defaults from experimental results and untested
workloads. The remaining sections record the study design and follow-ups.

## Stages

| Stage | Question | First comparison |
| --- | --- | --- |
| [4.0 · measured](rd04-method/README.md) | Where should we measure reuse first? | Mesh and shape rebuilding dominated pick time. Test avoiding work and include journal overhead. The 1D gate verified transfer accounting only. |
| [4.1 · measured](rd04-1-journal/README.md) | Can workers safely share edit history? | The late cut, retry and reload checks passed. The test still rebuilt the whole wall. |
| [4.1a · measured](rd04-1a-timber/README.md) | Can a project define wood species without solver changes? | Pine and oak failed at different loads. Both retained finish, moisture, damage and grain through a split and reload. |
| [4.2 · measured](rd04-2-shared/README.md) | Does coordination reduce duplicate work? | The five commands required three collider builds instead of four. Keep shared tracking optional. |
| [4.2a · measured](rd04-2a-grains/README.md) | Can local grain rules scale to 3D? | Both schedules agreed. Sleeping blocks avoid idle scans and wake on the first tick. Compare stencil bias and queue cost before selecting a default. |
| [4.2b · measured](rd04-2b-packed/README.md) | Can packed face masks predict and reduce geometry work? | A single edit favoured the sparse list. Packed columns reduced arch build times. Equal boundary counts still gave 14 and 49 quads. |
| [4.2c · measured](rd04-2c-room/README.md) | Which local cuts change remote support? | Four solvers agreed through wall loss, reload and loss of ground. The tile graph remains optional. |
| [4.2d · measured](rd04-2d-inertia/README.md) | Can fragments reuse mass calculations? | Page sums matched direct integration through mixed-material cuts and reload. New crops start cold. |
| [4.2e · measured](rd04-2e-purr/README.md) | When does incremental block lookup repay its metadata? | Warm lookups read fewer bytes. Repeated pages favour direct comparison. The count-only rule missed that case. |
| [4.3 · measured](rd04-3-selection/README.md) | When is a full pass cheaper? | The oracle's advantage over local was small on A16. The online selector failed the rollout gate. |
| [Engine rollout · measured](rd04-rollout/README.md) | Which measured improvements can the engine select automatically? | Bound greedy mask and palette work, skip quiet dense beds and reuse mass sums. Preserve forced controls. |
| [4.3a · measured](rd04-3a-hybrid/README.md) | Can prepared rooms still accept arbitrary cuts? | The hybrid opened the same passage with 1,920 expanded cells. Test live redistribution across changing joints separately. |
| [4.4 · measured](rd04-4-deck/README.md) | Can fracture, rigid motion, grains and water exchange changes safely? | The game model balanced every ml and grain. Erosion and a separate bypass partially restored flow. Jolt motion remains outside the local checkpoint. |
| [4.5 · measured](rd04-5-dispatch/README.md) | Which jobs belong on the CPU or GPU? | Direct CPU execution won every paired replay against two threads and GPU readback. Test independent regions separately. |
| [4.6 · measured](rd04-6-recovery/README.md) | Does the coupled scene survive a mid-fall restart and late subscription? | All 408 remaining ticks and all 300 subscriber views matched per device. Test active Jolt contacts and streamed regions separately. |
| [4.7 · measured](rd04-7-grouping/README.md) | Does shared tracking improve the whole workload? | No scene met the gate on any device. Keep independent dispatch in the synchronous experiment. |
| [4.7a · measured](rd04-7a-transient/README.md) | Does a transient change set beat independent readers? | No scene reached the rendered gate. Keep the journal available to delayed readers. |
| [4.7b · measured](rd04-7b-faces/README.md) | How much does full publication cost for a small edit? | Changed ranges cut submitted bytes by 78.9% in the castle and 70.0% in the mine. Check frame cost, extra cache capacity and output stability separately. |

## Adaptive selection in 4.3

The [decision protocol](rd04-3-selection/protocol.md) and
[results](rd04-3-selection/README.md) cover synchronous face masks
and occupancy. Apply the following checks separately to new consumers
in later trials. Outstanding cases include switching between grain
schedules, long-lived page reuse, support repair, native mass frames
and stale asynchronous work.

1. **4.3.1 · Traces.** Collect paired measurements on the same edits.
   Label release, quiet and wake phases separately. Keep the largest
   held-out structures and devices out of coefficient fitting.
2. **4.3.2 · Costs.** Fit full and local execution costs per consumer.
   Include feature extraction, invalidation, conversion and discarded work.
3. **4.3.3 · Policy.** Reject invalid candidates before comparing costs.
   Require predicted savings to cover the transition and prediction error.
4. **4.3.4 · Evaluation.** Compare with fixed policies and the best offline
   sequence on unseen edits. Test repeated reversals and long quiet spells.
5. **4.3.5 · Device calibration.** Bound the time spent probing each
   device. Retain the safe baseline until calibration pays for itself.

## Scope and dependencies

The [candidate list](rd04-models/README.md#where-the-other-candidates-belong)
keeps SDF repair, sharp geometry and screen-space LOD as targeted follow-ups.
Defer changes to storage layout, sparse hierarchies, peridynamics and FEM
until a measured bottleneck or a failed physical control justifies them.
A losing prototype can remain a reference. No new backend is required
to start 4.3. Keep the 4.0 protocol and previous measurements unchanged.
Use the [additional controls](rd04-models/README.md#2-dry-grain-controls-for-42a)
in fresh trials and record any change to a threshold before timing.

A region revision locates the edit. Each consumer expands its own
dependencies. A small cut can release a distant support or connect
two galleries. Reject stale results, including those built from old
neighbour revisions. Keep a single owner for each quantity of matter.

The 4.2 wall did not establish a need for a content cache. Consider one only if duplicate blocks
account for measurable work. The core already has [32-bit MurmurHash3
helpers](../rust/voxel-core/src/hash.rs) from Godot. Compare lookup and
verification time against a direct read. Verify equal content before
reuse and keep the spatial revision check at publication.

## Material mapping

Extend the [existing catalogue](../rust/docs/MATERIALS.md). Preserve its
original IDs and saved manifests. Resolve stable project keys to compact
runtime IDs at load time. Keep a complete reference inventory separate
from the subset a world enables. The current [compiler](../rust/voxel-core/src/destruction/catalogue.rs)
limits a pack to 64 total materials and 64 KiB. Test versioned migration
before exceeding those limits. Classify each entry as physical matter,
a reaction, an effect or an application entity. Record units, provenance
and a test case before enabling a definition.

| Layer | Timber example | Who supplies it |
| --- | --- | --- |
| Family | Wood, grain response, eligible heat reactions | Engine behaviour and pack defaults |
| Species profile | Pine or oak, density, failure thresholds, fracture work | Project pack with explicit units |
| Part | Beam dimensions, grain axis, joints and applied load | Model or construction tool |
| Local state | Moisture, accumulated damage, heat and char depth | Sparse simulation state |
| Appearance | Stain, paint or visible grain | Renderer and project assets |

Map a prefab or brush to a material key. Compile family defaults and
species overrides once. The [bond field](../rust/voxel-core/src/destruction/impact.rs)
uses the timber profile and the grain axis saved with the part. Finish
changes left the measured capacity unchanged. The [cost model](adaptive-cost-model.md)
tracks the remaining work for 4.3. Keep physical species identity through charring
where the model still needs it. Compare equal external loads and record
the change in self-weight separately.

## Granular experiment

The [wet deck](rd04-4-deck/README.md) records the first coupled
fixture, [controls](rd04-4-deck/protocol.md) and current limits.
Continue with the dense, sleeping and queued schedules as separate
controls. The [dispatch test](rd04-5-dispatch/README.md) covers worker
ordering and transfers. The [recovery test](rd04-6-recovery/README.md) restores rigid owners alongside the field.

The [sand-slide sand rule](https://github.com/sandsaber/sand-slide/blob/060e7c0baae585ea9fcdffb73b99c46a6d3d503a/extension/elements/basic/sand.h)
suggests a cheap local move. The [sand-spoon scheduler](https://github.com/sandsaber/sand-spoon/blob/bc5d387b037d7b3d9b058cbd1617810741e305aa/main/simulation/simulation.gd)
separates even and odd chunk rows and keeps chunks awake briefly.
Test these ideas independently. Row scheduling alone gives no safety
guarantee for arbitrary 3D neighbourhoods.

1. Keep settled material in the voxel field. Wake the exposed surface,
   its neighbours and cells that lost support across block boundaries.
2. Read a tick snapshot. Try down, then valid downhill neighbours in a
   reproducible order. Reject diagonal leaks through sealed corners.
   Resolve competing destinations before committing moves. Each source
   moves at most once. Compare results across worker counts and schedules.
3. Check axial and diagonal spread relative to the initial cylinder,
   slope, total mass, height change, boundary seams and time to rest. Compare both idle and avalanche cost. A sleeping pile must wake
   when a support disappears. Keep large detached beams as rigid bodies.
4. For the wet test, feed occupied volume and permeability into the
   [water grid](water-grid/README.md). Conserve water displaced by grains.
   Never store the same water in a grain cell and in the grid. Track
   material transferred between rigid fragments and loose debris once.

Repeat the timber deck test with both species, dry and wet beams, and
an intact control. Record failure load, time to collapse, deposited mass,
flow before and after the jam, recovery after excavation and the cost of
regrouping. Start with sand, gravel and timber. Review powders, liquids,
gases, heat, combustion, phase changes and other reactions in separate
batches. Keep game-specific items and actors in content packs or host
code.

## Engine rollout after 4.3

The [three-device report](rd04-rollout/README.md) and
[earlier inventory](rd04-rollout/earlier.md) record the outcome.
Use these criteria for follow-ups. Review every successful optimisation in the
[research index](README.md), including R&D 1–3, the mine and water
experiments and 4.1–4.2e. Record each path's owner, workload, memory
cost, evidence, integration status and fallback. Keep a reason and a
follow-up for every excluded or pending path.

1. Integrate improvements that preserve results into the normal engine
   entry points. Treat physics corrections such as full inertia separately
   from choices between equivalent algorithms. Check the native server,
   Godot, saved state and replay before changing physics defaults.
2. Use 4.3's measured costs to select workload-dependent paths
   automatically. Include conversion, invalidation and switching. Keep
   forced modes for regression tests and an immediate rollback.
3. Replay held-out workloads on Mac, A16 and S26 Ultra. Compare correctness,
   p95 and worst frame, retained memory and steady-state throughput
   against the baseline. Enable each path where the benefit survives.
   Record regressions and keep the original path elsewhere.

The rollout changed the defaults listed in the [series review](rd04-results/README.md). Public release remains on hold.
