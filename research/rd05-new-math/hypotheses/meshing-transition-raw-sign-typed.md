# meshing-transition-raw-sign-typed — the six transition passes of a variable-LOD block: raw signs on a typed input, one reset of the visited cells, the reference's return on an empty regular mesh

Branch `poc_new_math_formula` at `97a074e5`, written on 2026-12-25.

Nothing was built or run for this note: no cargo, no Godot, no script of the
repository. What is here is of three kinds, and each number says which:

- **counted** — read from the code, with `path:line`;
- *estimate* — arithmetic on counted numbers with a stated price per
  operation; no such number is a measurement;
- **static** — read with `nm` and `objdump` from the bench binary the
  scenario had already built (`rust/target/release/deps/block_task_bench-a8fd7d55878db059`),
  which was never executed.

Paths are from the root of the repository unless they start with `rust/`.
Criterion medians are the ones the ask gives for this machine.

## Claim

Every mesh block of a `VoxelLodTerrain` that is not uniform runs six
transition passes (`rust/voxel-core/src/meshers/builtin.rs:437-448`). Each
pass takes the samples through `&dyn RegularMesherInput`
(`rust/voxel-core/src/meshers/transvoxel/transition.rs:240-241`), reads nine
decoded samples per cell to learn that the cell is uniform
(`transition.rs:344-352`), and resets a 361-cell reuse cache of 52 B a cell
before its first cell (`transition.rs:280-284`). The passes therefore cost
**3 456 calls that the compiler does not inline and 112 632 B of defaults a
block, before a single vertex**.

Replace them by three changes that leave the output arrays bit for bit:

1. **Return before the passes when the regular mesh has no vertex or no
   index** — the order of the C++ reference
   (`voxel_mesher_transvoxel.cpp:326-330` at the pinned revision).
2. **Raw signs on a typed input.** Read the signs of the six 17 × 17 boundary
   planes once from the raw samples (1 734 reads), hold each plane as 17 rows
   of 17 bits, and test each of the 384 transition cells with three row
   words. Run the unchanged cell body, through a generic
   `S: RegularMesherInput + ?Sized` as the regular kernel already does
   (`rust/voxel-core/src/meshers/transvoxel/regular.rs:172-181`), only on the
   cells that are not uniform.
3. **Reset the 64 reuse cells a face visits** (3 328 B), not all 361.

Cost of the passes per non-uniform block: 3 456 calls + 112 632 B → about
2 000 raw reads + 20 KB.

## Derivation

### What the code does today (counted)

| Fact | Where |
|---|---|
| A `VoxelLodTerrain` sets `lod_hint: true` on every mesh task; the fixed-LOD core sets `false`. | `rust/voxel-core/src/terrain/voxel_terrain_core.rs:12114`, `:16905` (`self.variable_lod.is_some()`), `:8131` |
| `build_cells` runs `build_transition_mesh_with_textures` for `direction in 0..SIDE_COUNT` when `input.lod_hint && self.transitions_enabled`; `transitions_enabled` defaults to `true`. | `builtin.rs:437-448`, `:261` |
| The pass is called with `&transvoxel_input` coerced to `&dyn RegularMesherInput`; its signature takes `&dyn`. | `builtin.rs:439-440`, `transition.rs:240-241` |
| The pass runs after the regular kernel with no test of the regular result. | `builtin.rs:384-449` |
| Face coordinates run from `min_pos` (1) to `max_pos - 1` (16) in steps of 2: 8 × 8 = **64 cells a face, 384 a block**. | `transition.rs:272-277`, `:285-289`, `:330-333` |
| The early-out reads **9 samples through `sample_f32`** and compares each with the isolevel: **3 456 reads a block**. An active cell reads the 9 again and 54 for its gradients. | `transition.rs:344-352`, `:379-381`, `:428-438` |
| `reset_reuse_cells_2d` clears and resizes one deck to `19 × 19 = 361` cells of `ReuseTransitionCell` = `[i32; 12] + u32` = **52 B**: **18 772 B a face, 112 632 B a block**. | `transition.rs:280-284`; `rust/voxel-core/src/meshers/transvoxel/structures.rs:202-209`, `:227-240` |
| The terrain knows which faces stitch (`TransitionMask::for_block`, `NONE` on the last level) but a mask change alone is no remesh: the shader hides the faces. So the last level pays six passes whose faces are never shown. | `rust/voxel-core/src/terrain/variable_lod_coverage/transitions.rs:61-68`; `rust/voxel-gdext/src/terrain.rs:1196`, `:2565` (`…refreshes_rendered_blocks_without_remesh`) |

### Static: the calls are calls

In the binary already built for `block_task_bench`:

| Symbol (size) | instructions | direct calls to `<VoxelBufferTransvoxelInput as RegularMesherInput>::sample_f32` | indirect `call *` | `divss` / `divps` |
|---|---:|---:|---:|---:|
| `transition::build_transition_mesh_with_textures` (0x28e0 = 10 464 B of code) | 2 100 | 18 | 0 | 15 / 2 |
| `transition::build_transition_mesh_with_textures` (0x5563 = 21 859 B of code) | 4 212 | 7 | 9 | 13 / 6 |
| `regular::build_regular_mesh_with_textures` (both) | 2 711 / 3 028 | 0 | 0 | 44 / 15 each |

Command: `objdump -d --no-show-raw-insn --start-address=… --stop-address=…`
on the addresses `nm -C -S` gives, then `grep -c` (scripts in the session's
scratch directory, not in the repository). The release profile is
`lto = "fat"`, `codegen-units = 1` (`rust/Cargo.toml`), so the compiler may
inline across modules; in the transition passes it does not: every early-out
sample is a call. The regular kernels contain no call but
`panic_bounds_check`, `RawVec::grow_one` and `Cache::reset_reuse_cells`.

### Why the three changes are exact

**(1) Empty regular mesh ⇒ empty transition passes.** The regular cells cover
`[1, 17)³` and their corners `[1, 17]³` (`regular.rs:202-207`). If the mesh is
empty, every cell has case code 0 or 255, and since adjacent cells share
corners, every corner of `[1, 17]³` carries one sign. Every sample a
transition cell reads lies on one of the six planes of that grid: the pass
fixes `fz = MIN_PADDING` (`transition.rs:319`) and `face_to_block` maps the
face coordinates onto the block (`transition.rs:61-71`), for example
`SIDE_POSITIVE_X → (bs.x - 1 - z, y, x) = (17, fy, fx)` with `bs.x = 19`. So
every 3 × 3 patch is uniform, `all_same` holds for all 384 cells
(`transition.rs:353-356`), and nothing is emitted. `edge_clamp_margin` does
not enter the case (`transition.rs:394-408`).

**(2) The sign of a decoded sample is a property of the raw sample.** The pass
asks `sample_f32(i) < 0.0`. Per depth (`builtin.rs:83-96`, `:172-191`;
`rust/voxel-core/src/storage/funcs.rs:179-208`):

- Bit8, Bit16: `-(max(v / (2^n - 1), -1) × scale_inv) < 0` ⇔ `v > 0`
  (for `v = 0` the value is `-0.0`, which is not `< 0.0`).
- Bit32: `-raw < 0` ⇔ `raw > 0.0`, with `+0.0`, `-0.0` and NaN agreeing.
- Bit64: `-(raw as f32) < 0` ⇔ `(raw as f32) > 0.0`.

So a trait method `is_negative(i)` with those raw implementations, and the
default `sample_f32(i) < 0.0` for other inputs (the benches' `RawSdfInput`,
the tests' `FlatSdfInput`), decides every early-out exactly as today.

**(3) The planes as words.** Six planes × 17 rows of 17 bits = 102 words.
A cell at face coordinates `(fx, fy)`, both odd in `[1, 16)`, uses rows
`fy, fy + 1, fy + 2` and the columns `fx - 1, fx, fx + 1` of the plane:

```
m = (r[fy] | r[fy + 1] | r[fy + 2]) >> (fx - 1) & 7
uniform ⇔ m == 0 || m == 7
```

which is the word form of the nine comparisons at `transition.rs:345-352`.

**(4) The visited reuse cells.** The pass indexes the 2D cache by `(fx, fy)`
(`transition.rs:420-421`, `:594`, `:670`), both odd in `[1, 16)`: 64 cells a
face, 3 328 B. Resetting those 64, or tagging them with the face's serial
number, leaves every read equal.

## Cost model

Prices marked *estimate*; the counts are from the table above.

**Now, per non-uniform block.** 3 456 calls at 5–10 cycles each (the call and
its return, the enum match of `TypedSdfSampler::sample`, a decode whose
division costs 2.50 cycles of throughput on Zen 5 and 3.00 on Zen 4 —
[uops.info, DIVSS](https://uops.info/html-instr/DIVSS_XMM_XMM.html), read on
2026-12-25) = 17–35 k cycles = **3.4–6.7 µs at 5.14 GHz**. The resets,
112 632 B at 32–64 B a cycle = 0.34–0.68 µs, more if `Vec::resize` fills
element by element: say ≤ 1 µs. Total **3.7–7.7 µs**.

**After.** 1 734 raw reads ≈ 0.3–0.5 µs; 384 cells × about 6 operations ≈
0.1 µs; six resets of 3 328 B ≈ 0.1–0.2 µs. Total **≤ 1 µs**.

**On the block a terrain gives a task.** `block_task/single/sphere_16_halo`
is 29.109 µs without the passes on this machine; with them 32.8–36.8 µs
(*estimate*: no bench sets `lod_hint`, `rust/voxel-core/benches/block_task_bench.rs:198`,
`mesh_block_bench.rs:79`, `meshers_bench.rs:216-219`). After the change about
30.1 µs: **8–18 % less a block**, and a frame of one worker thread meshes
16 667 / 36.8 … 32.8 = 453–508 such blocks instead of 553 (**+9 % to +22 %**).

**In the frame on K.** The arrival publishes 152 non-uniform meshes in
100.2 ms (`rust/docs/RELEASE_GATE.md:253`, `:242-247`). The passes are
152 × 3.7–7.7 µs = 0.56–1.17 ms of it, **0.6–1.2 %**. The gain is a gain of
the worker's throughput per block; it is small in K's arrival, where the
main thread's publication (10.7 ms) and the structure of the update set the
time to calm (`research/rd05-new-math/survey/measures.md`).

**Not in the model.** Active transition cells: they keep their 9 + 54 reads,
now through an inlinable typed input; a corner-gradient memo shared with the
regular kernel (the second hypothesis) would remove part of the 54.

## Experiment

**Before changing anything — the measure that is missing.**

1. Add to `rust/voxel-core/benches/block_task_bench.rs` a case
   `block_task/single/sphere_16_halo_lod_hint`: `sphere_16_halo` with
   `lod_hint: true`. The sphere stays inside the block, so all 384 transition
   cells are uniform and the case times the overhead alone.
2. From `rust/`:
   `cargo bench -p voxel-core --bench block_task_bench -- 'sphere_16_halo' --noplot`
3. `T(lod_hint) - T(halo)` is the price of the passes.

| Number | Verdict |
|---|---|
| difference ≥ 2.5 µs | confirmed: the passes are worth removing |
| difference 1.5–2.5 µs | marginal; the change is cheap, the gain is not |
| difference < 1.5 µs | refuted: the compiler already makes them cheap |

**After the change.**

4. Same command. Confirm: `T'(lod_hint) - T'(halo) ≤ 1.0 µs`, and
   `T'(halo)` within 2 % of 29.109 µs.
5. `cargo bench -p voxel-core --bench meshers_bench -- 'meshers/transvoxel' --noplot`:
   `fjord_lod{1,2,3}` within 2 % of 45.70 / 41.72 / 41.01 µs (they do not set
   `lod_hint`; they show the regular path was not disturbed).
6. Under the scope of K, the probe of `rust/docs/RELEASE_GATE.md:230-237`:
   no PROBE field times the passes, so the line is expected to move by less
   than its run-to-run spread; it is the guard that nothing regressed
   (`worst_ms`, `over18`, `over25`).

## Correctness

Same bits. Every decision is the same predicate on the same sample, and the
cell body is untouched.

- Tests by name:
  - `rust/voxel-core/tests/transvoxel_parity.rs::matches_golden_sphere_16`,
    `::matches_golden_sphere_32` (regular cells; counts, indices and masks
    exact);
  - `rust/voxel-core/tests/transvoxel_sphere.rs::sphere_produces_a_closed_mesh`,
    `::empty_block_produces_no_geometry`;
  - the unit tests of `transition.rs`: `uniform_air_produces_zero_triangles`,
    `uniform_solid_produces_zero_triangles`,
    `sphere_produces_triangles_on_some_faces`, `all_directions_run_without_panic`,
    `too_small_block_is_a_noop`, `transition_hint_bit_matches_direction`;
  - `TransvoxelMesher::build_transition_mesh_for_direction`
    (`builtin.rs:327-368`) keeps its behaviour for its callers.
- A new test, the one that pins this change: for the three fjord blocks of
  `meshers_bench` and 1 000 seeded random 19³ SDF16 blocks — with samples
  equal to 0, with a surface through the padding only, with all six faces
  crossed — build with `lod_hint: true` on the old code and the new, and
  assert `vertices`, `normals`, `lod_data`, `indices` and `texture_data` equal
  by `to_bits`. The padding-only case is the one that covers change (1).
- The sample counter `TRANSVOXEL_SAMPLE_COUNT` (`builtin.rs:35-38`, under
  `cfg(test)`) on a block whose transition cells are all uniform: from
  `regular + 3 456` to `regular + 1 734`.
- Godot: `rust/voxel-gdext/smoke_test` `lod_terrain_api.tscn` (the look of a
  `VoxelLodTerrain`, 3-LOD seams), run by the driver, not by me.

Nothing in `AGENTS.md` is touched: no noise, no class hierarchy, no `unsafe`
(raw compares and words are plain Rust), the output contract that the shader
hides faces is kept.

## Prior art

- **The reference implementation, pinned revision
  `44ef4bf1e9914fed7c02b5577c494ff11342d2d2`**
  (`rust/voxel-gdext/api/port_status.json`, `upstream.commit`), read on
  2026-12-25 from `github.com/Zylann/godot_voxel`:
  - `meshers/transvoxel/transvoxel.cpp:795-806`: the transition early-out
    compares **raw** samples (`sdf_data[i] > isolevel`), in a function
    templated on the sample type — no call a sample;
  - `transvoxel.cpp:729`: it resets the 2D cache per face too, as here;
  - `meshers/transvoxel/voxel_mesher_transvoxel.cpp:326-330`: it returns when
    the regular mesh has no vertex or no index, **before** the passes;
  - `voxel_mesher_transvoxel.cpp:353-358`: it builds all six faces when
    `lod_hint` is set, "a vertex shader trick to discard them when neighbors
    change" — the contract this hypothesis keeps.
  So changes (1) and the raw, typed early-out of (2) are a **port of the
  reference's own behaviour**, lost in `sample_column` and `&dyn` of the Rust
  port. The sign planes as words and the 64-cell reset are mine; I found no
  measurement of either.
- **Transvoxel** (Lengyel, 2010) introduces the transition cells and the 2D
  reuse cache; it is named by the source header (`regular.rs:3-5`). The paper
  was not fetched.
- **`research/rd05-new-math/survey/meshing.md`**, hot spot 4 and seeds 4, names
  the typed pass, the mask and the reset as open; this note prices the first
  and third and leaves the second alone, because it changes what the mesh
  contains.

## Not verified

- The price of the passes: no bench sets `lod_hint`; 3.7–7.7 µs is an
  estimate from 3 456 calls and 112 632 B.
- The clock of this machine's cores. The record names the part ("AMD Ryzen
  AI Max+ 395", `rust/docs/benchmarks/README.md:134`); 5.14 GHz is the boost
  clock I assume for it from its specification, not a reading, and every µs
  derived from cycles scales with it.
- Whether `Vec::resize` of a 52-byte pattern is a `memset` or a loop: not
  read in the binary.
- The size of the same overhead on a little core (Cortex-A55): no figure.
- Lengyel's paper, and any published timing of transition passes: not found,
  not fetched.

## Screening

Skeptic's review on 2026-12-25, same branch and commit. Nothing was built or
run: no cargo, no Godot, no script of the repository. Read: every line the
note cites, the cell body of `transition.rs:358-706`, and the pinned C++
from the object store of the sibling checkout (`git show
44ef4bf1e9914fed7c02b5577c494ff11342d2d2:meshers/transvoxel/…` in
`../godot_voxel`, whose working tree sits at another commit and was not
touched). Disassembled with `objdump -d -C --no-show-raw-insn` the bench
binary the note names, `rust/target/release/deps/block_task_bench-a8fd7d55878db059`
(built at 01:31, after the 00:33 of the sources it was built from), into a
scratch directory outside the repository. Also read `/proc/cpuinfo`,
`/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq` and
[uops.info, DIVSS](https://uops.info/html-instr/DIVSS_XMM_XMM.html). The web
searches gave titles and links; no page was fetched, and no number below
comes from a search summary. Every figure marked *estimate* is arithmetic
on what the code and the disassembly show; none is a measurement.

### Objections

1. **Change (3) counts the cells the pass writes and forgets the cells it
   reads.** The 64 come from the three writes at `fx, fy`, both odd
   (`rust/voxel-core/src/meshers/transvoxel/transition.rs:420-421`, `:594`,
   `:670`). The pass also reads at
   `(fx - (reuse_direction & 1), fy - ((reuse_direction >> 1) & 1))`
   (`transition.rs:527-530`, `:615-618`): cells with an even coordinate,
   which no write ever touches (`get_reuse_cell_2d` is
   `decks_2d[0][y * face_width + x]`, `structures.rs:212-220`; a grep of
   `rust/` finds no other user). Today they hold `[-1; 12]` only because
   every face refills all 361. With a 64-cell reset they hold whatever they
   hold, and that is `-1` only while nothing wrote them under another face
   width: the cache is `thread_local!` (`builtin.rs:31-33`), and
   `VoxelMesherTransvoxel.build_vertex_count` and `build_triangle_count`
   (`rust/voxel-gdext/src/meshers.rs:555-587`) take any buffer size with
   `lod_hint` on the calling thread. Worked case: under a 19-wide face,
   index 20 is cell (1, 1), the first cell, written at `transition.rs:594`
   or `:670`; under a 35-wide face it is (20, 0), which the cell at
   (21, 1) reads. A stale `vertices[k] ≥ 0` is taken for a hit
   (`transition.rs:535-536`, `:623-624`): the vertex is not created and a
   triangle gets a foreign index. The set that keeps every read equal is
   writes ∪ reads = `x, y ∈ [0, 16]`: 289 cells, 15 028 B, 80 % of today's
   reset. So (3), done bit-exactly as a reset, is worth a fifth of the
   0.55–0.85 µs below, not the 0.25–0.5 µs the note's model takes from it
   (0.34–0.68 µs before, 0.1–0.2 µs after). Exact forms: reset
   289; or a per-cell serial tag compared at every read (the note's second
   wording, which does not have the fault); or the reference's layout
   (objection 3).

   *Side finding, the reason the read cells are never written:* cross-cell
   reuse never hits, here and in the reference at the pin alike. Writes go
   to odd `(fx, fy)`; the read for a neighbouring cell goes to `fx - 1` or
   `fy - 1`, a cell no pass wrote. Only the read of a cell's own entry
   (`(reuse_direction & 3) == 0`, `transition.rs:524-536`) can hit. So every
   shared maximal edge of a transition face carries two vertices at one
   position; the mesh is closed because they coincide and no step welds
   them. That is a vertex count on the main thread's upload path (hot spot
   1 of `survey/meshing.md`), probably dearer than the reset, and not
   bit-exact to fix, so it is outside this hypothesis; the note does not
   know it is there, and "(4) … leaves every read equal" is true today only
   because of it.

2. **The experiment exercises two of the three changes, on the one block
   where the third pays nothing.** `sphere_16_halo_lod_hint` has a
   non-empty regular mesh (`SphereSdfGenerator` carves a sphere of radius
   5.6 at the centre of each block, `rust/voxel-core/benches/block_task_bench.rs:66-106`),
   so change (1) never runs in it; its 384 cells are all uniform, so the
   typed input's effect on an active cell (its 9 + 54 reads, then the
   monomorphized body of a 10–22 KB function per input type) is in no arm.
   Not measured at all: the block whose buffer is not uniform and whose
   regular mesh is empty (the surface in the padding only), which today
   pays the 25.9 µs kernel and the whole of the passes for nothing and is
   the one block where (1) saves everything; how many tasks are of that
   kind is in no figure (`survey/meshing.md`, hot spot 6: 288 of 448 tasks
   end without geometry at the opening pose, counted; gap 6: nothing
   counts how).

3. **The reference's cache is not "as here".** At the pin,
   `reset_reuse_cells_2d` resizes each of the two `_cache_2d` decks to
   `p_block_size.x` and fills their `vertices` with `-1`, and
   `get_reuse_cell_2d` picks the deck by `y & 1` and the entry by `x`
   (`transvoxel.h:129-137`, `:146-151`, `:155`): 2 × 19 = 38 cells, 1 824 B
   a face. The port keeps one deck of 19 × 19 = 361 cells and 18 772 B
   (`structures.rs:202-209`). The oversized reset is a port regression, and
   "reset only what a face touches" is the reference's design, not a new
   one. Reading `transvoxel.cpp:729` as "per face too, as here" hides the
   one difference that makes the reset worth pricing.

4. **Where the gain goes.** Per non-uniform block it is real, but a
   terrain's worker spends more on its generator than on its mesher
   (`graph/single/ground_16_fbm` is 112.9 µs a block against the 25.9 µs
   kernel), so the "+9 % to +22 % blocks a frame" is a figure of the bench's
   sphere generator. In K the whole of it is 0.55–0.87 ms of an arrival of
   100.2 ms: six frames of 16.67 ms, with the ask's three runs spread over
   100.2–117.3 ms. K runs with one pool thread
   (`pool_threads=1`, `rust/docs/RELEASE_GATE.md:253`), so there the µs are
   CPU time taken from the main thread's competition; too few to cross a
   frame. Memory, I/O and the main thread are untouched by a bit-exact
   change; nothing eats the gain, nothing makes it visible either.

5. **(1) must be placed before `simplify_regular_mesh`.** The reference
   returns on an empty regular mesh at `voxel_mesher_transvoxel.cpp:326-333`,
   before it simplifies (`:336-348`). The port's simplifier can empty a
   mesh that was not empty: it drops every zero-area triangle first
   (`rust/voxel-core/src/meshers/transvoxel/simplify.rs:195-198`) and then
   compacts (`:274-276`). A check written after `builtin.rs:421-423` would
   skip transitions the old code built. The note says "the order of the
   C++" and proves only the unsimplified case.

6. **The correctness criterion is short in three places.** The equality
   test is 19³ SDF16 only: the 32- and 64-bit predicates (`raw > 0.0`, which
   differs from `!(raw < 0.0)` at `-0.0` and NaN; `builtin.rs:93-94`) are
   covered for the regular kernel alone (`builtin.rs:1151-1220`); no case
   meshes two sizes on one thread, which is what tells a safe reset from the
   64-cell one; and the sample counter `regular + 3 456 → regular + 1 734`
   (`builtin.rs:35-38`) holds only if the sign reads still go through
   `sample_f32`, which is the implementer's choice. No golden covers
   transition cells: `cpp-baseline/dump_mesh.cpp` is the regular mesher, so
   the new test is the whole of the guarantee.

7. **Small corrections to the note's statics.** Of the 9 `call *` in the
   `Textures` instance (`0x255240`, called by the `build_cells` closure at
   `0x25c540`), all are `memmove` (eight PLT stubs, one through the GOT
   pointer at `0x288eb8`) and none a virtual call: there LLVM inlined
   `sample_f32` at 11 of its 18 sites and kept 7 calls. The `NoTextures`
   instance (`0x24f2e0`, called by the closure at `0x263a70`, the one a
   terrain without texturing runs) has 18 direct calls and no other way to
   a sample; its 5 `call *` are PLT (`free`, `malloc`, `memcpy`). The reset
   is not a `memset` and cannot be one, the default
   being `[-1; 12]` (`structures.rs:233-239`): it is a loop of four stores
   a cell (three `movdqu` of `0xFF`, one `movl $0`; `0x24f4c0-0x24f4f3`),
   which answers the note's "not read in the binary".

### Gain estimate

*Estimate*, a non-uniform 16³ block in 16-bit SDF without texturing.

**Before.** Each of the 3 456 early-out samples is a direct `call` to a
236-byte `sample_f32` (`0x25a7b0`): about 12 instructions at the call site
(index, `call`, `xorps`, `ucomiss`, `setcc`, `cmp`, `je`) and 17 in the
callee on the 16-bit path (`push`, two loads, a jump table `jmp *`, the
bounds check, `movswl`, `cvtsi2ss`, `divss`, `maxss`, `mulss`, `pop`,
`ret`): about 30 instructions and three control transfers a sample. At
5.5–7.5 cycles a sample (30 at four to five a cycle; the divider's 2.50 on
Zen 5 is below that): 19–26 k cycles = 3.7–5.0 µs at the 5.19 GHz of
`cpuinfo_max_freq` (the note's 5.14 GHz is within 1 %). The 384 cells' own
arithmetic (`face_to_block` through a jump table, two `imul`) ≈ 0.3–0.4 µs.
The reset: 1 444 stores a face, 8 664 a block, 0.55–0.85 µs at two to three
stores a cycle. **Total 4.5–6.2 µs.** The note's arithmetic is right
(3 456 × 5–10 cycles is 3.4–6.7 µs); 5 cycles a call is its optimistic
edge, and 10 has nothing in the code behind it.

**After.** 1 734 raw reads at five to six instructions ≈ 0.4–0.5 µs; 384
cell tests ≈ 0.1–0.15 µs; six resets of 38–289 cells ≈ 0.03–0.3 µs:
**0.5–0.95 µs**.

**Gain 3.6–5.7 µs a non-uniform block.** On the bench block 33.6–35.3 →
29.6–30.0 µs, **−10 % to −16 %** (the note: −8 % to −18 %); a frame of one
worker 472–496 → 556–563 blocks, +12 % to +19 %, with the sphere generator.
**In K:** 152 × 3.6–5.7 µs = 0.55–0.87 ms of 100.2 ms, **0.5–0.9 %** (the
note: 0.6–1.2 %).

### Prior art

- The two ports are confirmed at the pin. `transvoxel.cpp:795-806` compares
  raw samples (`sdf_data[i] > isolevel`) in a function templated on
  `TSdf`; `voxel_mesher_transvoxel.cpp:326-333` returns on an empty regular
  mesh before the simplification (`:336-348`) and the six passes
  (`:353-373`).
- The sign planes as words are not new. The case index of Marching Cubes is
  that mask and every reference implementation skips 0 and 255
  ([Bourke, polygoniser](https://paulbourke.net/geometry/polygonise));
  bit-packed neighbourhood tests are Lysenko's
  ([0fps, 2012](https://0fps.net/2012/07/12/meshing-in-a-minecraft-game-part-2));
  and this survey already names the move: T10 of `survey/prior-art.md`
  (Gustafsson's bit-packed occupancy) and seed 2 of `survey/meshing.md`
  ("take the sign of the 19³ samples once as a bitmap … the bitwise test
  the cubes mesher already has", `rust/voxel-core/src/meshers/cubes/packed.rs:6-23`).
  The hypothesis is that seed applied to six faces.
- The small reset has the reference for prior art: 38 cells a face
  (objection 3).
- Not found: any published timing of transition passes. Looked at by title
  only: [transvoxel.org](https://transvoxel.org),
  [Lengyel's dissertation](https://transvoxel.org/Lengyel-VoxelTerrain.pdf),
  [Transvoxel in Practice](https://jeromem.dev/Notes/Transvoxel+in+Practice),
  the [transvoxel crate](https://docs.rs/transvoxel).

The claim of novelty stands only as "no published measurement of this
spot". As ideas, the return and the raw typed early-out are the reference's,
the words are the survey's seed and common practice, and the small reset is
the reference's.

### Decisive experiment

1. **Before touching the mesher**, three `lod_hint` cases in
   `rust/voxel-core/benches/block_task_bench.rs`, one session:
   - `block_task/single/sphere_16_halo_lod_hint`, as proposed: uniform
     faces only. Predicted 4.5–6.2 µs over `sphere_16_halo`; confirmed at
     ≥ 2.5, refuted under 1.5. Within one run the base is flat to 0.1 %
     (29.102–29.118 µs in the ask), so both thresholds are clear of noise.
   - `sphere_16_halo_r12` and `sphere_16_halo_r12_lod_hint`: the sphere of
     radius 12 of `builtin.rs:1229` (`sphere_buffer(16, 12.0)`), which
     crosses all six faces. The difference is what the passes cost on the
     block a terrain at a LOD seam gives a task, and the base line for the
     typed input on active cells.
   - `padding_only` and `padding_only_lod_hint`: the buffer uniform in
     `[1, 17)³` and not in its padding, so the regular mesh is empty and
     today's six passes find nothing. This is change (1).
2. **Arm 0, cheaper than the redesign:** `#[inline]` on
   `VoxelBufferTransvoxelInput::sample_f32` (`builtin.rs:136`; the typed
   input's carries it at `:218`) and the same three cases. It separates the
   price of the call from the price of the decode: 3 456 `divss` at 2.50
   cycles leave a floor of 1.7 µs that only the raw signs remove. If arm 0
   takes most of the difference, the generic signature is optional.
3. **After the change:** each of the three differences ≤ 1.0 µs
   (`padding_only` ≤ 0.2 µs, `padding_only_lod_hint` no dearer than
   `padding_only`); `T(halo)` and `meshers/transvoxel/fjord_lod{1,2,3}`
   within 3 % of the same session's pre-change runs, not of the historical
   29.109 / 45.70 / 41.72 / 41.01 µs, which a day's drift of 1–3 % turns
   into a coin flip.
4. **In the suite, not in a bench:** old against new by `to_bits` on the
   1 000 random SDF16 blocks as proposed, plus the same thread meshing 19³
   and 35³ buffers with crossed faces in turn (the case of objection 1),
   plus Bit32 and Bit64 blocks holding `+0.0`, `-0.0` and NaN.
5. K under the scope of `rust/docs/RELEASE_GATE.md:230-237` is the guard
   (`worst_ms`, `over18`, `over25`), never the proof.

### Verdict

**Rework.** Keep (1) and (2): both are ports of the reference and their
proof holds. Write (1) before the simplification. Replace (3) by the
reference's 38-cell layout, a 289-cell reset or per-cell tags compared at
every read. Add the seam block and the padding-only block to the bench and
the mixed sizes and the 32/64-bit samples to the test. The micro-bench will
show the gain, 4.5–6.2 µs of passes by the code; K will not, at 0.5–0.9 %
of a frame-quantized arrival.
