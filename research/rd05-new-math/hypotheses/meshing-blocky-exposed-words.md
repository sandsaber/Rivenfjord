# meshing-blocky-exposed-words — the blocky mesher visits only the voxels that have a face: a six-neighbour erosion of the modelled set in Y-column words

Branch `poc_new_math_formula` at `97a074e5`, written on 2026-12-25.

Nothing was built or run for this note: no cargo, no Godot, no script of the
repository. Numbers are **counted** (read from the code, `path:line`), quoted
(a document, with its reference) or *estimate* (arithmetic on those with a
stated price). One number that the hypothesis stands or falls on is known to
nobody yet — how many voxels of the bench's block are modelled and fully
occluded — and the experiment prints it first.

Paths are from the root of the repository unless they start with `rust/`.

## Claim

`generate_mesh_tinted` visits every interior voxel of the padded block — 16³ =
4 096 — and for each one that has a model reads its six neighbours and runs
`is_face_visible` six times before it knows whether the voxel emits anything
(`rust/voxel-core/src/meshers/blocky/mesher.rs:476-517`). A voxel whose six
neighbours cull it emits nothing at all: no side, no fluid, no inside surface
(`mesher.rs:505-653`).

For a library whose modelled voxels cull each other on every side — every
library of opaque cubes, the bench's `solid_cube_library` among them — do
this instead:

1. one pass over the padded block writes, for each of the 18 × 18 Y-columns,
   an 18-bit word of "is a culling model" (the form of
   `rust/voxel-core/src/meshers/cubes/packed.rs:6-58`);
2. erode that set by its six neighbours with shifts and ANDs of neighbour
   words;
3. visit, in the original `(z, x, y)` order and with the body unchanged, only
   the voxels that are modelled and not eroded.

The arrays are bit for bit those of today. The work of the scan becomes
proportional to the voxels that have a face, not to the block.

## Derivation

### What the loop does today (counted)

| Fact | Where |
|---|---|
| `for z, x, y in min..max` with `min = 1`, `max = size - 1`: 4 096 iterations; the padded block is 18³ = 5 832 voxels. | `mesher.rs:456-478` |
| A voxel is skipped when `voxel_id == AIR_ID \|\| !library.has_model(id)`; `has_model` is `id < models.len()`. | `mesher.rs:482-485`; `rust/voxel-core/src/meshers/blocky/baked_library.rs:492-494` |
| A modelled voxel: for each of the six sides not empty in the model, one `read_voxel` and one `is_face_visible`. | `mesher.rs:505-517` |
| `is_face_visible`: a bound, then `other.empty \|\| other.transparency_index > vt.transparency_index \|\| !other.culls_neighbors`, then the side patterns; an id outside the library is air. | `mesher.rs:86-131` |
| A visible side costs up to eight reads of ambient occlusion and pushes 4 vertices of 64 B and 6 indices. | `mesher.rs:147-185`, `:562-621` |
| Fluids and "inside" surfaces are emitted from a voxel whatever its neighbours. | `mesher.rs:532-557`, `:623-653` |
| A cube of `make_cube_model` culls its neighbours and has sides only; `solid_cube_library` is air plus one such cube a colour, one indexed material. | `rust/voxel-core/src/meshers/blocky/bake.rs:872-946`, `:948-962` |
| The bench meshes the fjord's block `(-128, 0, -32)` at level 0 with that library: `meshers/blocky/lodge_library`, **59.807 µs** median on this machine, 10.25 ns a padded voxel. | `rust/voxel-core/benches/meshers_bench.rs:80`, `:101-123`, `:149-169` |
| The C++ reference walks every voxel and tests six neighbours the same way. | `voxel_mesher_blocky.cpp:134-173` at the pinned revision |

### The skip rule

Let **C** be the set of model ids that are: in the library, not empty,
`culls_neighbors`, without a fluid, and without an inside surface (every
`surfaces[i].positions` empty for `i < surface_count`). Let the library be
**pairwise culling** when for all `a, b` in C and all six sides
`is_face_visible(library, models[a], b, side)` is false — a check the bake
makes once with the mesher's own function, |C|² × 6 calls (2 166 for the
bench's 19 cubes).

A voxel `v` with `id(v)` in C and all six neighbours in C: every side is
either empty in the model or invisible (`is_face_visible` false by the
pairwise rule), so `visible_sides_mask = 0`; no fluid; no inside surface.
The body pushes nothing and keeps no state: `index_offset` is
`arrays.positions.len()` at each use. Skipping it changes nothing.

```
visit(v) = modelled(v) ∧ ¬( id(v) ∈ C ∧ ⋀ n ∈ N₆(v) : id(n) ∈ C )
```

Modelled voxels outside C (a shape that does not cull, a fluid, a model with
an inside surface) are always visited. A library that is not pairwise
culling, or has no such C, keeps today's loop.

### The words

Y is the innermost axis of the type buffer (`mesher.rs:456-457`, ZXY), so a
column `(x, z)` is 18 contiguous ids and its 18 bits fit one `u32`: 324
words `w[z][x]`. Bit `y` of `w[z][x]` is `id(x, y, z) ∈ C`.

```
e[z][x] = w[z][x] & (w[z][x] << 1) & (w[z][x] >> 1)       // y-1 and y+1
        & w[z][x - 1] & w[z][x + 1] & w[z - 1][x] & w[z + 1][x]
visit[z][x] = m[z][x] & ~e[z][x] & 0x1FFFE                 // bits 1..=16: the interior
```

with `m` the same words for "modelled". Bits 1 to 16 have all their
neighbours inside the 18-bit word or in a neighbouring column, because the
columns run 0 to 17. The main loop becomes: for `z in 1..17`, `x in 1..17`,
`bits = visit[z][x]`, and while `bits != 0`, `y = trailing_zeros(bits)`,
`bits &= bits - 1`, the unchanged body. The order of voxels — and of every
vertex and index — is today's.

The pass that writes `w` and `m` touches the 5 832 voxels that today's loop
touches to reject most of them; it replaces that walk, it does not add one.

## Cost model

Prices are *estimates*; the counts are from the table.

**Now.** 5 832 iterations; the air ones cost a load and two compares; each
modelled voxel costs six neighbour reads and six `is_face_visible` — each a
bound and two or three dependent loads from `models[id]` (`baked_library.rs:337-358`)
— before anything is emitted: *estimate* 12–24 ns. For `M` modelled voxels
of which `O` are fully occluded, the scan spends `O × (12–24 ns)` on voxels
that emit nothing.

**After.** The word pass: 5 832 loads, a table lookup in a byte table of the
library's size, a shift and an OR: *estimate* 0.5–0.7 ns a voxel more than
today's walk, 3–4 µs a block. The erosion: 324 columns × about 12 operations
+ two 256-bit masks: 0.2 µs. The body runs on `M − O` voxels as today.

**Saving = `O × (12–24 ns)` − 3–4 µs.** Worked on the bench's 59.807 µs:

| composition of the block (invented; the bench prints none) | M | O | saved | share |
|---|---:|---:|---:|---:|
| ground with its surface at mid-height | 2 048 | 1 792 | 17.5–39.0 µs | 29–65 % |
| broken ground | 2 500 | 1 000 | 8–21 µs | 13–35 % |
| very broken | 2 000 | 300 | −0.4–3.2 µs | −1–5 % |

So the hypothesis holds if the bench's block has roughly 600 or more fully
occluded modelled voxels, and loses below about 300. That count is the first
number of the experiment.

**On a frame.** A blocky terrain has no LOD passes, so the mesher is the
worker's whole block; at the confirm threshold of −15 % (50.8 µs a block) a
worker thread meshes 16 667 / 50.8 = 328 blocks a frame instead of
16 667 / 59.8 = 278 (**+18 %**). In K's demo the mesher is not on the path
(the fjord is transvoxel); the gain is for `VoxelTerrainBlocky` games, whose
edit remeshes 16³ blocks on every stroke.

## Experiment

**Measure first, change nothing.**

1. In `bench_blocky` (`meshers_bench.rs:149-169`), before the timed closure,
   print one line from a small counting helper in `blocky/mesher.rs` that
   walks the bench's type buffer with the bench's library: visited, modelled
   `M`, and modelled voxels whose six neighbours are in a pairwise-culling C
   — `O`. It is about forty lines and changes no production path.
2. From `rust/`:
   `cargo bench -p voxel-core --bench meshers_bench -- 'meshers/blocky' --noplot`
   and read the line.

| `O` | Verdict |
|---|---|
| ≥ 600 | confirmed: there is 7–14 µs to take before the pass's cost |
| 300–600 | marginal: at most 3–7 µs net; not worth the code unless `O` is at the top |
| < 300 | refuted for this block; the words cost more than they save |

**Then implement** (the bake-time pairwise check and the flag on
`BakedLibrary`; the two words, the erosion and the bit loop in
`generate_mesh_tinted`, behind the flag, with the old loop as the fallback).

3. Same command. Confirm if `lodge_library` ≤ 50.8 µs (−15 %); refute if
   > 56.8 µs (−5 %).
4. A second fixture with a known `O` — a block half filled with one cube —
   as `meshers/blocky/half_solid`: confirm if it loses ≥ 40 %.

## Correctness

Same bits: the visited voxels run the unchanged body in the original order,
and the skipped ones push nothing (the skip rule above).

- Tests by name (`rust/voxel-core/src/meshers/blocky/mesher.rs`):
  `generate_mesh_single_solid_block_emits_all_six_faces`,
  `generate_mesh_two_adjacent_cubes_cull_shared_face`,
  `generate_mesh_ao_darkens_occluded_corners`,
  `generate_mesh_air_only_produces_nothing`,
  `fluid_quad_keeps_upstream_flow_winding_and_has_no_mesh_collision`,
  `fluid_surface_agrees_on_both_sides_of_a_block_boundary`,
  `visibility_helpers_basic`;
- `rust/voxel-core/tests/parity_suite.rs` (the blocky parity against the C++
  goldens);
- a new test that pins this change: 1 000 seeded random 18³ type blocks over
  (a) the 19-cube library and (b) a mixed library — a non-culling shape, a
  fluid, a model with an inside surface — built by the old loop and the new,
  every `BlockyArrays` field of every material compared by `to_bits`, and
  the collision arrays with `collision_hint`; (b) exercises the "always
  visited" branch and a library that fails the pairwise check;
- a test that the bake-time check rejects a library in which one pair is
  visible (two cubes of different transparency), so the fallback is taken;
- Godot: `rust/voxel-gdext/smoke_test` `blocky_parity.tscn` (cube tiles
  through the terrain, AO, rays against collision boxes), run by the driver.

`AGENTS.md`: no noise, no class hierarchy, no `unsafe` — shifts and ANDs on
`u32` are plain Rust.

## Prior art

- **The reference**, pinned revision `44ef4bf1e9914fed7c02b5577c494ff11342d2d2`
  (`rust/voxel-gdext/api/port_status.json`), read on 2026-12-25:
  `meshers/blocky/voxel_mesher_blocky.cpp:134-173` walks every voxel and
  tests six neighbours. No prefilter.
- **The repository's own cubes mesher:** `cubes/packed.rs` packs Y columns
  into two bit planes and finds the faces by XOR and shifts, adapted from
  [binary-greedy-meshing](https://github.com/cgerikj/binary-greedy-meshing)
  (`research/rd04-2b-packed/README.md:29-39`); it feeds a greedy merge whose
  scalar path stays the default because fragmented blocks lose
  (`:3-8`, `:53`). The column words and the shift algebra here are that
  technique. Different: the words here are an eroded **visit mask** for a
  culling mesher whose body and output order stay untouched, and the
  bake-time pairwise check that makes the skip exact for a library rather
  than a heuristic.
- **Lysenko, 2012** (`research/rd05-new-math/survey/prior-art.md`, T11):
  bitmask greedy meshing for blocky content; the gain there is in merging,
  not in the walk.
- No published timing of a voxel-visit prefilter for a model-library blocky
  mesher was found by my searches; none was searched for beyond the two
  queries listed for the regular kernel, so this is "not found", not "none".

## Not verified

- `M` and `O` of the bench's block: the experiment prints them; the table's
  compositions are invented.
- 12–24 ns a modelled voxel: from the count of loads, not from a profile;
  no profile of the blocky mesher exists on any machine
  (`research/rd05-new-math/survey/meshing.md`, "What is missing", 2 and 8).
- Whether the side-pattern occlusion of the bake makes two full-quad cubes
  with different tiles pairwise culling: not read in `bake.rs`; the bake-time
  check decides it per library, and a library that fails keeps today's loop.
- The vertex count of the bench's block (`> 1000`, `meshers_bench.rs:158-161`):
  the exact figure is printed by nothing.
- A phone: no figure of the blocky mesher on any ARM device.

## Screening

Skeptic's review, 2026-12-25, branch `poc_new_math_formula` at `97a074e5`.
Nothing of the repository's code was built or run: no cargo, no Godot, no
script of the repository, and no file of it changed but this note. Every
number below is from two models written for this review in
`/tmp/skeptic_blocky/`, outside the tree. Both are **independent
re-implementations, not the repository's code**, and say so in their headers.

- **The generator** (`fnl2d.py`, `fjord_port.py`, `block.py`, `dump_ids.py`):
  the 2D OpenSimplex2 sample of the vendored crate and the scalar `Fjord`
  column, every operation in f32. Checked against the repository's own data:
  `python3 -I fnl2d.py <repo>` prints `golden 2D OpenSimplex2 seed 42 f 0.06:
  32/32 values in the same bits` (`rust/voxel-core/tests/golden/
  fastnoise_lite_cpp.txt`); `python3 fjord_port.py rust/vendor/fastnoise-lite/
  src/lib.rs` holds the assertions of `home_pad_overlooks_water_and_a_ridge`
  (three seeds) and of `trail_leads_through_a_dry_gallery_to_a_skylight`
  (`trail walk: 97/97 steps hold`).
- **The mesher** (`model.c`): `generate_mesh_tinted` as the bench runs it —
  air plus 19 full cubes, AO on, no tint, no collision, the same neighbour
  tables, the same per-voxel loads and branches, Rust's `Vec` growth (double,
  minimum 4, glibc `realloc`), `BakedModel` at 1552 B — today's loop and the
  hypothesis' loop, each also with the emission left out (the walk alone).
  Built `clang -O3 -std=gnu11` (once `-O2`, once gcc), run as `taskset -c 2
  nice -n 19 ./model <blocks>`, 9 batches of 1000 builds, medians. The two
  loops give identical arrays on every block (`outputs identical`), which is
  the skip rule checked on the bench's cave block, a solid, a half and an
  empty one.

### Objections

1. **The walk is a sixth of the build, and a buried voxel costs half to a
   quarter of the model's price.** The model's old loop takes the bench's
   block in 60.7–64.5 µs against the base's 59.524 / 59.807 / 60.261 µs
   (1.5–8 % apart), so its split is credible on this machine. A buried voxel
   costs **6.0–6.6 ns** there (all-solid 18³: 26.1–28.8 µs for 4 096, less
   the 1.2–1.9 µs of the empty walk), not 12–24 ns. The whole visibility walk
   of the bench's block is **9.0–9.2 µs = 15 %** of it. The other **85 %**,
   52–53 µs, is the emission of the 968 faces — 54 ns a face, 280 B pushed
   into six arrays that start empty on every build (`mesher.rs:592-609`,
   `bake.rs:940`, `mesh_block_task.rs:535`) — and the change leaves every
   byte of it. (The `expectedGain` line also normalises by 5 832 voxels; the
   loop makes 4 096 iterations, `mesher.rs:476-478` — 14.6 ns one, as the
   note's own table has it.)
2. **`M` and `O` are no longer unknown, and `O` was never what decides.**
   `python3 block.py <lib.rs>` on the bench's block (origin `(-129, -1, -33)`,
   seed 731): modelled **2 496**, buried **1 872**, exposed 624, faces
   **968** — 3 872 vertices, which agrees with the bench's
   `vertices > 1000` (`meshers_bench.rs:158-161`); by exposed sides
   `{0: 1872, 1: 377, 2: 158, 3: 81, 4: 8}`. The block is the floor of the
   gallery under its roof (65 columns solid through all 18 voxels, 1 210 air
   voxels below the top of their column). The hypothesis' first row (M 2 048,
   O 1 792) was close and its gate `O ≥ 600` passes — but a terrain block
   always has about three quarters of its matter buried, so that gate could
   not fail; the number that decides is the price of objection 1.
3. **A library-wide pairwise flag is the wrong gate, and its bake check is
   quadratic.** (a) One model that does not cover a whole side switches the
   whole library back: for a full cube against a shorter cube — which
   `make_cube_model` keeps `culls_neighbors` on purpose, `bake.rs:878-883` —
   `is_face_visible` is true on the four lateral sides, because the bake's
   patterns differ and the shorter side does not occlude the full one
   (`bake.rs:774-795`, `mesher.rs:99-109`; `python3 -I slab_pair.py` prints
   `full against short: visible on ['+X', '-X', '-Z', '+Z']`). A slab, a
   stair or a carpet beside the cubes is the ordinary Minecraft-like
   library, and it never takes the fast path. (b) The check is |C|² × 6 calls
   of `is_face_visible` at every bake (`rust/voxel-gdext/src/meshers.rs:
   1757-1776`, `blocky_types.rs:1083`): 2 166 for the bench, 6 × 10⁸ for
   10 000 models, 2.6 × 10¹⁰ at `MAX_MODELS` = 65 536 (`baked_library.rs:18`).
   (c) It is not needed: the bake already dedups patterns by bitmap
   (`bake.rs:732-745`) and marks full sides (`bake.rs:724-730`), so "opaque
   full cube" is a class of one model, and such a class is mutually culling
   by construction.
4. **No gate on the block's size.** The words and the mask `0x1FFFE` are for
   an 18-voxel column in one `u32`. `generate_mesh_tinted` takes any
   `block_size` from 2 up on each axis (`mesher.rs:451-454`), and
   `VoxelMesherBlocky.build_mesh` hands it whatever `VoxelBuffer` a script
   passes (`rust/voxel-gdext/src/meshers.rs:1038`). A 32³ buffer there is a
   34-bit column: a shift past 31 is a panic in a debug build — and
   `cargo test` is one — and a wrong mask in a release one. The claim's
   "иначе — прежний цикл" covers libraries only.
5. **Where it loses.** A block with nothing buried pays the pass for nothing:
   the empty 18³ block goes from 1.3–2.0 µs to 2.6–3.8 µs (+40…+186 % over
   the four builds), and the mesh task calls `mesher.build` on every block,
   uniform or not (`mesh_block_task.rs:535-545`). A solid one goes from
   26–29 µs to 2.6 µs. The bench's block is between the two and gains; the
   "very broken" row of the note loses.
6. **The bench leaves out the collision a terrain asks for.**
   `MesherInput::new` sets `collision_hint: false` (`voxel_mesher.rs:71-81`),
   so the 59.8 µs carry no collision arrays (`mesher.rs:610-619`); with them
   the faces cost more, the walk is the same, and the same gain in µs is a
   smaller share. Not modelled.
7. **A lever of the same size is next to it, and the survey names it.** With
   today's loop and the six arrays reserved to their final size before the
   walk, the model takes the bench's block at **−20.0…−20.3 %** — as much as
   the visit mask — and with both at **−42…−43 %**. Pooling those arrays is
   the survey's own first step for this mesher
   (`research/rd05-new-math/survey/meshing.md:523-524`). The hypothesis takes
   the costlier of two equal levers and overstates it two to three times.
8. **Step 1 of the experiment measures the composition, not the price.**
   Counting `M` and `O` answers a question whose answer is a property of
   terrain (objection 2); the number the note itself lists as "not verified"
   — 12–24 ns, from a count of loads — is the one that decides, and two
   synthetic blocks measure it with today's code and no change to production
   (Decisive experiment).
9. **The correctness bar is right; its list has holes; nothing of `AGENTS.md`
   is broken silently.** Bit-identical arrays on random blocks is the right
   bar, since the visited voxels run the same operations in the same order,
   and with that the blocky parity goldens and `blocky_parity.tscn` hold by
   themselves. The proposed test does not reach: a column taller than a word
   and a `block_size.y` of 2 or 3; `T = u8` and the narrowed channel
   (`builtin.rs:917-932`); the tint on; ids outside the library; cubes that
   share a transparency index other than 0. No `unsafe` is involved (shifts
   and ANDs on `u32`), the logic stays in `voxel-core`, the output is
   unchanged. Two things to keep: the shift gate of objection 4, and the
   counts of step 1 taken in the bench itself, so that no `pub` helper
   enters `blocky/mesher.rs`.
10. **Checked, and not a break.** Memory: 324 words × three arrays × 4 B
    ≈ 3.9 KB on the worker's stack per build, no heap. Block seams: the
    one-voxel padding gives every interior voxel its six neighbours
    (`mesher.rs:31`, `:459-461`), and the bench's block has matter in 1 277
    of the 1 736 shell voxels, so the model's identical outputs cover a
    shell that is not air. LOD: the blocky mesher has none (`supports_lod`
    is false, `builtin.rs:1020-1022`) and `append_skirts` is called from its
    own tests only (`lod_skirts.rs:444-498`). Main thread and I/O: nothing
    new on either, apart from the bake check of objection 3.

### Gain estimate

Model, this machine (AMD Ryzen AI Max+ 395, Zen 5), the bench's block
(M 2 496, O 1 872, 968 faces), nine batches of 1 000 builds, medians:

| build of the model | old loop | visit mask | change |
|---|---:|---:|---:|
| clang -O3, seven runs | 60.7–64.5 µs | 47.7–48.6 µs | −20.7…−25.3 % |
| clang -O2 | 65.9 µs | 49.3 µs | −25.1 % |
| gcc -O3 | 65.5 µs | 52.1 µs | −20.4 % |
| gcc -O2 | 73.1 µs | 56.5 µs | −22.8 % |
| the walk alone, clang -O3 | 9.0–9.2 µs | 4.8–5.0 µs | −44…−48 % |

Other blocks, clang -O3: half solid (M 2 048, O 1 792, 256 faces) 18.2–20.8 →
9.6–10.1 µs (−47…−53 %); solid −90…−91 %; empty +40…+78 %.

**On the Rust base of 59.807 µs the model gives 45–48 µs; with the
arithmetic's lower end, 45–51 µs — a gain of 9–15 µs a block (−20 % ± 5).**
The hypothesis says 19.5–41 µs (−33…−68 %). By plain arithmetic — O × 6.0…6.6
ns = 11.2–12.4 µs, plus the 1 600 air iterations the pass replaces (≈ 0.5 µs),
less the pass (0.8–2.5 µs over an empty walk) — it is 9–12 µs, −15…−20 %; the
model measures 13–16 µs, the difference being the rest of the body that a
buried voxel still runs today (`mesher.rs:519-557`, `:563-567`, `:624-627`)
and better predicted branches over 624 visits instead of 4 096. The truth is
between them. A worker then meshes 16 667 / 47.8 = 348 blocks a frame against
278 (**+25 %**, not +18 % at the threshold and not the +50…+210 % the claimed
range implies).

Not verified: the split inside the Rust build (the C model matches its
total, not its parts); a build with collision on; any other machine — the M5
Pro's 57.27 µs (`survey/meshing.md:320`) is another microarchitecture, and
there is no figure for a phone.

### Prior art

- **binary-greedy-meshing** ([cgerikj](https://github.com/cgerikj/binary-greedy-meshing),
  README read on 2026-12-25): "A 64x64 array of 64-bit integers is generated
  where 0 means air and 1 means an opaque voxel"; "Bitwise operations are
  used to cull 64 faces at a time"; "The masks from step 2 are iterated for
  each face". A bit-parallel occupancy whose set bits are the only cells
  visited is published, for a world of opaque and air; the repository's
  `cubes/packed.rs` is that technique. The hypothesis' mask is the complement
  of its face masks — the interior instead of the boundary — chosen to keep
  a library mesher's body and order of output.
- **Sodium** (CaffeineMC),
  [`BlockOcclusionCache.java`](https://github.com/CaffeineMC/sodium/blob/mc1.21.1-0.6.13/common/src/main/java/net/caffeinemc/mods/sodium/client/render/chunk/compile/pipeline/BlockOcclusionCache.java)
  at `mc1.21.1-0.6.13` (read with `gh api`): `shouldDrawSide` hides a face
  without a shape test when "both blocks use a full-cube cull shape"
  (`selfShape == Shapes.block() && otherShape == Shapes.block()`): the full
  cube is a class of a model, read per model, not a property of a library.
  That is the gate the rework proposes.
- **Upstream**: [Zylann/godot_voxel #150](https://github.com/Zylann/godot_voxel/issues/150),
  2020-06-15 (read with `gh api`): "more or less fancy mesh batching, with
  some extra effort to still cull faces of non-cube shapes. There is no
  greedy meshing". No prefilter of buried voxels there, as the hypothesis
  says of the pinned revision.
- **Survey**: T10 (Teardown's bit-packed occupancy with mip levels,
  `survey/prior-art.md:72`) is the same family at the scale of octants; T11
  (`:78`) is Lysenko's culled and greedy meshing.
- **Novelty**: seven searches found no published timing of a visit prefilter
  for a model-library blocky mesher, and none that says it cannot be done —
  "not found", as the note says. The technique is not new; what is new here
  is an exact per-library class with a bit-identical output. That is an
  engineering adaptation, and it should be sold as one.

### Decisive experiment

1. **Measure the price first; change nothing in production.** In
   `bench_blocky` (`rust/voxel-core/benches/meshers_bench.rs:149-169`):
   (a) count from `voxels`, which holds the whole block — modelled, buried
   (six matter neighbours), exposed faces — and print them; expected
   **2 496 / 1 872 / 968**. If they differ by more than a few dozen (42
   interior voxels lie within 0.031 of zero, 19 of them stored as 0), my port
   is wrong and this review's composition with it.
   (b) Add two fixtures with the same library: `meshers/blocky/solid` (every
   voxel of the 18³ buffer a cube) and `meshers/blocky/air` (none). The
   hypothesis' command, three times as the base is taken:
   `cargo bench -p voxel-core --bench meshers_bench -- 'meshers/blocky' --noplot`.
   Read `p = (t_solid − t_air) / 4096`; the model expects t_solid ≈ 25–28 µs
   and t_air ≈ 1.4–1.9 µs, so **p ≈ 6 ns**. `p ≥ 6 ns`: implement (the
   arithmetic gives −15…−18 %, the model −20…−25 %). `p ≤ 3 ns`: drop (−6…−9 %
   by the arithmetic). Between: only together with the reservation of
   objection 7.
2. **Then the reworked version** (Verdict). The hypothesis' thresholds stand,
   and they stand clear of the noise (the base's three runs span 1.2 %):
   confirm `lodge_library ≤ 50.8 µs`, refute `> 56.8 µs`. The model puts it
   at 45–48 µs; a result over 54 would say that the Rust build's walk is
   cheaper than the C model's.
3. **Against the other lever, not instead of it.** Pool or reserve the six
   arrays in the same bench (the survey's item 8): the model gives −20 % for
   it alone and −42 % with the mask. The mask's worth is what it adds on top
   of that.

### Verdict

**Rework.** The idea holds: the skip rule is exact (the model's two loops
give identical arrays on four blocks), the bench's block has 1 872 buried
voxels, and the model clears the −15 % threshold on it with a margin. What
does not hold is the size (−20 % ± 5, not −33…−68 %), the gate (a class of one
model, not a flag of a library, and no quadratic bake check), the missing
gates on the block's size, and the first step of the experiment (the price of
a buried voxel, not the count of them).

**The changed version to try.** Keep the words and the erosion; change four
things.

- The gate is a class of one model, fixed at bake from what the bake already
  has: not empty, `culls_neighbors`, no fluid, no inside geometry,
  `full_sides_mask | empty_sides_mask == 0x3F`, and one transparency index
  (0 unless the library says otherwise). Such a class is mutually culling by
  construction (`mesher.rs:87-109` with the one full pattern of
  `bake.rs:732-745`), so a slab, leaves, glass or a mesh beside the cubes
  no longer switches the library off, and the |C|² × 6 check becomes a test
  of that property instead of a cost of every bake.
- The words are taken only when the column fits one `u32` (`block_size.y`
  ≤ 32) and `sx × sz` is small enough for the stack; every other size keeps
  today's loop.
- The gain is quoted as −20 % ± 5 on the bench's block, and read next to the
  pooling or reservation of the output arrays, which the survey already asks
  for and which the model puts at the same size.
- The experiment begins with the all-solid and all-air fixtures, which give
  the price of a buried voxel with today's code.
