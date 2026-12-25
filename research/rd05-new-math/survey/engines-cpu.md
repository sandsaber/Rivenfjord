# Web study: the craft of fast voxel kernels on a CPU

Written 2026-12-25 for R&D 5 (`poc_new_math_formula`). Read-only: nothing was
built, run or measured — no `cargo`, no Godot, no script of the repository,
and no state-changing git command. Pages were pulled and read as text; three
PDFs (Lengyel's dissertation, the psrdnoise paper, an attempt at Wilhelms and
Van Gelder) were downloaded to a scratch directory outside the repository and
converted with `pdftotext -layout`. Search-engine AI summaries were not used
as evidence where a primary page could be opened instead; where only a search
result's snippet carried a quote and the primary page was unreachable, the
note says so.

Every number below is one of:

- **quoted** — from a source I opened, with its link;
- **read** — from this repository, with `path`;
- **derived** — arithmetic on quoted or read numbers, shown inline;
- **snippet** — a quote I could verify only through a search result's copy of
  the source's own text, the primary page itself being unreachable; each such
  row says so;
- **unverified** — a practitioner claim no source measures.

This note is the CPU-kernel lens of the R&D 5 survey. It does not repeat the
twenty-one techniques of [prior-art](prior-art.md) (T1–T21) — where the two
overlap (greedy meshing T11, span space T12, the FastNoise2 table T14), it
links and adds only what that note does not hold. The sibling web studies
[engines-compression](engines-compression.md) and
[engines-games](engines-games.md) cover field compression and the commercial
engines; this note stays with the kernels: meshing passes, noise evaluation,
memory layout, SIMD, ARM and Rust specifics.

The measured costs it maps onto, from the opening record
([README](../README.md), Baseline and Round 1):

- one 16³ data block filled by the generator: **30 µs** (the SIMD prototype
  does it in **16.8**); `generators/fjord_16` **30.05 µs** saved series;
- the transvoxel regular kernel: **26 µs** a mesh block
  (`transvoxel/regular/sphere_16` 25.946); the block task with halo
  **29.1 µs**; the gather alone **15.7 µs**;
- the six transition passes: **13.94 µs** on a block with no surface,
  **21 µs** crossing all faces, **8.7 µs** typical;
- on K (one CPU, `--max-fps 60`): the arrival loads **1 104 data blocks** and
  builds **432 meshes** over 6 frames; the worker's single thread is inside
  tasks **43–60 %** of the calm; loads are **~75 %** of the worker's task
  time; the main thread's worst update publishes **7.9–9.4 ms**; a brush
  stroke shows in **2 frames**.

## Summary

- The strongest published numbers are for **skipping work before a kernel
  runs**, not for faster inner loops: branch-on-need octrees gave Wilhelms
  and Van Gelder 1.6–11× in 1992 (K2); a per-column min/max heightmap took
  Vercidium's 32³ chunk mesh from 0.89 to 0.48 ms (K5); binary greedy
  meshing meshes a 64³ chunk in 50–200 µs by never visiting a face one at a
  time (K1). This agrees with what the repository's own hypotheses
  (silicon-sign-words-skip, meshing-blocky-exposed-words) bet on.
- For the **noise graph**, the best-documented source is Factorio's
  noise-compiler rewrite: compile-time simplification made one planet's
  surface creation 15× faster and cut chunk generation from 18.35 to
  2.83 ms, while removing dead procedures gave 25 % on another (K8). Its
  levers — constant folding, expression dedup, one multi-output program with
  dead-result reuse — are all compile-step work, which the port's graph
  compiler could do before a block is ever sampled.
- **FastNoise2's design claim** is fusion: a whole node graph computed inside
  SIMD registers, no intermediate buffers between nodes (K9). The port's
  graph runtime is a slice-at-a-time AST walker with a per-node buffer and a
  per-voxel writer; the writer, not the arithmetic, is what the repository's
  screening measured as dearest — the published design points the same way.
- The **SDF-mesher kernel** has thin published evidence: Lengyel's
  dissertation gives the design (vertex reuse, small case tables, 16³
  blocks) and no CPU timings (K4); the `transvoxel` crate publishes none; a
  modern Rust Surface Nets crate gives one number, 20 M triangles/s on one
  2.5 GHz core (K4, notes). Nobody seems to have published a transvoxel
  kernel benchmark at all.
- On the **weak ARM core** (Cortex-A55, the A16's little cluster): in-order,
  2-wide, two 64-bit vector pipes, 4-cycle FMA latency, ~8 instructions in
  flight after a cache miss, no hit-under-miss (K11). Four-lane NEON can
  still win there — the repository measured 2.42–4.96× on the A55 itself —
  but only for unit-stride kernels with short dependency chains; indexed
  addressing costs an extra cycle and nothing hides latency.
- The **Rust-specific material** is directly actionable: per-write bounds
  checks on interleaved indexing defeat auto-vectorization even when the
  slice is re-sliced first, and typed fixed-size rows fix it, reaching
  hand-written intrinsics speed (K12); LLVM will happily emit gather/scatter
  that runs 1.75× (Intel) to 4× (AMD) slower; `f32::min`/`max` follow
  IEEE minNum and do not map onto x86 `MINPS`/`MAXPS` without care (K12,
  notes) — exactly the trap the repository's screening already flagged for
  `cmp_lt().blend()`.
- **Claims to distrust**, found while collecting: the "one to two orders of
  magnitude" of Flying Edges is a threaded figure against VTK's oldest
  sequential filter on tens-of-megabyte volumes (K3); the HN critic's
  "22 % of the function is allocation" is unverified (K1); community
  "ms per chunk" ranges for transvoxel are anecdote (Gaps); psrdnoise's
  table is GPU-only (K10).

## Techniques

| # | Technique | Source | What it buys (the source's numbers) | Conditions and cost | Mapping onto Rivenfjord |
|---|---|---|---|---|---|
| K1 | Binary greedy meshing: occupancy bit planes, cull and merge 64 faces per bit op | [cgerikj/binary-greedy-meshing](https://github.com/cgerikj/binary-greedy-meshing); Rust port [Inspirateur/binary-greedy-meshing](https://github.com/Inspirateur/binary-greedy-meshing); talk: Davis Morley, Handmade Seattle 2022 | 64³ chunk "50us to 200us", average "74us single-threaded and 108us in a thread pool" (Ryzen 3800X); Rust port: `fast_mesh` ~100 µs against ~700 µs for the mask-less path, "~30x faster than block-mesh-rs" at ~3 ms (Ryzen 5 5500, 62³) | Binary occupancy only (opaque), one mask plane per face direction per block type — cost grows with block types (HN critique, unverified); fixed 64³ chunk; T-junctions hidden by rendering quads ~1 px larger; 8 bytes per quad | The blocky mesher (`meshers/blocky/lodge_library` 59.8 µs, 10.25 ns/voxel): Y-column words + neighbour erosion is the same move one width down — already hypothesised (meshing-blocky-exposed-words, rework). Cuts the 432 meshes and the stroke on K. Not drop-in for the SDF kernel (sign planes, not occupancy) |
| K2 | Branch-on-need octree: min/max at branch nodes, skip subtrees wholly above or below the isovalue | Wilhelms & Van Gelder, [TOG 11(3) 1992](https://dl.acm.org/doi/10.1145/130881.130882) | "We observed speedups in the range of 1.6 to 11" (snippet: verified only through the ACM record text, PDF unreachable); plus a cost model whose predictor is the count of empty branches | CPU, 1992 SGI-class; min/max tree over the volume; branch-on-need keeps the tree small for non-power-of-two sizes; tree build and maintenance on edit | The scan inside the 26 µs regular kernel: the same skip one level down is per-row or per-4³-brick all-solid/all-air masks built from the sign words the repository already proposes. Cuts `transvoxel/regular/*` and `block_task/*` on typical surface blocks; expect a small loss on full-crossing blocks (the tree costs when everything is active) |
| K3 | Pass-structured isosurfacing: independent passes over edges, no neighbour search, per-thread bounds first | Schroeder, Maynard, Geveci, [Flying Edges, LDAV 2015](https://ieeexplore.ieee.org/document/7348069); [Kitware blog](https://www.kitware.com/really-fast-isocontouring); [Parallel SurfaceNets, arXiv 2401.14906](https://arxiv.org/abs/2401.14906) | "one to two orders of magnitude faster than the basic marching cubes algorithm" — **threaded**; "much faster than Marching Cubes even when run sequentially (with one thread)" (no sequential figure published); SurfaceNets 2024: "one to two orders of magnitude faster than the current sequential algorithms" on small-core CPUs | Multithreaded VTK on 512³–2048³ volumes; the sequential speedup itself is asserted, not tabled, on the pages I could open | Design only for the block task: pass 1 computes sign words and active bounds, pass 2 emits without re-reading samples — the shape silicon-sign-words-skip proposes. The measurable claim is the meshing survey's, not these papers' |
| K4 | Transvoxel implementation craft: vertex reuse across neighbouring cells, small case tables, 16³ blocks | Lengyel, [Voxel-Based Terrain for Real-Time Virtual Simulations](https://www.terathon.com/lengyel/Lengyel-VoxelTerrain.pdf), §3.3–§4 | No timings (checked: the dissertation prints none). Design claims: vertices shared "as often as possible" for "hardware post-transform caches" and mesh size; a transition cell split into two cells of nine sample values because the direct 2.5D analog needs "nearly 1.2 million cases … dozens of megabytes … the high number of data cache misses … severely affecting performance" | CPU; the reuse structure is the deck cache the port already mirrors (`meshers/transvoxel/structures.rs:151-156`); the dissertation also fixes the 16³ block-with-halo unit the port uses | Validates the existing kernel's shape; the live lever is not the design but its constant costs — the reuse caches' reset and refill (silicon-transition-typed-stamped-cache, rework). Vertex sharing bounds vertex output, which is upstream of the main thread's 7.9–9.4 ms publication |
| K5 | Per-column min/max heightmaps + increment-only Y loop + bit-packed vertex writes | [Vercidium, Further Voxel World Optimisations](https://vercidium.com/blog/further-voxel-world-optimisations) | Chunk (32³) mesh generation 0.89 → 0.48 ms, "54% faster"; hoisting products cut multiplications "from 65536 down to 1056" worst case; heightmaps "updated each time a block is added or removed" | C#-like code, hardware not stated (unverified); blocky content, one mesh per 32³ chunk; skip is "mostly-empty air" — the skip is only as good as the emptiness | Two uses: the blocky mesher's buried-voxel skip (as K1), and the generator's constant-fill for blocks outside the Fjord's band — the same per-column-min/max shape field-separable-column-memo proposes, published here as an industrial practice |
| K6 | Remesh only what an edit touched: neighbour-only updates, sub-chunk meshes | 0fps part 2 comments ([Lazlo Bonin](https://0fps.net/2012/07/07/meshing-minecraft-part-2/)); [vkguide, Ascendant](https://www.vkguide.dev/docs/ascendant/ascendant_geometry) | Bonin: full-chunk remesh "30–45 ms" even optimized, against remeshing "only the 6 neighbors (~36 reads vs. 32,768 voxels per chunk)" (unverified); Minecraft moved to 16³ sub-sections to bound remesh cost (practice, no number) | Blocky engines; the numbers are a forum comment; the sub-chunk claim is common practice with no published figure | Rivenfjord already meshes per 16³ block, so the lever is smaller: for the stroke (2 frames) the costs are the halo gather and the edition grouping, not chunk granularity. The idea argues against ever widening mesh blocks on edit paths, and for keeping `edition/grouping.rs` group-small |
| K7 | Greedy vs monotone meshing, measured; the author's fast-meshing advice | Lysenko, [Meshing in a Minecraft Game Part 2](https://0fps.net/2012/07/07/meshing-minecraft-part-2/) | node.js, 65³ volume, ω=0→10: naive 81.80 → 297.15 ms; greedy 92.40 → 198.30 ms; monotone 79.00 → 297.60 ms; at high complexity "A victory for greedy meshing!"; author in comments: preallocate a typed buffer, RLE copies per axis | JS, 2012, single thread; the author cautions the benchmark himself; quad-vs-triangle output difference alone is "nearly a 30%" of the count | Context for T11: greedy's win grows with noise frequency — relevant if the Fjord's roughness rises. The preallocate advice is the seed of Idea 3 below. The monotone alternative buys nothing for SDF content |
| K8 | Compile-time simplification of a noise graph: fold constants, dedup expressions, one multi-output program with dead-result reuse | [Factorio FFF-390, Noise expressions 2.0](https://factorio.com/blog/post/fff-390) | Vulcanus chunk 18.35 → 2.83 ms; Nauvis "25% faster chunk generation on average (4.8 ms → 3.58 ms)"; noise operations "6,016 → 2,233"; moving simplification into the compile step made Vulcanus surface creation "15x faster"; expression dedup "280,000 → 5,300" objects, "125 MB of RAM"; "Nauvis noise programs are compiled 85% faster" | Shipped in Factorio 2.0 (2024), C++ runtime, ~4 months, "around 90% of the noise expression engine was rewritten"; gains are per-map and "varied depending on map" — the fold pays only where the authored graph repeats itself | The port's compiled graph (`generators/graph/`) compiles once already; the levers port directly: fold constant subtrees, dedup nodes by hash, fuse outputs into one pass with dead-result reuse. Cuts `graph/single/*` (9.5 µs non-noise, 112.9 µs fbm) wherever the demo graph has foldable structure — count first (Idea 2) |
| K9 | Fused SIMD node graph: the whole expression evaluated inside SIMD registers, no per-node buffers | [FastNoise2](https://github.com/Auburn/FastNoise2) README (the performance table is prior-art T14; this row is the design) | "the entire computation is fused and executed in SIMD, maximizing throughput and minimizing both memory allocation and bandwidth"; "intermediate values stay in SIMD registers rather than being written to memory"; FastSIMD compiles one source per ISA: Scalar, SSE2, SSE4.1, AVX2, AVX512, NEON, WASM SIMD | C++17 with generated kernels; scalar fallback exists; MSVC miscompiles the SIMD paths (clang-cl recommended); no published NEON table — the repository's own A16 lanes numbers (android-1 README) are the only ARM figures on file | The graph runtime is the alternative: an AST walker storing each node's Y-slice back to a buffer (`generators/graph/runtime.rs:1-7`) plus a per-voxel writer the screening measured at 46 instructions and two indirect jumps a voxel. Fusion is the published answer to exactly this shape (Idea 5) |
| K10 | Analytic gradients at small cost; drop unused features at compile time | Gustavson, [psrdnoise, JCGT 11(1) 2022](https://jcgt.org/published/0011/01/02/paper.pdf), §9 | Feature split of the 3D function: 58% noise value, 14% tiling, 19% gradient rotation, **9% the gradient itself**; second derivatives +18–20%; "the gradient is computed at a remarkably low cost compared to several repeated evaluations of the entire function"; unused features are dead-code-eliminated | **GPU-only timings** (RTX 3080 21,100 M values/s 3D = 0.0474 ns/value; Intel HD 520 334 M/s = 2.84 ns/value). No CPU number in the paper | Supports computing per-corner gradients analytically inside the kernel rather than re-deriving them from extra samples (meshing-regular-rawsign-gradmemo step B) — but the 9% figure is a GPU's; the CPU share is unknown and could be worse |
| K11 | What a weak ARM core actually does to a SIMD kernel | [Chips and Cheese, Arm's Cortex-A55](https://chipsandcheese.com/p/arms-cortex-a55); Arm Cortex-A55 Software Optimization Guide (tables not extracted) | In-order, 2-wide; **two FP/vector pipes, each 64 bits wide** (a 128-bit NEON op runs as two halves); FMA latency 4 cycles; L1D load-to-use 2 cycles, **3 with indexed addressing**; L2 9 cycles; "roughly eight instructions can be in flight after a cache miss"; no hit-under-miss; L1D prefetcher 5–7 outstanding | Genio 1200 (2 GHz) measurements; the A55 is the little core of the Galaxy A16 (A78+A55), the one real weak device on record | Sets the shape of a winning lane kernel on the A55: unit-stride loads, fused FMA chains, no gathers, short dependency loops — matches the repository's own A55 lanes result (2.42–4.96×, android-1 README) and its Apple Silicon lanes-off counterexample. Predicts the gather and any strided transition pass lose more on A55 than the desktop suggests |
| K12 | Rust auto-vectorization: bounds proofs, function size, NaN min/max | [Wilcox](https://www.nickwilcox.com/blog/autovec); [Shnatsel 2026](https://shnatsel.github.io/state-of-simd-rust-2026); [RFC 3514-float-semantics](https://rust-lang.github.io/rfcs/3514-float-semantics.html); [MINPS/MAXPS](https://www.felixcloutier.com/x86/maxps) | Wilcox: interleaved writes were not vectorized because of per-write bounds checks — re-slicing `dst[0..n*2]` did **not** fix it, typed fixed-size structs did; auto-vectorized 25.535 µs == hand intrinsics 25.781 µs vs 77.67 µs initial (x86_64, 100k samples). Shnatsel: "The larger and more complex your function is, the greater is the chance that the compiler will not be able to vectorize it"; iterate `as_chunks`; multiversion call overhead "under a dozen instructions"; LLVM autovectorized scatter/gather runs 1.75× (Intel) / 4× (AMD) slower; Rust 1.98 stabilized `algebraic_*` ops ("a less dangerous -ffast-math") | Wilcox measured a 2020 rustc on one loop; the scatter/gather trap is LLVM behaviour under `-C target-cpu`; NaN: `f32::min`/`max` are IEEE minNum/maxNum (NaN in either operand ignored), `MINPS`/`MAXPS` return the **second** operand on NaN, `f32::minimum`/`maximum` (IEEE 754-2019) propagate NaN — a vectorizing compiler must bridge the difference or change behaviour (RFC 3514). The repository's own reading: `wide::f32x4::min`/`max` match the scalar at three SSE ops (read: the screening in [README](../README.md), field-column-run-fill) | Three hooks: (a) the per-voxel writer through generic bounds (`set_voxel_f`) is the Wilcox failure pattern — typed slices are the fix (field-column-run-fill, field-lane-graph-rows step A); (b) the graph runtime's big per-node functions will not autovectorize whatever the inner loop does; (c) any lane min/max (the Fjord's, the graph's Min/Max nodes) must pick its NaN story deliberately, per depth and platform |
| K13 | Cost of Morton encoding itself | [libmorton](https://www.forceflow.be/2013/10/07/morton-encodingdecoding-through-bit-interleaving-implementations); [ryg](https://fgiesen.wordpress.com/2009/12/13/decoding-morton-codes/) | LUT-based encode/decode ~3–4 cycles per operation depending on CPU; BMI2 `PDEP`/`PEXT` "roughly 3x faster" than the fastest LUT method — x86 only, NEON has no equivalent | C++ benchmarks on desktop CPUs; the library's own tool reproduces them | Weak case here: the hot paths are Y-linear already (`meshers/transvoxel/regular.rs:209-212`), so Morton would serve only the connectivity/support scans and raycasts, and costs 3–4 cycles an access on a core that has no PDEP. Recorded to close the question, not to open one |

### Notes per technique

**K1, binary greedy meshing.** The 64³ occupancy mask is one `u64` per
(x,z) row; face culling and greedy merging are then shifts, ANDs and
subtractions on whole rows, so the per-face work drops by a factor of 64 per
op. The Rust port adds two things the C original lacks: transparency (two
mask sets) and a LOD variant (~800 µs incl. meshing). Its ~30× against
`block-mesh-rs` at ~3 ms is the port's own machine comparison — treat the
ratio as one machine's, the absolute µs as its own. The HN critique of the
original (allocation share "22%", per-type mask planes scaling with block
types) is a critic's reading, unverified — but its second point matches the
port's own finding that the blocky mesher's cost is the per-voxel neighbour
reads, and its first point is testable cheaply (Idea 3). The technique's
deeper lesson for the SDF side is the one the repository already drew:
build the bit plane once, per block, and let every later consumer (culling,
merging, raycast, collider) read the bits.

**K2, branch-on-need.** The octree stores min/max per branch; a subtree
whose minimum exceeds the isovalue or whose maximum is below it is skipped
without touching its cells, and "branch on need" keeps the tree shallow for
arbitrary sizes. The 1.6–11× range is from the paper's abstract-era text as
surfaced by the ACM record (snippet — the PDF I tried, at Duke and
CiteSeerX, was unreachable or wrong). What it adds over T12 (span space,
interval trees): the skip structure can be as coarse as one wants and is
cheap to keep per block, because the min/max can be built from the same sign
words the gather already produces — no extra pass over the samples. The
paper's own warning, echoed by T12's source, stands: the win vanishes as
content fills the volume, so on `sphere_16` (all-crossing) the structure is
pure overhead; on a typical Fjord block (the transition pass's 8.7 µs
"typical" suggests small active sets) it should pay.

**K3, Flying Edges.** Read as a design source, not a number source: its
four passes (classify cells by case → compute edge cases → interpolate
points → build triangles) are each independent and allocation-free given a
first pass that computes per-thread output sizes. That last property — know
the output size before you write — is what lets the kernel avoid reallocation
and gives the caller exact buffer sizes, which is also the port's
publication-path shape. The headline "orders of magnitude" is against VTK's
original sequential `vtkMarchingCubes` with threads thrown at it; the
sequential-only advantage the blog asserts ("much faster even when run
sequentially") comes with no table on the pages I could open. The 2024
SurfaceNets paper repeats the same claim form for label fields.

**K4, Lengyel.** Three design facts worth keeping: (a) vertex reuse between
neighbouring cells is bounded by allowing new-vertex creation only at
specific corners — the port's deck caches implement the same reuse;
(b) the transition scheme deliberately keeps the case table at 2D size by
splitting each transition cell into a half-res part and a full-res part,
expressly to avoid a 1.2M-case table whose cache misses would dominate —
the port's six transition passes are the same decision; (c) the whole
terrain is 16³ blocks with one-voxel halo, editing "small regions of terrain
without having to reconstruct the entire terrain surface" — the block task's
unit is Lengyel's. The dissertation contains no milliseconds anywhere; its
value is that the port's hot constants (cache resets, gathers) are the
things its design leaves unpriced.

**K5, Vercidium.** The heightmap is two bytes per column, updated on every
add/remove, and the mesher's outer loops consult it to bound the inner Y
loop — "all 32768 blocks in the data array are checked, when most may be
empty" was the stated before. This is the blocky twin of the generator's
band/constant-fill idea (field-separable-column-memo): a per-column bound
computed once and consulted per block. The 54% figure is one project, one
unidentified machine, blocky content with lots of air — treat it as a
demonstration that the skip class pays at chunk scale, not as a prediction
for the Fjord's band density (327 of 1056 blocks clear, by the screening's
model in the README).

**K6/K7, incremental remeshing and the 0fps part 2 benchmark.** Bonin's
comment is the only number I found for "whole chunk vs neighbours" remesh
cost (30–45 ms, unverified), and its ratio (36 reads vs 32,768) is the
whole argument for sub-block granularity. Rivenfjord's mesh blocks are
already 16³, so the argument's conclusion is already built in; what remains
controllable is not widening it (an edit's re-mesh set is (1 + halo) blocks
per level today) and keeping the stroke's edit grouping small
(`edition/grouping.rs`). The part 2 benchmark itself is the only
like-for-like greedy-vs-monotone table I found; its caveat (JS, 2012,
untuned) is the author's own.

**K8/K9, the graph: compile and fusion.** These two belong together.
Factorio's numbers separate the levers: folding and dedup (compile step,
15× on one surface) and dead-procedure removal (25% runtime). FastNoise2's
claim is the runtime form of the same idea — one fused kernel per graph,
values staying in registers. The port sits between: it compiles to a
program, then walks it per Y-slice with a buffer per node and a writer per
voxel. The screening's own measurement (the writer at 53–68% of the
non-noise block, the arithmetic rows already vectorized by LLVM) says the
port's first gap is the writer and the slice round-trips, not the arithmetic
— which is why Idea 2 (count what folds) is free and Idea 5 (fuse two
nodes) is the smallest runtime test of K9's claim on port soil.

**K10, psrdnoise.** The paper's §9 is the only place I found that prices a
gradient inside a noise kernel against the kernel itself (9% in 3D, GPU).
For meshing-regular-rawsign-gradmemo step B — one gradient per corner
instead of re-decodes — the published shape of the trade is favourable but
the hardware is not the port's. Its secondary lesson is free regardless:
every feature the caller does not use should die at compile time, which is
exactly what the port can do with const parameters on depth (Bit16/Bit32)
and margins.

**K11, the A55.** The chipsandcheese piece is the only measured
microarchitecture source I found for the little core in the one real weak
device on record (the A16). The four facts that matter to the port:
64-bit vector pipes mean a `f32x4` op costs the same as two scalar FMA
pairs' worth of work in one instruction — the lane win is throughput, not
magic; 4-cycle FMA latency on an in-order core means a serial chain of lane
ops runs at latency, so the kernel must interleave independent columns
(the repository's `column_4` grouping does exactly this); indexed addressing
costs +1 cycle, so strided halo reads are doubly punished; ~8 instructions
in flight after a miss means no out-of-order cushion — the gather's cache
behaviour matters more on A55 than on the dev machine. The Arm Software
Optimization Guide exists and holds the per-instruction tables; I did not
extract them, and the note says so.

**K12, Rust.** Wilcox's failed-then-fixed sequence is the exact recipe for
the port's writer problem: re-slicing is not enough when the index is
computed (`i * 2 + 1`), typed fixed-size rows are. Shnatsel's 2026 survey
adds the three traps a port meets the moment it goes wider: function size
(the graph runtime), scatter/gather emission under `target-cpu` (the gather,
if ever lanes-ified), and multiversioning overhead on small functions (the
lanes kernels are small — dispatch per call would eat the win; dispatch per
block is the right grain, which is what `noise_lanes.rs` does). The NaN
min/max fork is documented at the RFC level; the repository's screening
already found `wide::f32x4::min`/`max` both matching and cheap, so the
practical rule is: use `wide`'s, not a `cmp`/`blend` hand-roll, and say in
each kernel which NaN contract it keeps (the generators are held to the
scalar bits at Bit32, so the lanes must keep minNum semantics — `wide`'s do,
per the screening's reading).

**K13, Morton.** Recorded mostly to close a tempting door: on this code's
hot paths (Y-linear columns, linear block tasks) Morton adds 3–4 cycles per
access and buys nothing, and its fast path (BMI2) does not exist on NEON.
If the connectivity scans or raycasts ever need spatial locality, the
published cost says a per-block Z-order index is affordable and a per-voxel
one is not.

## Ideas to test

At most five, each with the smallest experiment that would decide it
against the measured costs above. All are pure `voxel-core` bench work: one
binary, arms inside it, the existing criterion targets, no default changed.

1. **Skip bricks, not cells, from the sign words (K2).** While building the
   row sign words (as silicon-sign-words-skip proposes), also derive
   all-solid/all-air masks for 4³ bricks — two more AND/shift ops per row,
   no extra pass over samples. *Experiment:* `transvoxel_bench`, one
   binary, three arms (scan only / scan + words / scan + words + brick
   masks) over `sphere_16` (worst case: nothing skippable — measure the
   overhead) and a `fjord_lod1` block (typical: measure the win). *Decision:*
   the brick arm beats 26 µs on the Fjord block by more than its overhead
   on the sphere block, in the median of three runs. Kill if the sphere
   arm regresses by more than ~1 µs and the Fjord win is under ~2 µs.

2. **Count what folds before building any folder (K8).** A debug-only pass
   over the compiled demo graph reporting: constant-foldable nodes, nodes
   duplicated by hash, outputs with no gathered dependency, dead nodes.
   *Experiment:* none that runs a benchmark — the report itself is the
   result. If the demo's ground graph folds nothing and dedups nothing,
   the Factorio lever has no soil here and dies at zero cost; if it shows,
   say, a fifth of the fbm graph foldable, hand-fold that once and time
   `graph/single/ground_16_fbm` (112.9 µs) against the fold. *Decision:*
   µs per folded node against the 112.9 µs base, one A/B.

3. **Measure the allocation share of a mesh task (K1/K7).** The HN "22%"
   is unverified; Inspirateur's reusable `MeshData` is the practice.
   *Experiment:* patch `mesh_block/single/sphere_16` (35 µs block task,
   26 µs kernel) to run with a reused output buffer versus fresh `Vec`s
   per iteration, one binary, three runs. *Decision:* ≥2 µs of the 35 µs
   → add "reusable output buffers" as a clause to the paging/meshing
   hypothesis it serves; below that → drop. Nothing on the main thread's
   7.9–9.4 ms publication path changes in this test — it buys worker time
   only, which on K is the 432 meshes and the stroke.

4. **Bounds-proof gather rows (K12).** The gather (15.7 µs) copies a
   padded 18³ field through generic indexing. Re-type the inner copy as
   fixed-size rows (`[f32; 18]` via const generics, no computed indices),
   bits identical. *Experiment:* `block_task/parts/gather_16` A/B in one
   binary, three runs, plus the identity test through the block task.
   *Decision:* the typed arm wins by >1 µs median; also read the assembly
   of the inner loop once (no bounds-check panic path in the hot loop).
   This is the Wilcox pattern applied at the port's smallest hot loop.

5. **Fusion before lanes: two nodes, one loop (K9).** Take the cheapest
   graph block (`graph/single/ground_16_no_noise3d`, 9.5 µs) and build one
   binary with three arms: the runtime as-is; a fused kernel computing the
   graph's first two arithmetic nodes in one pass over the slice with no
   intermediate buffer; fused with the slice written through a typed row
   (Idea 4's pattern). *Decision:* if arm 2 beats arm 1 by >10% median,
   FastNoise2's fusion claim transfers and the graph runtime's slice
   round-trips are a real cost worth a hypothesis of its own; if not, the
   screening's writer conclusion stands and step A (the typed writer)
   is confirmed as the only first move. Either outcome decides something
   against the 9.5 µs measured cost.

## What I could not find

- **A published CPU timing for a transvoxel implementation.** Lengyel's
  dissertation prints none; the Rust `transvoxel` crate publishes none
  ([docs](https://docs.rs/transvoxel/latest/transvoxel/)); the community's
  "ms per chunk" ranges found in searches are anecdote. The only like
  numbers on file are the repository's own (26 µs a 16³ kernel).
- **Game-scale dual contouring CPU timings.** The recent DC papers
  (Self-Supervised DC, CVPR 2024; Occupancy-Based DC, 2024) are offline
  quality tools with seconds-long CPU times on workstations — a different
  trade from a 60 fps kernel. The old practitioner posts (jojendersie,
  BorisTheBrave) discuss technique, not measured cost.
- **A benchmark of OpenSimplex2.** KdotJPG's repo claims only
  "about as fast as common Simplex implementations" (qualitative); the
  "~1.5× slower" figure circulating for the original OpenSimplex 2D is a
  community claim, and I found no published per-sample cost for
  OpenSimplex2S vs 2F on any CPU.
- **A published SIMD-noise NEON table.** FastNoise2 lists NEON as a
  supported ISA and publishes no NEON numbers; the only NEON noise figures
  on record anywhere in this study are the repository's own A16
  measurements (android-1 README, quoted in T14).
- **Prefetching numbers for voxel kernels.** Searches turned up GPU
  prediction buffers and ray-traversal work, nothing that prices a
  `prefetch` in a CPU meshing or generation kernel. No source, no claim.
- **Morton-ordered voxel meshing on CPU** — nothing published at all,
  beyond the encoding costs of K13.

## Sources

- cgerikj, [binary-greedy-meshing](https://github.com/cgerikj/binary-greedy-meshing) (README, read 2026-12-25)
- Inspirateur, [binary-greedy-meshing (Rust port)](https://github.com/Inspirateur/binary-greedy-meshing) (README, read)
- TanTanDev, [binary_greedy_mesher_demo](https://github.com/TanTanDev/binary_greedy_mesher_demo) (README, read)
- Davis Morley, "Greedy Meshing Voxels Fast", Handmade Seattle 2022 (talk, referenced via TanTanDev's credits; not transcribed)
- Hacker News, [Binary Greedy Voxel Meshing Algorithm](https://news.ycombinator.com/item?id=40087213) (thread, read)
- Wilhelms, Van Gelder, "Octrees for Faster Isosurface Generation", [ACM TOG 11(3) 1992](https://dl.acm.org/doi/10.1145/130881.130882) (record text via search snippet; full PDF unreachable)
- Schroeder, Maynard, Geveci, "Flying Edges", [LDAV 2015](https://ieeexplore.ieee.org/document/7348069); Kitware, [Really Fast Isocontouring](https://www.kitware.com/really-fast-isocontouring) (blog, read)
- Schroeder et al., [Parallel SurfaceNets, arXiv 2401.14906](https://arxiv.org/abs/2401.14906) (abstract, read; PDF fetch unsupported)
- Lengyel, [Voxel-Based Terrain for Real-Time Virtual Simulations](https://www.terathon.com/lengyel/Lengyel-VoxelTerrain.pdf) (PDF, read in full via pdftotext)
- [fast_surface_nets](https://docs.rs/fast-surface-nets) (docs.rs, read)
- bonsairobo, "Smooth Voxel Mapping: a Technical Deep Dive" ([Medium](https://bonsairobo.medium.com/smooth-voxel-mapping-a-technical-deep-dive-on-real-time-surface-nets-and-texturing-ef06d0f8ca14), read; the ef7c8dee slug 404s)
- Vercidium, [Further Voxel World Optimisations](https://vercidium.com/blog/further-voxel-world-optimisations) (read)
- Lysenko, [Meshing in a Minecraft Game Part 2](https://0fps.net/2012/07/07/meshing-minecraft-part-2/) (read, incl. comments)
- Factorio, [FFF-390: Noise expressions 2.0](https://factorio.com/blog/post/fff-390) (read)
- Auburn, [FastNoise2](https://github.com/Auburn/FastNoise2) (README, read; table already in prior-art T14)
- Gustavson, "Tiling Simplex Noise and Flow Noise in Two and Three Dimensions", [JCGT 11(1) 2022](https://jcgt.org/published/0011/01/02/paper.pdf) (PDF, §9 read)
- KdotJPG, [OpenSimplex2](https://github.com/KdotJPG/OpenSimplex2) (README, read)
- Chips and Cheese, [Arm's Cortex A55](https://chipsandcheese.com/p/arms-cortex-a55) (read); Arm, Cortex-A55 Software Optimization Guide (title only; tables not extracted)
- Nick Wilcox, [Taking Advantage of Auto-Vectorization in Rust](https://www.nickwilcox.com/blog/autovec) (read)
- Shnatsel, [The state of SIMD in Rust in 2026](https://shnatsel.github.io/state-of-simd-rust-2026) (read)
- Rust, [RFC 3514-float-semantics](https://rust-lang.github.io/rfcs/3514-float-semantics.html); felixcloutier.com, [MAXPS](https://www.felixcloutier.com/x86/maxps) (read)
- Jeroen Baert, [Morton encoding/decoding implementations](https://www.forceflow.be/2013/10/07/morton-encodingdecoding-through-bit-interleaving-implementations) and [libmorton](https://github.com/Forceflow/libmorton) (read); Fabian Giesen, [Decoding Morton Codes](https://fgiesen.wordpress.com/2009/12/13/decoding-morton-codes) (referenced)
- vkguide, [Ascendant: high-performance voxel and mesh rendering](https://www.vkguide.dev/docs/ascendant/ascendant_geometry) (referenced for the sub-chunk practice)
