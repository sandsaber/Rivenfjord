# silicon-sign-words-skip — sign words of the gathered SDF skip the cells, faces and blocks that cannot cross

Hypothesis note, R&D 5. Lens: memory layout, bit-packing, cache lines, vector
lanes. Area: meshing. Branch `poc_new_math_formula` at `97a074e5`, written
2026-12-25. Nothing was built or run for it: no `cargo`, no Godot, no script
of the repository. Every number is one of:

- **stored** — the criterion median the run of 2026-12-25 01:33–01:40 left in
  `rust/target/criterion/*/new/estimates.json`, read in this session; the same
  figures are the ask's baseline;
- **counted** — read from the code at the lines given;
- **derived** — arithmetic on the two, by the `python3 -I` commands under
  [Checks](#checks-run-for-this-note).

Paths are from the root of the repository.

## Claim

Before the transvoxel kernel runs on a non-uniform mesh block, take the sign
of the gathered padded SDF once: 361 `u32` words, one per `(x, z)` row with
bit `y` set where the sample is negative, and 256 activity words derived from
them (2.4 KiB together). Use them three ways, and change nothing else:

1. **Regular scan.** A cell is looked at only if its activity bit is set: one
   32-bit load and a shift, where today it is four decoded samples and eight
   sign compares. A whole row of sixteen cells is skipped with one test.
2. **Block.** If the 256 activity words OR to zero, `build_cells` returns at
   once: before the regular scan and before the six transition passes.
3. **Transition face.** If the 17 × 17 sample layer a face reads has one
   sign, the face returns before its cache reset and its 64 early-outs.

Invariant: the output arrays are the same. Only cells that write nothing are
skipped, and the cells that write are visited in the same `(z, y, x)` order,
so the vertex order of the C++ goldens holds.

## Derivation

The conventions are the kernel's (`rust/voxel-core/src/meshers/transvoxel/regular.rs`):
padded block of `n = 19` samples a side in ZXY (index `y + n·(x + n·z)`,
`:209-216`); inside is negative (`sign_f`, `:74-76`); cells run over
`1 ≤ x, y, z ≤ 16` (`min_pos = 1`, `max_pos = 17` exclusive, `:202-207`).

**Sign words.** For `0 ≤ x, z ≤ 18`:

```
W[x][z] = Σ_{y=0}^{18} [ s(x,y,z) < 0 ] · 2^y          (u32, 19 bits used)
```

361 words = 1,444 B. A row is contiguous in memory, so the pass reads the
typed channel in memory order. For `Bit16` and `Bit8` no sample has to be
decoded: the typed sampler negates the snorm (`builtin.rs:179-184`), so the
sample is negative exactly where the raw integer is positive.

**Activity words.** For `1 ≤ x, z ≤ 16`, with `a = W[x][z]`, `b = W[x+1][z]`,
`c = W[x][z+1]`, `d = W[x+1][z+1]`:

```
X[x][z] = (a ^ b) | (a ^ c) | (a ^ d)          the four corner pairs differ
Y[x][z] = a ^ (a >> 1)                          the pair of the first row is mixed
A[x][z] = (X | (X >> 1) | Y) & 0x1FFFE          bits 1..=16
```

256 words = 1,024 B. Then, for every cell:

```
cell (x,y,z) is inactive  ⇔  ((A[x][z] >> y) & 1) == 0
```

where inactive is the kernel's own `case_code == 0 || case_code == 255`
(`regular.rs:238-244`). Proof: the cell's eight corners are the bits `y` and
`y+1` of the four words `a, b, c, d`. They are all equal if and only if the
three pairs equal the first (bit `y` of `X` clear) and the first pair is not
mixed (bit `y` of `Y` clear); bit `y+1` of `X` covers the upper corners.
The closed form was checked against the kernel's case code on 503 sign fields
(random densities 0–100 %, four spheres, nineteen height fields):
0 mismatches over 503 × 4,096 cells, and the block test (OR of all `A` is
zero ⇔ no active cell) matched on all 503 ([Checks](#checks-run-for-this-note)).

**Row skip.** For each `z`, `R[z] = OR_{x=1}^{16} A[x][z]`. The sixteen cells
of the row `(y, z)` are all inactive iff bit `y` of `R[z]` is clear.

**Block.** A cell writes to the output only past the inactive test
(`regular.rs:240-244` is a bare `continue`), so no active cell means an
untouched output — which is what the kernel, `simplify_regular_mesh` and the
collision prefix leave today for a block without geometry.

**Faces.** The transition pass reads, per face, the 3 × 3 patches of its 64
cells (`fx, fy ∈ {1, 3, …, 15}`, `rust/voxel-core/src/meshers/transvoxel/transition.rs:330-356`)
in the layer `fz = MIN_PADDING = 1` (`:319`). By `face_to_block` (`:61-71`)
that is the layer `x = 1` (−X), `x = 17` (+X), `y = 1` (−Y), `y = 17` (+Y),
`z = 1` (−Z), `z = 17` (+Z), each a 17 × 17 patch with its other two
coordinates in `1..=17` — 289 samples a face, checked by the script under
Checks. A face whose 289 samples have one sign has every cell `all_same`
(`:344-356`), and the pass then writes nothing to the output; the only
thing it did before its loop is `reset_reuse_cells_2d` (`:280-284`), which
has no output either. So:

```
face −X is empty ⇔ OR_{z=1}^{17} (W[1][z] & 0x3FFFE) ∈ {0, 0x3FFFE}     (+X: W[17][z])
face −Z is empty ⇔ OR_{x=1}^{17} (W[x][1] & 0x3FFFE) ∈ {0, 0x3FFFE}     (+Z: W[x][17])
face −Y is empty ⇔ OR_{x,z=1}^{17} ((W[x][z] >> 1) & 1) == 0
                    or AND_{x,z=1}^{17} ((W[x][z] >> 1) & 1) == 1        (+Y: bit 17)
```

The test is sufficient, not necessary: a face with two signs runs as today.

## Cost model

**Today, on this machine (stored).**

| id | µs | what it holds |
|---|---:|---|
| `transvoxel/regular/sphere_16` | 25.94 | the kernel alone on a raw `f32` 19³ slice, fresh cache and output (`rust/voxel-core/benches/transvoxel_bench.rs:94-101`) |
| `transvoxel/regular/sphere_32` | 139.72 | the same on 32³ |
| `block_task/single/sphere_16_halo` | 29.10 | gather + kernel on the Bit16 block a terrain gives a task |
| `meshers/transvoxel/fjord_lod1` / `2` / `3` | 45.26 / 41.42 / 40.89 | `VoxelMesher::build` on Bit16 blocks of the demo's fjord |

What the scan costs is in no bench. Three estimates:

- *By volume and area.* A sphere scales with its block (`(16, 6.0)`, `(32, 13.0)`,
  `transvoxel_bench.rs:108`). With active cells as `N²`, `T16 = S + A`,
  `T32 = 8·S + 4·A` give `S = (139.72 − 4 × 25.94) / 4 = 8.99 µs` (the part
  that grows with the volume: the scan, with the fixed costs of the reset
  and the fresh arrays in it) and `A = 16.96 µs`. The spheres have 680 and
  3,176 active cells (16.6 % and 9.7 %; counted by the script under Checks),
  a ratio of 4.67, not 4. With it and `T = S + A + c`, `c` the fresh cache
  and output: `S = 5.58 + 1.10·c`, so 6.7–7.8 µs for `c` = 1–2 µs
  (*estimated*), about 9 cycles a cell. The 32³ input (167.5 KiB of `f32`)
  already exceeds the 48 KiB L1d (`lscpu`) and the pair leaves the 64³ block
  22 % under its measure (846 against 1,032 µs), so the figure is not exact.
- *By op count.* A skipped cell loads four samples through `sample_column`
  (`regular.rs:143-155`, `:233-239`): 17,408 decoded samples a block. Four
  loads, eight compares, three shifts, three ORs, two tests and a branch are
  about twenty operations; at four a cycle that is 4–5 µs — a floor.
- *The division on the terrain's path.* The bench reads `f32`; a terrain
  reads Bit16, and the typed decode divides: `s16_to_snorm` is
  `max(v as f32 / 32767.0, -1.0)` (`rust/voxel-core/src/storage/funcs.rs:200-202`,
  through `builtin.rs:179-184`). `divss` has a measured throughput of 2.50
  cycles on Zen 5 and `divps` the same ([uops.info, DIVSS](https://uops.info/html-instr/DIVSS_XMM_XMM.html),
  read on 2026-12-25). The 17,408 decodes of the scan are then at least
  10.9 k cycles, 2.1 µs, if the compiler keeps them four wide, and 43.5 k
  cycles, 8.4 µs, if it does not — on top of the loads, or binding under
  them. The sign words decode nothing on the skip path.

So the scan is between about 4 and 9 µs of the 25.94 on `f32`, and more on
Bit16. What the division costs in the kernel on this machine is isolated by
no record; Step 0's third case takes it.

**After.** Sign words: 361 rows × about eight vector operations (Bit16: two
full vectors and three samples a row). Activity: 256 × eight. Tests: 256 row
loads and one test per active cell. About 5.9k operations, 0.4 µs at three a
cycle; 2.4 KiB of scratch, all in L1. No decode on the skip path.

| id | today | expected | arithmetic |
|---|---:|---:|---|
| `transvoxel/regular/sphere_16` | 25.94 | 17.5–22.4 | `25.94 − S + 0.5`, `S` = 8.99 … 4.0: −33 % … −14 %; the middle of the decomposition, 7.2, gives 19.2: −26 % |
| `block_task/single/sphere_16_halo` | 29.10 | 20.6–25.6 | the same difference; the gather is not touched |
| `meshers/transvoxel/fjord_lod1` | 45.26 | 36.8–41.8 | the same difference |
| `meshers/transvoxel/fjord_lod2` | 41.42 | 32.9–37.9 | the same |
| `meshers/transvoxel/fjord_lod3` | 40.89 | 32.4–37.4 | the same |

On the three Bit16 ids the difference is the scan's at least, and more
where the divisions bind. One thread of this machine, a 16.67 ms frame: the
kernel alone goes from 642 to 743–955 blocks, 2.63 M to 3.04–3.91 M cells a
frame (869 at the middle of the decomposition).

**Blocks that carry no mesh.** At the opening pose of the five-level terrain
448 mesh positions are asked and 288 carry none, 64 % (`rust/docs/COAST_BENCH.md:653-656`,
`:696-699`); at `low` the fourth level has 39 instead of 47, so 391 positions
and 239 without a mesh. A block whose channel is uniform returns before the
kernel (`builtin.rs:481-487`). One that is not uniform and has no crossing —
the Fjord clips its SDF to ±24 m (`fjord.rs:86`), so every block within 24 m
over or under the ground is one — pays today the 14,440-byte cache reset,
the scan of 4,096 cells and the six transition passes. How many of the 239
are of that kind is in no record. For each, the change turns all of it into
the 0.4 µs of the two tables.

**Where it does nothing.** A uniform block (already returned). The owner
thread of K, whose bursts the publication limits (`RELEASE_GATE.md:244-247`).
A GPU-bound phone. An A55: not measured; the kernel's ratio there is an
estimate in `measures.md`, 7.39, and nothing here adds to it.

## Experiment

**Step 0 — price the scan, with no change to the engine.** Two bench cases:

- `transvoxel/regular/uniform_16`: a `RawSdfInput` of `19³` filled with
  `+1.0`, in `transvoxel_bench.rs`. `T_u` is the scan of 4,096 inactive cells
  with the fresh cache and output.
- `meshers/transvoxel/fjord_lod1_nosurface`: the block of LOD 1 moved down
  until `!voxels.is_uniform(sdf)` and `vertices == 0` both hold (asserted, as
  `meshers_bench.rs:222` asserts its own), in `meshers_bench.rs`. `T_e` is
  what a non-uniform block without a crossing pays today.
- `transvoxel/regular/sphere_16_s16`: the same sphere stored as Bit16 and
  decoded as the terrain decodes it (a `RegularMesherInput` in the bench that
  does what `SdfSample for i16` does, `builtin.rs:179-184`). Its difference
  from `sphere_16` is the price of the decode on this machine; the sign
  words take the decode off the skip path.

```sh
cargo bench --locked -p voxel-core --bench transvoxel_bench -- 16 --warm-up-time 1 --measurement-time 3
cargo bench --locked -p voxel-core --bench meshers_bench -- transvoxel --warm-up-time 1 --measurement-time 3
```

(the filter `16` takes `sphere_16` and `uniform_16`).

**Step 1 — the change.** In `build_cells` (`builtin.rs:370-451`), once the
typed slice is resolved (`run_typed_mesher`, `:460-477`): build `W` and `A`
generic over `T` (integers: `raw > 0`; `f32`: the decoded sample `< 0.0`);
return `None` when `OR(A) == 0`. Hand `A` to `build_regular_mesh_with_textures`
as an optional row table: in the x loop (`regular.rs:233-244`) test the row
word, then the cell bit, in place of the two `sample_column` calls; the
active cell takes its eight samples as it does today. Hand `W` to
`build_transition_mesh_with_textures` for the face test, before `:280`.
The `&dyn` fallback path (Bit64, no typed slice) keeps today's code.

**Step 2 — the same two commands, and the block as a terrain gives it:**

```sh
cargo bench --locked -p voxel-core --bench block_task_bench -- sphere_16_halo --warm-up-time 1 --measurement-time 3
```

**Numbers.**

| outcome | `transvoxel/regular/sphere_16` |
|---|---|
| confirmed | ≤ 23.3 µs: −10 % or more, far outside the stored ±0.004 µs interval |
| strongly confirmed | ≤ 21.9 µs: −15 % |
| refuted | ≥ 25.4 µs, or Step 0's `uniform_16` under 3 µs: there is less to take than the tables cost |

`fjord_lod1_nosurface` confirms the third use if it falls by 5 µs or more;
`fjord_lod1` falls by the kernel's difference and no more. If `uniform_16`
comes out under 3 µs while `fjord_lod1_nosurface` stays above 20 µs, the
block's time is in the transition passes, and that is
[silicon-transition-typed-stamped-cache](silicon-transition-typed-stamped-cache.md),
not this note.

## Correctness

The output arrays are the same bytes: only inactive cells and cells of
one-signed faces are skipped, and the kernel's order over the rest is kept.
The quantization, the decode and the arithmetic of an active cell are not
touched, so no tolerance is needed.

```sh
cargo test --locked -p voxel-core --test transvoxel_parity --test transvoxel_sphere --test transvoxel_tables_parity
cargo test --locked -p voxel-core --lib meshers::
cargo test --locked -p voxel-core --test end_to_end_pipeline
```

`transvoxel_parity.rs` holds the C++ goldens (`matches_golden_sphere_16`,
`_32`), including the transition flag of every vertex; the unit tests that
touch these paths are `build_regular_mesh_empty_volume_emits_no_geometry`,
`…_fully_solid_volume_…` (`regular.rs:724-765`),
`transvoxel_lod_hint_produces_transition_geometry` (`builtin.rs:1223`),
`collision_prefix_excludes_transition_indices` (`:1380`) and the seven of
`transition.rs:782-915`. One test is to add: `activity_words_match_the_case_code`,
the check of the Derivation on random fields, in the repository.
None of these was run in this session.

The rules of `AGENTS.md`: no `unsafe` (the words are built with the `wide`
crate the file already uses); the noise engine is not touched; the goldens
hold as they are; no new `unwrap` or `expect`.

## Prior art

- **Bit-packed occupancy with mip levels.** Gustafsson,
  [From screen space to voxel space, 2018](https://blog.voxagon.se/2018/10/17/from-screen-space-to-voxel-space.html):
  eight octants to a byte, two mip levels; "If the byte is zero is means
  there are no voxels in any octant, and this can be exploited later to
  speed up raytracing"; 256 + 32 + 4 = 292 Mb for two billion voxels. Same
  idea — a one-bit summary consulted before the work — for a ray caster over
  a static scene; here it is 1.4 KiB per block, rebuilt per task, and the
  consumer keeps the kernel's order. (T10 of `survey/prior-art.md`.)
- **Output-sensitive search for surface cells.** Livnat,
  [Accelerated Isosurface Extraction Approaches, 2005](https://publications.sci.utah.edu/publications/yarden05/ch02_livnat.pdf),
  O(k + √n) through the span space; Lysenko's interval tree
  ([2012](https://0fps.net/2012/01/14/an-analysis-of-minecraft-like-engines/)).
  These build an index over min and max per cell and pay to keep it; they
  win where content is in runs. A one-bit table has no build cost beyond one
  pass and saves nothing where signs alternate — the gap `prior-art.md`
  names for fBm content stands for this note too.
- **Upstream.** The C++ the port follows compares the raw samples for its
  skip (`sdf_data[data_index] > isolevel`, `meshers/transvoxel/transvoxel.cpp:242`
  at `44ef4bf1`) and decodes a cell only when it crosses; the Rust scan
  decodes every sample it looks at. So the release from the division is a
  return to the reference as well.
- **In the repository.** The greedy cubes mesher already builds a word per
  column along the contiguous Y axis (`rust/voxel-core/src/meshers/cubes/packed.rs:1-58`:
  `filled` and `opaque` bits of a `u64`), for face masks. The same layout,
  applied to the sign of an SDF, is this note.
- **Upstream.** The C++ the port follows (`Zylann/godot_voxel` at the pinned
  `44ef4bf1`, `meshers/transvoxel/transvoxel.cpp:294`) makes the same
  `case_code == 0 || case_code == 255` test per cell and has no summary; its
  two early-outs carry the comment "We must figure this out as fast as
  possible, because it will happen a lot" (`:252-253` and `:807-808`).

- **Sibling notes of this run.** `meshing-regular-rawsign-gradmemo.md` takes
  the signs raw for the skip as a trait method (its A) — the same release
  from the division, a sample at a time instead of a table — and, as its
  optional C, tests rows of cells on corner-sign words laid along x. The
  words of this note lie along y, the order the buffer keeps, so nothing is
  transposed, and the verdicts on a block and on a face come from the same
  table. `meshing-transition-raw-sign-typed.md` returns before the six
  passes when the regular mesh is empty, the reference's order
  (`voxel_mesher_transvoxel.cpp:326-330` at the pin, by its reading); the
  block verdict here is that return taken before the scan.

So: a transfer of a known technique into a kernel that has none. The one
new piece is the closed form of a cell's activity on the ZXY row words, which
needs no transpose and no second layout.

## Checks run for this note

- Stored medians: a `python3 -I` script over
  `rust/target/criterion/*/new/estimates.json` (the table under Cost model).
- The closed form: `/tmp/silicon_checks/sign_words.py` (kept outside the
  repository) builds `W` and `A` for 503 sign fields and compares every cell
  with the kernel's case code: `fields checked: 503  cell mismatches: 0
  block-test mismatches: 0`.
- The face layers: `/tmp/silicon_checks/transition_faces.py` replays
  `face_to_block` and the loop bounds of `transition.rs`:
  `64 cells, 289 distinct samples, layer 1 or 17 along the normal, other
  coordinates 1..17` for each of the six faces.
- The active cells of the two spheres: `/tmp/silicon_checks/active_cells.py`
  rebuilds `RawSdfInput::sphere` and counts the cells of mixed corners:
  `sphere_16: active cells 680 (16.6 %)`, `sphere_32: 3176 (9.7 %)`.
- The arithmetic: `/tmp/silicon_checks/cost.py` (the volumes-and-areas
  decomposition, the per-frame figures).
- `uops.info/html-instr/DIVSS_XMM_XMM.html` and `…/DIVPS_XMM_XMM.html`: 200
  on 2026-12-25; their AMD Zen 5 sections read `Latency ≤ 10` / `≤ 9`,
  `Measured (loop): 2.50` for both; Zen 4: `≤ 11`, `3.00`.
- `lscpu`: AMD Ryzen AI Max+ 395, L1d 48 KiB a core, L2 1 MiB a core, up to
  5187 MHz. The clock the benches ran at is not known.
- Links: the four above answered 200 on 2026-12-25 (`curl -L`); the upstream
  sources were read from `raw.githubusercontent.com` at the pin, and the
  header is byte-identical to the copy the C++ harness keeps at
  `rust/cpp-baseline/build/meshers/transvoxel/transvoxel.h`
  (`cmp`).

## Not verified

- The cost of the scan: both figures are estimates; Step 0 is the measurement.
- The cost of the division in the Bit16 decode on this machine.
- How many of the mesh tasks without geometry at the opening pose are
  non-uniform.
- Anything on a phone, on K, or on Apple Silicon.
- That LLVM keeps the kernel's branches predicted with the new tests in
  place; the row skip removes about four branches in five, which should help.

## Screening

Skeptic's pass, 2026-12-25, branch `poc_new_math_formula` at `97a074e5`. Nothing
was built or run: no `cargo`, no Godot, no script of the repository. The
evidence is the code, the bench binary the scenario had already built
(`rust/target/release/deps/meshers_bench-6526174e42d1f3b7`, 01:31 today, read
with `llvm-objdump`, never executed), the ask's baseline, and three scripts
outside the repository (`/tmp/skeptic_checks/verify_words.py`, `gain.py`,
`mix.py`, run with `python3 -I`).

### Objections

1. **The experiment cannot see two of the three uses.** No bench sets
   `lod_hint`: `meshers_bench.rs:216-219` builds its input with
   `MesherInput::new` (`lod_hint: false`, `voxel_mesher.rs:78`),
   `block_task_bench.rs:198` writes `lod_hint: false`, and
   `transvoxel_bench.rs:101` calls `build_regular_mesh` directly. The
   transition passes run under `input.lod_hint && self.transitions_enabled`
   (`builtin.rs:437`), which only a `VoxelLodTerrain` sets
   (`voxel_terrain_core.rs:16905`); the survey says the same
   (`survey/meshing.md:67`: "no bench sets `lod_hint`"). So the face skip and
   the "before the six transition passes" half of the block return are never
   timed. The proposed `fjord_lod1_nosurface`, added the way its neighbours
   are, would time a block whose transitions do not run, and the note's
   diagnostic ("`uniform_16` under 3 µs while `fjord_lod1_nosurface` stays
   above 20 µs ⇒ the time is in the transition passes") cannot trigger.
   `fjord_lod*` also assert `vertices > 500` (`meshers_bench.rs:221-224`), so
   the block return does not fire in them either.
2. **The correctness gate as listed does not reach the changed code.** Every
   golden and kernel test calls the free function on an input of its own:
   `tests/transvoxel_parity.rs:82,147`, `tests/transvoxel_sphere.rs:68,92,150`;
   the typed-versus-dyn test makes `TypedSdfInput` and
   `VoxelBufferTransvoxelInput` itself and calls `build_regular_mesh`
   (`builtin.rs:1155-1175`). The words are built in `build_cells` and
   `run_typed_mesher` (`builtin.rs:370-477`), which only
   `TransvoxelMesher::build` reaches. The goldens pass whether or not the skip
   is right. The tests that do reach the new path assert counts and lockstep,
   never equality with the unskipped kernel.
3. **The constants fit the 16-voxel mesh block only.** A `u32` row word and
   the mask `0x1FFFE` hold for the padded side 19. The mesh block size is a
   runtime setting (`mesh_block_task.rs:411-413`, `:492-500`;
   `voxel_terrain_core.rs:3161`, `:3509-3522`; a test uses 32 at
   `mesh_block_task.rs:1612`). My replay of the note's literal mask on the
   bench's 32³ sphere (padded 35) marks 1,588 of 3,176 active cells inactive,
   and 10,916 of 13,736 on 64³: a wrong mesh, and no test would say so.
4. **The division premise of Step 0's third case is contradicted by the
   binary.** The Bit16 inactive-cell path is 54 instructions with one `divps`
   (`0x27186e-0x27192a` and the tail `0x271852-0x271868`; `divps` at
   `0x2718da`, `movmskps` at `0x2718f9`); the `f32` path is 61
   (`0x26f7d2-0x26f8a3` and `0x26f7a9-0x26f7cc`: four `movss`, four `xorps`,
   four `ucomiss`/`seta`). Both carry four bounds checks and a stack spill a
   cell. At 4–6 instructions a cycle a cell takes at least nine, and a
   `divps` 2.5–3 (uops.info, as the note reads it): the division hides behind
   the instruction stream. Bit16 is not slower than `f32` in the scan, so the
   gain on the Bit16 ids is "the same", not "at least", and `sphere_16_s16 −
   sphere_16` should be near zero. The same count shows the note's floor
   ("about twenty operations; … 4–5 µs") is low by three: in the hypothesis's
   favour.
5. **The tables cost more than 0.4 µs, and nothing is won where signs
   alternate.** 361 rows of 19 samples and 256 activity words are 11k–30k
   instructions, by how well the bits are packed: 0.35–1.5 µs. On a field
   that is 99 per cent active (my random p = 0.5 replay) they are pure cost,
   +1–6 per cent of the block, and the face and block tests never fire.
   `wide` 0.7.33 is a dependency (`voxel-core/Cargo.toml:48`) but `builtin.rs`
   does not use it (`grep -rn "wide::" voxel-core/src`: `generators/noise_lanes.rs`,
   `generators/fjord.rs`, `destruction/field/purr.rs`): the note's "the file
   already uses" is wrong, and the words are new code in the mesher.
6. **The frame-level share is small and nothing measures it.** An upload on K
   costs the owner thread 62 µs against 42.68 µs of worker time a block
   (`survey/meshing.md:64`), and the worst update publishes 7.9–10.6 ms of an
   arrival that calms in about 100 ms (`RELEASE_GATE.md:244-247`). One fBm
   block costs 112.9 µs to generate (`graph/single/ground_16_fbm`, the ask's
   baseline) against 25.9–45.7 µs to mesh. By the arithmetic under *Gain
   estimate* the change saves 0.7–1.2 ms of worker time an arrival on the 152
   surface blocks, and 0.7–2.9 ms more if 100–200 of the no-mesh positions are
   non-uniform: 0.6–4.1 per cent of the time to calm, which spread over
   100.2–117.3 ms in the ask's three K runs. "642 → 743–955 blocks a frame"
   is kernel throughput, not a frame number. The benches run on this desktop
   only (Zen 5, 16 cores, 5.0–5.19 GHz, `lscpu`); on the M5 Pro the kernel is
   88.5–88.8 per cent of the block (`survey/meshing.md:65`), on a phone
   nothing is known.
7. **The face skip is worth about 2 per cent and is the riskiest code.** A
   face without a crossing costs 0.23–0.36 µs by the binary: the 18,772 B
   reset is an unrolled fill of 18 stores per 8 cells (`0x25eb60-0x25ec5f`),
   then 64 cells × 9 samples through the sampler's `match` (the `&dyn` is
   devirtualized in this build: 32 calls, none indirect, in
   `0x25e980-0x261000`). A ground block has two one-signed faces of six (my
   replay: four faces write on a flat heightfield): about 0.5–0.7 µs of a
   45 µs block, against six hand-mapped face tests (`transition.rs:61-71`).
8. **Small errors.** 448 positions and 288 without a mesh is the count of
   LOD 0–3 (`COAST_BENCH.md:653-656`: 64, 144, 144, 96 positions; 14, 52,
   47, 47 meshes); with LOD 4 it is 488 and 59 per cent. The one-way block
   claim holds — a sign change in a face layer is between two 4-adjacent
   samples, which share a regular cell — and so does the face test, because
   the patches overlap with step 2; both should be comments in the code.

What holds: the closed form, re-derived and replayed against the kernel's
case code on 30 fields (spheres 16/32/64, random densities 0–100 per cent,
four heightfields, non-uniform air, a field with exact zeros): 0 mismatches
in every cell, the block test and the face test, with the mask that belongs
to the side. The inactive count of the two bench spheres is 680 and 3,176
active cells as the note says. `simplify_regular_mesh` returns on fewer than
three indices (`simplify.rs:168-172`), so the early return skips nothing that
acts. `AGENTS.md`: no rule is broken and none is bent silently — no `unsafe`
is needed, no golden changes, the `&dyn` fallback stays, the logic stays in
`voxel-core`.

### Gain estimate

- *Scan today.* 3,416 inactive cells × 54–61 instructions = 184k–208k; at 4–6
  instructions a cycle and 5.0–5.19 GHz, 5.9–10.4 µs. The 16↔32 decomposition
  redone with the exact active ratio 4.671 (`A = (8·25.94 − 139.75 − 7c)/(8 −
  4.671)`) gives `S` = 6.68–7.79 µs for a fixed part `c` of 1–2 µs. Taken
  together `S` ≈ 6–8.5 µs, the same on `f32` and Bit16.
- *Tables after.* 0.35–1.5 µs.
- `transvoxel/regular/sphere_16`: 25.94 → **17.8–21.4 µs (−17…−31 per cent,
  midpoint −24)**. The note's 17.5–22.4 stands.
- `block_task/single/sphere_16_halo`: 29.11 → 21.0–24.6 µs (−15…−28).
- `meshers/transvoxel/fjord_lod1/2/3`: 45.70 / 41.72 / 41.01 → 37.6–41.2 /
  33.6–37.2 / 32.9–36.5 µs if the scan is as on the sphere; with 20–40 per
  cent of the cells active (my heightfields have 6–69) −6…−21 per cent.
- A non-uniform block without a crossing, `lod_hint` set: 8.5–14.7 µs →
  0.35–1.5 µs. How many of the 288 are such is unknown; the generator fills a
  block uniformly only wholly above `PEAK + BAND` or below `BED − BAND`
  (`fjord.rs:24`, `:487-491`), so at LOD 0–2 most no-mesh positions inside the
  band should be non-uniform, at LOD 3–4 few.
- Per arrival: 0.6–1.2 per cent of the calm time from the surface blocks,
  up to 1.8–4.1 with 200 no-crossing blocks. Not to be seen in the K probe as
  it is run.

### Prior art

- **Lin, "Fast Cell Mask Building with Pseudo-SIMD Techniques"** (Voxelspace,
  12 December 2017). The blog is gone and the Wayback Machine holds no copy
  (`web.archive.org/cdx/search/cdx?url=voxelspace.wordpress.com/*` returned 0
  rows); the thread is
  [r/VoxelGameDev, 2017-12-18](https://www.reddit.com/r/VoxelGameDev/comments/7khmm8/fast_cell_mask_building_using_pseudosimd),
  and the code is [Lin20/BinaryMeshFitting](https://github.com/Lin20/BinaryMeshFitting),
  `BinaryMeshFitting/DMCChunk.cpp` (file history from 2018-03-28): sign bits
  packed along the contiguous axis into `u32` words (`samples[x * y_per_x + y
  * z_per_y + z_block]`, `:209`), per-cell bytes derived from neighbouring
  lines by the SWAR macro `EDGE_LINE` (`:20-30`), a 32-sample line skipped by
  `if (line == 0) continue;` (`:211-218`, `:274-275`), and the consumer
  testing eight cells with one `u64` (`if (mask != 0 && mask !=
  0xFFFFFFFFFFFFFFFF)`, `:458`) then `sub_mask != 0 && sub_mask != 255` a
  cell. Same layout (words along the contiguous axis, no transpose), same
  group skip, same inactive test; it derives the eight corner bits where the
  note derives one. The author, in the thread: cell masks "are used in just
  about every smooth extraction algorithm … marching cubes, surface nets,
  dual contouring, dual marching cubes, snapmc".
- **Novelty does not hold** as "the one new piece is the closed form of a
  cell's activity on the ZXY row words": that is Lin's cell mask reduced to a
  bit. What holds is the note's other sentence: a transfer of a known
  technique into a kernel that has none. The survey has no row for Lin; one
  belongs next to T10 and T12.
- **As the note says.** Gustafsson 2018 (T10) and Livnat 2005 (T12) are more
  remote. Upstream at `44ef4bf1` (read from the local checkout:
  `git -C "$GODOT_VOXEL" show
  44ef4bf1:meshers/transvoxel/transvoxel.cpp`, lines 242–256) compares eight
  raw samples a cell under "We must figure this out as fast as possible,
  because it will happen a lot", with no summary.
- Searches that found nothing nearer: bit-plane and SWAR corner codes for
  marching cubes, min/max block skipping (Parker 1998, Knoll 2006),
  `volumeToMesh` (OpenVDB skips by tree topology, not by sign words).

### Decisive experiment

**Step 0, no change to the engine.**

- In `transvoxel_bench`: `uniform_16` (`f32`) and `uniform_16_s16` (Bit16,
  decoded as `SdfSample for i16` does, `builtin.rs:179-184`). Predicted from
  the binary: 7–12 µs and 6–11 µs; `sphere_16_s16 − sphere_16` within ±1 µs.
- In `meshers_bench`: `fjord_lod1_nosurface_lodhint` (a block with
  `!is_uniform` and `vertices == 0`, asserted, **with `lod_hint: true` and
  `collision_hint: true`**) and `fjord_lod1_lodhint` (today's block with the
  same flags). Predicted: 8.5–15 µs, and 45.7 µs + 1.4–2.2 µs × the share of
  faces that write.

**Step 1.** Uses 1 and 2 only; words and mask derived from `voxels.size()`,
the unskipped kernel above side 32; the face test left out. The note's three
commands.

| outcome | criterion |
|---|---|
| confirmed | `sphere_16` ≤ 22.5 µs (−13 per cent; midpoint −24); `uniform_16` and `uniform_16_s16` ≤ 2 µs; `fjord_lod1_nosurface_lodhint` ≤ 2 µs; `fjord_lod1_lodhint − fjord_lod1` unchanged |
| refuted | `sphere_16` ≥ 24.4 µs (−6), or the `uniform_*` cases stay above 4 µs: the tables cost what the scan did |

**Correctness to add before the goldens mean anything.**
`transvoxel_build_with_words_equals_free_function`: `TransvoxelMesher::build`
against `build_regular_mesh` on the same `VoxelBuffer`, the five arrays equal,
at Bit8, Bit16 and Bit32, `lod_hint` and `collision_hint` on and off, on
random densities 0–100 per cent, heightfields, exact zeros, ±0.0 and a
non-uniform field without a crossing; `activity_words_match_the_case_code`
(the note's); a 32-voxel mesh block (`with_mesh_block_size(32)`) taking the
fallback and giving the same arrays.

The K probe is not the instrument: its spread (100.2–117.3 ms) is wider than
the 1–4 per cent expected. Phones and Apple Silicon after the desktop says yes.

### Verdict

**Rework.** Keep the row skip and the block return, for mesh blocks of side
32 or less, with the words sized from the buffer; leave the face skip out of
the first pass; time the block return with `lod_hint` set; add the identity
test through `TransvoxelMesher::build` before trusting the goldens. Confidence
0.7 that `sphere_16` falls by 10 per cent or more; about 0.15 that the K probe
can see the change at all.
