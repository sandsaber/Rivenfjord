# Field generation: where the frame goes

Read-only survey of the generation subsystem of `voxel-core` on
`poc_new_math_formula` at `97a074e5` (2026-12-25). Method: reading the code
and the committed measurement records, and recomputing shares from the
committed tables. Nothing was built, run or measured in this session: by the
rules of this survey no cargo, Godot or repository script was started. Every
number below is either quoted from a committed document, with the commit it
belongs to, or derived from quoted numbers by a formula that is given. What
was not verified is listed under *Measures → Not measured*.

Scope read: `rust/voxel-core/src/generators/` (`base.rs`, `fjord.rs`,
`noise.rs`, `noise_lanes.rs`, `simple.rs`, the head of `noise_range.rs`,
`graph/runtime.rs` and `graph/generator_graph.rs` without their tests),
`rust/voxel-core/src/math/funcs.rs` (the helpers on the per-voxel path),
`rust/vendor/fastnoise-lite/src/lib.rs` (the constructor, setters and the two
OpenSimplex2 kernels), the three benches, the callers of `generate_block`
and `generate_single`, and the demo's generator set-up.

## Summary

- **What stands.** Three generators share the field: the demo's `Fjord`
  (two-dimensional, nine noises per column), the compiled graph (an
  interpreter over Y-slices of 16×16 with range analysis) and the simple 3D
  `Noise`. One `generate_block` fills a 16³ block at the LOD asked for; the
  paging calls it once per data block from `LoadBlockForTerrainTask`
  (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:18431-18441`). The
  lane kernels of the noise give the bits of the C++ crate 1.9–2.7 times
  faster on the reference desktop (`rust/docs/RELEASE_GATE.md:121-135`), 1.7–3.2 times on a Cortex-A78 and
  2.4–5.0 times on a Cortex-A55 (`rust/docs/benchmarks/android-1/README.md:52-54`).
- **What bounds the voxels per frame is the CPU of one pool thread**, not
  memory and not the main thread. A sampled block touches 8–16 KiB (a fill,
  the write, a short uniform scan) and two 1 KiB gradient tables; the main
  thread makes one scalar `height_at` call a frame
  (`rust/demo/world.gd:631`). The kernel is the cost: on a 16³ block the
  desktop spends 29.87 µs in the Fjord and 42.48 µs in the ground graph, of
  which one 3D sample per voxel is 30.2 µs.
- **What the weak machine does to it.** Only the noise kernel has a number on
  a weak core. A Cortex-A55 takes 22.1 ns for a 2D sample and 54.4 ns for a
  3D one on the lanes, 5.4 and 7.4 times the desktop's. From the kernel
  alone, one A55 thread can take the nine column noises of at most 328 Fjord
  blocks or the 3D noise of at most 75 ground-graph blocks in a 16.7 ms
  frame; the arithmetic between the noises has no number on that core.
- **What the arrival asks.** 1104 data blocks at the start
  (`rust/docs/benchmarks/android-1/README.md:118`). On the emulated weak
  machine K the arrival calms in 100.2 ms on one thread
  (`rust/docs/RELEASE_GATE.md:244`); 1104 Fjord blocks at the gate's number
  are 33.0 ms of that, an upper bound, since the vertical blocks outside the
  band are cleared without a sample.
- **The gap.** No measurement says how long generation takes inside a running
  terrain, on any machine: the probe, the terrain statistics and the runner
  statistics count blocks and tasks, never the time or the voxels generated.

## Hot spots

Prices are per 16³ block on one thread. "x86" is the reference desktop of the
gate at `75eb5f78` (`rust/docs/RELEASE_GATE.md:4-5`); "M5 Pro" is
`rust/docs/benchmarks/m5-pro-2026-12-20/cpu.csv`; "A55" and "A78" are the two
kinds of core of the Galaxy A16 (`rust/docs/benchmarks/android-1/README.md:36-50`,
kernels of `a3a0e292`). "Derived" means computed here from quoted numbers.

| # | Where | What | Cost | Source |
|---|---|---|---|---|
| 1 | `rust/voxel-core/src/generators/fjord.rs:343` (`height_4`), `:421` (`column_4`), `:514-536` (the per-voxel loop) | Everything in a Fjord block but the noise: by a read of the code, some 150 `f32x4` operations outside the kernels and twelve `sqrt` per four columns, computed for all four lanes whether or not a lane is in the basin, the gallery or the house pad (`:379-411`, `:448-456`); then 4096 scalar `Column::sdf` (`:82-87`) through a closure that rebuilds a `Vector3i` per voxel (`rust/voxel-core/src/storage/voxel_buffer.rs:2094-2106`) | x86: 29.87 − 9.42 = **20.45 µs, 68.5 %** of `fjord_16` (derived: `RELEASE_GATE.md:92` minus row 2). M5 Pro: 35.98 − 14.49 = **21.49 µs, 59.7 %** (derived: `cpu.csv:11-12`). A55: not measured | `RELEASE_GATE.md:92`; `cpu.csv:11-12` |
| 2 | `rust/voxel-core/src/generators/fjord.rs:322` (`sample_4`), called nine times per four columns (`:344-350`, `:425-427`) | Nine 2D OpenSimplex2 samples per column: 576 calls of `open_simplex_2d_4`, 2304 samples a block. Each call hashes three corners and reads the gradient table eight times scalar (`rust/voxel-core/src/generators/noise_lanes.rs:251-289`, `:321-338`) | x86: 2304 × 4.09 ns = **9.42 µs, 31.5 %** of `fjord_16` (derived: `RELEASE_GATE.md:124`). M5 Pro, measured: **14.49 µs, 40.3 %** (`fjord_noise_16`). A55: 2304 × 22.1 ns = **50.9 µs of noise alone**, so at most 328 blocks (1.34 M voxels) a 16.7 ms frame (derived: `android-1/README.md:39`) | `RELEASE_GATE.md:124`; `cpu.csv:12`; `android-1/README.md:38-39` |
| 3 | `rust/voxel-core/src/generators/graph/runtime.rs:3160-3172` (`Noise3D` node) | One 3D sample per voxel: 1024 calls of `open_simplex_3d_4` a block, each taking all three ways of the corner step and reading the table four times with a transpose (`noise_lanes.rs:644-719`, `:758-769`). The sampler is rebuilt from its settings at every row (`runtime.rs:3161` → `rust/voxel-core/src/generators/simple.rs:561-563`, `:542-558`; cheap: `analysis_16`, which builds two and takes a sample, is 0.10 µs on M5 Pro). The range analysis gives this noise kind no slope, so a node's range is the whole [−1, 1] whatever the box (`rust/voxel-core/src/generators/noise_range.rs:14-19`, `:58-59`, `:413-415`): a section is cleared without a sample only where the rest of the graph lies beyond the clip threshold by more than the node's whole amplitude (`rust/voxel-core/src/generators/graph/generator_graph.rs:475-482`), and every section nearer the surface is sampled in full, wherever the noise varies or not. The threshold grows with the LOD stride (`:421-423`) and the node's amplitude does not: a detail of two metres is still sampled a voxel at LOD 3, where a voxel is eight | x86: 4096 × 7.36 ns = **30.15 µs, 71.0 %** of `ground_16` 42.48 (derived: `RELEASE_GATE.md:126`, `:90`); with three octaves 87.0 µs of 112.8, 77.2 % (`:130-131`, `:91`). M5 Pro, measured: `ground_16` − `ground_16_no_noise3d` = **60.72 µs, 85.6 %** (`cpu.csv:18`, `:21`). A55: 4096 × 54.4 ns = **222.8 µs of noise alone**, at most 75 blocks (0.31 M voxels) a frame (derived: `android-1/README.md:41`) | `RELEASE_GATE.md:90-91`, `:126`, `:130-131`; `cpu.csv:15`, `:18`, `:21`; `android-1/README.md:41` |
| 4 | `rust/voxel-core/src/generators/simple.rs:390-398` (`Noise`), written voxel by voxel (`:405`) | One 3D sample per voxel, plus `set_voxel_f` per voxel | M5 Pro: **51.48 µs a block**, of which `noise3d_16` is 43.33 µs, 84.2 % (derived: `cpu.csv:13`, `:15`). x86: no number in the committed documents. A55: 4096 × 54.4 = 222.8 µs of noise alone (derived) | `cpu.csv:13`, `:15`; `android-1/README.md:41` |
| 5 | `rust/voxel-core/src/generators/fjord.rs:529-533` (`excavate`), `:144-170` (`Passage::sample`) | For every voxel of a block a passage's box touches: a box test, the distance to the passage axis with a `sqrt`, and where the roughness counts a **scalar** `get_noise_3d` of the crate (`:163`), never the lanes. Up to 256 passages (`:192`). Added by `5d19ba6d` (2026-12-24), after the gate's number; the demo installs them (`rust/demo/mine/mine.gd:77`, `rust/voxel-gdext/src/generators.rs:2652-2667`) | **Not measured on any machine.** Worst case if every voxel reached the noise: +4096 × 17.73 ns = **72.6 µs** on x86, +573 µs on an A55 (derived: `RELEASE_GATE.md:126`, `android-1/README.md:41`); `Passage::sample` returns early far from the wall (`:159-161`), so the real figure is lower and unknown | `git log 75eb5f78..HEAD -- rust/voxel-core/src/generators/fjord.rs`; `generator_bench.rs:65` builds the Fjord without passages |
| 6 | `rust/voxel-core/src/generators/graph/runtime.rs:2966-2991` (`emit!`), `:2899-2914` (`column`), `:2885-2893`, `:381-447` with `:2334-2341` | One pass over the 256-voxel row per node with a scalar closure (`:3001-3012`); a `HashMap` lookup per input port per row; `buffer.to_vec()` — an allocation and a 1 KiB copy — per output per row; `NodeKind::inputs()` returns a fresh `Vec`, and `execution_map` calls it for every node it walks (`:2363-2411`), which with `node_ranges` (`:2438-2439`) and `xs`, `zs`, `outputs`, `required` (`rust/voxel-core/src/generators/graph/generator_graph.rs:449-450`, `:561`, `:463-467`, `:574-576`) is dozens of small allocations a block (counted from the code, not measured) | x86: 42.48 − 30.15 = **12.33 µs, 29.0 %** of `ground_16` (derived: `RELEASE_GATE.md:90`, `:126`). M5 Pro, measured: **`ground_16_no_noise3d` 10.19 µs, 14.4 %** of `ground_16`; `analysis_16` 0.10 µs; `row_16` (two rows, one of them with the 3D noise) 8.98 µs | `cpu.csv:14`, `:17`, `:21` |
| 7 | `rust/voxel-core/src/meshers/mesh_block_task.rs:1046-1069` (`generate_missing_voxel_regions`) | Each data-block region the gather finds missing gets its own scratch buffer — `create`, `configure_buffer`, `generate_block`, then a `copy_channel_from_area` per channel — up to 26 regions for one mesh block (`:994-1028`) | x86: `generate_16` **13.22 µs, 31 %** of the bench block 42.68 (`RELEASE_GATE.md:148-150`, `:160-162`). M5 Pro, measured: `sphere_16` 32.72 − `sphere_16_halo` 24.29 = **8.43 µs, 25.8 %** of the block (`cpu.csv:8-9`). **A terrain pays none of it**: it asks for a mesh once the data blocks around are there (`RELEASE_GATE.md:210-215`) | as listed |
| 8 | `rust/voxel-core/src/generators/graph/generator_graph.rs:865-880` (`write_sdf_section_slice`); `rust/voxel-core/src/storage/voxel_buffer.rs:892-909`, `:913-923`, `:667-671` | The generic write path every generator goes through: `decompress_channel` allocates and **fills** the 8 KiB channel before a voxel is written (`voxel_buffer.rs:313-323`); each voxel goes through `set_voxel_f` → `voxel_index` → a `match` on the storage width; the graph writes Y-slices, so neighbours along x sit `size.y` voxels apart, 32 bytes at Bit16; `compress_uniform_channels` scans the block again | No bench isolates it. Floor from the cheapest generator there is: `generate_16` with a sphere of no noise is 13.22 µs for 2,763 voxels on x86, **3.8–4.8 ns a voxel** (`RELEASE_GATE.md:148`, `:215-217`), 8.34 µs on M5 Pro, 3.0 ns a voxel (`cpu.csv:7`) — the same order as the whole non-noise part of a Fjord block (row 1), whose split between the column arithmetic and this path is not measured | `RELEASE_GATE.md:148`, `:215-217`; `cpu.csv:7` |
| 9 | `rust/voxel-core/src/generators/base.rs:98-113` (`generate_single`, default); `fjord.rs:469-479` | A voxel query where no level is resident (`rust/voxel-core/src/storage/voxel_data.rs:5211-5213`, `:5237-5238`): the default builds a 1×1×1 buffer and runs a whole block's generation for one voxel — for a graph, its whole analysis; the Fjord overrides it with a scalar column, nine scalar calls of the crate | Not measured. Bound: nine × 8.63 ns = 78 ns a query on x86, nine × 107.8 = 970 ns on an A55 for the Fjord (derived: `RELEASE_GATE.md:123`, `android-1/README.md:38`) | as listed |

Minor, read and set aside: the `Mutex` the graph generator takes on every
block to fetch its compiled form (`generator_graph.rs:278-285`, `:289`), two
threads contending at the most; the warp of a `NoiseGradient` node, built per
row (`runtime.rs:3174`, `:3192`); the shared heightmap loop of `Waves`,
`Flat` and `HeightmapNoise`, one `set_voxel_f` a voxel
(`base.rs:256-262`, `simple.rs:177-186`); the per-block `Vec` of passages a
block's box touches (`fjord.rs:502-507`); the refresh of generated blocks,
which allocates a fresh buffer, generates and copies it over the old
(`voxel_terrain_core.rs:18281-18300`). None has a number.

### Who calls, how often

- **Per data block, once.** `LoadBlockForTerrainTask::run` makes a buffer,
  asks the stream, and on a miss calls `generate_block` at the block's LOD on
  a paging thread (`voxel_terrain_core.rs:18413`, `:18431-18441`). A stream
  that keeps generator output is off by default
  (`rust/voxel-core/src/streams/voxel_stream.rs:240-246`),
  so every session generates the world again.
- **Per frame at the arrival.** 1104 data blocks and 152 mesh blocks
  (`android-1/README.md:118`, at `medium`, whose terrain is `low`'s:
  `rust/demo/quality.gd:40-43`). On K, one pool thread calms in 100.2 ms, six
  frames of 60 a second (`RELEASE_GATE.md:244-253`): about 184 data blocks and
  25 mesh uploads a frame, on average. The count at `low` on K is not printed.
- **Cost follows blocks, not voxels.** Every level's blocks are generated at
  that level (`:18440`), 4096 voxels of work for `4096 × 8^lod` voxels of
  world, so the coarser levels cost what the finest one does per block.
- **Per mesh block, none in a terrain.** The gather copies the 26 neighbouring
  regions (`mesh_block_task.rs:994-1028`) and generates only what is missing
  (`:1037-1070`), which the bench's `sphere_16` makes 26 regions
  (`block_task_bench.rs:16-24`).
- **On an edit, none.** A streaming terrain refuses an edit whose blocks are
  not loaded instead of generating them (`voxel_data.rs:2096-2098`,
  `:2380-2381`); the coarser levels take their voxels from the finer ones,
  not from the generator.
- **On the main thread, one scalar query a frame**: `field.height_at` for the
  cave depth (`rust/demo/world.gd:631`), six scalar 2D samples of the crate
  (`fjord.rs:221-228`).

### What they do to memory

A sampled 16³ block at Bit16 is 8 KiB of SDF. Generation makes an allocation
and a fill of those 8 KiB with the default value, writes them once, and
`is_uniform` reads until the first voxel that differs
(`voxel_buffer.rs:877-888`), at most a few voxels in a sampled block; a block
the analysis or the band clears holds no data at all (`fjord.rs:487-492`,
  `generator_graph.rs:476-482`). The lane kernels read two tables of 1 KiB
(`noise_lanes.rs:106`, `:149`), and the graph's scratch is one 1 KiB row a
node (`runtime.rs:2926-2932`), reused from row to row. Nothing here streams
memory: on the reference desktop a Fjord block moves about 16 KiB in 30 µs.
The allocations are the graph's: one per output per row and the small ones of
its analysis (row 6), which a weak core pays in time, not in bytes.

## Measures

### What exists

Criterion, from `rust/` (`RELEASE_GATE.md:81-85`, `:115-119`):

- `graph/single/ground_16`, `ground_16_no_noise3d`, `ground_16_fbm`,
  `ground_16_fbm_no_noise3d` — one thread, one block
  (`rust/voxel-core/benches/graph_bench.rs:245-274`).
- `graph/threads/{1,2,4,8,16}` — the pool's scaling, 64 blocks a thread
  (`graph_bench.rs:279-310`).
- `graph/parts/row_16`, `analysis_16`, `noise3d_16`, `noise3d_16_lanes`
  (`graph_bench.rs:151-243`).
- `generators/simple_noise_16`, `generators/fjord_16`
  (`rust/voxel-core/benches/generator_bench.rs:55-91`);
  `generators/parts/fjord_noise_16`, the nine noises of a block by the
  crate's API (`generator_bench.rs:97-143`).
- `noise_lanes/{crate_api,lanes_4}/` over thirteen sets of positions
  (`rust/voxel-core/benches/noise_lanes_bench.rs:146-150`, `:225-229`,
  `:374-397`), read as the ratio of the pair.
- `block_task/parts/generate_16`, `gather_16`, `single/sphere_16`,
  `single/sphere_16_halo` (`rust/voxel-core/benches/block_task_bench.rs:14-30`).
- Bits: `cargo test --locked -p voxel-core --test noise_lanes_parity`, in
  debug and in release; `fastnoise_parity`; `end_to_end_pipeline`;
  `fjord_gives_the_same_bits_with_and_without_lanes` (`RELEASE_GATE.md:107-119`,
  `:137-138`).

The probe, from the root of the repository (`RELEASE_GATE.md:230-237`): one
`PROBE` line a phase with `calm_ms`, `worst_ms`, `over18`, `over25`,
`publish_usec_max`, `publish_usec_sum`, `render_ops`, `render_uploads`,
`resident_mesh_bytes` (`rust/demo/tools/stream_probe.gd:343`).

Documents with numbers:

- `rust/docs/RELEASE_GATE.md` § *Optimization: the graph, the noise and the
  block (1–4)*, criteria 1–3 of the table (`:41-43`), at `75eb5f78`.
- `rust/docs/benchmarks/m5-pro-2026-12-20/cpu.csv` and its `README.md`
  (`:68-96`), 75 cases of nine targets, lanes off in the final run.
- `rust/docs/benchmarks/android-1/README.md` (`:27-66`), the noise kernels on
  an A78 and on an A55 of a Galaxy A16 5G, and three workloads at two
  profiles.

### Not measured

- **Generation inside a running terrain.** `VoxelTerrainStats` counts blocks
  loaded, unloaded, meshes built and dropped, and bytes
  (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:359-368`), and
  `blocks_loaded` counts a generated block with a loaded one: both kinds go
  through one arm (`:7094-7097`) to one counter (`:7218-7222`). `RunnersStats`
  has counts and the names of the tasks running
  (`rust/voxel-core/src/tasks/threaded_task_runner.rs:513-527`). `Generating`
  counts the tasks generating at a moment, not their time
  (`rust/voxel-core/src/tasks/stats.rs:9-32`). No `PROBE` line carries a
  generation time, a count of generated blocks or of voxels
  (`stream_probe.gd:343`, `:353`).
- **`fjord_16` as it is at HEAD.** The gate's 29.87 µs is of `75eb5f78`; the
  passages came with `5d19ba6d`, and the bench builds a Fjord without them
  (`generator_bench.rs:65`).
- **Any generator on a weak core.** The Android record has the kernels alone
  (`android-1/README.md:193-202`). `simple_noise_16`, `ground_16_no_noise3d`
  and `ground_16_fbm_no_noise3d` have no x86 number in the documents; the
  Fjord's split between its column arithmetic and its write loop has no
  number anywhere.
- **The parts a block pays besides its samples**: the build of an execution
  map, the rebuild of a sampler per row, the per-row `to_vec`, the uniform
  scan, the allocations a block makes, `generate_single`, the `NoiseGradient`,
  `Spot`, `FastNoise2` and `Expression` nodes, `HeightmapNoise`, `Waves`.
- **Voxels a frame.** Every bench is a time a block; the voxels a frame of
  this note are derived, at 4096 a block and 16.7 ms a frame.
- **The count of data blocks of an arrival at `low` on K.**

## Open leads

The documents' own words on what is left:

- **A real weak machine and a weak video card**: K is an emulation, "only the
  owner measures the gate on the hardware itself" (`rust/docs/RELEASE_GATE.md:650-652`).
- **NEON of the lane kernel on one device**: a Galaxy A16 5G; no other ARM64
  device, no Apple Silicon, no test of HEAD's tree (`RELEASE_GATE.md:653-660`).
- **The block a terrain gives a task**, `single/sphere_16_halo`: "not yet
  measured on a quiet host" (`RELEASE_GATE.md:691-696`); the M5 Pro record
  has it at 24.29 µs beside 32.72 for `sphere_16` (`cpu.csv:8-9`).
- **The alignment of the functions of the release build**
  (`-C llvm-args=-align-all-functions=6`): a lead for the extension, the
  whole series of benches never run (`RELEASE_GATE.md:679-690`, `:734-737`).
- **The generation of the padding** of a mesh block: "an item for a later
  plan, if wanted" (`RELEASE_GATE.md:703-715`).
- **The `low` profile keeps four levels**: three would end the terrain where
  the fog is open, "and go only with a fog by profile" (`RELEASE_GATE.md:716-718`).
- **The startup and the frame at `low` on the phone**: "The breakdown of the
  fifteen seconds of the startup and of the frame at `low` is work to do";
  the stream probe did not run on the device; `stream`, `voxelize`, `debris`,
  `save` and `endurance` were not run (`rust/docs/benchmarks/android-1/README.md:193-202`).
- **Which core the pool gets**: "A scheduler that gives the threads of a pool
  the little cores has them run at these rates" (`android-1/README.md:52-58`).
- **The lanes on Apple Silicon**: off in release since `d7a1a057`
  (`rust/voxel-core/src/generators/noise.rs:30-38`); "Measurements on one M5
  Pro do not establish the best choice for every Apple Silicon generation"
  (`rust/docs/benchmarks/m5-pro-2026-12-20/README.md:68-79`).
- **The passages of the Fjord**: "Compare update cost on A16 when a strike
  crosses a block boundary" (`ROADMAP.md:342-344`).
- **Graph generation**: "Editor polish and caching repeated direct graph
  calls remain possible improvements" (`ROADMAP.md:432-433`).
- **Terrain GPU generation**: deferred, "require a separate scope decision"
  (`ROADMAP.md:464-466`; `AGENTS.md`, *Known deferred*).
- **The range of 3D OpenSimplex2**: no slope bounds it over a seam, so the
  analysis gives it the whole range whatever the box
  (`rust/voxel-core/src/generators/noise_range.rs:14-19`, `:413-415`); a graph
  that reads it clears only the sections the rest of the graph puts beyond
  the threshold by more than the node's amplitude.
- **Where the profiles meet**: "starting numbers, to be set by measurements
  on machines" (`rust/demo/quality.gd:12`).

## Seeds

One line an idea, at most three a hot spot.

**Row 1 — the Fjord's column arithmetic and per-voxel loop**

- Compute the sixteen columns of a row once into a tile, then fill each
  column as one contiguous run of sixteen voxels, which is the buffer's own
  ZXY layout, instead of a closure a voxel.
- Branch by block where the scalar path branches by column: skip the basin,
  the gallery and the house pad when no column of the block lies in them.
- Give the Fjord the skip a graph has: a conservative bound on a block's
  columns from its corners and a measured slope, so a block of deep rock or
  of open air inside the band is cleared without a sample.

**Row 2 — the Fjord's nine noises**

- Keep a column's nine noises (or its `Column`) from one Y-layer of blocks to
  the next: at `low` the vertical distance is 128 × 0.4, rounded to 48 voxels
  (`rust/demo/quality.gd:40-41`, `:47`, `:19-21`;
  `rust/voxel-gdext/src/terrain.rs:4823`), so the data box is three to six
  layers of 16 at LOD 0 that each compute the same 256 columns, and every
  layer lies inside the sampled band (`fjord.rs:22-24`, `:487-492`).
- Evaluate the 2D kernel a lattice cell at a time over a 4×4 tile of columns,
  where neighbours share their corners and gradients.
- At the coarser levels drop the noises that move the height least; this
  changes the bits of those levels, so it is the owner's to decide.

**Row 3 — the 3D noise node of a graph**

- Leave a detail node out, or take it smaller, at the levels where its
  amplitude in metres is under half a voxel: the clip threshold grows with
  the stride and the amplitude does not (`generator_graph.rs:421-423`); this
  changes the bits of the coarser levels, so it is the owner's to decide.
- Bound 3D OpenSimplex2 over a box by a measured slope with room for the
  seam, so that a section the noise leaves within the threshold is cleared.
- Fuse the `Multiply` and the `Add` after the node into its lane loop, and
  build the sampler once, with the compiled graph.

**Row 4 — the simple 3D `Noise`**

- Write four voxels of a column with one store, as the sampler gives them.
- Let the slab's two uniform fills (`simple.rs:372-378`, `:414-420`) be one
  `fill_area` each.

**Row 5 — the passages**

- Measure `fjord_16` with the demo's passages first; the bench has none.
- Take a passage a column at a time — its floor and ceiling along the axis —
  and only its wall noise a voxel.
- Sample that noise four voxels along Y through `get_noise_3d_4`, which is
  the direction the buffer keeps contiguous.

**Row 6 — the graph interpreter**

- Fuse the arithmetic nodes between two noises into one pass over the row, on
  four lanes, as the Fjord is written.
- Resolve a port to its slot when the graph is compiled: no `HashMap` a row,
  no `Vec` in `inputs()`, no `to_vec()` for an output.
- Give each noise node a budget in voxels and show it in the execution map,
  so a graph's cost is read before a block is generated.

**Row 7 — the gap-fill of the mesh task**

- Generate the missing regions as one padded block in one call, which asks
  for a generator API over an arbitrary box.
- Pool the scratch buffer of the regions, as the mesh arrays are pooled.

**Row 8 — the write path**

- Let a generator that fills every voxel skip the fill of `decompress_channel`.
- Learn uniformity while writing, from the first value written, instead of a
  second scan.
- For the graph, evaluate sixteen rows and write column by column, or
  evaluate in the buffer's order.

**Row 9 — `generate_single`**

- An API that samples a small box in one call, for rays, paths and brushes.
- For the Fjord, a column cache under consecutive queries of one caller.

**The kernel, on a weak core**

- Choose between the scalar crate and the lanes once, by a measurement the
  process makes at its start; the macOS default shows the choice is a matter
  of the microarchitecture.
- Pin the threads of the pool to the big cores where the device has two
  kinds.

## Checks

Commands run in this session, and what each gave:

- `git rev-parse --abbrev-ref HEAD`, `git rev-parse HEAD` → `poc_new_math_formula`,
  `97a074e5de71b8cde50401aa01c1115fd862be37`.
- `git log --oneline 75eb5f78..HEAD -- rust/voxel-core/src/generators rust/vendor/fastnoise-lite rust/voxel-core/benches/generator_bench.rs rust/voxel-core/benches/graph_bench.rs rust/voxel-core/benches/noise_lanes_bench.rs rust/voxel-core/src/math`
  → `5d19ba6d`, `d7a1a057`; two commits of 144 since the gate's.
- `git show --stat 5d19ba6d -- rust/voxel-core/src/generators` → `fjord.rs`
  +179 −6; `git show 75eb5f78:rust/voxel-core/src/generators/fjord.rs | wc -l`
  → 697, against 870 at HEAD, and no `Passage` at `75eb5f78`.
- `grep -rn 'generate_block(\|generate_single(' rust/voxel-core/src` and
  `grep -n 'generat' …/terrain/voxel_terrain_core.rs` → the callers listed
  under *Who calls*; `LoadBlockForTerrainTask::run` at `:18437` is the one
  the first grep does not find, since it calls `gen.generate_block`.
- `grep -n 'fn \|struct ' …/tasks/threaded_task_runner.rs`,
  `…/tasks/stats.rs`, `…/terrain/voxel_terrain_core.rs` (the statistics) and
  `grep -n 'PROBE ' rust/demo/tools/stream_probe.gd` → no field of a
  generation time, block or voxel count.
- `ls rust/target/criterion` → `report`, `transvoxel_regular`: no stored
  result of a generator bench.
- A `python3 -I` script over the quoted numbers, with each input labelled by
  its line, for every figure marked derived: the shares of rows 1–4, 6 and 7;
  the voxels a frame — 559 blocks (2.29 M voxels) for the Fjord and 393 (1.61 M)
  for the ground graph on x86, 328 (1.34 M) and 75 (0.31 M) from the kernel
  alone on an A55; 1104 × 29.87 µs = 33.0 ms, 32.9 % of 100.2 ms.

Not run: `cargo bench`, `cargo test`, Godot, `scripts/verify.sh`, the stream
probe, anything on a device.
