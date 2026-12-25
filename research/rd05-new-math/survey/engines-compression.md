# Web study: representing the voxel field more cheaply (compression, LOD, lazy sampling)

Written 2026-12-25 for R&D 5 (`poc_new_math_formula`). Read-only: nothing was
built, run or measured — no `cargo`, no Godot, no script of the repository.
Papers were downloaded to a scratch directory outside the repository and
converted with `pdftotext -layout`; pages were pulled and read as text. Where a
number could not be traced to a page this note says so plainly.

Every number below is one of:

- **quoted** — from a source, with its link;
- **read** — from the repository's committed records (the R&D 5 README, the
  survey notes, the guides), cited as such;
- **derived** — arithmetic on quoted or read numbers, with the arithmetic shown.

This note does not repeat the twenty-one techniques of
[prior-art.md](prior-art.md) (T1–T21). It goes past them along the lens given
to this study: compression of the field, level of detail, adaptive and lazy
sampling, and cheaper evaluation. The measured costs it maps onto (from the
R&D 5 opening record, [README](../README.md#cost-of-one-block-this-machine-today)
and [Baseline](../README.md#the-probe-of-the-base-with-the-counters-round-1)):

- one 16³ data block filled by the generator: **30 µs** (a SIMD prototype
  does it in **16.8**); `generators/simple_noise_16` **52.7 µs**;
  `graph/single/ground_16_fbm` **112.9 µs**; `generators/parts/fjord_noise_16`
  **22.8 µs**;
- the transvoxel regular kernel: **26 µs** a mesh block; the padded block task
  with halo **29.1 µs**; the gather alone **15.7 µs**;
- the six transition passes of a variable-LOD block: **13.94 µs** when the
  block holds no surface, **21 µs** crossing all faces, **8.7 µs** typical;
- on K (one CPU, `--max-fps 60`): the arrival loads **1 104** data blocks and
  builds **432** meshes over **6** frames; the pool's one thread is inside
  tasks **43.1–59.8 %** of the arrival's calm; **loads are 68–78 % of the
  worker's task time**; the main thread's worst update publishes at
  **7.9–9.4 ms**; a brush stroke shows in **2 frames**.

## Summary

Ten techniques beyond prior-art T1–T21, four of them with primary numbers read
from the papers themselves (geometry clipmaps, segment tracing, the BONO case
study, HashDAG), two verified only through publisher or wiki pages (zfp, BONO's
own abstract), three industry practices documented without performance figures
(Minecraft's interpolated density, paletted containers, Distant Horizons), one
checked and found unusable on a CPU (VQ-AD).

What the four numbered sources buy, in one line each: a terrain pyramid that
predicts each level from the previous one and stores only residuals compresses
**537 MB → 8.5 MB** and updates a full level in **21–26 ms on a 2004 Pentium 4**,
refilling only an L-shaped band in practice; local Lipschitz bounds cut field
evaluations by **one to two orders of magnitude** (22.87 M → 0.09 M queries) at
the price of evaluating the bound; a branch-on-need min/max octree isosurfaces
**2.13 s → 0.58 s** against marching cubes on a 128³ CPU and **beats the
provably-optimal interval tree on noisy data** while using the least extra
memory; an append-only hashed DAG takes edits of **millions of voxels in
milliseconds** without re-encoding, at **1.5–2×** traversal overhead.

Mapped onto Rivenfjord: the arrival's cost sits in the **load tasks**
(68–78 % of the worker's task time), whose dominant part is generation of the
1104 blocks; three of the four numbered techniques attack exactly that —
deriving coarse levels from fine ones (clipmap), skipping no-crossing blocks by
a local bound (segment tracing's principle), and skipping empty cells in the
mesher (BONO's min/max). The one technique that answers the repository's own
open question — *how does an editable compressed volume re-encode after a local
change* — is the HashDAG: it does not re-encode at all; it appends and
deduplicates. None of the found techniques cuts the **7.9–9.4 ms main-thread
publication**, which remains outside this lens.

## Techniques

| # | Technique | Source | What it buys (the source's numbers) | Conditions and cost | Mapping onto Rivenfjord |
|---|---|---|---|---|---|
| E1 | Clipmap pyramid: each LOD predicted from the previous, store compressed residuals only; L-shaped incremental refill | Losasso, Hoppe, [SIGGRAPH 2004](https://hhoppe.com/geomclipmap.pdf), §7, §9, Table 1 | Puget Sound 537 MB → 8.5 MB (63×, ratio mine) at 1.0 m rms; US 40.4 GB → 355 MB (114×) at 1.8 m rms, "0.02 bytes/sample" total memory. Full 255² level update: z_c 2 ms + subdivision 3 ms + decompression 8 ms (or synthesis 3) + upload 2 + normal maps 11 = **21 or 26 ms** on a 3.0 GHz Pentium 4; 60 fps held | Heightmaps, not volumes. Residuals compressed with PTC (overlapping bases, regional decompression). Decompression only during incremental uploads; in practice only the newly exposed L-shaped region is filled per movement. Synthesis (procedural fill of missed regions) 3 ms per full level | The variable-LOD terrain generates every level independently (the Fjord samples at stride `1 << lod`, read from the screening of field-separable-column-memo in the R&D 5 README). Deriving each coarse block from its fine children would make the 888 non-zero-LOD loads of an arrival nearly free (a fill+read, against 30 µs of generation each). A semantic change: coarse values stop being the generator's own samples |
| E2 | Coarse density lattice + per-voxel interpolation ("interpolated"/"upscale" density functions) | [Minecraft Wiki: Density function](https://minecraft.wiki/w/Density_function) | No performance figures published. Mechanism (quoted from the page): the removed `interpolated` function used cells of "size_horizontal * 4 and size_vertical * 4", values interpolated "at each block in one cell"; its successor `upscale` "samples the input function at a reduced resolution" | Shipped at the scale of the largest voxel game. The cost is accuracy: interpolation blurs fine features; the community documents the resulting "interpolation artifacts" (not from the wiki page — the page gives no rationale or artifact claim; the artifacts are common knowledge I could not trace to a primary source) | A 16³ block filled from a 5×5×5 lattice + trilinear interpolation evaluates the expensive noise chain 128× less (4096 → 125 samples, ratio mine). Against `graph/single/ground_16_fbm` 112.9 µs this is the only found technique that scales the *graph* generator, not just a hand-written kernel. Must be gated: full evaluation where the interpolated field is near 0, or sign errors reach the mesher |
| E3 | Fixed-rate block codec with random access (zfp) | Lindstrom, [zfp](https://zfp.readthedocs.io/en/release1.0.1/introduction.html), [LLNL page](https://computing.llnl.gov/projects/zfp/zfp-compression-ratio-and-quality) | "up to 2 gigabytes/second throughput" on CPU; "between 6 and 170 times faster" than ISABELA/fpzip/SZ 1.3 and others; fixed-rate mode gives each 4³ block a fixed bit count → **block-level random access, read and write**; fixed-accuracy mode bounds absolute error per value | Lossy by default, lossless possible. Numbers are for double-precision scientific data on unspecified hardware; ratios on 16-bit SDF values are not published (no number found). C++ library — a Rust port or binding is a project of its own | The region-file path today: LZ4 at 4.97 µs save / 1.45 µs load per block (read from the R&D 5 Criterion table). zfp-style fixed rate would cut bytes per block below LZ4 at similar decode cost on smooth SDF data, which shrinks the 1104 block reads of an arrival on a seeking drive and the resident footprint on a 2 GB machine — not the CPU of the load task |
| E4 | Segment tracing: local Lipschitz bound over a ray segment instead of a global bound | Galin, Guérin, Paris, Peytavie, [CGF 39(2) 2020](https://onlinelibrary.wiley.com/doi/10.1111/cgf.13951) ([author PDF](https://hal.science/hal-02507361v1/preview/lipschitz-author-version.pdf)), Tables 1–2 | Field queries per 512×512 primary-ray frame: Chandelier 22.87 M → 0.09 M, Temple 19.74 M → 0.33 M, Fluid 704.13 M → 0.16 M — "one to two orders of magnitudes". Times (CPU, single-thread): Temple 2.04 → 0.39 s, Geode 0.89 → 0.19 s; "reducing the number of field function queries does not necessarily improve computation time" — evaluating the accurate bound λ(e) costs. GPU: sphere tracing 6 Hz vs segment tracing 67 Hz | Implicit fields built from primitives whose per-primitive Lipschitz bounds are known. When the bound is uniform over the object (Chess king, Amphora) the gain "is limited or negative" | The repository's global range analysis gives 3D OpenSimplex2 "the whole range" (read from the survey, `generators/noise_range.rs:17-20` as cited there), so blocks cannot be skipped on the demo's main noise. The paper's principle — compute the bound *locally, from samples of the field itself* (8 corners or a 3³ lattice per block, finite-difference slope) — needs no kernel-specific constant and would skip in-band blocks that never cross zero, past the 327 constant-fill blocks the screening already counts |
| E5 | Branch-on-need octree of min/max spans to skip isosurface-free subvolumes | Wilhelms, Van Gelder, [TOG 11(3) 1992](https://dl.acm.org/doi/10.1145/130881.130882); measured comparison: Sutton, Hansen, [Case Study, 2000](https://www.osti.gov/servlets/purl/15006491), Tables 1–2 | The 1992 paper's own abstract claims "speedups by factors of 2 and 3 in some cases, even when octree creation time is included" (publisher abstract; I could not open the PDF — paywalled). The case study (SGI Origin 2000, one processor): Head128 CT 128³, marching cubes 2.13 s vs **BONO 0.58 s** (3.7×, ratio mine); Rage256 CFD 256³: BONO best of all; the span-space interval tree 8.84 s, "slower than every algorithm but Marching Cubes", with ~5× the original data as overhead; BONO "uses the least amount of additional memory" | CPU-era measurements. The interval-tree result is the skeptical counterweight to prior-art T12's span-space optimism: on noisy content the theoretically optimal index loses to a plain min/max tree because of cache and memory behaviour — "the theoretical gains do not appear in practice" (quoted from the case study's conclusion) | A per-8³ (or per-row) min/max built during the 15.7 µs gather would let the 26 µs kernel and the six transition passes skip whole groups — the same lever as the repository's internal sign-words hypotheses (silicon-sign-words-skip estimates 25.9 → 17.8–21.4 µs), with a published 1992–2000 pedigree and a noisy-data warning that matches fBm content. Edits update only the touched min/max path (the time-varying extension of Sutton and Hansen claims this; that PDF's URL is dead, number not verified) |
| E6 | Editable compressed DAG: append-only node pool + hash deduplication (HashDAG) | Careil, Billeter, Eisemann, [Eurographics 2020](https://github.com/Phyronnaz/HashDAG) ([paper PDF](https://graphics.tudelft.nl/Publications-new/2020/CBE20/ModifyingCompressedVoxels-main.pdf)), §5 | Epic Citadel voxelized at 2¹⁷ per side "less than 1GB, while still enabling real-time rendering". Edits "of the size of several million voxels" on scenes of 10¹⁵ voxels complete "in the order of milliseconds" on the CPU, threaded, including color attributes; the largest tested edits touch 350 M voxels. Traversal overhead of the hashed structure over the original DAG: **1.5–2×**. Garbage collection of old versions: 25 s unoptimized at 64k³. Undo/redo = keep the old DAG version; no de- and recompression ever | Binary occupancy + attributes; CUDA path-traced rendering, edits on CPU. The authors found DAG nodes hash-deduplicate well for binary geometry — the opposite of the smooth-SDF case, where the repository measured "no identical 4 KiB pages after template reuse" (read from `rust/docs/CPP_ENGINE_STUDY.md:90-93` via the prior-art cross-check). Successors: attributes in compressed scenes ([Molenaar et al. 2023](https://doi.org/10.1111/cgf.14757), page not readable — Wiley 403); occupancy encoded by memory location ([CGF 2025](https://doi.org/10.1111/cgf.70292), not read) | This is the published answer to the repository's open question of how an editable compressed volume re-encodes: it appends new nodes along the edit path and dedups by hash, so the cost is proportional to the edited path, not the volume. For Rivenfjord it fits binary/palette content — blocky models, destruction-tile occupancy, replication snapshots — not the 16-bit SDF channel. A versioned append-only block store would also give the replication stream cheap revisions |
| E7 | Sparse 64-trees: 4³ nodes, one 64-bit population mask, compressed by omitted bits | [dubiousconst282, Oct 2024](https://dubiousconst282.github.io/2024/10/03/voxel-ray-tracing) | Bistro voxelized at 8k: 358.33 M voxels in **224.1 MB ≈ 0.62 bytes/voxel** against the same scene in an ESVO tree at **368 MB ≈ 1.02 bytes/voxel** (3×, ratio mine); theory: 0.19 vs 0.57 bytes/voxel. Traversal by popcount over the mask; ancestor memoization made rays "nearly 2× faster"; empty 2³ coalescing 21 %; ray-octant mirroring 10 % | GPU ray tracing in the demo, but the representation and its decode (mask popcount + packed arrays) are plain CPU work. Edits: "dynamic edits are quite a bit more complicated in the case of compressed nodes". Wide nodes "leverage far lower de-duplication efficiency" in DAG form than 2³ nodes | Not the hot path — the engine meshes blocks, it does not ray trace trees. Where it could pay: a compact resident form for far-LOD or destruction occupancy on the 2 GB budget, with trivial CPU decode and O(edited path) updates left unsolved by the author himself |
| E8 | CPU sparse octree TSDF framework (supereight 2) | [supereight2 docs](https://supereight2.readthedocs.io/en/latest/), [ethz-mrl/supereight2](https://github.com/ethz-mrl/supereight2) | Integrating one 320×240 depth frame at 1 cm voxels: TSDF 16.9–25 ms per frame, multiresolution TSDF 17–37 ms (timing table in the docs; TBB-parallel, CPU) | SLAM mapping, not games: allocate along rays, 8³ blocks, marching cubes on demand. No memory figures and no edit-amplification numbers in the docs — it does not close the repository's gap of "no published edit amplification for a sparse SDF" | Evidence that a CPU octree SDF with local incremental updates runs in tens of ms per frame on commodity hardware — an existence proof, not a technique to import. Its block-level allocation maps onto the destruction fields' page table (read from the survey note on storage), which is already sparse per page |
| E9 | Paletted containers: per-section palette, bit-packed indices, single-value mode | [Minecraft Wiki: Chunk format](https://minecraft.wiki/w/Java_Edition_protocol/Chunk_format), [voxel.wiki](https://voxel.wiki/wiki/palettes) | No performance figures published (industry format, not a paper). Mechanism: each 16³ section stores indices into a per-section palette; a uniform section stores one value; small palettes pack 4–8 bits per entry; a growing palette spills to global ids | Decode = bit-unpack + table lookup, O(1); an edit may grow the palette and re-pack the section | Rivenfjord's discrete channels (blocky types, destruction ink) could use the same shape; for the continuous SDF channel a palette is meaningless. The single-value mode is already the engine's whole-channel uniform (`compress_uniform_channels`, as cited by prior-art T2); the missing step in between is a *few*-value palette, which only helps where the field quantises coarsely |
| E10 | Vector-quantised variable-bitrate neural fields (VQ-AD) | [NVIDIA Research](https://research.nvidia.com/labs/toronto-ai/vqad) | Hierarchical VQ latents decoding to fields including SDFs at chosen bitrates | Decode is a neural network evaluation — GPU. No CPU decode number published (I found none). Listed so the learned-codec area is marked checked beyond NeuralVDB (prior-art T17): still not usable on the weak machine's CPU | None on the hot path; at most an archive format where a GPU is guaranteed, which the authoritative server is not |

### Notes per method

**E1, the clipmap pyramid.** The part worth stealing is not the compression
ratio (heightmaps are far more coherent than a 3D SDF with caves) but the
*update structure*: each level is
`T_l = upsample(T_l−1) + R_l`, so generating a coarse level is one
interpolatory-subdivision pass plus a cheap residual, and the newly exposed
region is an L-shape around the viewer's path. In Rivenfjord terms: the
arrival loads 1 104 blocks of which 216 are LOD 0 (read from
paging-stream-miss-negative-cache's split in the R&D 5 README); the other 888
are today generated at their own stride from scratch. If each coarse block
were the 2:1 downsample of its eight (or sixty-four) fine neighbours — or of a
once-generated fine footprint — their generation cost drops to a gather-scale
fill. Two honest costs: the fine blocks must exist first (the LOD 0 ring
becomes the critical path), and the coarse values change meaning —
`variable_lod` benches and the transition goldens assume the generator's own
samples, so this needs its own acceptance rule, not the bit-identity bar.

**E2, interpolated density.** Minecraft's density functions are computed once
per cell (4 × 4 × 8 blocks in the vanilla configuration) and interpolated at
every block — the same shape as evaluating the graph's expensive nodes on a
lattice and interpolating. For a 16³ block the lattice overhead is ~125
samples of the graph against 4096; even at `ground_16_fbm`'s 112.9 µs the
lattice pass is ~3.4 µs (derived: 112.9 × 125/4096), plus an interpolation
pass over the output buffer. The failure mode is documented by the format
itself: the function was there and is being replaced ("removed in
26.4-snap5", quoted from the wiki page) — sampling "at a reduced resolution"
is exactly the trade Rivenfjord would be buying. A gated variant —
interpolate, and fall back to full evaluation only within k voxels of a sign
change of the interpolated field — bounds the error where the mesher looks.

**E3, zfp.** The relevant property is not the 2 GB/s (LZ4 already decodes a
block in 1.45 µs, which is ~2.8 GB/s for a 4 KiB block — derived: 4096 B /
1.4494 µs) but the *fixed bits per 4³ block* giving random access and
**write** access in compressed form. That is a middle ground the engine lacks
today: `VoxelBuffer` knows only "whole channel uniform" and "allocated"
(read from the prior-art note, `voxel_buffer.rs:133`, `:913`). A fixed-rate
SDF page could stay compressed while resident in the destruction fields, whose
2048-sample i16 pages are the memory question on K. No ratio for 16-bit SDF
data was found; the experiment below is the only honest way to get one.

**E4, segment tracing.** Read the tables, not the headline: the query count
falls 10–500× (derived: 22.87/0.09 = 254; 704.13/0.16 = 4401) while time falls
2–5× on the complex models and "limited or negative" on uniform-bound ones,
because the accurate local bound costs real work. The transferable idea for a
*generator* (not a ray marcher) is the cheap end of their spectrum: the "Ray"
variant — one bound for the whole segment — evaluated from the field's own
samples. A block-level analogue: sample the 8 corners of a block (they are
already gathered), take `L = max |Δd| / Δx` over its edges, and if all corners
share a sign and `L · half-diagonal` keeps the block's values off zero, skip
the voxel loop. That is interval arithmetic with a slope term, and it needs no
per-noise-kind constant — the repository's own range analysis is blind for 3D
OpenSimplex2 precisely because it asks for a global constant (read from
prior-art T16).

**E5, BONO and the case study.** This sharpens prior-art T12 rather than
repeating it: the same 2000 case study that measured BONO's win also measured
the span-space interval tree — the technique T12 quotes for its
"optimal Θ(k)" claim — executing *slower than everything but marching cubes*
on the noisy CFD volume, at five times the data in overhead. The lesson for
Rivenfjord's fBm terrain: prefer the dumb, cache-friendly min/max grouping
over any per-cell index. The 1992 speedup ("2 and 3 in some cases") is
consistent with the case study's 3.7× on CT data; both include structure
construction in the timing, which matters because the structure must be
rebuilt per gathered block — at 8³ granularity over a 16³ block that is 8
min/max reductions (derived), tens of nanoseconds each against the 26 µs
kernel it prunes.

**E6, HashDAG.** The design constraint that makes it work — nodes are
*appended*, never rewritten, and old versions stay valid — is what the
repository's replication and save paths would need if edits ever travel as
state instead of whole blocks. Its economics do not transfer to the SDF
channel (no repeated subtrees in a smooth field — measured in the five-tower
inventory), but they do transfer to any binary occupancy store the project
keeps (destruction tiles, blocky models, far-LOD presence). Note the
maintenance cost the paper admits: garbage collection of stale versions was
25 s unoptimized at 64k³ — a background cost K's single CPU would feel.

**E7, 64-trees.** The measured 0.62 bytes/voxel is for a dense-ish surface
model, not a narrow band; the SBS comparison in prior-art T1 got 4.1–24.6 MB
for comparable scenes with values included. The blog's honest self-assessment
("edits … quite a bit more complicated") is why it is not a candidate for the
editable volumes; it is a candidate for *static far content* if Rivenfjord
ever keeps it as occupancy rather than meshes.

**E8, supereight 2.** The docs' timing table (16.9–25 ms per integrated depth
frame, CPU, TBB) is the closest published per-frame number for an *editable*
CPU sparse SDF I found — it still says nothing about the cost of an edit that
splits a page, so the repository's gap (prior-art Gaps #1) remains open after
this study.

**E9, paletted containers.** Included as industry evidence that
*palette-per-section with a single-value mode* is the storage shape the
biggest voxel deployment settled on, and that its decode is a table lookup.
The Fjord's continuous channel gains nothing from it; the blocky and
destruction channels already have palettes of their own (blocky library ids,
`ink: Option<Box<[u8]>>` as cited by prior-art T9).

**E10, VQ-AD.** Checked so the programme does not re-explore it: decode is a
neural forward pass; the paper measures on GPU hardware and I found no CPU
decode figure. Prior-art T17 (NeuralVDB, 9.6× slower than trilinear at random
access, GPU) remains the state of the learned-codec evidence.

### Checked, no usable number found

- **Distant Horizons** (Minecraft far-LOD mod): LODs live in a SQLite cache
  per dimension (quoted from the [Retro fork's docs](https://github.com/R-Besson/DistantHorizonsRetro));
  the advertised "256+ chunk render distance" is marketing text on
  [CurseForge](https://www.curseforge.com/minecraft/mc-mods/distant-horizons).
  No published ms-per-chunk, memory or decode figure. The idea it embodies —
  far LOD as a separately cached compressed dataset that never runs the full
  generator — is E1's argument in industry form.
- **Analytic heightfield distance** (iq, [terrain marching](https://www.iquilezles.org/www/articles/terrainmarching/terrainmarching.htm)):
  the construction (heightfield intersected analytically between two samples,
  step grows with distance) is ray marching, and the article publishes no
  timing. Nothing with a CPU number was found for "SDF of a heightfield"
  beyond the repository's own column fill, which prior-art's Gaps section
  already notes is cheaper than anything published.
- **"Encoding Occupancy in Memory Location"** (CGF 2025): found, abstract
  only; Wiley blocked the full text (HTTP 403) and no preprint surfaced.
- **Supereight 2's paper PDF**: the arXiv identifiers offered by search
  engines for it resolved to unrelated papers twice (renewal processes,
  supernova flows) — the docs and repository were used instead, as the more
  primary source for its numbers.
- **BONO's own 1992 tables**: the ACM PDF is paywalled; its abstract-level
  claim is quoted as such and the 2000 case study (read in full) carries the
  measured numbers.

## Ideas to test

At most five, each with the smallest experiment that would decide it against
the measured costs. None of these has been built; each names the number it
must beat and how correctness is judged.

1. **Gated lattice fill for the graph generator (E2).** Fill one 16³ block
   where every graph node runs on a 5×5×5 lattice and the voxels get a
   trilinear interpolation, except within a shell of k voxels around the
   interpolated sign change, where the full graph runs. Decides against
   `graph/single/ground_16_fbm` 112.9 µs and `generators/simple_noise_16`
   52.7 µs: if the gated fill lands under ~40 µs on the fbm block with zero
   sign flips inside the shell at Bit16, it is worth a block-oracle round;
   if the shell covers more than a third of the block on the Fjord's band,
   drop. Smallest form: one bench binary, two arms, the oracle of
   silicon-fjord-column-lanes reused for sign agreement.
2. **Block-local Lipschitz skip (E4's cheap end).** During the gather of a
   block (already 15.7 µs), take the max finite-difference slope over the 8
   gathered corners; skip the generator's voxel loop when the corner signs
   agree and `L · half-diagonal` cannot reach zero. Decides against
   `generators/parts/fjord_noise_16` 22.8 µs: measure the skip's hit rate
   over the arrival's 1 056 in-band blocks — it must clear more than the
   327 blocks the constant fill already takes (both read from the R&D 5
   README) for the added corner arithmetic to pay. Smallest form: count
   skippable blocks offline over a saved arrival footprint, then one bench
   arm.
3. **Per-8³ min/max pyramid in the mesher scan (E5).** Build 8 min/max words
   while the padded block is gathered; the regular kernel and the six
   transition passes test a group's words before its 64 cells. Decides
   against `transvoxel/regular/sphere_16` 26 µs and the 13.94 µs of
   transition passes on a surface-free block: the pyramid build must cost
   under ~1 µs and the skipped kernel under ~18 µs on the sphere block to
   beat silicon-sign-words-skip's estimate (17.8–21.4 µs) on the same
   target; identity of the output arrays is the correctness bar, plus a
   noisy-fBm block added to the bench because the case study's warning is
   exactly about noisy content. Smallest form: one modified kernel behind a
   bench switch, run against the existing goldens.
4. **Coarse blocks derived from fine ones (E1).** On one (x, z) footprint of
   the demo, generate the LOD 0 blocks once and produce the LOD 1 blocks by
   2:1 downsampling instead of sampling the Fjord at stride 2. Decides
   against the arrival's load task: the 888 non-zero-LOD blocks cost a fill
   plus reads (the whole-buffer fill is 67.6 ns as measured; even with eight
   child reads and averaging, budget ~2–5 µs against 30 µs of generation).
   The decisive measurement is correctness economics, not speed: max
   abs deviation of the derived coarse block from the generator's own
   stride-2 samples, and whether the transition passes against a
   derived coarse neighbour stay within the mesher's existing margins. If
   the deviation changes any meshed vertex, the idea needs its own
   acceptance rule and stops being a drop-in. Smallest form: one bench that
   writes both coarse blocks to two buffers and diffs them.
5. **Fixed-rate 4³ quantised codec for region files (E3).** Quantise each
   16³ Bit16 SDF block into 4³ groups at a fixed budget of 8 and 12 bits per
   value (the zfp transform or even plain group quantisation + LZ4), and
   measure bytes per block and decode µs against today's
   `serialize+compress_lz4` 4.97 µs / `decompress+deserialize_lz4` 1.45 µs.
   Decides whether the arrival's 1 104 block reads shrink enough to matter
   on a seeking drive and whether resident compressed pages are viable for
   the 2 GB budget: the error bound per value must stay inside the mesher's
   existing margin (the transvoxel parity goldens decide). Smallest form:
   an offline script over saved demo blocks — no engine change — reporting
   bytes, µs, and max abs error; the codec enters the tree only if it beats
   LZ4's ratio at under twice its decode time.

## Sources

- Losasso, Hoppe 2004: [Geometry Clipmaps](https://hhoppe.com/geomclipmap.pdf) (read in full as text)
- Lindstrom et al.: [zfp introduction](https://zfp.readthedocs.io/en/release1.0.1/introduction.html), [LLNL: compression ratio and quality](https://computing.llnl.gov/projects/zfp/zfp-compression-ratio-and-quality), [llnl/zfp](https://github.com/llnl/ZFP)
- Galin, Guérin, Paris, Peytavie 2020: [Segment Tracing Using Local Lipschitz Bounds](https://hal.science/hal-02507361v1/preview/lipschitz-author-version.pdf), [publisher page](https://onlinelibrary.wiley.com/doi/10.1111/cgf.13951) (read in full as text)
- Wilhelms, Van Gelder 1992: [Octrees for Faster Isosurface Generation](https://dl.acm.org/doi/10.1145/130881.130882) (abstract-level claim; PDF paywalled)
- Sutton, Hansen 2000: [A Case Study of Isosurface Extraction Algorithm Performance](https://www.osti.gov/servlets/purl/15006491) (read in full as text)
- Sutton, Hansen: [Accelerated Isosurface Extraction in Time-Varying Fields](https://collections.lib.utah.edu/dl_files/23/88/2388696a0aa59003e12e7ba6bb32097c5108c852.pdf) (link dead at reading; cited unverified)
- Careil, Billeter, Eisemann 2020: [Interactively Modifying Compressed Sparse Voxel Representations](https://graphics.tudelft.nl/Publications-new/2020/CBE20/ModifyingCompressedVoxels-main.pdf) (via the [Internet Archive](https://web.archive.org/); read in full as text), [code](https://github.com/Phyronnaz/HashDAG)
- Molenaar et al. 2023: [Editing Compressed High-resolution Voxel Scenes with Attributes](https://doi.org/10.1111/cgf.14757) (Wiley 403; abstract only)
- Careil et al. 2025: [Encoding Occupancy in Memory Location](https://doi.org/10.1111/cgf.70292) (abstract only)
- dubiousconst282 2024: [A guide to fast voxel ray tracing using sparse 64-trees](https://dubiousconst282.github.io/2024/10/03/voxel-ray-tracing) (read in full)
- supereight 2: [documentation](https://supereight2.readthedocs.io/en/latest/), [ethz-mrl/supereight2](https://github.com/ethz-mrl/supereight2)
- Minecraft Wiki: [Density function](https://minecraft.wiki/w/Density_function), [Java Edition protocol/Chunk format](https://minecraft.wiki/w/Java_Edition_protocol/Chunk_format); voxel.wiki: [Palette Storage](https://voxel.wiki/wiki/palettes)
- NVIDIA Research: [Variable Bitrate Neural Fields (VQ-AD)](https://research.nvidia.com/labs/toronto-ai/vqad)
- Inigo Quilez: [Terrain marching](https://www.iquilezles.org/www/articles/terrainmarching/terrainmarching.htm) (read; no numbers)
- R-Besson/DistantHorizonsRetro: [fork documentation](https://github.com/R-Besson/DistantHorizonsRetro); CurseForge: [Distant Horizons](https://www.curseforge.com/minecraft/mc-mods/distant-horizons)
