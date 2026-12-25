# Survey: open-source engines and libraries, their documented performance work

Branch `poc_new_math_formula`, written 2026-12-25. Companion to
[prior-art.md](prior-art.md), which collects twenty-one techniques T1–T21 from
papers, Teardown's blog and upstream's performance page. This note keeps the
same lens but goes where that note did not: the engine and library projects
themselves — upstream godot_voxel's issues and design documents, Vercidium,
Cubyz, Veloren, Goxel, bevy voxel plugins, OpenVDB/NanoVDB's practical
documentation, and an SVO-adjacent implementation with benchmarks. It does not
repeat T1–T21; where it re-touches the same source, it says what is new.

Nothing was built, run or measured: no `cargo`, no Godot, no script of the
repository. All numbers are **quoted** (from a linked source, read this
session), **read** (from a project's source file, with path), or **derived**
(arithmetic on quoted numbers, shown). "Unverified" marks a claim no source
supports with a number. The repository's own reviews
([VOXEL_ENGINE_COMPARISON.md](../../../rust/docs/VOXEL_ENGINE_COMPARISON.md),
[CPP_ENGINE_STUDY.md](../../../rust/docs/CPP_ENGINE_STUDY.md)) cover Voxel,
VoxelPhase, DVE, Cubiquity and Maul3D by reading their sources; none of that is
repeated either.

The measured costs this note maps against (from the opening record,
[README](../README.md), *Cost of one block* and *The probe of the base with
the counters*): generation 30 µs a 16³ data block (SIMD prototype 16.8), the
transvoxel regular kernel 26 µs a mesh block, the six transition passes
14 µs on a block with no surface, 21 µs all faces, 8.7 µs typical; on K the
arrival loads 1 104 data blocks and builds 432 meshes over six frames, the
worker's single thread is inside tasks 43–60 % of the calm, loads are about
75 % of the worker's task time, the main thread's worst update publishes
7.9–9.4 ms, a brush stroke shows in two frames.

## Summary

1. **Upstream godot_voxel is the richest comparable source, and its numbers
   are about the places this programme did not measure.** Its author's
   documented costs are the collider (20× the visual mesh, issue #54), the
   main thread (an 8 ms budget; Godot 4's Vulkan allocator destroys mesh
   buffers slowly on the main thread and "mesh pooling [is] impossible" there),
   and culling (16³ blocks chosen as a "sweet spot between culling performance
   and edition speed"). Its graph generator's internals (buffer processing,
   range analysis, `sdf_clip_threshold`, execution map, XZ caching, buffer
   reuse) are documented on one page — the port already implements several;
   the page is the checklist.
2. **Two independent projects validate the port's existing hypothesis
   directions with measured numbers.** Vercidium's heightmap bounds and
   Y-fastest layout took a 32³ blocky chunk from 0.89 to 0.48 ms; upstream's
   "uniform chunks get compressed down to a single value … empty chunks don't
   generate a mesh or collider" and bevy_voxel_world's fill hints are the same
   idea as field-separable-column-memo's constant fill, carried end-to-end
   through meshing and publication. Neither adds a new mechanism; both add
   measured evidence.
3. **The genuinely new mechanisms found, none of which the fifteen hypotheses
   hold:** (a) Goxel gives each block its own border voxels, so no gather
   pass exists at all; (b) Cubyz meshes each chunk knowing which of its six
   neighbours are coarser (`isNeighborLod`), replacing transition geometry
   with meshing-side seam handling, and switches LOD coarse-to-fine only when
   all eight children finished meshing; (c) NanoVDB stores per-node min/max
   metadata, the library-level form of the port's per-block early return;
   (d) upstream spreads Godot's slow mesh-buffer *destruction* over frames —
   a cost of publication the port measures only as part of its worst update.
4. **What could not be found:** Cubyz, Chunk Stories and Terasology publish
   no millisecond numbers (Cubyz's was checked in source; its performance
   surface is GPU command generation and per-LOD mesh storage). Veloren's
   numbers are server-tick and network ones, not client voxel pipeline ones.
   The 64-tree guide's numbers are for ray tracing, not meshing.

## Techniques

Numbering continues prior-art.md's T1–T21. "Cuts" names the measured cost of
the opening record the technique would attack.

| # | Technique | Source | What it buys (the source's numbers) | Conditions and cost | Cuts in Rivenfjord |
|---|---|---|---|---|---|
| T22 | 16³ blocks as the culling-vs-edit sweet spot | [Zylann, issue #150](https://github.com/Zylann/godot_voxel/issues/150) | "16x16x16 is a sweet spot between culling performance and edition speed. 32x32x32 is probably a bit faster if you don't mind slower chunk updates"; "Godot's culling system gets very slow with a lot of chunks" | Godot's culling, one surface per draw call; no occlusion culling ("Godot doesn't expose a way to register custom culling systems") | Informs `mesh_block_size`; the 432 meshes of an arrival are also 432+ draw calls on a weak GPU |
| T23 | Uniform chunks hold one value and no allocation; voxel memory pooled; no scene nodes, only `VisualServer`/`PhysicsServer` | [Zylann, issue #150](https://github.com/Zylann/godot_voxel/issues/150) | "Uniform chunks get compressed down to a single value … so they don't even allocate memory"; "Voxel memory is pooled, so creating/loading/destroying chunks is pretty fast"; "empty chunks don't generate a mesh or collider" | C++ module, 2020 state | The port has `compress_uniform_channels`; the end-to-end form (skip gather, mesh, publication for uniform blocks) is not there — see Idea 2 |
| T24 | Auto-sized thread pool: settings for minimum, margin below maximum, ratio over maximum | [performance.md](https://voxel-tools.readthedocs.io/en/latest/performance/) | "It is recommended to not use all available threads for voxel stuff"; ratio "0.5 will attempt to use half of them" | Editor restart needed to apply | The port's half-the-threads default matches upstream's ratio; nothing new |
| T25 | Godot 4 Vulkan: mesh buffer **destruction** is the slow half of publication | [performance.md](https://voxel-tools.readthedocs.io/en/latest/performance/) | "Godot4's Vulkan allocator is much slower to destroy mesh buffers than Godot 3 … it does that on the main thread. Creation is cheap; destruction is expensive"; "Mesh pooling impossible due to API constraints; a mitigation spreads destruction over time but slowdown persists" | Found by Tracy profiling in `release_debug` | The main thread's worst update 7.9–9.4 ms — see Idea 4 |
| T26 | Collider creation is 20× the visual mesh; about half is a BVH the physics engine never uses | [Zylann, issue #54](https://github.com/Zylann/godot_voxel/issues/54) | "Creating a collision mesh is 20 times slower than creating the visual mesh"; a 32³ block: "Debug takes 80 ms, release takes 8 ms"; "Godot builds a BVH when TriangleMesh is created, which is completely useless when Bullet is used anyways. It basically takes almost HALF the time"; after the fix "twice as fast now" | Godot 3 + Bullet, 2019; vertices pulled back from `VisualServer` were part of the cost | The collider part of publication (the gate's 1.86 ms an upload; the A16's 10.9 ms collider p50); the port's Jolt path already skips Godot's mesh, the lesson is to also skip any intermediate triangle copy |
| T27 | One box-list spatial lock instead of per-buffer RWLocks | [performance.md](https://voxel-tools.readthedocs.io/en/latest/performance/) | A 16³ area once needed "4,096 RWLocks"; meshing "needs 27 locks (block + 26 neighbors)"; "on Windows RWLock is also quite heavy … taking 244 bytes"; replaced 17/06/2023 by `SpatialLock3D`, a mutex-protected list of boxes | History of the design the port already copied | Background; the port has `SpatialLock3D` |
| T28 | Graph generator internals: buffer processing, range analysis, SDF clipping, execution map, XZ caching, buffer reuse | [performance.md](https://voxel-tools.readthedocs.io/en/latest/performance/) | Graphs run on slices (a 16×16×16 block "4096 voxels") for SIMD; range analysis uses "maximum derivatives"; blocks whose SDF range misses zero "get collapsed to a uniform value" (`sdf_clip_threshold`, "an extremely large value like 10000" disables it); an execution map skips whole branches; XZ-only operations "run once per first slice"; temporary buffers "reused across nodes … assigned at compile time" | CPU graph generator; subdivision "16x16x16 is ok. 8x8x8 is even more precise, but below that size the cost of iteration will eventually exceed the cost of computations again" | Generation (30 µs a block). The port has the execution map and range analysis (partly blind for 3D OpenSimplex2, T16); XZ caching and SDF clipping of whole blocks are the two to check against `generators/graph/runtime.rs` |
| T29 | Octree streaming vs clipbox streaming; the geometry of the LOD octree | [smooth_terrain.md](https://github.com/Zylann/godot_voxel/blob/master/doc/source/smooth_terrain.md) | Octree: "loading blocks in a spherical pattern", one viewer only. Clipbox: "Loads blocks in concentric boxes and updates only differences as viewers move", for several viewers; "may load less precisely since it conforms to boxes". With 4 LODs and block size 16, "LOD0 blocks will be 16, LOD1 will be 32, LOD2 will be 64 … LOD3 … 128"; "optimal bounds … 256"; the implementation "keeps at minimum 8 blocks around the origin" | Both shipped; selectable by `streaming_system` | The port has both (lod_octree, clipbox_coordinator); the numbers explain the arrival's 1 104-block box shape on K |
| T30 | LOD seam smoothing and fading in the vertex/fragment shader, not in geometry | [smooth_terrain.md](https://github.com/Zylann/godot_voxel/blob/master/doc/source/smooth_terrain.md) | Transvoxel stitches LODs "without causing cracks"; remaining "sharp little steps" smoothed by a vertex shader over `CUSTOM0` and `u_transition_mask`; `lod_fade_duration` "0.25" cross-fades by pixel `discard`, keeping meshes in the opaque pass; shadow maps give "noisy patches" during fade | GPU cost paid per pixel; CPU transition geometry still built | Alternative to part of the transition machinery — but upstream still builds the transition meshes; see Idea 5 for the stronger form |
| T31 | 16-bit SDF quantisation kept at all LODs; far LODs re-queried from the generator | [issue #60](https://github.com/Zylann/godot_voxel/issues/60), [smooth_terrain.md](https://github.com/Zylann/godot_voxel/blob/master/doc/source/smooth_terrain.md) | 8-bit at range −10…10 steps "0.078" and "Values have a tendency to be clamped at -1 or 1 much earlier"; 16-bit at −500…500 steps "0.015"; "a transvoxel_binary_search branch … improved the look of far-away meshes"; downsampling by nearest neighbour gives "terracing, aliasing, or surface shifting"; upstream stores and maintains half-resolution data ("This half-resolution data is also getting saved and maintained") and settled on a base+edit layer for edits | Godot_voxel history, 2020 on | Confirms the port's `Bit16` default; suggests generating LOD>0 blocks from the generator instead of storing downsampled copies — would touch the 888 non-LOD0 loads of the arrival |
| T32 | Run-based partial greedy meshing | [Vercidium 2019](https://vercidium.com/blog/voxel-world-optimisations) | 32³ chunk mesh: "1 chunk initialised in 5.15 ms" → "0.89 ms"; runs merged along X and Y only, split on texture or damage; itemised gains: inlining 3 %, precalc/ref locals 5 %, neighbour-chunk references 10 %, single-dimensional arrays 20 %, `Array.Clear` instead of reallocation 10 %, direct buffer writes 20 %, chunk-local block access 20 % | C#, blocky destructible shooter, meshes regenerated "nearly every frame", benchmarked single-threaded on their map; full greedy "wasn't regenerating chunks fast enough" | The blocky mesher (59.8 µs lodge_library); the buried-voxel words of meshing-blocky-exposed-words attack the same loop; no effect on the transvoxel kernel |
| T33 | Heightmap bounds per column and Y-fastest layout | [Vercidium 2020](https://vercidium.com/blog/further-voxel-world-optimisations) | "0.89 ms → 0.48 ms per chunk (54 % faster)"; multiplications per chunk 65,536 → 1,056, additions 197,664 → 135,232 (worst case); Y stored fastest so a column walk is `access++` | C#, 32³ chunks, blocky | The Fjord's band (the constant-fill part of field-separable-column-memo); the port's buffers are already Y-innermost |
| T34 | 32-bit packed vertices (18 position + 5 texture + 4 health + 3 normal bits) | [Vercidium 2019](https://vercidium.com/blog/voxel-world-optimisations) | "to reduce GPU memory overhead"; one `uint` per vertex | Blocky quads, custom attribute layout | Publication bytes on the main thread and on the integrated GPU (the A16's 177k–311k primitives); needs a shader change in Godot |
| T35 | Unsynchronised threading, persistent-mapped buffers, native memory, no loading screens | [Vercidium 2022](https://vercidium.com/blog/sectors-edge-game-engine) | "particles can update at lower frame rates while the game continues to update and render at 144 FPS"; triple-buffered particle instances via OpenGL 4.4 persistent mapping; .NET NativeMemory for "voxel storage and meshing" | **Unverified** — claims without measurements; a separate meshing article was promised, not found | Method-only: unsynchronised publication is what paging-inline-remesh-slice wants |
| T36 | Terrain generation "sped up … by more than 100 %" (zesterer) | [TWiV 93](https://veloren.net/blog/devblog-93) | Server tick at the 0.7 release party: budget 33 ms, average ~280 ms; terrain 42 ms of it; the generation fix cut that by ">100 %" — no mechanism given in the post | Rust, multiplayer server, 53 players | Direction only; no mechanism to copy without reading the Veloren tree further |
| T37 | SIMD CPU vector math for terrain meshing; deterministic world from seed | [TWiV 81](https://veloren.net/blog/devblog-81), [Veloren book](https://book.veloren.net/players/world-generation.html), [CHANGELOG line 996](https://github.com/veloren/veloren/blob/master/CHANGELOG.md) | vek's SIMD used for "bone animation, terrain meshing, shadow map math"; world map precomputed with erosion; "Terrain chunks are now deflate-compressed when sent over the network" | Veloren ships terrain as compressed chunks, not as edits | Confirms the port's lane direction on the meshing side (not only generation); the deflate line is a disk/transport codec parallel to the port's LZ4/ZSTD |
| T38 | Server tick hygiene: no compensating clock, sleep ends 0.2 ms early | [TWiV 93](https://veloren.net/blog/devblog-93) | A compensating-averaging clock caused "a ~2s wave of fluctuating tick times after a >200ms lag spike"; replacing it with a constant tick time, and busy-waiting the last 0.2 ms, "stabiliz[ed] ticks at ~33 ms" | Server; Tracy + Prometheus instrumentation | A frame-pacing parallel for the main thread: after a burst, return to the constant budget immediately instead of averaging |
| T39 | Neighbour-LOD-aware meshing instead of transition meshes; coarse-to-fine switch after all eight children finish | [Cubyz source](https://github.com/PixelGuys/Cubyz/blob/master/src/renderer/mesh_storage.zig) | `isNeighborLod: [6]bool` per mesh node ("Must be synced with mesh.isNeighborLod"); `finishedMeshingHigherResolution: u8` counts the 8 higher-resolution children; per-LOD fixed sparse-grid mesh storage `storageLists[lod]` of 64³ nodes; `priorityMeshUpdateList` ConcurrentQueue for edit remeshing; chunk draw commands generated by a compute pipeline (`commandPipeline`, `chunk_meshing.zig`) | Zig/Vulkan, 32³ chunks, voxelSize = 1<<lod per level; **no ms numbers published**; source read this session | The six transition passes (8.7–21 µs a block) and the publication order of an arrival — see Ideas 5 and the "eight children" rule as a publication-ordering pattern |
| T40 | Hash table of 16³ blocks, copy-on-write blocks, and **border voxels owned by the block** | [Goxel internals, part 2](https://gcher.com/posts/2017-03-13-goxel-internals-part2-data-structure) | Blocks in a hash keyed by position, empty blocks absent; COW makes duplication "basically free" and undo/redo trivial; "adjacent blocks overlap by two voxels … a block of 16³ voxels actually represents only a 14³ region" so edge reads need no neighbour fetch; "it only works if a block isn't updated using neighbors' values" | Voxel editor (RGBA, 4 bytes a voxel), single-threaded; derived: the overlap wastes 16³/14³ = 1.40× of block memory (ratio mine) | The gather (15.7 µs of the block task, read 3×3×3) — see Idea 3 |
| T41 | Save files compressed as PNG slices via the 64² layout | [Goxel internals, part 2](https://gcher.com/posts/2017-03-13-goxel-internals-part2-data-structure) | 16³ = 64² lets a block ride through a PNG encoder | Editor saves; no numbers | Curiosity only; the port's region codec is LZ4/ZSTD |
| T42 | Procedural layer plus a persistent edit layer; fill hints; edits as deltas | [bevy_voxel_world README](https://github.com/splashdust/bevy_voxel_world) | "The persistent layer always overrides the procedural one"; saves are deltas of edited chunks; `chunk_fill_hint` declares all-air or single-material chunks "so streaming can skip or stop early"; light propagation off by default ("no performance cost is payed") | Rust/Bevy, `WorldVoxel` u8 material, 32-voxel level-0 chunks | Same shape as upstream's base+edit and the port's streaming; the fill hint is Idea 2's mechanism |
| T43 | LOD levels that all cost about the same; new level spawns before old despawns | [bevy_voxel_world README](https://github.com/splashdust/bevy_voxel_world) | "A chunk at level L is 32 << L voxels on a side and, by default, samples every 1 << L voxels", so distant chunks are as cheap as near ones; "new-level chunks spawn first, and old ones are despawned only after coverage, so no holes appear"; the LOD example "streams terrain 500 chunks out in six levels" | Rust/Bevy; skirts hide cracks in the example | Confirms the port's variable-LOD sampling scheme and publication ordering |
| T44 | VDB tree practice: tiles, prune, accessor cache | [OpenVDB overview](https://www.openvdb.org/documentation/doxygen/overview.html) | Standard tree `Tree4<float, 5, 4, 3>` — 32³/16³/8³ levels; a tile is "a uniform value assigned to all voxels subsumed by a given node"; `prune` "replaces with tile values any nodes that subsume voxels with the same values"; an accessor is "significantly faster (a factor of three is typical)" on repeated access | CPU library; narrow-band level sets keep "three voxels wide on either side" only at leaf level; background value returned outside | The library-level form of the block-uniform fast path and of per-block metadata; the accessor cache is what a repeated gather could use |
| T45 | NanoVDB: linearised pointer-free layout; per-node min/max and AABB metadata | [NanoVDB FAQ](https://www.openvdb.org/documentation/doxygen/NanoVDB_FAQ.html), [NVIDIA blog](https://developer.nvidia.com/blog/accelerating-openvdb-on-gpus-with-nanovdb) | CPU rendering of the dragon level set, same dual Xeon: OpenVDB+TBB 148.18 ms → NanoVDB CPU 11.55 ms (**12.8×, ratio mine**) from the layout change alone; GPU 2.42 ms (blog lists "75X"); fog volume 243.98 → 4.97 ms GPU (blog lists "144X", which does not follow from its own table — 243.98/4.97 ≈ 49×, ratio mine; the baseline may differ); metadata "min/max values and AABBs of active values" per node; topology static | Dual Xeon E5-2669 v4 88 threads vs RTX 8000; header-only C++11/C99; "values in a grid can be modified, but not its topology" | The 12.8× CPU figure is the strongest published "layout beats structure" number; the per-node min/max is Idea 1's mechanism |
| T46 | Sparse 64-trees with ancestor memoisation | [A guide to fast voxel ray tracing using sparse 64-trees, 2024](https://dubiousconst282.github.io/2024/10/03/voxel-ray-tracing) | 4³ nodes, 12 bytes (1 flag + 31-bit child offset + 64-bit child mask); Bistro at 8k: "358.33M voxels in 224.1 MB … ~0.62 bytes per voxel" against "the same ESVO tree takes 368.0MB and ~1.02 bytes per voxel"; traversal on a laptop iGPU: 16 903 cycles a ray → "about 8896 cycles - or nearly 2x faster!" with ancestor memoisation → 7 052 with 2³ empty-cell coalescing → 6 358 with octant mirroring; cites benchmarks where SVO traversal "performs comparatively worse than much simpler methods based on hierarchical grids (by as much as 60%!)" | Ray tracing, not meshing; no DAG ("far lower de-duplication efficiency" of 64-ary nodes, citing HashDAG); no build-time numbers | Supports row-word skipping (meshing-regular-rawsign-gradmemo C) and any per-column occupancy word: masks in one machine word, skip in powers of 4³ |

### Notes per engine

What the task asked for each: memory and disk storage, thread scheduling of
generation/meshing/streaming, hitch and time-to-loaded handling, numbers.

**godot_voxel (upstream; the port's compatibility reference).** Memory:
channels of configurable bit depth (default 16-bit, values 8–64 supported and
clamped on conversion), ZXY order with Y deepest, uniform chunks compressed to
one value, voxel memory pooled. Disk: region file formats v2/v3, instances
v0/v1 and SQLite v0/v1 specified under `doc/source/specs` (listed this
session; contents not read). Threads (2020, issue #150): "2 threads at once to
produce visual meshes, and a third thread to generate voxel data"; today the
pool is auto-sized from settings (T24). Main thread: an 8 ms task budget;
single-voxel edits run a documented eleven-step pipeline through `VoxelTool`.
Hitches: the OpenGL 3 first-call stall ("a whopping 15 milliseconds", prior
art quotes it), and the Godot 4 Vulkan destruction cost with destruction
spread over time (T25). Time-to-loaded: LOD octree or clipbox streaming
(T29); colliders deferred and spread because shape creation "slows down
terrain loading tremendously" (performance.md). Numbers: collider 20× (T26),
3–5× (prior art T13), block sizes, quantisation steps (T31). Not present:
occlusion culling (issue #150: Godot has no custom-culling API; BFS cave
culling "a bit annoying to do"); greedy meshing for blocky terrain ("more or
less fancy mesh batching"); GPU generation of edited voxels ("GPU normalmaps
currently don't support edited voxels").

**Vercidium (Sector's Edge).** Memory: one 32³ dense `Block[]` per chunk
(2 bytes a voxel: kind + health), chunk-sized visited-flag arrays reset with
`Array.Clear` rather than reallocated to spare the GC; from 2022, engine
state in native memory. Disk: not documented in the posts read. Threads:
one meshing thread per chunk with a per-thread helper (2019); "unsynchronised
threading" with no main-thread waits for particle/UI/audio/meshing (2022).
Hitches: grow-in-place vertex buffers (2 048-entry extends), no loading
screens after startup. Numbers: 5.15 → 0.89 → 0.48 ms per 32³ chunk mesh,
single-threaded, on their own map (T32, T33); the 12 000 FPS video claim is
**unverified**. Content is blocky and destructible — closest to the port's
cubes/blocky meshers, not to transvoxel.

**Cubyz.** Memory (source read): 32³ chunks (`chunkShift = 5`,
`src/chunk.zig`), block data plus a separate structure map; meshes held in
one fixed 64³-node table per LOD level rather than an octree
(`src/renderer/mesh_storage.zig`); light-map fragments in a parallel table.
Disk: not examined. Threads: the contribution guide prescribes "lock-free-readable"
designs (GC + atomic pointer), arena allocators, `assertLocked`; meshing
queues are `ConcurrentQueue`; edits go through `priorityMeshUpdateList`.
Rendering: a compute pipeline builds chunk draw commands on the GPU
(`src/renderer/chunk_meshing.zig`). LOD: `voxelSize = 1 << lod`; seams handled
at meshing time from `isNeighborLod[6]`; a coarse mesh is replaced only once
`finishedMeshingHigherResolution` counts eight finished children (T39).
Hitches/time-to-loaded: no published discussion; **no numbers anywhere**.
The Java predecessor (Cubyz-Java) had quadtree far-LOD; the current `src/`
holds no LOD mesher file — the mechanism above is the current one.

**Veloren.** Memory/disk: terrain generated deterministically from the world
seed with a precomputed, erosion-processed map file; server sends terrain
chunks deflate-compressed (CHANGELOG line 996, verified directly); a
persistence MR loads chunk files under `VELOREN_TERRAIN` (GitLab !2662, not
read in full). Threads: server tick decomposed per subsystem with Prometheus
and Tracy (T36, T38). Hitches: the clock fix and early-sleep busy wait are
the closest published "frame pacing after a burst" story found in any project
this session. Numbers: tick breakdown (80/60/42/35/35/10/7 ms of a ~280 ms
tick); terrain generation ">100 %"; no client chunk-gen or meshing ms.

**Goxel.** Memory: hash table of 16³ blocks, empty blocks absent, 4 bytes a
voxel (RGBA), COW with refcounts (T40). Disk: the 16³ = 64² trick rides saves
through PNG (T41). Threads: editor, effectively single-threaded; per-block
render data cached and deferred. Numbers: none. The overlap design is the one
transferable mechanism (Idea 3); its stated price is that "a block [isn't]
updated using neighbors' values".

**bevy_voxel_world.** Memory: procedural layer plus a persistent edit
`HashMap` keyed by chunk, `WorldVoxel` with a small material index; edits
surface as `EditDelta` per affected chunk with sequence numbers. Disk: serde
feature saves edited-chunk deltas only. Threads: meshing on Bevy's task pool;
optional light propagation runs inside the same tasks. LOD: T43. Numbers:
none beyond "500 chunks out in six levels". The fill hint (T42) is its
documented anti-hitch device: streaming stops at declared-uniform chunks.

**OpenVDB / NanoVDB.** Practice beyond the paper already cited as T2: the
standard 5-4-3 configuration; tiles as node-level uniform values; `prune` to
collapse equal-value subtrees; the accessor's factor-of-three cache; narrow
band three voxels wide each side, leaf-level only; background value outside.
NanoVDB's linearised layout is worth 12.8× on the same CPU (T45, dragon
rendering) — the cleanest published demonstration that a cache-friendly
pointer-free layout beats a structurally identical pointer tree. Cost:
topology is static; values may change, not structure.

**Sparse 64-trees (dubiousconst282).** A 2024 implementation guide with
numbers, not a paper (T46). Node 12 bytes; 0.62 B/voxel against ESVO's 1.02;
traversal halved by memoising ancestors, then −21 % by coalescing 2³ skips and
−10 % more by octant mirroring. Also documents (with a citation) that
hierarchical grids beat SVO traversal by up to 60 % — consistent with this
repository's own Cubiquity result (exact-page sharing bought nothing on
smooth fields, CPP_ENGINE_STUDY.md:90-93).

**Engines checked and left empty.** Chunk Stories (chunkstories.xyz): no
performance numbers on the site's pages fetched this session; its devlog
content is the Vulkan rewrite and a GI experiment. Terasology: a "5 %
performance boost for writing/reading" with LOD chunks appears in a search
excerpt of its TeraSpotlight post — **not opened, not verified**; nothing else
with numbers surfaced. Luanti/Minetest and PolyVox were not pursued: PolyVox's
canonical repository no longer exists (404 on `volumesoffun/polyvox` this
session; its successor Cubiquity is already reviewed by the repository).

## Ideas to test

At most five, each with the smallest experiment that would decide it against
the measured costs. None repeats a hypothesis the fifteen already hold; where
one supports a hypothesis, it says so.

1. **Gate the kernel and the transition passes on a per-gather min/max.**
   The gather already reads every sample of the padded block; take its min
   and max of the SDF channel and return before the regular scan when the
   interval misses zero — the same trick as upstream's `sdf_clip_threshold`
   (T28) and NanoVDB's per-node metadata (T45), one comparison per block
   instead of per row. It would cut the regular kernel's scan (26 µs a mesh
   block) and, above all, the six transition passes, which cost 13.94 µs even
   on a block whose hint adds no vertex. *Smallest experiment:* two new ids in
   `block_task_bench` — the existing `sphere_16_halo` task with and without
   the gate (compute in the timed region), measured in one binary; decide on
   the medians against 29.109 µs and on the `lod_hint` empty twin's passes
   falling from 13.94 µs to about a microsecond. Correctness: identity
   through `TransvoxelMesher::build` at three margins, per the skeptics'
   standing objection. This is the block-level gate under
   silicon-sign-words-skip's row words, not a replacement for them.
2. **Carry the uniform verdict end-to-end.** Generation already knows a block
   lies wholly outside the Fjord's band; let that verdict skip the gather,
   the mesher, and publication, the way upstream skips mesh and collider for
   uniform chunks (T23) and bevy_voxel_world's fill hints stop streaming
   (T42). By the screening's recount, 375 of the arrival's 1 104 loads are
   uniform and 729 are sampled — about a third of the loads and their
   generation (derived: 375 × 30.05 µs ≈ 11.3 ms of worker time per arrival).
   *Smallest experiment:* extend the probe's four counters (the `f605c77f`
   metric) with `uniform_loaded` and `meshes_skipped`, run K's arrival three
   times; decide on `load_usec` falling by the uniform share and on whether
   the calm (100.6–117 ms) loses a frame — with the honest prior that the
   worker is inside tasks only 43–60 % of the calm, so calm may not move.
3. **Own the border: overlapping blocks instead of the 3×3×3 gather.** Goxel
   gives every block its own border voxels, so neighbour reads are local and
   no gather pass exists (T40). The port's gather costs 15.69 µs of the
   42.5 µs block task on this machine. *Smallest experiment:* bench-only,
   three states in one binary — full task (gather + kernel), pre-padded
   buffer (no gather), gather alone — plus a memory model (18³/16³ = 1.42×
   per block, ratio mine) and an edit-cost model (an edit near a border must
   write up to 7 border strips instead of gathering them). Decide on the
   measured gather share against the edit path's slack; Goxel's own caveat —
   no block may be computed from its neighbours' values — must hold, which
   the Fjord satisfies (columns are local) and a 3D-noise generator does not.
4. **Spread mesh-buffer destruction over frames.** Upstream's Godot 4
   finding — creation cheap, destruction expensive on the main thread,
   pooling impossible, so destruction is spread (T25) — names a cost the
   port's 7.9–9.4 ms worst update lumps into "publication". *Smallest
   experiment:* two more probe counters (mesh buffers freed per update, µs of
   free) on K's arrival and teleport, three runs; if frees cost a millisecond
   or more of the worst update, cap them per frame within the existing
   publication budget and re-run the same probe; if not, drop with the
   counters' print as the record.
5. **Meshing-side seams instead of transition geometry.** Cubyz handles LOD
   seams by telling each chunk which neighbours are coarser (T39), and
   0fps's POP method (Lysenko 2018, the same post family as prior art's T11)
   replaces per-level meshes with one vertex buffer sorted coarse-to-fine and
   shader geomorphing — "if we have geomorphing, then we don't need to
   implement seams or skirts". *Smallest experiment:* offline, outside the
   repository (the skeptics' `/tmp` pattern): take a meshed `fjord_lod1`
   block, cluster its vertices to the 2× grid of the coarser level, drop
   degenerate triangles, and compare the triangle output and maximum surface
   deviation with the six transition passes' output on the same block. Decide
   by whether the clustered mesh plausibly costs less than the passes' 8.7 µs
   typical / 21 µs worst to build per block, before any shader work is
   considered.

## Sources

Upstream godot_voxel:

- [Issue #150 — What optimizations are used in this module?](https://github.com/Zylann/godot_voxel/issues/150) (Zylann, 2020, with 2024 additions)
- [Issue #54 — Creating physics shapes is extremely slow](https://github.com/Zylann/godot_voxel/issues/54) (2019)
- [Issue #60 — Improving LOD / exploiting procedural sources](https://github.com/Zylann/godot_voxel/issues/60) (2020)
- [Performance documentation](https://voxel-tools.readthedocs.io/en/latest/performance/)
- [Smooth terrain documentation](https://github.com/Zylann/godot_voxel/blob/master/doc/source/smooth_terrain.md)
- [doc/source/specs listing](https://github.com/Zylann/godot_voxel/tree/master/doc/source/specs) (formats; contents not read)

Vercidium (Sector's Edge):

- [Voxel World Optimisations, 2019](https://vercidium.com/blog/voxel-world-optimisations)
- [Further Voxel Mesh Generation Optimisations, 2020](https://vercidium.com/blog/further-voxel-world-optimisations)
- [Sector's Edge Game Engine, 2022](https://vercidium.com/blog/sectors-edge-game-engine)
- [Voxel mesh generation source](https://github.com/Vercidium/voxel-mesh-generation)

Cubyz (source read this session):

- [PixelGuys/Cubyz](https://github.com/PixelGuys/Cubyz) — `src/chunk.zig`, `src/renderer/mesh_storage.zig`, `src/renderer/chunk_meshing.zig`, `docs/CONTRIBUTING.md`

Veloren:

- [This Week In Veloren 93](https://veloren.net/blog/devblog-93) (xMAC94x, server tick analysis)
- [This Week In Veloren 81](https://veloren.net/blog/devblog-81) (Sharp, LOD/greedy meshing/vek SIMD)
- [Veloren book — world generation](https://book.veloren.net/players/world-generation.html)
- [CHANGELOG.md line 996](https://github.com/veloren/veloren/blob/master/CHANGELOG.md) (verified by direct fetch)
- [Persistence MR !2662](https://gitlab.com/veloren/veloren/-/merge_requests/2662) (named, not read)

Goxel:

- [Goxel internals, part 2: voxel data structure](https://gcher.com/posts/2017-03-13-goxel-internals-part2-data-structure) (Guillaume Chereau, 2017)

Bevy voxel plugins:

- [bevy_voxel_world README](https://github.com/splashdust/bevy_voxel_world)

OpenVDB / NanoVDB:

- [OpenVDB overview (tree, tiles, narrow band)](https://www.openvdb.org/documentation/doxygen/overview.html)
- [NanoVDB FAQ](https://www.openvdb.org/documentation/doxygen/NanoVDB_FAQ.html)
- [NVIDIA — Accelerating OpenVDB on GPUs with NanoVDB](https://developer.nvidia.com/blog/accelerating-openvdb-on-gpus-with-nanovdb) (benchmark table; one listed speed-up does not follow from its own table — noted at T45)

Sparse trees / SVO implementations:

- [A guide to fast voxel ray tracing using sparse 64-trees](https://dubiousconst282.github.io/2024/10/03/voxel-ray-tracing) (2024)
- [0fps — A level of detail method for blocky voxels](https://0fps.net/2018/03/03/a-level-of-detail-method-for-blocky-voxels) (Lysenko, 2018; used in Idea 5's background)

Checked without results:

- [Chunk Stories](https://chunkstories.xyz) (homepage fetched; no performance content)
- [Terasology — TeraSpotlight: Extreme View Distances with LOD Chunks](https://terasology.org/blog/tera-spotlight-extreme-view-distances-with-lod-chunks) (search excerpt only, not opened, unverified)
- PolyVox: canonical repository gone (GitHub 404, checked this session); successor Cubiquity already reviewed in `rust/docs/CPP_ENGINE_STUDY.md`
