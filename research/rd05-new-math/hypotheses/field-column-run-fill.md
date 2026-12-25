# field-column-run-fill

* Area: generation. Branch `poc_new_math_formula`, HEAD `97a074e5`, 2026-12-25.
* Status: a hypothesis. Nothing was built or run with cargo or Godot. Every
  number below is **quoted** (from the ask's list of this machine's medians,
  or from `rust/docs/RELEASE_GATE.md` at `75eb5f78`), **counted** from the
  code at the line named, or **derived** by the arithmetic shown. Paths are
  from the root of the repository; file names without a directory are in
  `rust/voxel-core/src/`.

## Claim

In the three generators that write one SDF value a voxel through the
generic storage call, the path to the voxel costs more than the field does.
They are the Fjord (`generators/fjord.rs:514-536`: `read_write_area` with a
closure that receives a `Vector3i` a voxel), `Noise` (`generators/
simple.rs:383-413`: `set_voxel_f` a voxel) and the heightmap loop of `Waves`,
`Flat` and `HeightmapNoise` (`generators/base.rs:254-262`: `set_voxel_f` a
voxel, sixteen to a column).

The buffer keeps Y innermost (`storage/voxel_buffer.rs:2204-2206`: `index =
y + size.y·(x + size.x·z)`), so a column `(x, z)` is one contiguous run of
`size.y` values. Fill it as one: take the channel's typed slice once a block,
and for each column evaluate the per-voxel function on four lanes of `y`,
quantize on four lanes, and store the raw values four at a time into the run.

```
raw[voxel_index(x, 4g + k, z)] = q_depth( φ(C, bottom + step·(4g + k)) )     (1)
    k = 0..3, g = 0..size.y/4, on f32x4;  the four indices are consecutive
q_16(v) = s16( clamp(v·0.002, −1, 1) · 32767 )                voxel_buffer.rs:234-236, storage/funcs.rs:223-225
φ:  Fjord      ψ(C, y) of fjord.rs:82-87 (the note field-separable-column-memo, its (3))
    Noise      (noise(y) + 2·(y − h₀)/H − 1) · period          simple.rs:399-402
    heightmap  iso_scale · (y − h)                             base.rs:257-260
```

Invariant: every raw voxel is bit-identical to today's at every depth: each
lane performs the scalar's IEEE operations in the scalar's order
(`+`, `−`, `×`, and `min`/`max`/`clamp` written with the scalar's rules for
NaN and the sign of zero), and the quantizer is the same three operations.

Expected gain on this machine: `generators/simple_noise_16` from
**52.72 µs to 32–34 µs (1.54–1.64 times)**; `generators/fjord_16` (30.05 µs,
the stored median) to 13.4–18.4 µs (1.63–2.24 times).

## Derivation

**What a voxel costs today.** The evidence is by subtraction, on this
machine, from the ask's list:

```
generators/simple_noise_16          52.719 µs
graph/parts/noise3d_16_lanes        30.141 µs   the 3D kernel on the lanes, 4096 samples
                                   ─────────
other                              22.578 µs  = 5.51 ns a voxel
```

The `Noise` generator samples one 3D value a voxel through the same lane
kernel (`simple.rs:390-398`). Two ids time that kernel on 4096 samples of a
16³ block: `noise_lanes/lanes_4/3d_block` 30.035 µs at frequency 0.01
(`rust/voxel-core/benches/noise_lanes_bench.rs:226`) and
`graph/parts/noise3d_16_lanes` 30.141 µs at frequency 0.05
(`rust/voxel-core/benches/graph_bench.rs:156-166`, `:197-203`); the kernel's
time does not follow the frequency. The 22.58 µs left are the
loop of `simple.rs:383-413`: two products and two sums a voxel and
`set_voxel_f`. A bare `set_voxel` in a tight loop is 0.66 ns
(`packed_array/voxel_access/set_voxel 16³ block`, 2.7038 µs / 4096); a typed
fill is 0.0165 ns a voxel (`packed_array/voxel_access/fill 16³ block`,
67.62 ns / 4096). So 5.5 ns is eight times the store and more than a 3D
noise sample costs against it (7.36 ns, `RELEASE_GATE.md:126`).

What each call walks (`set_voxel_f`, `voxel_buffer.rs:682-685`): the depth
of the channel; `real_to_raw_voxel`'s `match` on it (`:231-240`); `set_voxel`
(`:667-671`); `decompress_channel`'s test of the compression (`:892-896`);
`voxel_index` with three casts to `usize`, two products and two sums
(`:2204-2206`); the channel's bounds check; `set_u64`'s `match` on the typed
storage and its bounds check (`:367-374`). None of it depends on the voxel;
all of it runs 4096 times. In the Fjord the closure is called from
`for_each_index_and_pos` (`:2094-2106`), which builds a `Vector3i` for each
voxel, and the closure takes two remainders, a conversion and a `match` on
the depth a voxel (`fjord.rs:523-534`).

The Fjord's share is by the same subtraction: `generators/fjord_16` is
30.05 µs (the stored median of 2026-12-25,
`rust/target/criterion/generators/fjord_16/new/estimates.json`, read in this
session), its nine noises are 2304 × 4.077 ns = 9.39 µs, and the column
arithmetic is 1.5–4.5 µs by an op count (the note
field-separable-column-memo, its cost model). So the per-voxel loop is
16.2–19.2 µs: 3.9–4.7 ns a voxel. Two generators put the generic path at
3.9–5.5 ns a voxel.

**What it costs as a run.** Per four voxels of a column, counted from the
formulas:

| generator | operations per four voxels | per block (256 columns × 4 groups) |
|---|---|---|
| `Noise` | `t` 2, `bias` 2, `d` 2, quantize 7, convert and store 5: **18** | 18.4k |
| Fjord | `y` 1, `ψ` 17, quantize 7, convert and store 5: **30** | 30.7k |
| heightmap | `y − h` 1, `iso·` 1, quantize 7, convert and store 5: **14** | 14.3k |

The lane kernels retire about ten such operations a nanosecond on this
machine (the 2D kernel: about 170 vector operations in 16.3 ns a call;
`noise_lanes/lanes_4/2d_fjord`, 16.702 µs / 1024 calls). At 8–12 a
nanosecond the run costs W = 1.5–2.3 µs for `Noise`, 2.5–3.7 µs for the
Fjord, and the model takes W ∈ [2, 4] for both. The stores are contiguous:
four `u16` at `4g + size.y·(x + size.x·z)`, one 64-bit store each.

**The quantizer is the same in lanes.** `real_to_raw_voxel(v, Bit16)` is
`funcs::snorm_to_s16(v·QUANTIZED_SDF_16_BITS_SCALE)` (`voxel_buffer.rs:234-236`)
= `(clamp(v·0.002, −1, 1)·32767) as i16` (`storage/funcs.rs:223-225`), with
`clamp(x, lo, hi) = min(max(x, lo), hi)` and `max(a, b) = if a > b { a }
else { b }` (`math/funcs.rs:11-17`, `:39-42`). In lanes: `v·0.002` is one
operation a lane; `x.max(splat(−1)).min(splat(1))` with `wide::f32x4::max`
and `min`, which return the other operand where one is NaN on every target
(`wide-0.7.33/src/f32x4_.rs:590-624`, `:655-689`: `vmaxnmq_f32` on NEON, a
blend on SSE), is `funcs::clamp`'s answer for every input, NaN included
(`max(NaN, −1) = −1`, `min(−1, 1) = −1`); `·32767.0`; `trunc_int()` gives the
`i32` the cast gives, since the value lies in [−32767, 32767] and no
saturation is reached. `Bit8` is the same with 0.1 and 127; `Bit32` stores
`to_bits`; `Bit64` widens to `f64`. The depth is matched once a block.

**`ψ` in lanes keeps the scalar's rules.** `Column::sdf` uses `f32::min`,
`f32::max` and `f32::clamp`. The lane form writes them as comparisons and
blends, as `clamp_4` already does (`fjord.rs:55-61`): `min(a, b)` as
`a.cmp_lt(b).blend(a, b)`, `max(a, b)` as `a.cmp_gt(b).blend(a, b)`. With
those, a NaN passes as the scalar's `clamp` passes it, a NaN operand of
`min` gives the other operand as `f32::min` does, and two zeros of different
signs give the one the scalar's `if` gives. `Bit32` stores the bits, so the
sign of zero is visible there, and the tests compare at `Bit32`.

**What stays scalar.** A Fjord block that a passage box crosses keeps
today's loop: `excavate` reads the position and a scalar `get_noise_3d` of
the crate a voxel (`fjord.rs:144-170`, `:529-533`) and is not a column
function. The blocky branch of the heightmap loop is already a `fill_area`
(`base.rs:263-278`).

**Why it was not seen.** No bench isolates the write path of a generator:
`packed_array/voxel_access/*` time the storage calls in their tightest loop,
and the generators' benches time the whole block. The crate states the rule
itself: a source test demands that "write-box style loops should dispatch
channel depth once before iterating voxels" (`voxel_buffer.rs:3255-3259`),
and the generators above dispatch it once a voxel.

## Cost model

This machine, one thread, the ask's medians.

| id | today | = | after | gain |
|---|---|---|---|---|
| `generators/simple_noise_16` | 52.72 µs | 30.14 (noise) + 22.58 (other) | 30.14 + W, W ∈ [2, 4] → **32.1–34.1** | **1.54–1.64×** |
| `generators/fjord_16` (a miss; 30.05 µs, stored) | 30.05 µs | 9.39 (noise) + A + V, A ∈ [2, 5] | 9.39 + A + W → **13.4–18.4** | **1.63–2.24×** |

The corner cases: A = 2, W = 4 → 15.39 (1.95×); A = 5, W = 2 → 16.39
(1.83×); A = 0 would give 11.39 (2.64×) and is not claimed.

In voxels a frame on one thread: `simple_noise_16` 1.29 M → 2.0–2.1 M; the
Fjord 2.27 M → 3.7–5.1 M.

**With the memo of field-separable-column-memo.** There a hit block is the
per-voxel loop alone; this note is what makes that loop small. Together, on
the arrival of the home pose (1056 sampled blocks, 174 misses, 882 hits,
120 cleared by the verdict; that note's table):

```
arrival generation = 19·(N + A + L_m) + 155·(N + A + W + L_m) + (882·k − 101·k)·(W + L_h)
                     + 101·k·0.4 + 882·(1 − k)·(N + A + W + L_m)
N = 9.42, A ∈ [2, 5], W ∈ [2, 4]; L_h ∈ [0.6, 2.6] and L_m ∈ [2.0, 4.6]: the hit and the
first block's share of the table the workers share (that note's revision); k = 0.989
                     →  4.7–9.3 ms, against 31.73 ms today: 3.4–6.7×
```

That is the product of two projections, each unmeasured; it is here to show
that the two changes do not overlap: the memo removes the column work, the
run removes the per-voxel path.

**On a weak core.** No generator but the noise kernel has a number on a
Cortex-A55 (`rust/docs/benchmarks/android-1/README.md:36-50`). An in-order
core pays each dependent step of the path above at its latency, so the
per-voxel path should cost it more, not less, than 3.8–5.5 ns; the run's
ratio there is not estimated.

**Not changed.** The mesher, the gather of a mesh block (`block_task/parts/
gather_16`, 15.69 µs, another typed path this note does not touch), the
graph generator (the note field-lane-graph-rows), the noise.

## Experiment

The smallest one that decides it: `Noise` first, 25 lines of
`rust/voxel-core/src/generators/simple.rs`.

1. Add to `VoxelBuffer` the mutable counterpart of `channel_typed_slice`
   (`storage/voxel_buffer.rs:1496`): a crate-private
   `with_channel_typed_mut<T: Pod>(channel, |&mut [T]|)` that decompresses
   once and lends the typed slice, so that a generator never casts bytes by
   hand. (The byte view `channel_bytes_mut`, `:1437-1440`, is upstream's
   `get_channel_as_bytes` and would do on a little-endian target.)
2. In `Noise::generate_block` (`simple.rs:368-422`): take the `Bit16`,
   `Bit8`, `Bit32` or `Bit64` slice once; the two uniform slabs of a column
   (`:372-378`, `:414-420`) become one `fill_area` each, on the column's
   run; the sampled loop keeps its four-row noise call (`:390-398`) and
   computes `t`, `bias`, `d` and the quantizer on `f32x4`, storing the four
   raw values at `voxel_index(size, x, y, z)`. A switch
   `set_column_runs(bool) -> bool` beside `set_noise_lanes`
   (`generators/noise.rs:46-48`) keeps the old loop for the tests.
3. Run, before and after:

```sh
cd rust
cargo bench --locked -p voxel-core --bench generator_bench -- 'simple_noise_16$' --warm-up-time 1 --measurement-time 3
```

| id | before | predicted after | confirms | refutes |
|---|---|---|---|---|
| `generators/simple_noise_16` | 52.72 µs | 32.1–34.1 µs | ≤ 38 µs (≥ 1.39×) | ≥ 47 µs (< 1.12×) |

A result between the two is the per-voxel path costing less than the
subtraction says; then the Fjord's share `V` is smaller too.

4. The Fjord second (`fjord.rs:512-537`): the same typed run with `ψ` on
   four lanes; blocks with `!cuts.is_empty()` keep today's closure. Measure
   with the memo off, on `generators/fjord_16_walk` (that note's id, all
   misses: before 30.05 µs): predicted 13.4–18.4 µs; confirms ≤ 20 µs
   (≥ 1.50×); refutes ≥ 25 µs (< 1.20×). With the memo on,
   `generators/fjord_16_stack6`: `(30.05 + L_m) + 5·(W + L_h)` = 45–68 µs,
   against 180.3 today (`L_h`, `L_m`: the table's share of a hit and of a
   first block, that note's revision).
5. The heightmap loop third (`base.rs:254-262`), the same form; it has no
   bench today and needs one (`generators/heightmap_noise_16`).

## Correctness

The same bits, at every depth:

* New test `column_runs_are_the_voxel_writes_in_the_same_bits`: the three
  generators, with the switch off and on, over the patch the lanes test uses
  (four blocks by four at each of the heights −24, −8, 8, 24;
  `tests/end_to_end_pipeline.rs:423-499`), at `Bit8`, `Bit16`, `Bit32` and
  `Bit64`: the raw voxel of every position equal, 0 different. At `Bit32`
  the comparison sees the sign of zero. Run on the lanes and off them.
* New test `lane_quantizer_is_real_to_raw_voxel`: `q_depth` on the lanes
  against `real_to_raw_voxel` on a sweep that includes `±BAND`, `±100`, the
  multiples of 1/500 around 0, the values at which `v·0.002` rounds to
  ±1, `±0.0`, `±inf`, NaN and a denormal, at the four depths: the same
  `u64` for all.
* The existing tests, unchanged: `cargo test --locked -p voxel-core --test
  end_to_end_pipeline simple_generators_give_the_same_bits_with_and_without_lanes`
  (`:417`) and `fjord_gives_the_same_bits_with_and_without_lanes` (`:608`);
  the unit tests `blocks_are_the_single_samples_on_every_width_and_lod`
  (`fjord.rs:678`, `Bit32`), `aligned_samples_match_across_lods_and_block_edges`
  (`:820`, `Bit32`), `separate_passages_preserve_the_shelf_and_match_block_samples`
  (`:549`), `distant_vertical_blocks_are_uniform_even_on_reuse` (`:851`);
  `sdf_float_roundtrip_16bit` and `sdf_quantization_constants_match_cpp_ranges`
  (`storage/voxel_buffer.rs:2514`, `:2464`);
  `voxel_buffer_hot_paths_use_depth_hoisted_helpers` (`:3239`), which the
  new helper must keep true.
* The block's state after the run: `Compression::None` and the same bytes as
  today's loop before `compress_uniform_channels` (`fjord.rs:538`), which
  stays where it is.

No `unsafe`: `wide` is a dependency (`rust/voxel-core/Cargo.toml:48`), and
the typed slice is lent by `VoxelBuffer` itself.

## Prior art

* **Upstream writes the graph's slice into the typed channel.** At the
  pinned upstream commit `44ef4bf1e9914fed7c02b5577c494ff11342d2d2`,
  `generators/graph/voxel_generator_graph.cpp:451-470`:
  `channel_data[dst_i] = convert_func(sdf_scale * src_data[src_i]); … dst_i
  += x_stride;` over a `Span<Data_T>`, with the depth matched once
  (`:473-540`: `get_channel_as_bytes`, then `reinterpret_cast_to<uint16_t>`
  and `snorm_to_s16`). The port's graph writes through `set_voxel_f` a voxel
  (`rust/voxel-core/src/generators/graph/generator_graph.rs:865-880`); that
  is the other note's subject.
* **Upstream's other generators write a voxel at a time, and the port
  inherits it.** `generators/simple/voxel_generator_heightmap.h:86`:
  `out_buffer.set_voxel_f(sdf, x, y, z, channel);` inside `for (int y = 0; y
  < bs.y; ++y, gy += stride)`; `generators/simple/voxel_generator_noise.cpp:202,
  :214, :236`: `buffer.set_voxel_f(...)`. The port is `base.rs:261` and
  `simple.rs:374, :405, :416`. So this is a known cost that upstream pays
  too, in these two generators; what is proposed is to apply to them what
  upstream applies to its graph.
* **The buffer already has the run primitives.** `fill_area` fills typed
  ZXY rows (`rust/voxel-core/src/storage/voxel_buffer.rs:703-758`);
  `read_write_area` is "the safe Rust counterpart of C++ `write_box_template`"
  (`:760-808`), depth dispatched once. The Fjord uses the second but hands it
  a closure that indexes by `Vector3i`; this note asks for the slice itself.
* **Lanes in the port.** The Fjord's columns are four lanes (`fjord.rs:3-9`),
  the noise nodes of a graph are four lanes (`rust/voxel-core/src/generators/graph/runtime.rs:2977-2991`,
  `:3148-3172`), `Noise` samples four rows of a column (`simple.rs:379-398`).
  None of them carries the lanes to the store.
* **A SIMD pipeline end to end.** FastNoise2's README: "The node-based
  approach keeps all noise generation and operations (add, multiply, blend,
  etc.) within the SIMD pipeline. This means when combining multiple noise
  types or applying modifiers, the intermediate values stay in SIMD
  registers rather than being written to memory."
  ([FastNoise2](https://github.com/Auburn/FastNoise2), read 2026-12-25).
  This note is the same principle for the last three operations of a
  generator: the quantizer and the store.
* **In the repository.** `research/rd05-new-math/survey/generation.md`
  lists the seeds: "Compute the sixteen columns of a row once into a tile,
  then fill each column as one contiguous run of sixteen voxels" (`:245-247`),
  "Let a generator that fills every voxel skip the fill of `decompress_channel`"
  and "Learn uniformity while writing" (`:309-311`), "Write four voxels of a
  column with one store" and one `fill_area` a slab (`:280-283`). This note
  adds the price of the path by subtraction, the op counts, the exact lane
  form of the quantizer and of `ψ`, and the numbers of the experiment.
* **Beside this note.** `silicon-fjord-column-lanes.md` in this directory
  (the lens of layout and lanes, read 2026-12-25) proposes the Fjord's
  column pass independently: the same change and the same invariant, with a
  step 0 that isolates the closure in a bench and a count of the instructions
  a voxel. What this note adds is the `Noise` generator as the smallest
  experiment, with its 22.58 µs measured outside the kernel; the heightmap
  loop; the quantizer at the four depths; and upstream's typed slice as the
  published form.
* Not found, in the sources read: a published measurement of a per-voxel
  SDF write path against a typed column run.

## Not verified

* The split `22.58 µs = loop + set_voxel_f` rests on one subtraction; which
  of its parts dominates was not profiled (no cargo in this session). It
  does not change the prediction, since the run replaces both.
* W ∈ [2, 4] µs is an op count at an assumed rate; no lane loop of this
  shape was timed here.
* The Fjord's `V` inherits the unknown `A` of the other note.
* The lane form of `f32::min`/`max`/`clamp` for NaN and signed zeros is
  argued from `wide`'s source and the scalar definitions; it is the new
  tests' to hold at `Bit32`.
* The heightmap generators (`Waves`, `Flat`, `HeightmapNoise`) have no bench
  in the ask's list; their gain is asserted from the same loop, not sized.
* Anything on a weak core.

## Screening

Skeptic's pass, 2026-12-25. Read: this note, every path it cites, and the two
bench binaries the morning's run left in `rust/target/release/deps/`
(`generator_bench-fca278c71ac010d7`, `graph_bench-561c5ed7a549536f`,
`noise_lanes_bench-f0bd82d5b803d2ce`, built 01:31 from the sources of 00:33;
HEAD `97a074e5`, clean tree). Nothing was built or timed: no `cargo`, and
`perf` is not installed. Every statement below is read from source or from
`llvm-objdump -d -C` of those binaries, or derived by arithmetic that is
shown. Addresses are file offsets in `generator_bench` unless named.

### Objections

1. **The split is subtracted, not measured, and the one in-place kernel the
   baseline can check is dearer than its bench.** `22.58 µs = loop +
   set_voxel_f` needs the 3D kernel to cost inside the generator what it costs
   in three benches that all lane along X (`benches/noise_lanes_bench.rs:192-206`,
   `:209-221`; `benches/graph_bench.rs:156-166`, `:223-240`), while `Noise`
   lanes along Y (`generators/simple.rs:382-398`). The code is the same size
   either way: the kernel inside `Noise::generate_block` is 603 instructions
   with 31 stack stores and 33 stack loads (0x240d81–0x2418a0), and the whole
   of `noise_lanes_bench::lanes_3d` (0x7a950) is 672 with 33 and 31. But the
   graph's FBM node costs 103.42 µs in place (`ground_16_fbm` 112.91 −
   `ground_16_fbm_no_noise3d` 9.49) against 86.40 µs in
   `lanes_4/3d_fbm_block`: 19.7 % more. At +19.7 % the kernel takes 36.1 µs
   and "other" is 16.5 µs, not 22.58.
2. **The prediction keeps nothing for the work per group of four rows that
   stays.** Before the kernel each group spends about 75 instructions: `count`,
   the gating of the lanes, and `rows` built through `block_coordinate` as
   64-bit products (0x240b31–0x240d81: four `pmuludq`, three
   `pshufd $0xe8`, a `cvtdq2ps`); the result then goes to the stack in one
   `movaps` (0x2418a0) and comes back a lane at a time
   (`movss 0x90(%rsp,%r14)`, 0x241ab1 and 0x241aca). 1024 × 75 at 3–4
   instructions a cycle is 3.8–5.1 µs that the run does not touch. So
   32.1–34.1 µs is not reachable by replacing the per-voxel loop alone.
3. **What the path is — in the note's favour, and more than it says.** On the
   `Bit16`/SDF path `set_voxel_f` is a 56-instruction loop body a voxel with
   two register-indirect jumps through jump tables (the depth's `match` at
   0x241afa, the `ChannelData` variant's at 0x241e83) and five loads from the
   channel a voxel (depth 0x241ae6, compression 0x241b37, discriminant
   0x241e6c, length 0x241e70, pointer 0x241ed3). In the Fjord the closure of
   `read_write_area` is not inlined: `generate_block` calls
   `generate_block::{{closure}}` (0x23d170, 7936 bytes with `column_4`
   inside) once per voxel (0x23bb9a and a sibling per depth), inside an
   eleven-instruction loop (0x23bb80–0x23bbab). That is direct evidence for
   the mechanism, stronger than the subtraction, and the note lacks it.
4. **"The path costs more than the field" is false for `Noise`.** 22.58 µs of
   path against 30.14 µs of kernel. It holds for the Fjord (16.2–19.2 against
   9.39 + 1.5–4.5) and for the heightmap loop. After the change the kernel is
   30 of the 36 µs of a `Noise` block: its next gain is elsewhere.
5. **The lane form of `min`/`max` for `ψ` is not the scalar's.**
   `Column::sdf` uses `f32::min`/`f32::max` (`generators/fjord.rs:85-86`),
   which return the other operand for a NaN in either place.
   `a.cmp_lt(b).blend(a, b)` returns `b`, so `min(a, NaN)` gives NaN. The note
   cites `math/funcs.rs:39-42` for `max`; those lines are `clamp`, `max` is
   `:20-26`. `wide::f32x4::min`/`max` is the form that matches for a NaN in
   either operand (`wide-0.7.33/src/f32x4_.rs:593-624`, `:658-689`) and costs
   three operations on SSE, not one: `ψ` with its quantizer is about 43
   operations a group, not 30. I found no way to reach a NaN column from an
   `i32` position (`fjord.rs:271` clamps the height; the noises are finite)
   and did not prove it; the proposed patch never meets one, so the test would
   pass with the wrong form while the invariant as written is untrue.
6. **Scope.** The graph generator, the engine's main one, has the same path
   and is another note's: `write_sdf_section_slice` → `set_voxel_f`
   (`generators/graph/generator_graph.rs:865-880`, called at `:635`).
   `graph/single/ground_16_no_noise3d` is 9.58 µs for a graph whose field is
   one 2D noise (64 lane calls ≈ 1.04 µs) and a plane: most of the cheapest
   graph block is the write. Also outside: a Fjord block a passage crosses
   (`fjord.rs:529-533`, the scalar closure stays), `Noise` on a blocky
   channel (`simple.rs:406-410`), `Bit64` (`f64x4` or a scalar tail).
7. **The end-to-end figure is a one-thread sum.** 31.73 ms is 1056 × 30.05 µs
   ("All on this machine, one thread",
   `field-separable-column-memo.md:205-237`) on a pool of 16 threads (that
   note, `:178-180`). Generation is one stage of three: 30.05 µs against
   15.69 (`gather_16`) + 34.99 (`mesh_block/single/sphere_16`); halving it
   shortens a block's pipeline by 18.6 %. The K runs' worst frames
   (16.8–17.5 ms) sit at the vsync budget, so (my inference) no frame-time
   gain is to be looked for; the arrival calm (100–150 ms) is the only place,
   and no bench here sees it.
8. **One machine, one ISA.** Zen 5, SSE (`lscpu`: AMD Ryzen AI MAX+ 395, max
   5187 MHz). Lanes are off by default on Apple Silicon
   (`generators/noise.rs:30-38`), where the scalar kernel dominates and the
   `Noise` ratio falls to about 1.2×. `survey/prior-art.md:162-165` (gap 5):
   nothing predicts ARM. The note says so and estimates nothing.
9. **The switch is not what holds correctness.** The generators are already
   held to their scalar definitions in every bit at `Bit32`, at odd heights
   (5, 6, 8, 11, 17), origins of ±1000 and LODs 0–5:
   `noise_block_four_rows_at_a_time_is_the_block_one_row_at_a_time`
   (`simple.rs:1403-1473`, reference `:1346-1358`),
   `blocks_are_the_single_samples_on_every_width_and_lod` and
   `aligned_samples_match_across_lods_and_block_edges` (`fjord.rs:679-730`,
   `:821-849`), `generate_heightmap_4_is_the_heightmap_a_column_at_a_time`
   (`generators/base.rs:472-549`). A four-row group written past a column's
   end lands in the next column of the same flat slice, and these fail on
   it. A second process-wide `AtomicBool` is a second path to keep; the
   lanes' one (`noise.rs:46-48`) is for the benches.
10. **AGENTS.md.** Nothing is broken silently. Two to mind: the unwrap
    ratchet — the typed accessor answers `Option`, a uniform channel needs the
    old loop back, not an `expect`; and `set_column_runs` follows the
    precedent of `set_noise_lanes` (`#[doc(hidden)]`, no `#[func]`), so it is
    a switch of the core, not of the Godot surface.

### Gain estimate

Mine, one thread, this machine; cycles turned at an assumed 5.0 GHz; nothing
measured.

* `generators/simple_noise_16`: 30.14 (kernel, as its benches time it) +
  3.8–5.1 (the per-group work that stays) + 1.1–2.1 (the run: about 21 vector
  operations a group over 1024 groups, at 2–4 a cycle) = **34.8–37.2 µs,
  1.42–1.51×**. With the kernel 19.7 % dearer in place: 43.2 µs, 1.22×. The
  note: 32.1–34.1 µs, 1.54–1.64×.
* `generators/fjord_16`: 9.39 (576 lane calls × 16.3 ns) + 1.5–4.5 (`A`) +
  2.2–4.4 (`ψ`, the quantizer and the store on lanes, about 43 operations a
  group) + 0.5 (buffer, `compress_uniform_channels`) = **13.6–18.8 µs,
  1.60–2.21×**, which is the note's range.
* Voxels a frame on one thread: `Noise` 1.29 → 1.84–1.97 M (the note: 2.0–2.1
  M); the Fjord 2.27 → 3.6–5.0 M (the note: 3.7–5.1 M).
* The arrival figures (31.73 → 4.7–9.3 ms) are two projections on a one-thread
  sum; I did not check them and they should not be read as a wall time.

### Prior art

* Checked at the pinned revision by fetching the three files from
  `raw.githubusercontent.com/Zylann/godot_voxel/44ef4bf1…/generators/…`:
  `simple/voxel_generator_heightmap.h:86` and
  `simple/voxel_generator_noise.cpp:202`, `:214`, `:236` are `set_voxel_f` a
  voxel; `graph/voxel_generator_graph.cpp:451-471` is the typed
  `fill_zx_sdf_slice`, `:473-541` its dispatch (`decompress_channel` at
  `:486`, `get_channel_as_bytes` at `:489`). Upstream `master` today has the
  same two simple generators (same byte sizes, same lines). The note's
  citations hold.
* Upstream's typed fill is scalar and walks one Y-slice with
  `dst_i += x_stride` (`:468`, `:491-492`): a hoisted dispatch, not a column
  run and not lanes.
* Web, four searches: no published measurement of a per-voxel SDF write
  against a typed column run turned up. Nearest: FastNoise2's node graph
  ("intermediate values stay in SIMD registers", README and the wiki's
  Node-Graph-Architecture page), whose `GenUniformGrid3D` writes a contiguous
  buffer; the SoA/AoS literature. `survey/prior-art.md` T14 has FastNoise2
  and nothing on the write path.
* **The novelty statement holds as a measurement.** As a technique this is
  the ZXY layout the buffer has (`storage/voxel_buffer.rs:2204-2206`) plus
  the Y-runs `fill_area` already fills (`:720-726`); the note claims no more.

### Decisive experiment

The proposed one measures the right thing on the right machine, and its
effect (15–19 µs) is far outside the noise: the stored 95 % intervals are
±10 ns (`simple_noise_16` [52724, 52744], `fjord_16` [30042, 30056] ns). What
it cannot do is tell "the path was cheaper than the subtraction" from "the
kernel is dearer in place" (objection 1), and its `Noise` confirm line
(≤ 38 µs) lies inside the band I expect. A skeptic would run, in one binary
and one run, three ids a generator:

* the loop of today (switch off), the run (switch on), and the generator's
  compute with the store left out — a `generators/parts/simple_noise_kernel_16`
  beside `fjord_noise_16` (`benches/generator_bench.rs:120-143`): the sampled
  loop of `simple.rs:382-413` with `black_box` for `set_voxel_f`; for the
  Fjord, `column_4` and `ψ` without the store.

Then the path costs `today − compute` and the run `run − compute`, both read
off one morning, and the absolute thresholds can go. From `rust/`:

```sh
cargo bench --locked -p voxel-core --bench generator_bench -- 'generators/(simple_noise|fjord)' --warm-up-time 1 --measurement-time 3
```

Confirms: `fjord_16_runs ≤ 20 µs` and `simple_noise_16_runs ≤ simple_noise_16 − 12 µs`.
After that, one K run (stream probe) for the arrival calm: no microbench
sees the pool. Before coding the Fjord, swap the `cmp_lt().blend()` of
objection 5 for `wide::f32x4::min`/`max`, or assert the column finite.

### Verdict

**rework.** The mechanism is real and stronger than the note argues (an
out-of-line call a voxel in the Fjord, two jump tables a voxel in `Noise`),
and no correctness or AGENTS.md constraint is in its way. What changes: the
decision is read from an A/B with a compute-only state in one binary, the
Fjord and `Noise` together, against relative thresholds; `ψ` takes `wide`'s
NaN-handling `min`/`max`; the switch serves the benches, the existing `Bit32`
tests serve correctness. Expected: Fjord 13.6–18.8 µs (1.6–2.2×), `Noise`
34.8–37.2 µs (1.42–1.51×), not 1.54–1.64×.

Not verified here: the kernel's cost in place (no profiler, no run); that
lanes along Y cost what lanes along X do; anything on ARM or on a weak core;
the wall-time effect of the change.
