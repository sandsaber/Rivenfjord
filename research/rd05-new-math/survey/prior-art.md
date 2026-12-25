# Prior art: holding more voxels per frame on weak hardware

Branch `poc_new_math_formula` at `97a074e5`, read on 2026-12-25. Nothing was
built, run or measured: no `cargo`, no Godot, no script of the repository.
Sources were read as text: PDFs pulled into a scratch directory and converted
with `pdftotext -layout`, pages pulled with `curl` and stripped of tags. The
search engines' own summaries were not used as evidence; several of them
offered numbers that the sources do not contain (one gave Laine and Karras a
run-length scheme, another a "4–10×" for FastNoise2), and those were dropped.

Every number below is one of:

- **quoted** — from a source, with its link;
- **read** — from the repository, with `path:line`;
- **derived** — arithmetic on quoted or read numbers, with the arithmetic shown.

"Ratio mine" marks a division the source does not make. Paths are from the
root of the repository. "A16" is the Galaxy A16 5G record of
`rust/docs/benchmarks/android-1/README.md:14-18`.

The companion notes of this directory (`storage.md`, `generation.md`,
`paging.md`, `destruction.md`, `binding.md`) inventory the code side. This
note stays with what others have published, and only points each technique at
a place those notes or the code name.

## Scope

The ask listed six threads: SDF compression and approximation, sparse voxel
structures, output-sensitive and incremental meshing, cheap noise and
analytic fields, streaming and LOD, Teardown-style destruction, and what is
written about the cost of voxel engines. All six are covered below; two of
them (analytic fields, and Teardown's mesh rebuild) produced no source with a
number and are listed under [Gaps](#gaps) instead of the tables.

The repository already reviews five engines by reading their source (Voxel,
VoxelPhase, DVE, Cubiquity, Maul3D). None of them is repeated here; the
[cross-check](#cross-check-against-the-repositorys-reviews) says where the
published numbers agree or disagree with what those reviews measured.

## Where the frame goes on the weak device (read)

Prior art is worth reading against the place the frame is lost today.

| Fact | Evidence |
|---|---|
| At `medium` the A16 is bound by its GPU: 43–48 ms of GPU in a frame of 44–50 ms, render of the main thread 3 ms. At `low` the GPU takes 32–34 ms of a 44.5 ms frame. | `rust/docs/benchmarks/android-1/README.md:88-89`, `:179-181` |
| The same workloads draw 744–1083 times a frame, 177 k–311 k visible primitives. | `rust/docs/benchmarks/android-1/README.md:163-170` |
| An edit on the A16: mesh job 17.3 ms, apply 8.3 ms, collider 10.9 ms of the 36 ms the jobs take; the cut is on screen 221 ms after its request. | `rust/docs/benchmarks/android-1/README.md:130-137` |
| On the release gate's emulation one upload (a block's mesh with its collider) costs up to 1.86 ms. | `rust/docs/RELEASE_GATE.md:283-289` |
| The stream probe did not run on the device; the fifteen seconds of start and the frame at `low` are not broken down. | `rust/docs/benchmarks/android-1/README.md:195-200` |

What this suggests: in the three measured workloads the CPU voxel pipeline is
not what limits the A16. A technique has to buy one of four things to matter
there — fewer draw calls or less overdraw, a cheaper collider, a shorter
edit-to-collider path, or memory (the native heap is 342–388 MiB of a 3.5 GB
device, `android-1/README.md:163-170`). The published techniques below are
sorted by that test.

## A. Storing the field

| # | Technique | Source | Gain (the source's numbers) | Conditions and cost | Fits Rivenfjord | In repo |
|---|---|---|---|---|---|---|
| T1 | Bricks only where the surface is (sparse brick set, 8³, 8-bit snorm) | Söderlund, Evans, Akenine-Möller, [JCGT 11(3), 2022](https://jcgt.org/published/0011/03/06/paper.pdf), Table 2 | Dense grid 177.3 MB in every scene; sparse bricks 24.6 / 18.0 / 11.7 / 4.1 MB (Cheese, Goblin, Heads, Ladies) — 7.2× to 43× less (ratio mine). SVO 45.0 to 6.5 MB. "In a memory-constraint scenario, SBS is likely the winning method". | Only voxels the surface crosses get a brick; a brick is 512 × R8 = 512 B and encodes a 7³ region with replicated borders. Distances are clamped and stored as 8-bit snorm (in their SVO "a value of 1 encodes 0.5 interior voxel diagonals"). Measured on an RTX 3090 by path tracing; no CPU timing. A lossy border (BC4) "can give rise to cracks in the SDF surface"; texture compression left for future work. | Pages of `rust/voxel-core/src/destruction/field.rs:12-22` (2048 `i16` = 4 KiB each, `AIR` where nothing is cut); the "Sparse fields" row of `rust/docs/DESTRUCTION_PLAN.md:730` asks for memory per active sample, edit amplification and lookup cost. | Candidate in the plan; not built. |
| T2 | VDB tree: wide nodes, one tile value for a constant region, 8³ leaves with a value mask | Museth, [TOG 32(3), 2013](https://www.museth.org/Ken/Publications_files/Museth_TOG13.pdf), Fig. 4, §1.2, §2.2 | "228 million active voxels … the memory footprint of the VDB is 1GB, versus the 14 TB for a corresponding dense volume" (ratio mine: about 14,000×). "average O(1) random access". | CPU. "Areas of index space in which all voxels have the same value can be represented with a single value stored at the appropriate level". In a narrow-band level set every voxel outside the band is inactive and holds a constant signed distance. Topology can stay in memory while values stay on disk. Leaves may be compressed or bit-quantised. | The page table of `destruction/field.rs:30-38` is already sparse per page and copy-on-write; `rust/voxel-core/src/storage/voxel_buffer.rs:133` knows only a whole channel uniform or allocated (`compress_uniform_channels`, `:913`). No level between "whole channel" and "every voxel". | Partial: page-level sparsity in the destruction fields; none in `VoxelBuffer`. |
| T3 | Hierarchical run-length encoded level set | Houston, Nielsen, Batty, Nilsson, Museth, [TOG 25(1), 2006](https://www.cs.ubc.ca/labs/imager/tr/2006/Batty_HRLE/) | "effective voxel resolutions exceeding 5000x3000x3000 (45 billion voxels) on commodity PCs with only 1 GB of memory"; "superior in both narrowband sequential access speed and overall memory usage" to the octree and Peng level sets. | CPU. Run-length encoding along one axis, applied again along the others. The abstract gives no multiplier and no timing. | `VoxelBuffer` is Y-innermost (`rust/voxel-core/src/meshers/transvoxel/regular.rs:209-212`), the order a Y run needs; the support scans already group occupied runs along Y (`rust/docs/VOXEL_ENGINE_COMPARISON.md:67-68`). `grep -rn -i -E "run-length\|run length\|\brle\b" --include='*.rs'` over `storage`, `streams`, `format`, `destruction`, `meshers`, `generators`, `terrain` returns 0 lines; the block codec is LZ4 or ZSTD (`rust/voxel-core/src/streams/mod.rs:9-12`). | No. |
| T4 | Sparse voxel DAG (identical subtrees shared) | Kämpe, Sintorn, Assarsson, [TOG 32(4), 2013](https://www.cse.chalmers.se/~uffe/HighResolutionSparseVoxelDAGs.pdf) | "the number of nodes is reduced by one to three orders of magnitude". Epic Citadel at 131072³, 19 billion voxels: 945 MB; "A sparse voxel octree would require 5.1GB without counting pointers". | A binary grid of a static scene, ray traced on a GTX 680. Bottom-up build that works when the SVO does not fit. No editing in the paper. | Already measured here the Cubiquity way: "no identical 4 KiB pages after template reuse. Sharing exact blocks of eight distances within each template saved 1,086,024 bytes" (`rust/docs/CPP_ENGINE_STUDY.md:90-93`). | Measured; small gain (see cross-check). |
| T5 | Stop subdividing where a slab fits the surface (contours) | Laine, Karras, [NVIDIA TR NVR-2010-001](https://research.nvidia.com/sites/default/files/pubs/2010-02_Efficient-Sparse-Voxel/laine2010tr1_paper.pdf), Table 2, §4 | At octree level 13, cubical → contour voxels: CITY 2724 → 1368 MB, SIBENIK 2120 → 1034, CONFERENCE 1459 → 220, FAIRY 606 → 239 (1.99× to 6.6×, ratio mine); but SIBENIK-D 2734 → 2806 and HAIRBALL at level 11 1157 → 1552 (more). About 5 bytes per voxel. Memory of surface content grows "logarithmic[ally] … with respect to view radius". | Static content on a GPU ray caster; a 32-bit contour per voxel. The gain vanishes on displacement and hair, "because there contours cannot represent the surface well enough". | `rust/voxel-core/src/terrain/lod_octree.rs:1-11` refines by viewer distance; the published criterion is error. `rust/voxel-core/src/meshers/transvoxel/simplify.rs:168` already collapses a regular mesh by quadric error. | Different mechanism in place. |
| T6 | Adaptive discretisation of an SDF: adaptively sampled distance fields; hp-adaptive polynomials | Frisken, Perry, Rockwood, Jones, [MERL TR2000-15, 2000](https://www.merl.com/publications/docs/TR2000-15.pdf); Koschier, Deul, Brand, Bender, [TVCG 2017](https://animation.rwth-aachen.de/media/papers/2017-TVCG-HPDistanceFields.pdf) | hp: with nearness weighting "approximately 72% less memory compared to the unweighted result" (a skeleton hand); a distance query "4.76 × 10⁻⁴ ms and 7.16 × 10⁻⁴ ms" (armadillo, bowl). ADF: the abstract and introduction I read give the principle and no number. | Both are built from polygon meshes, on a CPU. hp: "it can not be guaranteed that the piecewise approximation is continuous over cell interfaces" (a post-process enforces it weakly); refinement is isotropic only; thin shells cannot tell inside from outside. | The bakes that turn meshes into fields: `rust/voxel-core/src/meshers/blocky/bake.rs`, `rust/voxel-core/src/generators/graph/sphere_bake.rs`, `rust/voxel-core/src/destruction/source/`; distance queries in `rust/voxel-core/src/destruction/mesh/collision.rs`. | No; samples are uniform 16-bit. |
| T7 | 8-bit snorm distance with a clamped range | [JCGT 2022](https://jcgt.org/published/0011/03/06/paper.pdf) §4.1.1; AMD, [GDC 2023](https://gpuopen.com/download/GDC-2023-Sparse-Distance-Fields-For-Games.pdf), slides 13 and 27; [Voxel Tools, Performance](https://voxel-tools.readthedocs.io/en/latest/performance/) | Half the bytes of 16-bit (arithmetic). JCGT: a value of 1 "encodes 2.5 interior voxel diagonals. This allows the SDF values to be stored as 8-bit snorm integers". Brixelizer: "Each Brixel is 8 bits (R8_UNORM) … 512 Bytes per Brick". Upstream: "By default, it is 16 bits, so the value may get clamped and encoded". | The range must be clamped to what the mesher needs, and both sides of a block border must quantise alike or the surface cracks (JCGT, on BC4 borders). The transvoxel parity goldens are 16-bit. | Terrain already reads 8-bit: `rust/voxel-core/src/meshers/builtin.rs:88-91`, `:175`; the default is `Bit16` (`rust/voxel-core/src/storage/depth.rs:46`). A destruction page of 2048 × `i16` (`destruction/field.rs:12`) would be 2 KiB at 8 bits. | Available for terrain, not default; not in destruction fields. |
| T8 | Lossless predictor on distances before entropy coding | Jones, [Distance Field Compression, 2004](https://dspace.zcu.cz/bitstreams/e3a4902f-0b0d-4768-9fd2-3dca4ef1aa5e/download), Tables 4 and 5 | On a 67,108,864-byte 64-bit distance field: the predictor gives 17,459,421 bytes (26%) lossless with error 0.000; entropy coding 91%; bit-plane 80%; a lossy Haar transform 26% with a maximum error of 0.300. On a second field: 23% lossless. "the Haar compression takes about 12 seconds, and this method takes about 3 seconds (on a P4 2.5GHz)". | CPU, one forward pass, three slices resident. The predictor is built on the vector distance transform, from "two previous voxels chosen from one of 13 directions" (its abstract), so it fits distance fields and not arbitrary channels. | `rust/voxel-core/src/streams/block_serializer.rs` (LZ4 or ZSTD only) and the whole-block frames of `rust/voxel-core/src/terrain/replication.rs:33`. | No. |
| T9 | One byte of material per voxel; run-length encoding for saves | Gustafsson, [Teardown quicksave, 2020](https://blog.voxagon.se/2020/11/18/teardown-quicksave.html); [The Spraycan, 2020](https://blog.voxagon.se/2020/12/03/spraycan.html) | Run-length encoding "has almost zero cost, both on the compressing and the decompressing end … gets the size down to 15-20% of original size"; levels of "roughly half a billion voxels" give saves "around 80 Mb"; zlib at bake time gives "about 20 Mb per mission". | zlib reached "a few percent" but "compressing half a gigabyte of data takes a while even on a fast machine", so it runs at bake time only. Derived data is never saved: it is "100% reproducible from the main voxel data". | Material is already one byte and lazy (`destruction/field.rs:18`, `ink: Option<Box<[u8]>>`). | Material: have. RLE: no. |
| T10 | Bit-packed occupancy with mip levels | Gustafsson, [From screen space to voxel space, 2018](https://blog.voxagon.se/2018/10/17/from-screen-space-to-voxel-space.html) | "two billion voxels, or two gigabytes if storing one voxel per byte" becomes "256 + 32 + 4 = 292 Mb". "If the byte is zero is means there are no voxels in any octant, and this can be exploited later to speed up raytracing". | Binary occupancy only. The CPU rasterisation of moving objects "for large objects … can be rather slow". | A mip pyramid of occupancy over a field would let the meshers and the connectivity scans skip empty octants; today the regular mesher tests every cell (`rust/voxel-core/src/meshers/transvoxel/regular.rs:233-243`) and the only fast path is a whole channel (`meshers/builtin.rs:481`). | No. |

## B. Finding the surface

| # | Technique | Source | Gain (the source's numbers) | Conditions and cost | Fits Rivenfjord | In repo |
|---|---|---|---|---|---|---|
| T11 | Culled and greedy meshing | Lysenko, [Meshing in a Minecraft Game, 2012](https://0fps.net/2012/06/30/meshing-in-a-minecraft-game) | An 8³ solid cube: 3072 quads naive, 384 culled ("a factor of 8x better"), 6 greedy ("a factor of 64"). Demos: 690 → 22, 4770 → 2100, 2198 → 1670 quads. "the performance gets worse as the curvature" rises. | "you would only merge two quads if the lighting values at their vertices are the same". Blocky content; no SDF. | `rust/voxel-core/src/meshers/cubes/greedy.rs:140`, `:153`. | Have. |
| T12 | Span space: find the active cells by their min and max, do not scan | Livnat, [Accelerated Isosurface Extraction Approaches, 2005](https://publications.sci.utah.edu/publications/yarden05/ch02_livnat.pdf), §2.2–2.4; Lysenko, [An Analysis of Minecraft-like Engines, 2012](https://0fps.net/2012/01/14/an-analysis-of-minecraft-like-engines/) | Octree search: "O(k + k log n/k)". Span space with a kd-tree: "O(√n + k)" worst case, "optimal, Θ(k), for almost all cases"; kd-tree memory O(n), two reals and a pointer per cell. Lysenko's CPU table (256³ map, five layers, 2¹⁶ random blocks of 32 types), µs per read: flat array 0.224 random / 0.178 sequential; octree 2.05 / 0.981; interval tree + hashing 0.571 / 0.003. Derived: 59× faster sequential than the flat array, 2.5× slower at random access; the octree 9.2× slower at random access. | The gain is for iteration and for content in runs: "this claim goes out the window if your level geometry is really chaotic and not amenable to run-length encoding". "octree decompositions are known to be sensitive to the underlying data. If the underlying data contain some fluctuations or noise, most of the octree will have to be traversed". An index to build (O(n log n)) and to keep current on edit. | The X loop of `rust/voxel-core/src/meshers/transvoxel/regular.rs:233-243` samples two columns per cell; a per-column bound on the distance to the next sign change would let it jump. The support and connectivity scans of `rust/voxel-core/src/destruction/support.rs`. | Candidate; no number for fBm content (see Gaps). |
| T13 | The collider is the dear part, not the mesh | [Voxel Tools, Performance](https://voxel-tools.readthedocs.io/en/latest/performance/) | "Creating a collider from a mesh is actually much more expensive than meshing itself (about 3 to 5 times)". Their cheaper substitute is "Box Physics: a small specialized API that only works with axis-aligned boxes on blocky terrain, exposed with VoxelBoxMover and voxel raycasts. It is much more limited and requires some setup, but performs faster". | A triangle-mesh collider builds an acceleration structure on the main thread. | `rust/voxel-core/src/terrain/collision_sync.rs`, `rust/voxel-core/src/terrain/publication_gate.rs`; the demo already limits the levels that get one (`rust/demo/quality.gd:37`). | Known and partly applied; no published CPU voxel collider cheaper than a mesh was found (see Gaps). |

## C. Generating the field

| # | Technique | Source | Gain (the source's numbers) | Conditions and cost | Fits Rivenfjord | In repo |
|---|---|---|---|---|---|---|
| T14 | Noise four positions at a time, and a node graph fused in registers | [FastNoise2 README](https://github.com/Auburn/FastNoise2#performance); `rust/docs/benchmarks/android-1/README.md:36-57` | FastNoise2, Intel 7820X, AVX2, million 3D points per second, FastNoise Lite → FastNoise2: Value 64.13 → 494.49, Perlin 47.93 → 261.10, (Open)Simplex 36.83 → 268.44, Cellular 12.49 → 52.43 (4.2× to 7.7×, ratio mine). Their second claim: with a node graph "the entire computation is fused and executed in SIMD, maximizing throughput and minimizing both memory allocation and bandwidth". Here, A16: the four lanes are "1.68 to 3.19 times as fast as the crate on the A78 and 2.42 to 4.96 times on the A55". | The published table is one desktop CPU with AVX2; the library publishes no NEON figure. Lanes do not always win: "Four-wide OpenSimplex2 costs more than scalar sampling on Apple Silicon" (`rust/voxel-core/src/generators/noise.rs:30-37`), where they are switched off. | Lanes: `rust/voxel-core/src/generators/noise_lanes.rs:1-10`, used from `generators/simple.rs:391`. Fusion is not: the graph runtime is an "AST-walker … evaluating every node over a Y-slice of voxels at a time and storing the resulting f32 buffer back on the node" (`rust/voxel-core/src/generators/graph/runtime.rs:1-7`). | Lanes: have. Fused graph: no. |
| T15 | Band-limited noise from a precomputed tile | Cook, DeRose, [Wavelet Noise, TOG 24(3), 2005](https://www.cs.jhu.edu/~misha/ReadingSeminar/Papers/Cook05.pdf) (copy read), §5.2 | "27 (3x3x3) noise coefficients compared to the 24 (2x2x2 triples) used in Perlin noise". On a 1.4 GHz G4: 0.81 µs against 1.06 µs per evaluation ("about 30% faster"), 0.97 µs with tile meshing ("about 10% faster"). "Wavelet noise is almost perfectly band-limited". | A tile per band in memory. "a 2D slice through a 3D band-limited function is in general not band-limited". A 2005 desktop timing; no ARM figure. A new noise: it is not FastNoiseLite's bits, so the parity goldens would not hold it. | LOD sampling without aliasing: `rust/voxel-core/src/terrain/lod_octree.rs`, the slab loop of `generators/simple.rs:368-424`. A tile lookup with 27 reads and no hash is the shape the lanes take well (my inference, not measured). | No. |
| T16 | Range analysis: decide a box from an interval before sampling it | [Voxel Tools, Performance](https://voxel-tools.readthedocs.io/en/latest/performance/); `rust/voxel-core/src/generators/noise_range.rs:1-21` | Upstream: "the generator first runs a range analysis pass … a broad-phase before the heavy work"; "a subdivision size of 16x16x16 is ok. 8x8x8 is even more precise, but below that size the cost of iteration will eventually exceed the cost of computations again". No speed-up is published. | The port measured the published bounds too narrow: "Its steepest slopes are lower than the real ones", and "3D OpenSimplex2 gets no slope at all … No number bounds the slope over a seam, so this kind only gets the whole range" (`noise_range.rs:5-9`, `:17-20`). | In place: `rust/voxel-core/src/generators/noise_range.rs`, the slab rows of `generators/simple.rs:363-366`, the uniform fill below ground (`:160-170`). | Have; blind for 3D OpenSimplex2 (see Gaps). |
| T17 | Neural codec for a sparse SDF | Kim, Lee, Museth, [NeuralVDB, TOG 43(2), 2024](https://research.nvidia.com/labs/prl/neuralvdb/neuralvdb2024.pdf), Fig. 1, Tables 6 and 8 | "compression ratios on the order of 10× to more than 100× from already compressed VDB inputs"; the Disney Cloud 1.5 GB → 25 MB. | On an RTX A40, one million random points: NeuralVDB 2.762 ms against NanoVDB trilinear 0.287 ms and nearest 0.107 ms (9.6× slower than trilinear, ratio mine); a ray-marched bunny 1316 ms against 75 ms. The deeper configuration is "too slow for real-time random access applications". Encoding is training: the Disney Cloud row of Table 8 has encoding times in the hundreds of seconds (709.4 s in its first column). No CPU figure in the paper. | Not the hot path. At most an archive or transport codec, and only where a GPU is allowed — the authoritative server has none. | No. |

## D. Streaming, updates, publication

| # | Technique | Source | Gain (the source's numbers) | Conditions and cost | Fits Rivenfjord | In repo |
|---|---|---|---|---|---|---|
| T18 | Incremental update of a sparse field: skip the untouched, invalidate the touched, time-slice | AMD, [GDC 2023](https://gpuopen.com/download/GDC-2023-Sparse-Distance-Fields-For-Games.pdf), slides 33–46 | "Brixelizer only creates Bricks for voxels, that do not point to any Brick yet"; a pre-process "mark[s] any voxels that possibly intersects with new geometry", for deleted geometry too; "Voxelize only updated slices" with a toroidal centre; "Update the 1st cascade every even frame; The others every odd frame". On an RX 7900 XTX: "several hundreds of thousands of voxels in under a millisecond … If any of these go into the millions, the processing time can take a few milliseconds". | GPU only (DX12, Vulkan). "the gradient is not continuous by default on the Brick boundary". "If there are more invalidation jobs than twice static instances, the whole cascade will be cleared". | The hold and clip ledgers (`rust/voxel-core/src/terrain/clipbox_coordinator.rs`, `terrain/coverage_hold_ledger.rs`), the publication budget (`terrain/publication_gate.rs`), `rust/voxel-core/src/destruction/scheduler.rs`. | Analogues exist; the published number is GPU-only. |
| T19 | Vertex pooling: one buffer, partial updates | [Nick, 2021](https://nickmcd.me/2021/04/04/high-performance-voxel-engine/); [Voxel Tools, Performance](https://voxel-tools.readthedocs.io/en/latest/performance/) | "improves frames times by up to 40% and meshing times by up to 25% due to lower driver overhead". Static 16³ chunks: 10×10×10 64 → 27 ms, 15×15×15 170 → 91 ms; fifty chunks remeshed per frame: draw 171 → 122 ms. Upstream's own answer to "a lot of draw calls": "Increase mesh block size: they default to 16, but it can be set to 32 instead. This reduces the number of draw calls, but may increase the time it takes to modify voxels." | "valid for at least one laptop … a non-superior integrated GPU"; no CPU model, one developer's blog. | The publication of a block (`rust/voxel-gdext/src/terrain.rs:504-508`, a pool of mesh buffers of at most 8 MiB); the A16 draws 744–1083 times a frame. Cross-check: the direct GPU draw of R&D 1.9 "reduced host work on all devices, while the A16 frame interval increased on the largest grid" (`ROADMAP.md:193-195`). | Tried from the GPU side; mesh pooling in the binding not found by me (not verified). |
| T20 | Level of detail by distance; memory grows with the logarithm of view radius | Laine, Karras, [2010](https://research.nvidia.com/sites/default/files/pubs/2010-02_Efficient-Sparse-Voxel/laine2010tr1_paper.pdf), §4; Gustafsson, [Year summary, 2024](https://blog.voxagon.se/2024/12/29/year-summary.html) | "The usual situation … yields logarithmic complexity with respect to view radius". Teardown's next engine: a "sparse voxel format that splits each shape into 8x8x8 voxel ‘chunks’, which are tracked with a 3D bitmap … updates are fast"; Teardown itself "uses a dense voxel format". | The logarithm holds for surface content; vegetation, "because leaves and grass blades are two- or perhaps only one-dimensional", grows faster. | `rust/voxel-core/src/terrain/lod_octree.rs`. | Variable LOD: have. Chunked shapes: no. |
| T21 | Deterministic destruction commands instead of voxel bytes | Gustafsson, [Teardown Multiplayer, 2026](https://blog.voxagon.se/2026/03/13/teardown-multiplayer.html); [80.lv interview](https://80.lv/articles/teardown-developer-breaks-down-multiplayer-and-voxel-destruction-tech) | "Sending large amounts of voxel data wasn't an option because of bandwidth, so we had to rely on determinism." "commands are the same regardless of object size"; state sync "around one Mbit per client"; scene files "30-50 MB is common". A late join replays the commands; "we still limit the buffer size and disable join-in-progress when it fills up". | "rewrite the destruction logic in fixed-point integer math"; the order must be identical on every client; a long replay "can take a while". | `rust/voxel-core/src/terrain/replication.rs:33`: "What is not here: edit deltas (an edit goes as whole blocks)". A stroke whose brush and generator are the same bits on every device could travel as a command. | No. |

## E. What the sources say a voxel engine costs

- Iteration, not single reads, is the cost; memory is the limit. "Under the
  assumption that the world is much larger than cache (which is invariably
  true), these memory operations are effectively the limiting factor";
  "Increasing the draw radius linearly, degrades the performance
  quadratically!" ([Lysenko 2012](https://0fps.net/2012/01/14/an-analysis-of-minecraft-like-engines/)).
- A surface sample costs more as a voxel than as a displaced triangle: 5 bytes
  against 1.5 (Table 1 of [Laine and Karras](https://research.nvidia.com/sites/default/files/pubs/2010-02_Efficient-Sparse-Voxel/laine2010tr1_paper.pdf)).
  "Generic deformation of voxel data is, with current knowledge, impossible to
  do efficiently … However, fracturing voxel data, i.e. separating chunks of
  it, is easy" (§3.8).
- Upstream budgets the main thread at "about 8 ms, which is half of a frame",
  and found that "the first call to OpenGL during the frame appears to take a
  whopping 15 milliseconds on the CPU" ([Voxel Tools](https://voxel-tools.readthedocs.io/en/latest/performance/)).
- A research project at TU Dresden found, for one model, that an octree with
  64 children per node stores in "1048-1288 ms" against "1700-1800 ms" for
  eight, for "a mere 0.196% increase in bits", and that "SVOs and RLE perform
  almost identically in terms of compression ratio and complexity"
  ([eisenwave](https://eisenwave.github.io/voxel-compression-docs/svo/svo.html),
  [abstract](https://eisenwave.github.io/voxel-compression-docs/)). Not
  peer-reviewed; its author is not named on the pages.

## Cross-check against the repository's reviews

| Review in the repository | What the published numbers add |
|---|---|
| `rust/docs/CPP_ENGINE_STUDY.md:85-101` (Cubiquity: share unchanged subtrees) | The DAG literature's "one to three orders of magnitude" is for a **binary** grid of a large repetitive scene at 131072³. The five-tower inventory here measured distance pages and found none identical at 4 KiB. Both are consistent: exact sharing pays in proportion to exact repetition, and a smooth distance field has little of it. |
| `rust/docs/DESTRUCTION_PLAN.md:730` ("Sparse fields": occupancy bitsets, run lengths, sparse page table) | VDB (T2), H-RLE (T3) and the sparse brick set (T1) are the three published designs to compare it with. Only VDB and H-RLE publish CPU behaviour, and only for sequential narrow-band access. |
| `rust/docs/VOXEL_ENGINE_COMPARISON.md:30-32` (Voxel's dense palette grid of 10 cm cells) | Teardown made the same choice for its shipped game: one byte per material index in a dense volume, objects "merged into larger volumes to improve performance", and moved to 8³ chunks only in its next engine (T9, T20). |
| `ROADMAP.md:187-216` (CPU and GPU research, R&D 1.8–1.12) and `research/adaptive-grouping.md` | Brixelizer (T18) is the GPU form of what R&D 1.10 and 1.11 schedule by hand: skip what did not change, spread the rest over frames. Its numbers are for an RX 7900 XTX and say nothing about an A55. |
| `research/PLAN.md:33` ("Broader prior-art review … remain outstanding") | This note is a first pass, not that review. |

## Gaps

What the literature I read does not solve, or solves only on a GPU.

1. **Editable sparse SDF on a CPU.** Every memory and speed figure for sparse
   brick sets, SVOs, contours and DAGs is for a GPU ray caster over static
   content ([JCGT](https://jcgt.org/published/0011/03/06/paper.pdf),
   [Laine and Karras](https://research.nvidia.com/sites/default/files/pubs/2010-02_Efficient-Sparse-Voxel/laine2010tr1_paper.pdf),
   [Kämpe et al.](https://www.cse.chalmers.se/~uffe/HighResolutionSparseVoxelDAGs.pdf)).
   VDB and H-RLE are CPU structures, but publish sequential narrow-band
   access and memory, not the cost of a brush edit that splits pages. The one
   CPU access table I found says the octree is 9.2× slower than a flat array
   at a random read (ratio mine, from [Lysenko's](https://0fps.net/2012/01/14/an-analysis-of-minecraft-like-engines/) 2.05 and 0.224 µs). No source gives
   edit amplification for a sparse SDF.
2. **Neural codecs are GPU and off-line.** [NeuralVDB](https://research.nvidia.com/labs/prl/neuralvdb/neuralvdb2024.pdf)
   measures on an RTX A40, is 9.6× slower than trilinear at random access
   (ratio mine), and needs training in seconds to minutes. I found no
   real-time neural decode on a phone, and no ARM figure in the paper.
3. **Wavelet compression of a narrow band.** The only wavelet-on-distances
   number I found is lossy on a 64-bit 128³ field, equal to a lossless
   predictor ([Jones 2004](https://dspace.zcu.cz/bitstreams/e3a4902f-0b0d-4768-9fd2-3dca4ef1aa5e/download)).
   Nothing on 8- or 16-bit narrow-band SDF, and nothing at edit time.
4. **No bound on the slope of 3D OpenSimplex2.** This is a gap in the
   repository's own evidence, not in a paper I read: the range analysis gives
   that kind "the whole range" because of a seam in the library's kernel
   (`rust/voxel-core/src/generators/noise_range.rs:17-20`), so a block is not
   skipped on it. The noise the demo uses most is the one that cannot be
   bounded. A noise with a provable gradient bound, or a bound for this one,
   was not found in the literature I reached.
5. **SIMD noise on ARM is not published.** [FastNoise2](https://github.com/Auburn/FastNoise2#performance)
   publishes AVX2 on one Intel CPU. The repository measured NEON itself
   (`rust/docs/benchmarks/android-1/README.md:36-57`) and also found a
   target where four lanes lose (`generators/noise.rs:30-37`). No source
   predicts when four wide win.
6. **Skipping empty space in noisy content.** [Livnat](https://publications.sci.utah.edu/publications/yarden05/ch02_livnat.pdf)
   gives complexity and warns that noise forces most of an octree to be
   traversed; Lysenko's interval tree wins on a map built of runs. No source
   measures min/max or span-space skipping on fBm terrain.
7. **Cost of a remesh proportional to the edit, on a CPU.** Brixelizer's
   incremental scheme (T18) is GPU. Teardown's posts give RLE for saves and a
   sparse format for its next engine, and no figure for what a destruction
   event costs to remesh; I did not find one in the six posts I read. The
   academic work on isosurface search is about finding cells, not updating
   a mesh.
8. **No Android budget for voxel streaming.** My searches found no published
   ms-per-chunk figure for generation, meshing or streaming on a phone.
   Upstream says only that consoles and mobile "might not allow creating that
   many locks" ([Voxel Tools](https://voxel-tools.readthedocs.io/en/latest/performance/)).
9. **A CPU voxel collider cheaper than a triangle mesh.** Upstream's number
   (3 to 5 times the meshing) is confirmed here by the A16 edit (11 of 36 ms)
   and the gate's 1.86 ms upload. The only published cheaper collider I found
   is upstream's box mover, for blocky terrain only.
10. **Adaptive SDFs are built from meshes.** The hp-adaptive method is
    isotropic, discontinuous across cells until post-processed, and silent on
    procedural fields and on editing ([Koschier et al.](https://animation.rwth-aachen.de/media/papers/2017-TVCG-HPDistanceFields.pdf)).
11. **Not measured here.** The A16 record has no stream probe, no breakdown
    of its fifteen-second start and none of the frame at `low`
    (`rust/docs/benchmarks/android-1/README.md:195-200`). Until those exist,
    no published gain can be mapped onto the A16 frame.

## Not verified

- Teardown's voxel size, grid dimensions and remesh cost: none of the six
  posts and the interview I read states them.
- NGLOD's own numbers: read only as NeuralVDB compares against it.
- Sutton et al., "A Case Study of Isosurface Extraction Algorithm
  Performance", and "Quick CSG Operations Based on Fusing Signed Distance
  Fields": named by the search, not opened.
- Lagae et al., "State of the Art in Procedural Noise Functions": its cost
  table was not retrieved (three URLs tried, all failed).
- Analytic distance fields (primitives and min/max): nothing with a number
  was found; the repository's own plane fill (`generators/simple.rs:160-190`)
  is cheaper than anything a source showed me.
- Whether mesh pooling exists anywhere in the binding: not searched beyond
  `retained_mesh_bytes`.
- The eisenwave pages document a research project whose author is not named;
  its numbers are quoted as such.

## Sources

- Lysenko 2012a: [Meshing in a Minecraft Game](https://0fps.net/2012/06/30/meshing-in-a-minecraft-game)
- Lysenko 2012b: [An Analysis of Minecraft-like Engines](https://0fps.net/2012/01/14/an-analysis-of-minecraft-like-engines/)
- Laine, Karras 2010: [Efficient Sparse Voxel Octrees — Analysis, Extensions, and Implementation](https://research.nvidia.com/sites/default/files/pubs/2010-02_Efficient-Sparse-Voxel/laine2010tr1_paper.pdf)
- Kämpe, Sintorn, Assarsson 2013: [High Resolution Sparse Voxel DAGs](https://www.cse.chalmers.se/~uffe/HighResolutionSparseVoxelDAGs.pdf)
- Museth 2013: [VDB](https://www.museth.org/Ken/Publications_files/Museth_TOG13.pdf)
- Houston et al. 2006: [Hierarchical RLE Level Set](https://www.cs.ubc.ca/labs/imager/tr/2006/Batty_HRLE/)
- Söderlund, Evans, Akenine-Möller 2022: [Ray Tracing of Signed Distance Function Grids](https://jcgt.org/published/0011/03/06/paper.pdf)
- AMD 2023: [Real-Time Sparse Distance Fields for Games](https://gpuopen.com/download/GDC-2023-Sparse-Distance-Fields-For-Games.pdf)
- Kim, Lee, Museth 2024: [NeuralVDB](https://research.nvidia.com/labs/prl/neuralvdb/neuralvdb2024.pdf)
- Jones 2004: [Distance Field Compression](https://dspace.zcu.cz/bitstreams/e3a4902f-0b0d-4768-9fd2-3dca4ef1aa5e/download)
- Frisken et al. 2000: [Adaptively Sampled Distance Fields](https://www.merl.com/publications/docs/TR2000-15.pdf)
- Koschier et al. 2017: [An hp-Adaptive Discretization Algorithm for Signed Distance Field Generation](https://animation.rwth-aachen.de/media/papers/2017-TVCG-HPDistanceFields.pdf)
- Cook, DeRose 2005: [Wavelet Noise](https://www.cs.jhu.edu/~misha/ReadingSeminar/Papers/Cook05.pdf)
- Livnat 2005: [Accelerated Isosurface Extraction Approaches](https://publications.sci.utah.edu/publications/yarden05/ch02_livnat.pdf)
- [FastNoise2 README](https://github.com/Auburn/FastNoise2#performance)
- Gustafsson: [From screen space to voxel space](https://blog.voxagon.se/2018/10/17/from-screen-space-to-voxel-space.html), [Teardown quicksave](https://blog.voxagon.se/2020/11/18/teardown-quicksave.html), [The Spraycan](https://blog.voxagon.se/2020/12/03/spraycan.html), [Year summary](https://blog.voxagon.se/2024/12/29/year-summary.html), [Teardown Multiplayer](https://blog.voxagon.se/2026/03/13/teardown-multiplayer.html)
- [80.lv: Teardown developer breaks down multiplayer and voxel destruction tech](https://80.lv/articles/teardown-developer-breaks-down-multiplayer-and-voxel-destruction-tech)
- [Nick 2021: High Performance Voxel Engine: Vertex Pooling](https://nickmcd.me/2021/04/04/high-performance-voxel-engine/)
- [Voxel Tools: Performance](https://voxel-tools.readthedocs.io/en/latest/performance/)
- [eisenwave: Compression of Voxel Models](https://eisenwave.github.io/voxel-compression-docs/), [Sparse Voxel Octree](https://eisenwave.github.io/voxel-compression-docs/svo/svo.html)
