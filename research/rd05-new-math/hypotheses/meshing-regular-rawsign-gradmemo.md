# meshing-regular-rawsign-gradmemo — the regular kernel: raw signs for the skip, a corner-gradient memo, and sign words for uniform runs

Branch `poc_new_math_formula` at `97a074e5`, written on 2026-12-25.

Nothing was built or run for this note: no cargo, no Godot, no script of the
repository. Numbers are of four kinds, each labelled:

- **counted** — read from the code (`path:line`) or from a formula that
  reproduces the bench's input (the script in the appendix, run with
  `python3 -I`);
- **static** — read with `nm` and `objdump` from the bench binary the
  scenario had already built
  (`rust/target/release/deps/block_task_bench-a8fd7d55878db059`), never
  executed;
- *estimate* — arithmetic on the above with a stated price per operation;
- quoted — a document or a page, with its reference.

Criterion medians are the ones the ask gives for this machine.

## Claim

The regular kernel decodes every sample it looks at: `sample_column` turns
four samples into `f32` and takes the case bits from the decoded values
(`rust/voxel-core/src/meshers/transvoxel/regular.rs:143-155`, `:233-239`). A
decode of a 16-bit sample is an integer-to-float convert, an **f32 division by
32 767**, a `max`, a multiply and a negation
(`rust/voxel-core/src/meshers/builtin.rs:179-184`,
`rust/voxel-core/src/storage/funcs.rs:198-202`). The C++ reference this port
follows compares the **raw** samples for the skip and decodes only the cells
that cross the surface (`transvoxel.cpp:242-251`, `:279` at the pinned
revision).

So a 16³ block of the bench sphere decodes **27 040 samples at most**
(16 384 in the scan + 12 a created vertex) where the reference decodes 16 096.

Three changes, bit-identical in output:

- **A. Raw signs, lazy values.** `RegularMesherInput` grows
  `is_negative(i)`, true ⇔ `sample_f32(i) < 0.0`, implemented on the raw
  sample; the scan uses it and a column is decoded only when a cell needs
  values, at most once a row.
- **B. One gradient a corner.** A two-deck memo of 19 × 19 `Vector3f`, indexed
  by the corner and `z & 1`, reset once a block; `get_corner_gradient`
  (`regular.rs:512-531`) runs once a corner instead of twice a created vertex.
- **C. Sign words** (optional, after A and B are measured). The corner signs
  as 17-bit rows; a row of 16 cells is tested with about twelve word
  operations, and uniform runs of 64 cells disappear.

Decodes on the bench sphere: **27 040 → 8 384 (−69 %)** for 16³, **175 424 →
38 080 (−78 %)** for 32³.

## Derivation

### A. The predicate

`sign_f(v) = v < 0.0` (`regular.rs:73-76`) on the decoded value. Per depth
(`builtin.rs:83-96`, `:172-191`; `funcs.rs:179-208`):

| depth | decode | `decoded < 0.0` ⇔ |
|---|---|---|
| Bit8 | `-(max(v / 127, -1) × scale_inv)` | `v > 0` |
| Bit16 | `-(max(v / 32767, -1) × scale_inv)` | `v > 0` |
| Bit32 | `-raw` | `raw > 0.0` |
| Bit64 | `-(raw as f32)` | `(raw as f32) > 0.0` |

`v = 0` decodes to `-0.0`, which is not less than `0.0`, as `v > 0` is false.
A default method `self.sample_f32(i) < 0.0` serves every other input.

### B. What is decoded today (counted)

Per visited cell `sample_column` decodes 4 samples (`regular.rs:233`,
`:236`): 4 × 4 096 = 16 384 on a 16³ block, whatever crosses it. Per created
vertex in the interior branch, two gradients of 6 samples (`:394-395`,
`:512-531`); the two coincident branches make one (`:429`, `:460`). The
appendix reproduces the bench's sphere (`rust/voxel-core/benches/transvoxel_bench.rs:36-69`)
and counts the cells, columns and corners:

| sphere | cells | active | columns an active cell touches | corners a vertex touches | V | decodes now | after A | after B | after A + B |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 16, r = 6 | 4 096 | 680 | 908 | 792 | 888 | 27 040 | 14 288 (−47 %) | 21 136 (−22 %) | **8 384 (−69 %)** |
| 32, r = 13 | 32 768 | 3 176 | 4 228 | 3 528 | 3 696 | 175 424 | 61 264 (−65 %) | 152 240 (−13 %) | **38 080 (−78 %)** |

V is the parity fixture's count (`REPORT.md:46-47`). "Now" charges 12 a
vertex; the 210 vertices by which V exceeds the 678 crossing edges of the
model are, by my reading of `regular.rs:454-456`, coincident vertices that
are charged 6, so 27 040 is an upper bound (about 25 780 with that split).
After A: 4 a column + 12 a vertex. After B: 16 384 + 6 a corner. After A + B:
4 × 908 + 6 × 792.

Active cells are 16.6 % of the 16³ block and 9.7 % of the 32³: the scan
decodes 3 416 and 29 592 cells, respectively, to discard them.

### C. Why the output does not move

- A decoded value is the same function of the same raw sample wherever it is
  computed; A only stops computing values nobody reads, and the predicate it
  replaces is equivalent (table above). The case code of every cell is
  unchanged.
- The memo returns the six reads and three subtractions of
  `get_corner_gradient` on the same corner, or the stored result of exactly
  that computation. The corners a vertex touches lie in `[1, 17]³`, whose
  gradient reads stay inside the 19³ padded buffer (`[0, 18]³`).
- C decides "case code is 0 or 255" from the same eight signs. With the
  corner signs `S[z][y]` as 17 bits along x:

```
A = S[z][y] | S[z][y+1] | S[z+1][y] | S[z+1][y+1]      (any negative)
B = S[z][y] & S[z][y+1] & S[z+1][y] & S[z+1][y+1]      (all negative)
a0 = A & 0xFFFF          a1 = (A >> 1) & 0xFFFF
b0 = B & 0xFFFF          b1 = (B >> 1) & 0xFFFF
active = (a0 | a1) & !(b0 & b1)        bit x - 1 = cell x
```

  visited with `trailing_zeros`, so the order of cells — and therefore of
  every vertex and index — is the order of today's loops.

### Static: what the compiler does with a decode today

In the binary already built, the typed kernels are inlined into the two
`TransvoxelMesher::build_cells::{{closure}}` bodies (6 167 and 5 443
instructions; each holds three call sites of `Cache::reset_reuse_cells`, one
a typed depth, and sign-extended byte and word loads): 37 `divps` and 12
`divss` sites, 40–46 `cvtdq2ps`, no `ymm`.
So the decodes are inlined and SLP packs part of them four wide; the build is
baseline x86-64. The two `VoxelBufferTransvoxelInput` kernels carry 44
`divss` and 15 `divps` each.

### The price of a division (quoted)

[uops.info](https://uops.info/html-instr/DIVSS_XMM_XMM.html) and its
`DIVPS_XMM_XMM` page, read on 2026-12-25: AMD Zen 5 — latency ≤ 10, measured
throughput 2.50 cycles for `divss` and for `divps` (xmm); AMD Zen 4 — 3.00.

## Cost model

**The divisions in the decodes, 16³, on this machine** (*estimate*: 2.5
cycles a `divss` or a 4-wide `divps` on Zen 5, 3.00 on Zen 4; clock assumed
5.14 GHz; the convert, `max`, multiply and negation of a decode come on top
and share their ports with the rest of the kernel):

- if every decode runs four wide: 6 760 divisions × 2.5 = 16.9 k cycles =
  **3.3 µs**;
- if every decode is scalar: 27 040 × 2.5 = 67.6 k cycles = **13.2 µs**.

**After A + B** (8 384 decodes): 1.0–4.1 µs. **Saved: 2.3–9.1 µs.**

**On `block_task/single/sphere_16_halo`** (29.109 µs; the 16-bit path with
the pool): 26.8–20.0 µs, **−8 % to −31 %**. The kernel alone is about 26 µs
of that block (29.109 minus the 2.59 µs of assembly that
`block_task/parts/gather_16` 15.692 µs minus `generate_16` 13.102 µs leaves).
The three divisions a vertex of `normalized_not_null` and the one of `t`
stay: 3 552 a block, 1.7 µs.

**On `transvoxel/regular/sphere_16`** (25.946 µs, the f32 path: no decode):
B removes 5 904 reads and 984 gradient evaluations of 27 040 reads, and C
the scan of 3 416 cells; *estimate* −8 % to −15 %; the experiment measures.

**Memo overhead.** 8 664 B of decks and 96 B of tags reset a block
(0.14–0.27 µs at 32–64 B a cycle; today's reuse cache resets 14 440 B,
`structures.rs:175-182`), and two lookups a created vertex, against 984
gradient evaluations and 5 904 decodes less.

**C.** 256 rows × about 12 operations and 4 913 sign reads, against 4 096
cells × 4 loads: *estimate* 1–2 µs, 3–7 % of the block.

**Blocks a frame of one worker thread** (4 096 samples a block): 573 today,
622–833 after A + B.

**In the frame on K.** 152 non-uniform meshes in the 100.2 ms arrival
(`rust/docs/RELEASE_GATE.md:253`): 152 × 2.3–9.1 µs = 0.35–1.38 ms, **0.4–1.4 %**
of the calm. As with the transition passes, this is a gain of the worker's
throughput per block, not of K's time to calm.

## Experiment

**Before changing anything — the price of a decode on this machine.**

1. Add to `rust/voxel-core/benches/transvoxel_bench.rs` the case
   `transvoxel/regular/sphere_16_sdf16`: the same sphere quantized as the
   storage quantizes (`VoxelBuffer::set_voxel_f`'s `snorm_to_s16(value ×
   QUANTIZED_SDF_16_BITS_SCALE)`, `rust/voxel-core/src/storage/voxel_buffer.rs:235`),
   given through an input whose `sample_f32` is the 16-bit `SdfSample`
   conversion (`builtin.rs:179-184`; `TypedSdfInput` is private to
   `builtin.rs`, so the bench either repeats those two lines or `builtin.rs`
   exposes a constructor for benches), with a fresh cache and output an
   iteration like the existing case.
2. From `rust/`:
   `cargo bench -p voxel-core --bench transvoxel_bench -- 'transvoxel/regular' --noplot`

| `T(sphere_16_sdf16) - T(sphere_16)` | Verdict |
|---|---|
| ≥ 4 µs | confirmed: decodes are a scalar or half-packed cost; A and B pay |
| 2–4 µs | confirmed, at the low end of the model |
| < 2 µs | refuted on this machine: the decodes are nearly free here; A and B are worth their bytes only where a division is slow |

**After A and B.**

3. `cargo bench -p voxel-core --bench block_task_bench -- 'sphere_16_halo' --noplot`:
   confirm if ≤ 26.8 µs (−8 %; 20.0 µs at the top of the model); refute if
   > 28 µs.
4. `cargo bench -p voxel-core --bench meshers_bench -- 'meshers/transvoxel' --noplot`:
   `fjord_lod1/2/3` (45.70 / 41.72 / 41.01 µs, the 16-bit path with the pool):
   confirm if each is ≤ 0.95 of its median; their vertex counts are printed
   by nothing, so no model predicts them.
5. Step 2 again: `T'(sdf16) - T'(sphere_16)` ≤ 35 % of what it was
   (8 384 of at least 25 780 decodes).

**C, only if A and B confirmed:** the same two commands; confirm if
`sphere_16` and `sphere_16_halo` lose a further ≥ 1 µs each.

**On K**, the probe of `rust/docs/RELEASE_GATE.md:230-237`: no PROBE field
times the kernel; `worst_ms`, `over18`, `over25` are the guard.

## Correctness

Same bits (section C of the derivation). Tests by name:

- `rust/voxel-core/tests/transvoxel_parity.rs::matches_golden_sphere_16`,
  `::matches_golden_sphere_32` — counts, indices and integer masks exact,
  floats within the suite's small tolerance (`REPORT.md:44-45`);
- `rust/voxel-core/tests/transvoxel_sphere.rs::sphere_produces_a_closed_mesh`,
  `::empty_block_produces_no_geometry`;
- the unit tests of `regular.rs`: `build_regular_mesh_empty_volume_emits_no_geometry`,
  `…_fully_solid_volume_emits_no_geometry`,
  `…_half_space_produces_watertight_slice`,
  `…_emits_normals_on_both_sides_of_the_plane`;
- a new test that pins this change: 1 000 seeded random 19³ blocks at each
  depth (8, 16, 32 bit; samples equal to 0 and to −32768; a plane exactly on
  samples; a surface only in the padding), built by the old and the new code,
  `vertices`, `normals`, `lod_data`, `indices` compared by `to_bits`;
- the sample counter `TRANSVOXEL_SAMPLE_COUNT` (`builtin.rs:35-38`,
  `cfg(test)`) on the bench sphere: today 25 780–27 040; after A + B ≤ 8 600;
- `rust/voxel-core/tests/transvoxel_tables_parity.rs` (the tables, untouched).

`AGENTS.md`: no noise, no class, no `unsafe` — raw compares, a memo and word
arithmetic are plain Rust. The golden data is generated from the pinned C++
(`rust/cpp-baseline`), which already skips on raw samples; the port comes
back to it.

## Prior art

- **The reference implementation, pinned revision
  `44ef4bf1e9914fed7c02b5577c494ff11342d2d2`:** `transvoxel.cpp:242-251`
  skips a cell on **raw** samples ("We must figure this out as fast as
  possible, because it will happen a lot") and decodes its eight corners at
  `:279` only then. **A is a port of that, with the column sharing the Rust
  scan already has** (4 decodes a column instead of 8 a cell). The same file
  computes two corner gradients for each created vertex; it has no memo.
- **B.** No source that I could verify describes or times a corner-gradient
  memo in a CPU mesher of this kind. Two searches on 2026-12-25 returned the
  original paper of Lorensen and Cline (normals by central differences at the
  cube's vertices, interpolated) and implementations' notes; the search
  engine's summary asserted that optimized libraries precompute a gradient a
  grid point, which I could not verify in a source and do not use. The memo
  is a proposal, not a transfer.
- **C.** Skipping a region by the signs of its corners is the block-level
  form of Livnat's span-space search (`research/rd05-new-math/survey/prior-art.md`,
  T12), and the bit-column algebra is the repository's own
  `rust/voxel-core/src/meshers/cubes/packed.rs:6-103` (adapted from
  [binary-greedy-meshing](https://github.com/cgerikj/binary-greedy-meshing)
  per `research/rd04-2b-packed/README.md:29-39`).
- **`survey/meshing.md`**, hot spot 2 and seeds 2 and 3 of "Mesh task", names
  the sign bitmap and the shared gradient; this note counts what they save.

## Not verified

- How much of the decode SLP packs at run time: the static counts show both
  `divps` and `divss` sites, not their execution counts. The range of the
  model is that uncertainty; step 2 of the experiment closes it.
- The clock of the cores; 5.14 GHz is a specification figure, not a reading.
- The split of the 888 vertices into interior and coincident: inferred from
  the crossing-edge count, not printed by the mesher.
- The vertex counts of the fjord blocks: printed by nothing.
- Cortex-A55 and A78: the price of an f32 division there is in no document of
  the repository and was not looked up; the lanes record of the A16 times
  noise, not the kernel.
- Lengyel's paper and any published timing of a gradient memo: not found.

## Appendix — the count model

Run with `python3 -I`; it reproduces `RawSdfInput::sphere` and counts; it is
not the mesher. `V` is given from the fixture, not derived.

```python
import math
MIN, MAX = 1, 2

def sphere(inner, radius):
    n = inner + MIN + MAX
    c = inner * 0.5
    s = [[[0] * n for _ in range(n)] for _ in range(n)]   # [z][x][y]; 1 where the value is < 0
    for z in range(n):
        for x in range(n):
            for y in range(n):
                d = math.sqrt((x - MIN - c) ** 2 + (y - MIN - c) ** 2 + (z - MIN - c) ** 2) - radius
                s[z][x][y] = 1 if -d < 0.0 else 0
    return n, s

def analyse(inner, radius, V):
    n, s = sphere(inner, radius)
    lo, hi = MIN, MIN + inner
    active = set()
    for z in range(lo, hi):
        for x in range(lo, hi):
            for y in range(lo, hi):
                cs = (s[z][x][y], s[z][x+1][y], s[z][x][y+1], s[z][x+1][y+1],
                      s[z+1][x][y], s[z+1][x+1][y], s[z+1][x][y+1], s[z+1][x+1][y+1])
                if 0 < sum(cs) < 8:
                    active.add((x, y, z))
    corners = set()
    for z in range(lo, hi + 1):
        for x in range(lo, hi + 1):
            for y in range(lo, hi + 1):
                for dx, dy, dz in ((1, 0, 0), (0, 1, 0), (0, 0, 1)):
                    if x+dx <= hi and y+dy <= hi and z+dz <= hi and s[z][x][y] != s[z+dz][x+dx][y+dy]:
                        corners.update(((x, y, z), (x+dx, y+dy, z+dz)))
    cols = set()
    for (x, y, z) in active:
        cols.update(((x, y, z), (x+1, y, z)))
    cells = inner ** 3
    return dict(cells=cells, active=len(active), cols=len(cols), corners=len(corners), V=V,
                now=4*cells + 12*V, A=4*len(cols) + 12*V, B=4*cells + 6*len(corners),
                AB=4*len(cols) + 6*len(corners))

for args in ((16, 6.0, 888), (32, 13.0, 3696)):
    print(analyse(*args))
# {'cells': 4096, 'active': 680, 'cols': 908, 'corners': 792, 'V': 888, 'now': 27040, 'A': 14288, 'B': 21136, 'AB': 8384}
# {'cells': 32768, 'active': 3176, 'cols': 4228, 'corners': 3528, 'V': 3696, 'now': 175424, 'A': 61264, 'B': 152240, 'AB': 38080}
```

## Screening

Skeptic's pass, 2026-12-25, on `poc_new_math_formula` at `97a074e5`. Nothing
was built, run or timed: no `cargo`, no Godot, no script of the repository,
and the bench binaries were disassembled, not executed. Every claim is
labelled: **read** (`path:line`), **static** (`objdump -d -C` of
`rust/target/release/deps/block_task_bench-a8fd7d55878db059`, function
`TransvoxelMesher::build_cells::{{closure}}` at `0x25c540`, which the
scenario had built), **run** (`python3 -I`, scripts of my own on stdin),
**quoted** (a page read today), *estimate* (arithmetic on the above). The
figures of the base are the medians the ask gives. Not run: any test of the
repository, on the criterion that a check not executed here is not passed.
Scratch of this pass: seven files in `/tmp` (`skeptic_block_task_bench.dis`,
`skeptic_vtk_sst3d.cxx`, five `skeptic_mc_*.pyx`), created and removed; the
other `/tmp/skeptic_*` directories are not this pass's and were not touched.
If another pass used one of these seven names, this pass's write or removal
could have clobbered it; that cannot be checked after the fact.

What reproduces: the appendix's counts (run: 680 active cells, 908 columns,
792 corners, 678 crossing edges); the static counts of the note (37 `divps`,
12 `divss`, 40–46 `cvtdq2ps`, no `ymm`); the predicate at every depth (run:
`decoded < 0` equals `raw > 0` over all 65 536 `i16` and 256 `i8` values,
`decode(0)` is `-0.0`, `decode(-32768)` is `500.0`); the quoted C++
(`git show 44ef4bf1…:meshers/transvoxel/transvoxel.cpp` in the local
checkout: eight raw compares `sdf_data[i] > isolevel`, then `sdf_as_float`
on the corners of the cell that stays); uops.info (Zen 5 `DIVSS` and `DIVPS`
measured 2.50, latency ≤ 9–10; Zen 4 3.00); the tests by name exist
(`tests/transvoxel_parity.rs:380`, `:385`, `tests/transvoxel_sphere.rs:83`,
`:136`). The bit algebra of C is right.

### Objections

1. **The upper half of the cost model is excluded by the base.** `T(block_task/single/sphere_16_halo) − T(transvoxel/regular/sphere_16)` = 29.109 − 25.946 = 3.163 µs, and the assembly of the gather is 15.692 − 13.102 = 2.590 µs (`block_task_bench.rs:359-376`). So: the decodes' price D, plus the pool and the task's overhead, minus what the f32 bench pays for a fresh cache and output each iteration (`transvoxel_bench.rs:94-103`), comes to **0.573 µs**. D can only be large if those fresh allocations are large: 14.4 KB of reuse decks, 888 × 40 B in three `Vec`s grown by doubling, 3 912 indices, some fifty `malloc`/`free` pairs. The same relation holds on the M5 Pro: 24.44 − (11.60 − 8.30) − 21.70 = −0.56 µs (`rust/docs/benchmarks/m5-pro-2026-12-20/cpu.csv:6-9`, `:70`), under another allocator. *Estimate*: the allocations cost 2–4 µs, so D is about 1–4.5 µs here. Not measured: their size. The note's 9.1 µs saved needs D ≈ 13 µs.

2. **"All scalar" is excluded statically.** The Bit16 scan loop of the built binary (`0x25f162`–`0x25f23a`: 54 instructions, 216 B for an inactive cell) decodes a column with one `punpcklwd`/`psrad` gather, one `cvtdq2ps`, **one `divps`** (`0x25f1ea`), `maxps`, `mulps`, `cmpltps`, `movmskps`. The Bit8 loop (`0x261392`–`0x2614aa`) is the same. The vertex path of the Bit16 kernel carries **three `divps`** for the twelve gradient decodes (`0x25f925`, `0x25f93c`, `0x25f945`, read by the order of the sites) before its `sqrtss`. So the divider sees 4 096 + 3 × 888 = 6 760 divisions, not 25 780–27 040: 16.9 k cycles = **3.3 µs** at 2.5 cycles. The 13.2 µs bound and the experiment's "≥ 4 µs: scalar or half-packed" row are dead; the note's uncertainty ("the share SLP packs at run time") is closed by the listing. The machine is a Ryzen AI Max+ 395 with a 5187.5 MHz maximum (`lscpu`); Zen 5 by its model, not read from a register.

3. **The division can hide, and step 1 does not measure A.** The scan spends 54 instructions (Bit16) and 61 (f32: `0x25d0b9`–`0x25d1b3`, four `movss`, four `ucomiss`/`seta`, four panic branches for the index checks, stack spills) on every inactive cell, sixteen of them the decode and its gather. A division of 2.5 cycles fits under that. If it does, D < 2 µs, step 1 says "refuted", and the note's conclusion ("worth their bytes only where a division is slow") does not follow: A would still shorten the loop, by about eight instructions a cell. Step 1 compares f32 with Bit16; whether A pays is only shown by A.

4. **C is gated on the wrong condition.** "C, only if A and B confirmed" ties the sign words to the price of a division, which they do not depend on. C drops the scan of 3 416 inactive cells on the f32 path as well as on Bit16, where A has nothing to drop, and it brings A's lazy column decode with it: a cell that stays decodes its two columns on demand. 116 of the sphere's 256 rows carry no active cell (run, the model extended). The f32 estimate "−8…−15 % from B and C" is nearly all C: on f32 a gradient is six plain loads, and B saves 984 of 1 776 of them, about 1–2 %. Where C does not apply: a block whose surface fills it (overhangs, caves, rubble of the destruction add-on), where most rows are active and the sign table is paid for nothing. The active share of the fjord blocks is printed by nothing.

5. **The memo as written returns a stale gradient.** "Indexed by the corner and `z & 1`, reset once a block" with "96 B of tags" — one bit for each of 722 slots — cannot tell a corner at `z` from one at `z + 2`. The vertical lines of the bench sphere are touched near its bottom (z ≈ 3–5) and near its top (z ≈ 13–15): same (x, y), same deck. The tag must carry the layer (a byte holding `z`, the deck cleared when z advances by two, or a generation stamp); the correctness section does not say so. The parity test would catch it. (Also: 8 760 B at 32–64 B a cycle is 137–274 cycles, 0.027–0.053 µs at 5.14 GHz, not 0.14–0.27 µs.)

6. **The correctness list misses three things.** *(a) Margin.* The goldens and every bench run at 0.0 (`builtin.rs:236-239`); the Godot class defaults to 0.02 (`rust/voxel-gdext/src/meshers.rs:653`, `:2039-2047`); the destruction add-on passes 0.01 (`rust/voxel-core/src/destruction/mesh.rs:113`). With a margin every crossing edge takes the interior branch (`regular.rs:362-368`): the coincident branches (`:426`, `:454`) are what the goldens exercise, the interior branch what the demo runs. The 210 vertices above the 678 edges are coincident at 0.0 (25 780 decodes) and interior at 0.02 (27 040). The random old-versus-new test must run at all three margins, and must say how the old code is kept (a `cfg(test)` copy or recorded `to_bits`). The parity suite allows a float tolerance (`REPORT.md:41-42`), so it does not prove "same bits". *(b) A fourth caller.* `destruction/mesh.rs:109-134`, `:301-306` builds the regular mesh from its own `Grid` on tiles of `(size − start).min(16) + 3` (`:260-263`): non-cubic at the edge of a volume. A 19 × 19 memo and 17-bit rows must be sized from the block; `tests/destruction_slice.rs` and `tests/destruction_unions.rs` belong in the list. *(c)* Other mesh block sizes are admitted (`rust/voxel-gdext/src/lod_terrain.rs:1990`; a test sets 32, `rust/voxel-core/src/terrain/lod_clipbox.rs:849`).

7. **No case times what most tasks pay.** 288 of 448 mesh tasks at the opening pose end without geometry (`survey/meshing.md`, hot spot 6). A gathered block that is dense but never changes sign fails `is_uniform` (`voxel_buffer.rs:874-888`) and pays the whole scan and nothing else. No bench has such a block, and it is the one case that times the scan, the ceiling of A and of C, without a line of kernel change.

8. **Noise, and the wrong hardware for half of the verdict.** Day-to-day drift is 1–3 % (0.3–0.8 µs on 25.9 µs); step 4's "≤ 0.95 of the median" on `fjord_lod1` (45.44–46.01 µs in the base) is inside it unless baseline and candidate run in interleaved rounds, as `scripts/bench_align_series.py` runs them. The decision is made on a Zen 5, where a division is 2.5 cycles. On the Cortex-A55 — six of the eight cores of the Galaxy A16 — `FDIV` S-form has a hazard of 10 cycles and a throughput of 1/10, scalar and ASIMD alike (Arm, *Cortex-A55 Software Optimization Guide* v2.0, §3.5.1 Table 4, §4.11, §4.16). There 6 760 divisions are ≥ 67.6 k cycles, about 34–38 µs at 1.8–2.0 GHz, if the kernel packs on aarch64 as it does on x86-64, and 25 780 × 10 if it does not; no aarch64 binary was read. Nothing times the terrain mesher on that phone, and its frame at `medium` is GPU-bound (43–48 ms of 44–50, `rust/docs/benchmarks/android-1/README.md:88-89` as quoted in `survey/prior-art.md`). The rule has one branch and two machines will not give one verdict.

9. **K cannot show the gain.** The arrival calms at 100.2 / 117.3 / 100.3 ms in the three runs of the base; a change of 0.2–1.4 ms is ten times under that spread. The pool there has one thread, and the main thread publishes 152 uploads at 62 µs (`rust/docs/RELEASE_GATE.md:253`): *estimate* 9.4 ms of publication against 4.4 ms of meshing at the halo rate. "573 blocks a frame" is 16 667 / 29.109, a rate; `render_ops=573` of the PROBE line is another thing with the same number.

### Gain estimate

*Estimate*, on the base and the static counts; nothing timed.

- **D**, the decodes' whole price here: at most 3.3 µs of divider time plus the decode's sixteen instructions a cell, and no more than the f32 bench's allocations + 0.57 µs. About 1–4.5 µs.
- **A + B on `sphere_16_halo`** (29.109 µs): 0.69 × D and a shorter loop, **1.5–3.5 µs → 27.6–26.2 µs, −5…−12 %**, ceiling about 5 µs. The note says 2.3–9.1 µs (−8…−31 %). Its confirm threshold, 26.8 µs, sits at the top of my range; its refute threshold, 28 µs, at the bottom.
- **B alone on `sphere_16`** (f32): 0.3–0.8 µs, 1–3 %.
- **C on either depth**: 3 416 inactive cells at 6–15 cycles, less the 6 859 sign reads, **3–8 µs, −10…−30 % of the kernel**, if the loop costs what its 61 instructions suggest. The largest and the surest item on this machine, and the one the note leaves for last.
- **K**: 152 × 1.5–3.5 µs = 0.23–0.53 ms = **0.2–0.5 %** of the arrival (with C 0.5–1.1 ms), under the spread of its runs.
- **A55-class**: if the kernel packs there, the decodes' divisions alone are some 34–38 µs a block, perhaps the larger part of it; an unknown share of a frame that is GPU-bound.

### Prior art

- **A** is the pinned reference's own skip, verified at `44ef4bf1` (above). The reference uses `s16_to_snorm_noclamp`, the port clamps (`builtin.rs:159-162`); the predicate holds for both. VTK's `vtkSynchronizedTemplates3D` selects on the raw value as well (`v1 = (*s1 < value ? 0 : 1)`, `Filters/Core/vtkSynchronizedTemplates3D.cxx`). Not new; the note says so.
- **B.** The claim "no source I could verify describes or times a corner-gradient memo in a CPU mesher" holds after two more checks. VTK computes a central-difference gradient at both ends of every edge and keeps one flag so the left end is not done twice (`VTK_CSP3PA`, `:193-214`; "this flag keeps up from computing gradient for grid point 0 twice", `:409`). scikit-image's Lewiner kernel computes the eight corner gradients of each cube and leaves "todo: we can potentially reuse these similar to how we store vertex indices in face layers" (`src/skimage/measure/_marching_cubes_lewiner_cy.pyx`, blob `20067eec`, the same at v0.25.2). So the memo is a small engineering step that a mainstream implementation names and has not taken; it is not a discovery, and the repository's survey names it already (`survey/meshing.md`, seeds 2 and 3).
- **C.** The trivial-case rejection is in every mesher, the reference included; the row-of-words form is the repository's own `cubes/packed.rs` algebra. One search found no published timing of a bit-row skip in a marching-cubes kernel; the search engine's summaries were not used as evidence.
- **Not in the note: a decode without a division.** `((v as f64) * (1.0 / 32767.0)) as f32` equals `(v as f32) / 32767.0` in every one of the 65 536 `i16` values, as the quotient and as the full decode with the clamp and the scale, and `127.0` in all 256 `i8` values (run: `python3 -I`, numpy 2.5.5, IEEE float32 and float64; a wrong variant with the reciprocal first rounded to float32 differs in 1 536 values, so the check has power). Why: the exact quotient `v / 32767` is never a float32 midpoint, since 32767 divides `v` only for 0 and ±32 767, so the double rounding is one rounding. Not run in Rust. It serves every path that decodes, the transition passes too, where A + B serve the regular typed kernel alone. On the A55 an `FMUL` is two a cycle against one `FDIV` in ten (same guide, §4.11). It changes a function that "Matches `s16_to_snorm`" in form while equal in result over all of its inputs: a decision for the owner, after a Rust test over all 65 536 values.

### Decisive experiment

1. **Before any kernel change**, two more cases in `transvoxel_bench`, in the harness of `sphere_16`: `flat_16` and `flat_16_sdf16`, a dense 19³ block whose values vary and never change sign (the 16-bit one quantized as `real_to_raw_voxel` does, `voxel_buffer.rs:231-242`), plus the note's `sphere_16_sdf16`. `flat_16` is the scan alone on f32, `flat_16_sdf16 − flat_16` the decodes' price in the scan with no vertex in the way, and `flat_16` the ceiling of A and C. From `rust/`: `cargo bench -p voxel-core --bench transvoxel_bench -- 'transvoxel/regular' --noplot`, in three rounds in turns with the baseline. `flat_16` under 2 µs: C is worth little here. `flat_16_sdf16 − flat_16` under 1 µs and `sphere_16_sdf16 − sphere_16` under 2 µs: A's half that C does not give is worth little here, and B too.
2. **Implement C first** — the sign words with the lazy column decode — and measure `transvoxel/regular/sphere_16`, `block_task/single/sphere_16_halo` and `meshers/transvoxel` against the baseline in interleaved rounds; a gain is one beyond the spread of the baseline's rounds. Then B, with the tag carrying `z`. Both at the three margins and on a non-cubic block.
3. **In the same bench**, a fourth input whose decode is the double-precision multiply. If it takes as much off the 16-bit cases as A + B do on this machine, it is three lines against a trait method and lazy state, and it is the lever where a division is slow.
4. **A weak ARM core decides for itself**: the cases of step 1 on an A55-class device, before anything is said of the phone.

### Verdict

**rework.** The code reading holds and the direction is right: A is the reference's own skip, the predicate is exact at every depth, the counts reproduce. The model's upper half and its order do not. The decodes are packed and cost at most about 3 µs of divider time here, so A + B are worth −5…−12 % of the worker's block, not −8…−31 %, and K will not show it. C is the larger and more certain item, it does not depend on the division's price, and the note leaves it for last behind a gate that can close for an unrelated reason. The memo needs a layer key, and the correctness list needs the three margins and the destruction caller. Try C first with the flat-block pair added, keep A + B for what the flat pair and the phone say. Confidence that the experiment as written shows a real gain: 0.4.
