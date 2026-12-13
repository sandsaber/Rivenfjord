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

**Objects.** A bounded dense grid makes a local brush and its neighboring
samples contiguous along Y. [Blueprint and Volume](../voxel-core/src/destruction/volume.rs)
share the immutable field. With 2²² samples, the signed 16-bit field takes
8 MiB and the byte material array takes 4 MiB. These are payload sizes.
A first edit can copy the entire shared field even when a single tile
changes. A rollback snapshot can also keep the old arrays alive.

The [object worker service](../voxel-core/src/destruction/service.rs)
has 32 queue slots, a 256 MiB admission limit on declared job inputs and
a separate 96 MiB template cache estimate. Live instances hold references
after eviction. Pending results, scratch, engine allocations and GPU
resources add to these figures. One native rebuild shares a limit of
three million non-indexed vertices across parent and fragments. The
[vertex fields](../voxel-core/src/destruction/mesh.rs) total 64 bytes,
or 192 MB of vertex payload at the limit, before upload copies.
Track completed output bytes waiting for the main thread alongside queue
depth. A fast worker can increase peak memory if uploads lag behind.

**Fracture.** A local tile rebuild can still require whole-volume
connectivity. A thin bridge may carry a tower far from the brush.
[Support analysis](../voxel-core/src/destruction/support.rs) walks runs of
solid samples, merges small islands under a body budget and schedules
unsupported cycles as units in the structural graph. Dynamic objects
use [compound boxes](../voxel-core/src/destruction/debris.rs) and a
diagonal inertia tensor in object axes. The collision budget can trade
small openings for fewer shapes. Test rays through doorways as well as
body counts. Static actors keep triangle collisions.

The [fortress graph](../demo/fortress/structure.gd) checks each authored
support contact against the edited field. The [district](../demo/fortress/district.gd)
publishes a wave before evaluating the next one. Its distance thresholds
separate unloading from re-entry. This bounds the lifetime of editable
instances while retaining the source scene. Reload requires stable piece
names and restores the actors before their debris.

**Streaming.** The [terrain save terminals](../voxel-core/src/streams/persistence_task.rs)
separate a write from a flush and keep the block revision and operation
generation. The [object codec](../voxel-core/src/destruction/archive.rs)
uses versioned, checksummed LZ4 records for templates (`RVT1`) and deltas
(`RVD1`). A delta needs the correct source identity and grid. The game
must also preserve the source ID, material lookup and motion of each
fragment. During unload, drain pending actors and debris, capture one
generation and keep later edits dirty until their own save succeeds.
The [demo sidecar](../demo/archive.gd) rotates generations independently
of region-file writes. A successful rename alone cannot establish
a single atomic commit across both stores. Exercise interrupted writes,
retry and reload at that boundary.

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
   approximate bakes. The object source requires closed meshes, winding
   tests and UV projection. Similarly, terrain floating chunks use search
   boundaries while moving bodies retain the largest island. Share grid
   indexing, triangle math and fixtures first. Preserve these distinct
   rules and the [legacy cabin component](../demo/addons/rivenfjord/destructible.gd)
   with its existing color-cell saves.

## Performance experiments

The [uncapped pre-change route](benchmarks/fjord-before.json) at
`b5ff919e` recorded median GPU times of 0.685 and 0.674 ms at 1080p,
and 2.114 and 2.129 ms at 4K on the Radeon 8060S. The two 1080p runs
also had individual frame times of 18.272 and 14.488 ms. These are
terrain-route observations. The new fortress, object edits and collapse
need separate measurements. Frame and GPU percentiles alone cannot assign
the cause of a slow frame.

| Candidate | Evidence to collect before changing the default |
| --- | --- |
| Deduplicate concurrent source bakes | Cache misses can bake the same mesh outside the lock. Count simultaneous misses, extraction time and peak resident memory with repeated models. Keep independent work parallel. |
| Tile-level copy-on-write or partial bakes | Compare bytes copied, edit latency and memory against dense grids on large, mostly empty objects. Verify halo equality and support across unloaded tiles before allowing local decisions. |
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
- **Preparation.** A process-wide helper limit bounds parallel sampling of
  large fields. [RenderingDevice baking](COMPUTE_PROBE.md) targets batches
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

Release CPU checks used a Ryzen AI Max+ 395 on Linux. The 64³ experiment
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
whole grid, coarsens the pitch when requested and remeshes only dirty
tiles. The fortress uses independently loaded structural pieces. A future
sparse single-object implementation needs cross-tile connectivity and
stable sample addresses for saves.

Run the CPU probes from `rust/` with other builds stopped.

```sh
cargo test --locked --release -p voxel-core --test destruction_source --test destruction_volume --test destruction_support -- --ignored --nocapture --test-threads=1
```

## Compatibility and provenance

Keep canonical class names, property usage, defaults and serialized
identifiers stable. [The manifest](../voxel-gdext/api/port_status.json)
tracks `RivenVolume` separately from the pinned C++ API. Regenerate the
class reference from a script-enabled build. For a format change, keep a
reader or migration for the prior version and test old saves against
the new implementation.

Use the [isolated sanitizer crate](../tsan/) for shared storage and
scheduling changes. The [fuzz targets](../fuzz/fuzz_targets/) exercise
terrain and asset parsers. Add targets for both object record types and
seed them from [round-trip tests](../voxel-core/tests/destruction_volume.rs).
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
