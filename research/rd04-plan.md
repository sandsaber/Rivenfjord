# R&D 4 · Shared change tracking and material behaviour

[R&D 4.0](rd04-method/README.md) established the baseline, model
choices and [experiment protocol](rd04-method/protocol.md).
[R&D 4.1](rd04-1-journal/README.md) added a shared journal and
spatial revisions. [R&D 4.1a](rd04-1a-timber/README.md) tested separate
pine and oak profiles. [R&D 4.2](rd04-2-shared/README.md) used the same
journal for mesh, collision and support. Next, compare active cells with
the dense dry grain reference.
Leave the combined [paper experiment](adaptive-grouping.md) until those
scenarios can run independently.

## Stages

| Stage | Question | First comparison |
| --- | --- | --- |
| [4.0 · measured](rd04-method/README.md) | Where should we measure reuse first? | Mesh and shape rebuilding dominated pick time. Test avoiding work and include journal overhead. The 1D gate verified transfer accounting only. |
| [4.1 · measured](rd04-1-journal/README.md) | Can workers safely share edit history? | The late cut, retry and reload checks passed. The test still rebuilt the whole wall. |
| [4.1a · measured](rd04-1a-timber/README.md) | Can a project define wood species without solver changes? | Pine and oak failed at different loads. Both retained finish, moisture, damage and grain through a split and reload. |
| [4.2 · measured](rd04-2-shared/README.md) | Does coordination reduce duplicate work? | The five commands required three collider builds instead of four. Keep shared tracking optional. |
| 4.2a · next | Can local grain rules scale to 3D? | Compare a dense reference with sleeping blocks and active cells on the same dry sand and gravel pile. |
| 4.3 | When is a full pass cheaper? | Vary active area and total volume separately. Include sparse edits, sustained motion and repeated changes to the same block. |
| 4.4 | Can fracture, rigid motion, grains and water exchange changes safely? | Break a timber deck over a flowing channel. Measure the resulting blockage and reopen the channel. |
| 4.5 | Which jobs belong on the CPU or GPU? | Compare one worker, several workers and selected compute passes. Count synchronization, staging, uploads and readbacks. |
| 4.6 | Can a saved or remote world resume during an avalanche? | Restart and rejoin midway. Compare revisions, material manifests, ownership, flow and remaining routes. |
| 4.7 | Does shared tracking improve the whole workload? | Replay the castle and mine on Mac, A16 and S26 Ultra. Compare reference, isolated changes, independent optimisations together and coordinated optimisations together. Report negative results too. |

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
3. Check pile symmetry, slope, total mass, boundary seams and time to
   rest. Compare both idle and avalanche cost. A sleeping pile must wake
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
