# silicon-fjord-column-lanes — the Fjord's per-voxel closure becomes a column pass on four lanes

Hypothesis note, R&D 5. Lens: memory layout, SoA and AoS, vector lanes,
alignment. Area: generation. Branch `poc_new_math_formula` at `97a074e5`,
written 2026-12-25. Nothing was built or run for it: no `cargo`, no Godot, no
script of the repository. Every number is one of:

- **stored** — the criterion median the run of 2026-12-25 01:33–01:40 left in
  `rust/target/criterion/*/new/estimates.json`, read in this session; the
  same figures are the ask's baseline (`generators/fjord_16` is in the stored
  set though not in the ask's list);
- **counted** — read from the code at the lines given;
- **derived** — arithmetic on the two, by `python3 -I`;
- **estimated** — a cost model from an operation count; Step 0 of the
  Experiment replaces it with a measurement.

Paths are from the root of the repository.

## Claim

`Fjord::generate_block` fills a block one voxel at a time through a closure
(`rust/voxel-core/src/generators/fjord.rs:514-536`). Fill it a column at a
time instead: for each row `z`, the four numbers of its sixteen columns in
four arrays (structure of arrays, made by four calls of the `column_4` the
file has), then for each column the SDF of four voxels of the column on four
lanes, quantized on four lanes, stored with one eight-byte write. The buffer
keeps Y innermost (`voxel_buffer.rs:2094-2106`), so a column is sixteen
contiguous voxels and nothing is shuffled. The raw bits of every voxel are
those of today's closure.

## Derivation

**Today.** `generate_block` loops over the rows `z` and hands each to
`read_write_area` with a closure (`fjord.rs:512-537`), which walks the typed
slice z outer, x, y inner (`voxel_buffer.rs:765-808`, `:2094-2106`; the
Bit16 arm `:789-793`). Per voxel the closure:

- tests `p.y == 0 && p.x % 4 == 0` and at the first voxel of a group takes
  four columns (`fjord.rs:523-526`, `column_4` `:421-465`, nine noises on
  lanes and the arithmetic between them on lanes, returned as four `Column`);
- takes `group[(p.x % 4) as usize]` — four fields through a dynamic index —
  and `y = bottom + step * p.y as f32` (`:527-528`);
- evaluates `Column::sdf` (`:82-87`):

```
rise   = y − floor
edge   = wall − 0.18 · |rise − 3|
tunnel = min(rise, min(ceiling − y, edge))
v      = max(y − height, tunnel).clamp(−BAND, BAND)          BAND = 24
```

- quantizes with `real_to_raw_voxel(v, depth)` (`:534`; `voxel_buffer.rs:231-240`),
  for Bit16 `snorm_to_s16(v · 0.002)` = `(clamp(v · 0.002, −1, 1) · 32767.0) as i16`
  (`rust/voxel-core/src/storage/funcs.rs:223-225`: truncation toward zero,
  saturating), and stores it as `u16` (`voxel_buffer.rs:792`).

**After.** For a row `z`, `height[16]`, `floor[16]`, `ceiling[16]`, `wall[16]`
come from four `column_4` calls (the lanes of a `LaneColumn` to four scalars
each, as `column_4` already does at `:457-464`). For a column `x`, the four
numbers are broadcast, and for `j` in `0..4`:

```
Y  = [ bottom + step·(4j+k) ]ₖ                      four lanes, each the scalar's own two roundings
v  = max(Y − h, min(Y − fl, min(ce − Y, w − 0.18·|Y − fl − 3|)))   then clamp(−24, 24)
r  = trunc( clamp(v · 0.002, −1, 1) · 32767.0 )     i32x4, then a saturating pack to four i16
```

One store of eight bytes per four voxels, two per column, 32 contiguous bytes.

**Why the bits are the same.**

- Every lane runs the operation sequence of the scalar with the same
  operands; Rust contracts no sum into a fused multiply-add, and `wide`'s
  `f32x4` multiply, add, subtract and abs are one instruction a lane.
- `min` and `max`: the scalar takes `f32::min`/`f32::max`, the lanes `wide`'s
  `f32x4::min`/`max` (`wide` 0.7.33, `f32x4_.rs:593-607`, `:658-672`:
  `rhs.is_nan().blend(self, min_m128(self, rhs))`). They differ only on a NaN
  operand and on +0 against −0. The three operands are differences of finite
  numbers — never NaN, and a zero only as +0 — and after the quantization
  either zero is the raw 0.
- The quantization: `clamp` and the multiplication are the same two
  operations (the clamp on lanes as `clamp_4` does it, `fjord.rs:57-61`, a
  compare and a blend a side, which is the scalar's branch on finite
  operands); `trunc_int` is `cvttps2dq`, which truncates toward zero and
  saturates as the cast does, and NaN gives 0 in both (not reachable here:
  `v` is clamped to ±24). A saturating pack is the `as i16` of the scalar.

So the block is the same at every depth that is put on lanes (Bit16, and
Bit32 as the bits of `v`); the other depths keep the closure. A block with a
passage in its box (`cuts` not empty, `:502-507`) keeps `excavate` per voxel
(`:529-533`): the lanes make `v`, the scalar folds the passages into it and
quantizes.

## Cost model

**Today, this machine (stored).**

| id | µs | what it holds |
|---|---:|---|
| `generators/fjord_16` | 30.05 | one block of 16³ at LOD 0, no passages, SDF at Bit16 (`generator_bench.rs:31-38`, `:65-70`) |
| `noise_lanes/lanes_4/2d_fjord` | 16.70 | 4,096 samples of the 2D kernel: 4.077 ns a sample |
| `generators/parts/fjord_noise_16` | 22.84 | the nine noises of a block by the crate's scalar API: 9.91 ns a sample |

The nine noises of a block are 2,304 samples (`height_4` six, `column_4`
three), on the lanes 2,304 × 4.077 ns = **9.39 µs**. The rest of the block is
30.05 − 9.39 = **20.66 µs**: 5.04 ns, about 26 cycles a voxel at the 5,187 MHz
of `lscpu`. The column arithmetic is about 540 vector operations and 12
square roots a group of four columns (counted from `fjord.rs:343-465`), 64
groups a block: 2.5–3 µs at three operations a cycle, more if the chains
through `smooth_4` and the blends bind. So the per-voxel loop is 13–18 µs
(**estimated**: no bench splits the two; `generation.md` says the same).

On the M5 Pro the same rest is 35.98 − 14.49 = 21.49 µs (`cpu.csv:11-12`;
the lanes are off there, the noise is the crate's), while the scalar noise
kernel runs 1.58 times as fast on that machine as here (6.29 against
9.91 ns a sample). The part that is the same on two cores so different is not
arithmetic; it is the per-voxel overhead: two conditions and a remainder a
voxel, four field loads through a dynamic index, three `f32::min`/`max`
with their NaN
sequences, the branchy `clamp`, a match on the depth (`voxel_buffer.rs:232-239`),
a second clamp and the cast — about 65–75 instructions with five to eight
branches a voxel (counted).

**After (estimated).** Four voxels: fourteen operations for the SDF, five for
the clamp and the product, one truncation, one pack, one store — about twenty
vector operations, five a voxel, 20.5k a block: 1.3 µs at three a cycle.

| | today | after | arithmetic |
|---|---:|---:|---|
| `generators/fjord_16` | 30.05 | 13.7–17.2 | 9.39 of noise + 2.5–6 of columns + 1.3 of loop + about 0.5 of buffer: −43 % … −55 % |
| fjord blocks a 16.67 ms frame, one thread | 555 (2.27 M voxels) | 969–1,216 (3.97–4.98 M) | the frame over the block |
| the arrival of K, `low` | 1,272 data blocks × 30.05 = 38.2 ms of worker time | 17.4–21.9 ms | the count is `paging.md`'s upper estimate |

The nine noises are not touched: `noise_lanes/lanes_4/2d_fjord` stays at
16.70 µs. On a little core the lanes lose less than scalar code does
(`rust/docs/benchmarks/android-1/README.md:52-57`: on `2d_block` the A55
takes 4.2 times the A78 for the crate and 2.3 times for the lanes); what that
does to this loop is not measured.

## Experiment

**Step 0 — isolate the loop, with no change to the engine.** In a throwaway
copy of `rust/voxel-core/benches/generator_bench.rs`, a case
`fjord_16_columns_off` whose generator is the Fjord with `column_4` replaced
by four constant `Column`s (no noise, no column arithmetic): `T_w` is the
per-voxel closure and the buffer around it.

| outcome | `T_w` |
|---|---|
| premise confirmed | ≥ 8 µs: the loop is what the change replaces |
| refuted | < 5 µs: the time is in the columns, and this note is void |

**Step 1 — the change.** A typed mutable accessor next to
`channel_typed_slice` (`voxel_buffer.rs:1496-1512`; none exists), or a typed
variant of `read_write_area`; the column pass in `generate_block`
(`fjord.rs:512-537`) for Bit16 and Bit32, the closure kept for the other
depths and for the passages.

```sh
cargo bench --locked -p voxel-core --bench generator_bench -- fjord_16 --warm-up-time 1 --measurement-time 3
```

| outcome | `generators/fjord_16` |
|---|---|
| confirmed | ≤ 20.0 µs: −33 %, against a stored interval of ±0.007 µs |
| strongly confirmed | ≤ 16.5 µs: −45 % |
| refuted | > 27.0 µs: under −10 % |

If the confirmation holds, the same bench with `lanes_4/2d_fjord` in
`noise_lanes_bench` should still read 16.70 µs: the kernel is not touched.

## Correctness

The same raw bits, voxel for voxel, block for block: no tolerance.

```sh
cargo test --locked -p voxel-core --test end_to_end_pipeline fjord_gives_the_same_bits_with_and_without_lanes
cargo test --locked -p voxel-core --lib generators::fjord
cargo test --locked -p voxel-core --test fastnoise_parity
```

The first holds the Fjord to itself with the noise lanes on and off, voxel
for voxel at Bit32 over a patch at three heights (`tests/end_to_end_pipeline.rs:608`);
the unit tests of the file are `four_columns_are_the_four_taken_one_at_a_time`
(`fjord.rs:634`), `blocks_are_the_single_samples_on_every_width_and_lod`
(`:679`), `single_samples_match_default_channel_storage` (`:784`),
`aligned_samples_match_across_lods_and_block_edges` (`:821`) and the five
others of `:550-870`. One test is to add,
`column_lanes_give_the_closure_bits`: today's closure kept as a
`#[cfg(test)]` function, both run over seeds × LOD 0–3 × Bit16 and Bit32 ×
origins about the cove and far from it × with and without passages, every
channel compared equal. None of these was run in this session.

The rules of `AGENTS.md`: the noise engine is vendored and gives the bits of
the C++ — it is not touched, and the lanes of this note are not the lanes the
switch `noise_lanes_enabled` turns off on Apple Silicon (`noise.rs:30-38`);
they are another kernel, and need a measurement of their own there before
they follow a profile. No `unsafe`: `wide`, as the file uses it.

## Prior art

- **Fused lanes.** [FastNoise2](https://github.com/Auburn/FastNoise2) (README,
  read on 2026-12-25): "The node-based approach keeps all noise generation
  and operations (add, multiply, blend, etc.) within the SIMD pipeline … the
  intermediate values stay in SIMD registers rather than being written to
  memory"; "the entire computation is fused and executed in SIMD, maximizing
  throughput and minimizing both memory allocation and bandwidth". The Fjord
  already does that for the columns (`column_4`); this note carries it to
  the one loop the file left scalar. A transfer (T14 of `survey/prior-art.md`).
- **Structure of arrays.** [AoS and SoA](https://en.wikipedia.org/wiki/AoS_and_SoA):
  the four numbers of sixteen columns side by side, then broadcast a column
  at a time; the output stays in the buffer's own order, so no transpose of
  the result.
- **In the repository.** The simple `Noise` generator makes the same split:
  four rows through the sampler on lanes, then a `set_voxel_f` a voxel
  (`rust/voxel-core/src/generators/simple.rs:379-411`) —
  `generators/simple_noise_16` is 52.74 µs against 30.14 µs of
  `graph/parts/noise3d_16_lanes`, 22.6 µs outside the kernel (stored), and
  what splits that is in no record. `fill_area` shows the depth-dispatched
  typed row loop the storage already has (`voxel_buffer.rs:713-757`).
- **Not this note, but a sibling.** `field-column-run-fill.md` proposes the
  same column fill for the Fjord, for the simple `Noise` and for the
  heightmap loops, with the same expected range on `generators/fjord_16`;
  `field-separable-column-memo.md` the memo of a column's noises across the
  Y-layers of a data box (`survey/generation.md`, Row 2 of the Seeds), which
  cuts the 9.39 µs of noise where this cuts the other 20.66. What this note
  adds to the first: the argument that the lanes give the closure's bits
  through `wide`'s `min` and `max`, the M5 Pro paying the same 21.49 µs
  outside its noise, and the typed mutable accessor the storage lacks.

## Checks run for this note

- Stored medians: a `python3 -I` script over
  `rust/target/criterion/*/new/estimates.json` (the table under Cost model).
- The arithmetic: `/tmp/silicon_checks/cost.py` (the noise share, the frame
  and arrival figures, the M5 Pro difference from `cpu.csv:11-12`).
- `wide` 0.7.33 from the local registry (`~/.cargo/registry/src/*/wide-0.7.33/src/f32x4_.rs`),
  read at the lines cited.
- `lscpu`: up to 5187 MHz.
- `rust/Cargo.toml`: `[profile.bench]` inherits `release` (opt-level 3, LTO
  fat, one codegen unit); no `.cargo/` directory at the root or under
  `rust/` and `RUSTFLAGS` unset in this session, so no target features
  beyond the baseline and the `wide` kernels are the SSE ones.

## Not verified

- The split of the 20.66 µs between the columns and the per-voxel loop:
  Step 0 is the measurement.
- That LLVM has not already vectorized the closure (the 5.04 ns a voxel say
  it has not; the conditions inside the y loop and the NaN semantics of
  `f32::min` are in its way).
- The cost of the column arithmetic on a machine where square roots and
  blends run at another pace.
- Anything on a phone, on K, or on Apple Silicon.
- The 22.6 µs outside the kernel of `generators/simple_noise_16`.

## Screening

Skeptic's review, 2026-12-25. Nothing was built or run: no `cargo`, no Godot,
no script of the repository, no bench. Evidence read in this session: the
sources at the lines cited, the stored criterion files, and the disassembly of
the bench binary `rust/target/release/deps/generator_bench-fca278c71ac010d7`
(built at 01:31, after the last change of `fjord.rs` at 00:33; HEAD
`97a074e5`), by `nm -C -S --size-sort` and by
`llvm-objdump -d --no-show-raw-insn -C`. `perf` is not installed, so no
profile was taken.

### Objections

1. **The loop costs what it costs because its closure is not inlined, and
   the note's model misses it.** `generate_block::{{closure}}` is a function
   of its own in the binary (`0x23d170`, 4,249 bytes: `column_4`, `height_4`
   and the nine kernels inlined into it), and `generate_block` (`0x23b340`)
   calls it once a voxel (`callq` at `0x23bdba` in the Bit16 arm). The
   executed path of a voxel is 104 instructions, not 65–75: 93 in the closure
   — five of prologue (four pushes and `subq $0x198, %rsp`, `0x23d170`–
   `0x23d176`: a 408-byte frame a voxel), seven of entry, nine to index
   `group[x % 4]` with its bounds check, nine for `y`, 38 for the SDF, nine
   for the per-voxel jump table on the depth (`0x23e14a`–`0x23e15f`), ten for
   the Bit16 quantization (`0x23e1af`–`0x23e1e7`), six of epilogue — and
   eleven in the caller's loop (`0x23bda0`–`0x23bdcc`: the index is formed
   again and checked again a voxel). Twenty-three of the 38 are the three
   `minss` and the `maxss` with the NaN fixup LLVM emits for
   `f32::min`/`f32::max` (`cmpunordss`, `andps`, `andnps`, `orps`) and the
   register copies around them (`0x23e099`–`0x23e0e9`). Both clamps are
   branchless `maxss`/`minss` (`0x23e0ec`–`0x23e100` and `0x23e1b7`–
   `0x23e1bf`): the "branchy clamp" of the note is not there. Five
   conditional branches a voxel, all regular, one indirect jump, one call.
   The conclusion of the note stands and is stronger than its count; the
   mechanism it gives is wrong, and that matters for the next two points.

2. **Step 0 cannot measure what it claims, and its refutation rule can
   reject a true premise.** With `column_4` replaced by constants the closure
   loses about 700 vector instructions and nine kernel calls; it becomes small
   enough that LLVM will likely inline it into the four `read_write_area`
   arms, and may then vectorize the y loop once its first iteration is
   peeled. `T_w` would read an inlined loop — of the order of 13–16 µs if it
   stays scalar, 1–3 µs if it is vectorized — and never today's outlined one.
   Which comes out is the compiler's decision, the very variable the step is
   meant to remove, and its "< 5 µs → refuted, the note is void" rule turns a
   vectorized build into a false refutation. The question of Step 0 is
   already answered by the disassembly: un-vectorized, scalar, through a
   call. Step 0 should gate nothing.

3. **The lanes are credited with what a scalar loop over a typed slice
   would also take.** Once the columns of a row are hoisted and the voxels go
   through `&mut [u16]` in plain loops, the call, the frame, the entry, the
   index and the jump table go without one lane: about 60 of the 104
   instructions by the count of objection 1. At the issue rate today's loop
   implies, that is 8–10 µs, so `generators/fjord_16` ≈ 22.5–24 µs (−19 % …
   −25 %) with no new correctness surface: the same scalar `Column::sdf` and
   the same `real_to_raw_voxel`. The lanes' own credit is that arm minus
   theirs (its 8–10 µs of loop against the 1.3–1.8 µs of the lanes): 6–9 µs.
   The experiment has no such arm.

4. **The end-to-end test named under Correctness is blind to the change.**
   `fjord_gives_the_same_bits_with_and_without_lanes`
   (`rust/voxel-core/tests/end_to_end_pipeline.rs:608`) fills blocks with the
   noise lanes on and off; both fills go through the one `generate_block`, so
   after the change both run the column lanes and a wrong quantization on the
   lanes passes it. The oracles that see the change are the unit tests that
   hold a block to `generate_single`: `fjord.rs:679` (widths 1..9, 6 by 3,
   LOD 0..4), `:821` (9 by 17 by 7, LOD 0..5) and `:550` (passages), all at
   Bit32.

5. **Bit16 — the production depth (`voxel_format.rs:86`) and the bench's —
   has no block-level oracle today.** Every block-level test of `fjord.rs`
   sets Bit32 (`:567`, `:705`, `:825`); at Bit16 there is a 1×1×1 block
   (`:784`) and the sign of two uniform blocks (`:852`). The lane
   quantization is new code at exactly the depth without a test. The test the
   note proposes to add is necessary, not optional, and should hold a block
   to the scalar `sdf` through `real_to_raw_voxel(·, Bit16)`, not only to the
   kept closure.

6. **The partial groups are not specified.** The claim names Bit16, Bit32
   and the passages, and says nothing of a width or a height that is not a
   multiple of four. The tests use widths 1..9 with a height of 6
   (`fjord.rs:692`) and 9 by 17 by 7 (`:823`): lanes past the end of a column
   and columns past the end of a group are where such a change goes wrong.
   Either the tail is written one voxel at a time in the scalar's
   operations, or such blocks keep the closure; either is right, but it has
   to be said.

7. **The K figures are worker time, not the time a player waits for.**
   1,272 data blocks is an upper estimate (`survey/paging.md:112-114`). The
   calm time of the arrival (100.2, 117.3 and 100.3 ms in the three runs of
   the ask) is not on record as proportional to worker time, and I could not
   derive that it is from `paging.md:20-31` and `:104-119`: data comes first
   and the meshes behind it. The arrival figure of the note (38.2 →
   17.4–21.9 ms) is arithmetic on worker time and may stay arithmetic.

8. **Where the gain is smaller, and where it is not measured.** A block with
   a passage in its box keeps `excavate` a voxel (`fjord.rs:529-533`; the
   mine's cuts, `rust/demo/mine/mine.gd:77`): there the lanes replace only
   the `Column::sdf` part. Blocks above `PEAK + BAND` or below `BED − BAND`
   return early (`:487-492`) and gain nothing. Nothing was measured on a
   phone or on Apple Silicon: on both this loop would be NEON code nobody has
   timed, and there the noise lanes are a different kernel
   (`generators/noise.rs:30-38` switches them off on Apple Silicon).

9. **Smaller points.** (a) With `v` in [−24, 24] (`fjord.rs:86`, and
   `excavate`'s `.min(BAND)` at `:213`), `v·0.002` is within ±0.048: the
   clamp to ±1 of `snorm_to_s16` and the saturating pack can never bind on
   the no-passage path; two multiplies, one `cvttps2dq` and the cut to 16
   bits are the whole quantization. (b) The four lane vectors of `Y` depend
   on `p.y` only: four a block, not a column. (c) `fast_min`/`fast_max` —
   the plain `minps`/`maxps`, `wide` 0.7.33 `f32x4_.rs:567` and `:632` — are
   what make the fourteen operations of the SDF; `min`/`max` carry the same
   NaN fixup as the scalar (`:593-607`, `:658-672`, read in the local
   registry) and cost six a piece. The operands are differences of finite
   numbers, so neither NaN nor −0 arises and either operand order gives the
   scalar's bits. (d) `field-column-run-fill.md` proposes the same fill for
   the Fjord with a wider range (13.4–18.4 µs): for the Fjord the two notes
   are one hypothesis.

### Gain estimate

Recomputed from the stored medians and the disassembly; nothing measured.

- Noise: 576 kernel calls a block (`fjord.rs:344-350`, `:425-427`: six and
  three a group of four columns, 64 groups); `noise_lanes/lanes_4/2d_fjord`
  is 16,699.045 ns for 1,024 calls, 16.3 ns a call → 9.39 µs. The note's
  figure stands.
- Buffer: `with_size`, the 8 KiB fill of `decompress_channel`, the compress
  scan and the drop, 0.2–0.4 µs (the ask's `buffer_lifecycle` row is 155.6 ns
  for create + fill + compress + decompress).
- Columns: 701 vector instructions in the column path of the closure (a
  static count over `0x23d192`–`0x23e01c`, the transposition of the four
  `Column`s included), about 44.8k a block: 2.2 µs at 4 a cycle, 2.9 at 3;
  to them about 30 `divps` and 12 `sqrtps` a group whose throughput I did not
  model. 2.5–6.5 µs. (The note counts 540.)
- The loop, by elimination: 30.05 − 9.39 − 0.3 − (2.5 … 6.5) = **13.9–17.9
  µs**. An independent floor: 104 instructions a voxel, 55 in the FP domain;
  at six FP-domain micro-operations a cycle — the widest I have reason to
  assume for Zen 5, not a figure I verified — that is 9.2 cycles a voxel,
  7.3 µs, and only if every other instruction hides behind them. Either way
  it is over the note's 8 µs.
- After: 9.39 + (2.5 … 6.5) + 1.3–1.8 (27–28 vector instructions a group of
  four: 14 for the SDF, 4 broadcasts, 4 for the quantization, a store, the
  loop) + 0.3 = **13.5–18.0 µs, −40 % … −55 %, centre about 15.5 µs
  (−48 %)**, against the note's 13.7–17.2. The confirmation line of 20.0 µs
  needs today's loop to be at least 11.2 µs; by elimination it is 13.9–17.9.
- The scalar control of objection 3: about 22.5–24.2 µs (30.05 minus the
  loop plus 0.58 of it); the lanes' own credit over it, 6–9 µs.
- K: 1,272 × 13.5–18.0 µs = 17.2–22.9 ms of worker time. The calm time of
  the arrival is not derived.
- The frame arithmetic of the note (555 → 926–1235 blocks of 16.67 ms on one
  thread) follows from the same two numbers and says nothing beyond them.

### Prior art

The note claims no novelty, and there is none to claim; what it says of its
neighbours holds.

- [FastNoise2](https://github.com/Auburn/FastNoise2) README (read
  2026-12-25): "the entire computation is fused and executed in SIMD,
  maximizing throughput and minimizing both memory allocation and bandwidth";
  "the intermediate values stay in SIMD registers rather than being written
  to memory". A fused node graph is what `survey/prior-art.md` T14 lists as
  had for the lanes and lacking for the graph.
- The reference engine at the pinned revision `44ef4bf1` (read from the local
  clone by `git show`): `FastNoise2::get_noise_2d_series` runs
  `GenPositionArray2D` over two contiguous arrays of positions
  (`util/noise/fast_noise_2.cpp:347-381`), and the graph node hands it the
  wires' buffers (`generators/graph/nodes/noise.h:693-704`): SIMD noise over
  an SoA buffer is upstream's design. Its simple `VoxelGeneratorNoise` still
  writes a voxel at a time through `set_voxel_f` in z, x, y loops
  (`generators/simple/voxel_generator_noise.cpp:189-236`), as this port's
  `Noise` does (`generators/simple.rs:382-411`).
- [AoS and SoA](https://en.wikipedia.org/wiki/AoS_and_SoA): "a single SIMD
  register can load homogeneous data". Textbook.
- The nearest Rust work found: [elcritch/sdfy](https://github.com/elcritch/sdfy),
  an SDF library whose "SIMD implementations evaluate four distances per call
  on SSE2 and NEON", rendering "in four-pixel SSE2/NEON packets" with
  "scalar tails" for what is left — the same shape (four lanes and a scalar
  tail) over image spans, not voxel columns.
- Five searches found no published work on a laned, bit-identical column
  fill of a voxel buffer. That is weak evidence: five queries, one engine.

### Decisive experiment

Step 1 of the note with the gate removed and a control added. On this
machine; none of it was run in this review.

1. No Step 0. The premise is settled by the disassembly under objection 1.
2. Two arms in one build, each on a typed mutable accessor next to
   `channel_typed_slice` (`voxel_buffer.rs:1496`; grep finds no mutable one),
   each hoisting the row's sixteen columns out of the per-voxel path:
   - **B, the control:** `&mut [u16]` or `&mut [u32]` and today's scalar
     `Column::sdf` and `real_to_raw_voxel`, voxel by voxel. The same bits by
     construction.
   - **C, the hypothesis:** B with the SDF on four lanes of y.

   ```sh
   cargo bench --locked -p voxel-core --bench generator_bench -- fjord_16 --warm-up-time 1 --measurement-time 3
   ```

   A is the stored 30.05 µs. The lines of the note for C (≤ 20.0 µs
   confirmed, ≤ 16.5 µs strong, > 27.0 µs refuted). B − C is what the lanes
   add; under about 3 µs, the scalar loop is the change to keep.
   `transvoxel/regular/sphere_16` (25.94 µs in the ask), run in the same
   session, is the machine's control; `2d_fjord` at 16.70 µs is untouched
   code and guards nothing but a drifted machine.
3. On the new binary, `nm -C -S --size-sort` and `llvm-objdump -d`: no
   `generate_block::{{closure}}` symbol of a size above zero, and
   `minps`, `maxps`, `cvttps2dq` in the loop. If a helper is outlined again,
   the bench will say so and this says why.
4. Correctness, in this order: the three commands of the note (the first is
   a regression guard, not a test of the change), then
   `column_lanes_give_the_closure_bits` at Bit16 and Bit32 over seeds × LOD
   0..3 × 16³ and the odd shapes of `fjord.rs:692` and `:823` × with and
   without passages, against both the kept closure and the scalar `sdf`
   through `real_to_raw_voxel`.
5. System level, after the block is confirmed: the stream probe's arrival on
   K, three runs against the ask's 100.2 / 117.3 / 100.3 ms.

### Verdict

Keep. The claim survives: the per-voxel loop is the larger half of a Fjord
block, the SoA row and the lanes remove it, and the bits can be held. The
experiment is changed as above: Step 0 out, the scalar control in, the Bit16
oracle in. Confidence that the bench shows a gain past the confirmation line:
0.8.

Not verified in this review: the split between the columns and the loop (by
elimination only); the issue rate assumed for the floor; anything on ARM or
Apple Silicon; the calm time of K after the change.
