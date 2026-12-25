# Rivenfjord architecture audit

Review of the Shattered Coast implementation, 2026-12-13. This covers the
runtime crates, demo integration, verification and distribution. The
[architecture guide](../../doc/source/concepts/architecture.md) follows an
update through the engine. This review identifies where to make changes
and what those changes could break.

**Keep the two runtime crates.** The most useful boundary is ownership of
engine objects. CPU workers can build ordinary Rust data without any Godot
lifetime or scene-tree dependency. Godot owns rendering, collision objects,
signals and simulation. The game decides when an object loads, what
supports it, how much debris to keep and when to save.

## Subsystem map

Core paths below start in [voxel-core/src](../voxel-core/src/). Binding
paths start in [voxel-gdext/src](../voxel-gdext/src/).

| Responsibility | Owner | Contract to preserve |
| --- | --- | --- |
| Sampling and terrain edits | Core `storage/`, `edition/`, `modifiers/` | Per-channel depths, uniform data, sparse per-LOD maps, spatial locks and revisioned edits |
| Generation | Core `generators/`, including `graph/` and `fjord.rs`, binding `generators.rs` and `graph_generator.rs` | Range analysis can skip sampling. A uniform result must agree with the sampled field. |
| Paging and scheduling | Core `terrain/`, `tasks/`, `engine/` | A terrain owns its runner. The owner validates a coverage plan against current demand before publishing it. Preserve cancellation and serial task ordering. |
| Surface extraction | Core `meshers/`, binding `terrain.rs` and `lod_terrain.rs` | Gather the halo and produce plain geometry on workers. Track visual and collision readiness separately during LOD changes. |
| Persistence and replication | Core `streams/`, `terrain/replication.rs`, binding `streams.rs` | A save acknowledges a particular revision. Replication sends edited LOD0 block snapshots through a transport chosen by the game. |
| Instance placement | Core `instancing/`, binding `instancer.rs`, `instance_library.rs` and `instancer_body.rs` | Keep scatter and persistence independent of Godot mesh, scene and body lifetimes. |
| Asset import | Core `format/vox/`, binding `vox_loader.rs` and `destruction/geometry.rs` | Decode MagicaVoxel scenes in Rust. Godot imports GLTF/GLB assets and hands static mesh surfaces to the object baker. |
| Mesh-derived objects | Core [destruction/](../voxel-core/src/destruction/), binding [destruction.rs](../voxel-gdext/src/destruction.rs) and [geometry.rs](../voxel-gdext/src/destruction/geometry.rs) | Source queries, edits, connectivity, material projection, collider decomposition and codecs stay in Rust. Only plain data crosses the worker queue. |
| Scene and tools | [Demo component scripts](../demo/addons/rivenfjord/), binding `editor.rs` and `graph_function.rs` | Install meshes, materials and shapes on the main thread. Release locks and exclusive object borrows before script callbacks that can read the emitter. |

## Storage and publication

**Terrain.** A 32³ mesh spans eight 16³ data blocks and may gather 64 with
padding. A small edit can therefore invalidate more than the containing
block. [Coverage holds](../voxel-core/src/terrain/coverage_hold_ledger.rs)
keep fallback meshes and the target data halo alive through a topology
change. Retiring the old mesh as soon as the first child arrives can leave
holes. Keep the validation and publication of each topology group together.

**Objects.** [Blueprint and Volume](../voxel-core/src/destruction/volume.rs)
share a bounded dense source field, contiguous along Y. At 2²² samples
the signed 16-bit distances take 8 MiB. A pristine instance inherits the
source without allocating another field. The first changed sample creates
a [page table](../voxel-core/src/destruction/field.rs) with at most 2,048
entries. Each populated page holds up to 4 KiB of distances and a further
2 KiB if painted. These figures exclude allocator and reference-count
overhead. A fully painted field may approach the original 12 MiB payload
and still hold older pages through rollback snapshots.

An edit copies shared table entries and detaches the pages it changes.
The writer owns one page for a run of samples. It returns the page when
crossing a boundary or when its borrow ends. Once all distances and
material overrides match the baseline, the entry can be dropped. A
fragment inherits air and keeps the original model for surface projection.
The delta encoder visits changed pages in Z-X-Y order and stores the same
sample indices as before. Storage pages and 16³ mesh tiles have independent
boundaries. A tile's normal halo can read across two pages in one row.

**Source meshes.** [Preparation](../voxel-core/src/destruction/source/topology.rs)
pairs every geometric edge with as many uses in each direction, whatever
material, UV or vertex index separates them. A face whose neighbour
divides an edge they share is split at the vertices on that edge first.
Shells that touch or overlap are the union of their solids, and a shell
wound inward is a cavity. The sign is the winding number, and depth skips
the faces another shell covers. Up to 64 shells are matched by a sweep
over their extents and more by a grid of cells as wide as the median
shell; a pair budget that runs out counts every shell as meeting another.
The device baker measures the nearest face, so it takes a mesh only while
no face lies under another shell. The [union tests](../voxel-core/tests/destruction_unions.rs)
compare each union with the one closed shell of the same solid.

The [object worker service](../voxel-core/src/destruction/service.rs)
has 32 queue slots, a 256 MiB admission limit on declared job inputs and
a separate 96 MiB template cache estimate. Live instances hold references
after eviction. Pending results, scratch, engine allocations and GPU
resources add to these figures. One native rebuild shares a limit of
three million non-indexed vertices across parent and fragments. The
[vertex fields](../voxel-core/src/destruction/mesh.rs) total 64 bytes,
or 192 MB of vertex payload at the limit, before upload copies.
UV2 coordinates add eight bytes per vertex on the source surfaces that
carry them. Mixed Smooth triangles split along shared material boundaries.
The [worker queue](../voxel-core/src/destruction/service/workers.rs) updates
admission, dispatch and completion counters under the lock that protects
the work list. It runs the job and sends the reply outside that lock.
A computation panic disconnects its ticket. A separate unwind boundary
protects the consumer if an abandoned reply panics during destruction.
External shutdown drains the queue and joins its threads. If a Rust job
owns the final pool reference, it signals shutdown without waiting for
siblings that might need its reply.

The [publication counters](../voxel-core/src/destruction/publication.rs)
charge each completed tile batch once, before the worker hands it over.
Moving a fragment to a separate volume preserves the charge. Taking a
tile releases its payload and dropping an undrained batch releases the
remainder. The [benchmark](COAST_BENCH.md#interpreting-the-worker-counters)
reports exact high-water marks even for short bursts between samples.
These counters measure payload volume and queue pressure. They do not
limit outstanding output memory.

**Tile rebuilds.** A batch of at least 12 dirty tiles can use up to eight
CPU threads including the caller. The [helper limit](../voxel-core/src/destruction/parallel.rs)
is shared with source sampling. Each participant owns a Transvoxel cache
and fills disjoint output slots in the original tile order. The queue
limits work in flight using the maximum number of vertices per tile.
As the budget runs down, a single worker finishes the batch or rejects
it. A failure preserves both pending tiles and the caller's vertex budget.
The [budget regressions](../voxel-core/tests/destruction_snapshots.rs)
exercise an exact fit, a one-vertex shortfall and a retry.

**Fracture.** A local tile rebuild can still require whole-volume
connectivity. A thin bridge may carry a tower far from the brush.
[Support analysis](../voxel-core/src/destruction/support.rs) walks runs of
solid samples, merges small islands under a body budget and schedules
unsupported cycles as units in the structural graph. It returns a cleared
occupancy mask to the fragment extractor. After validating all crop sizes,
the extractor tags each fragment's samples in turn and transfers them in
storage order. Overlapping crops retain the two positive layers used for
normals. A solid sample can belong to only one body.

The [portability audit](../../research/e1-support/README.md) separates
the graph search from geometry. `SupportLayout` can answer a compact
mask query, return all supported members or schedule collapse waves.
The host supplies active contacts and anchors. It decides when to
publish the resulting bodies and how to persist ownership.
[SupportState](../../research/e2-retry/README.md) compares attached
sets on fixed layouts of up to 64 members. The mine discards directly
cut cells. A house releases the struck wall and applies an impulse to it.
Both recover existing bodies from the checkpoint.

**Impacts.** An [impact](../voxel-core/src/destruction/impact.rs)
collects negative samples in the contact capsule. A source-grid hash
roughens the rim. Up to four levels of oblique splits produce at most
16 groups with stable tie-breaking. The shared extractor negates the
distance across newly exposed boundaries so adjacent smooth surfaces
agree at edge crossings. It transfers paint with the occupied samples.
The binding runs the support check on the remainder and meshes all the
outputs under one vertex budget before publishing the worker result.

The [actor](../demo/addons/rivenfjord/fracture.gd) keeps the last wall
visible while the [pool](../demo/addons/rivenfjord/debris.gd) prepares
the reserved bodies under its normal frame budget. New collision shapes
and meshes stay inactive until both sides are ready. A cancelled impact
discards hidden tiles and returns the bodies to the pool. Ordinary cut
requests retain their existing eviction policy. The [handoff regression](../demo/tools/impact_check.gd)
exercises one installation per frame and cancellation after a first hit.

**Contact damage and compression.** [Material response](../voxel-core/src/destruction/damage.rs)
uses normal kinetic energy and a per-material onset. The debris pool
coalesces physics callbacks by target, reserves capacity during the
worker request and propagates the generation through support waves.
Saved pieces recover as an inactive batch. This keeps the first falling
piece from striking an incomplete scene. Ordinary brush edits remain
available independently of the contact queue.

The district caches intact volume from the extrusion or polygonal frustum.
Edited volumes contribute their occupied sample count times pitch cubed.
On a changed graph, reverse topological order distributes load across
the remaining edges. [Section analysis](../voxel-core/src/destruction/load.rs)
counts original and surviving cells in one pass. Only changed volumes or
changed load parameters need a new ratio. The district timer allows a
repair before a worker rechecks the pressure and frees a failing layer.
The directed connectivity solver still handles unsupported cycles.
Load sharing requires an acyclic support graph.

**Contact shapes.** Static actors keep triangle collisions. Moving objects
use [compound boxes](../voxel-core/src/destruction/debris.rs) and a
diagonal inertia tensor in object axes. Fresh, compact impact fragments
can use a single inset convex hull. This reduces interlocking between
neighbouring voxel steps. Multiple islands, gaps of two or more cells
on an axis, thin or sparse crops, fields above 65,536 samples and a hull
that would cover more than one cell in 32 of the piece beyond one cell of
material fall back to boxes. The last rule keeps the hull out of the
notch of an L and the inside of a bracket. A later edit of a moving piece also uses boxes. Both
approximations can bridge small openings. The [core tests](../voxel-core/tests/destruction_impact.rs)
check shared edges, paint, doorways, attachment points, archive replay
and exact ownership by sample position.

The [fortress graph](../demo/fortress/structure.gd) checks each authored
support contact against the edited field. The [district](../demo/fortress/district.gd)
publishes a wave before evaluating the next one. Its distance thresholds
separate unloading from re-entry. This bounds the lifetime of editable
instances while retaining the source scene. Reload requires stable piece
names and restores the actors before their debris. The [trim resolver](../demo/fortress/attachments.gd)
compares attachment points in the source model frame across the static
and moving fields, including after reload. The closest surviving solid
within four pitches owns the ornament.

**Streaming.** The [terrain save terminals](../voxel-core/src/streams/persistence_task.rs)
separate a write from a flush and keep the block revision and operation
generation. The [object codec](../voxel-core/src/destruction/archive.rs)
uses versioned, checksummed LZ4 records for templates (`RVT1`) and deltas
(`RVD1`). A delta needs the correct source identity and grid. The game
must also preserve the source ID, material lookup and motion of each
fragment. During unload, drain pending actors and debris, capture one
generation and keep later edits dirty until their own save succeeds.
The [demo sidecar](../demo/archive.gd) rotates generations independently
of region-file writes. Its writer verifies the closed staging file before
renaming it. Region appends and same-size updates use an undo journal.
Resized allocations stage a replacement using a 64 KiB transfer buffer.
Only a writer or an explicit flush or close may finish recovery. Releasing
the last reader cannot rewrite a file that a later handle may have opened.
There is no atomic commit spanning all regions and the metadata file.

**Coverage publication.** A variable-LOD mesh revision identifies one set
of payloads. Demand can change while a request waits for its halo. Record
the features actually dispatched and issue a new revision if a committed
mesh needs more features. A resident coarse root retains collision readiness
for returning descendants. Active collision still follows demand. The
[viewer regression](../demo/tools/coverage_check.gd) requires a fresh
visual and collision frontier after two circuits and a teleport.

## Binding split

[voxel_buffer.rs](../voxel-gdext/src/voxel_buffer.rs) dropped from about
7,000 to 1,900 lines, including inline tests. It retains buffer validation
and Variant conversion. [instancer.rs](../voxel-gdext/src/instancer.rs)
owns `VoxelInstancerGD`, its streaming helpers, colliders and fades.
[graph_generator.rs](../voxel-gdext/src/graph_generator.rs) owns
`VoxelGeneratorGraphGD`, graph interchange and queries. Their unit tests
moved with them. Godot names and serialized properties remain unchanged.

## Recommended next steps

1. **Isolate the save journal.** [voxel_terrain_core.rs](../voxel-core/src/terrain/voxel_terrain_core.rs)
   spans about 18,000 lines despite existing planner, mesh-grid and tracked
   save modules. Extract `SaveJournalEntry` and checkpoint transitions
   before changing the scheduler. Keep admission, commit and shutdown
   sequencing in the owning terrain. Check
   [terminal allocation failures](../voxel-core/tests/persistence_terminal_allocation_guard.rs)
   and the [LOD reference model](../voxel-core/tests/variable_lod_reference_model.rs).
2. **Expose smaller internal storage interfaces.** In
   [voxel_data.rs](../voxel-core/src/storage/voxel_data.rs) separate
   transaction previews and prepared mutations from the map accessors.
   Preserve lock order and rollback on a failed publication. Move graph
   node serialization out of [runtime.rs](../voxel-core/src/generators/graph/runtime.rs)
   independently of graph evaluation. Keep node IDs and saved resources stable.
3. **Share tested primitives where semantics agree.** The
   [terrain mesh brush](../voxel-core/src/edition/mesh_sdf.rs) supports
   approximate bakes. The object source closes an open sheet behind its
   visible side, keeps a closed feature thinner than the pitch in the cells
   it passes through, turns the faces an export wound against their
   neighbours, and otherwise requires closed meshes, with winding tests and
   UV projection. Similarly, terrain floating chunks use search
   boundaries while moving bodies retain the largest island. Share grid
   indexing, triangle math and fixtures first. Preserve these distinct
   rules and the [legacy cabin component](../demo/addons/rivenfjord/destructible.gd)
   with its existing color-cell saves.

## Performance experiments

The [uncapped pre-change route](benchmarks/fjord-before.json) at
`6f5eed247` recorded median GPU times of 0.685 and 0.674 ms at 1080p,
and 2.114 and 2.129 ms at 4K on the Radeon 8060S. The two 1080p runs
also had individual frame times of 18.272 and 14.488 ms. These are
terrain-route observations. The new fortress, object edits and collapse
need separate measurements. Frame and GPU percentiles alone cannot assign
the cause of a slow frame.

| Candidate | Evidence to collect before changing the default |
| --- | --- |
| Partial source bakes | Edited instances already share unchanged pages. Compare initial bake time and memory for mostly empty objects. Verify halo equality and support across unloaded tiles before allowing local decisions. |
| Worker scheduling and upload batching | Measure terrain runners, optional LOD planner, object queue wait, mesh upload and collision installation separately. The binding creates up to four shared object workers in addition to terrain pools. Track edit-to-visible latency as well as throughput. |
| GPU sampling and rendering | Prototype batched distance evaluation through RenderingDevice only where sampling dominates. Include transfer, synchronization and CPU collision readback. Compare instance batching and culling on repeated geometry separately from unique damaged tiles. Keep the CPU implementation and compare occupancy, materials and seams at identical scene quality. |

Use the [benchmark protocol](COAST_BENCH.md) and
[scenario driver](../scripts/benchmark-coast.py) with matched
resolution, camera path, seed, draw distance and content. Preserve raw
runs and exit status. Report frame tails, memory peaks and save completion
alongside average FPS.

### What changed after profiling

- **Mesh publication.** Static tile uploads retain the CPU triangle list
  while building each Godot mesh. Collision consumes those positions directly.
  The scene no longer requests them back through `mesh.get_faces()`.
- **Autosave.** The actor and moving bodies cache compressed changes when
  geometry changes. Pose and velocity still come from the live bodies at
  the checkpoint. A worker serializes, checksums and writes the sidecar.
  The main thread waits for that generation before acknowledging the save.
- **Preparation.** Concurrent misses for one key now share the first result.
  Dropping the owner on failure wakes waiters. Clearing the cache detaches
  pending results without letting old work replace a later request. A
  process-wide permit counter bounds CPU helpers. For large inputs, each
  bake can use up to eight threads including its caller, or twelve for
  sources with at least 256 triangles, capped at half the logical CPUs
  rounded up. Workers take column batches instead of fixed strips.
  [RenderingDevice baking](COMPUTE_PROBE.md) targets batches
  of small meshes at loading time. First hits keep the CPU path. The
  support scan compares 16 mask bytes at a time without requiring alignment.
- **Rendering.** Repeated vegetation already uses MultiMesh with distance
  tiers. Static fortress sources share mesh resources. Independent tile
  lifetimes and per-surface bindings make a single combined draw awkward.
  The initial wall experiment spent more time rebuilding collision than
  rendering a frame. The first optimizations address transfers, queues
  and first-use particle compilation. A separate GPU-driven terrain renderer
  remains outside the measured changes.

### Whole fields and partial sampling

The [follow-up CPU tests](benchmarks/runtime/README.md) cover the newer
batch scheduler, memory retention, file failure cases and trade-offs.
The earlier release checks below used a Ryzen AI Max+ 395 on Linux. The 64³ experiment
included four complete bakes per input. The table gives the median of
those four calls, excluding BVH construction. Solid counts and quantized
field sums agreed. A separate test checks each parallel sample against a
sequential slice for a pitch that cannot be represented exactly in binary.

| Input | Serial | Parallel | Solid samples |
| --- | ---: | ---: | ---: |
| 12-triangle box | 75.60 ms | 12.94 ms | 185,193 |
| 2,048-triangle cylinder | 402.05 ms | 86.86 ms | 145,521 |

The 128-metre beam experiment compared a 1,030 × 22 × 22 source grid
at 0.125 m pitch against a central 19 × 22 × 22 slab including a Transvoxel
halo. The full signed field occupied 997,040 bytes and took 23.773 ms
with parallel sampling. The slab occupied 18,392 bytes and took 2.722 ms.
Each slab value matched the full field across five repetitions.
These figures cover sampling only. The slab alone cannot establish
connectivity to a distant support. The actor therefore keeps a bounded
whole source grid, coarsens the pitch when requested and remeshes only
dirty tiles. Sparse edit pages preserve stable sample addresses for saves.
The fortress uses independently loaded structural pieces. Streaming parts
of a single source would also need connectivity across unloaded tiles.

Run the CPU probes from `rust/` with other builds stopped.

```sh
cargo test --locked --release -p voxel-core --test destruction_source --test destruction_volume --test destruction_support -- --ignored --nocapture --test-threads=1
```

## Compatibility and provenance

Keep canonical class names, property usage, defaults and serialized
identifiers stable. For Rust object importers, add `uv2: None` to an
existing `SourceTriangle` literal, or supply `Some([[u, v]; 3])` with
the three actual secondary UV coordinates. Keep the presence of the
second chart consistent across each surface. `SurfaceSample` also carries
an optional `uv2`. `Tile.secondary_uv` maps each textured slot to a
parallel array for the vertices in `Tile.surfaces`. Use an empty map for
an untextured tile. Secondary UVs affect the live template cache key and
leave earlier RVT1 and RVD1 identities intact.

[The manifest](../voxel-gdext/api/port_status.json)
tracks `RivenVolume` separately from the pinned C++ API. Regenerate the
class reference from a script-enabled build. For a format change, keep a
reader or migration for the prior version and test old saves against
the new implementation.

Use the [isolated sanitizer crate](../tsan/) for shared storage and
scheduling changes. The [fuzz targets](../fuzz/fuzz_targets/) exercise
terrain and asset parsers. The [object record target](../fuzz/fuzz_targets/destruction_archive.rs)
loads complete envelopes and rebuilds checksums around mutated bodies.
The [seed tests](../fuzz/tests/destruction_archive.rs) protect the original
template, edited source and detached fragment examples.
Keep [actor](../demo/tools/fracture_check.gd) and
[debris](../demo/tools/debris_check.gd) checks on the real Godot extension.

The [reference harnesses](../cpp-baseline/) regenerate parity data.
The [FastNoiseLite patch](../vendor/fastnoise-lite/PATCH.md) preserves
floating-point evaluation order. Run noise and Transvoxel parity checks
before changing either implementation. Keep the original copyright notices
in [LICENSE.md](../../LICENSE.md), the attribution in
[CREDITS.md](../../CREDITS.md) and source headers when moving code.
The [desktop](../scripts/package-desktop.py) and
[demo](../scripts/package-fjord.py) packagers include dependency notices.
Inspect the resulting `THIRD_PARTY.txt` for the features actually shipped
and track imported asset credits separately.
