# field-separable-column-memo

* Area: generation. Branch `poc_new_math_formula`, HEAD `97a074e5`, 2026-12-25.
* Status: a hypothesis. Nothing was built or run with cargo or Godot. Every
  number below is one of: **quoted** from the ask's list of this machine's
  medians, from `rust/docs/RELEASE_GATE.md` at `75eb5f78`, or from the survey
  notes of this directory; **counted** from the code at the line named;
  **emulated** by the float32 model of [Reproducibility](#reproducibility);
  or **derived** by the arithmetic shown. Paths are from the root of the
  repository; `fjord.rs` is `rust/voxel-core/src/generators/fjord.rs`.
* Revised on 2026-12-25, after the runner was read: the table is one the
  pool's workers share, not a thread's own, and the gain is 1.32–1.76 times
  where the first version said 1.48–1.80 (Derivation, Cost model).

## Claim

The Fjord's field is separable in y:

```
sdf(x, y, z) = ψ(C(x, z), y)                                   (1)
C(x, z) = (height, floor, ceiling, wall)  ∈ R⁴                  (2)   fjord.rs:66-71
ψ(C, y)  = clamp( max( y − height,
                       min( y − floor, ceiling − y, wall − 0.18·|y − floor − 3| ) ),
                  −24, 24 )                                      (3)   fjord.rs:82-87
```

`C` does not read `y`. A terrain loads its data in vertical stacks that share
one footprint: at `low`, the data box is six, eight, seven and four blocks
tall at the four levels (emulated, table below). Today every block of a stack
computes the 256 columns of its footprint again: nine 2D noise samples and
about 490 `f32x4` operations for each four columns, through the closure of
`generate_block` (`fjord.rs:523-526` → `column_4`, `:421-465`).

Two changes, both inside `Fjord`:

1. **Memo.** Keep `C` of each group of four columns by the key
   `(seed, step, x₀, z)` — the LOD stride, the world x of the group's first
   column, the world z of the row — in one table the pool's workers share:
   a direct-mapped array of 2¹⁶ `[Column; 4]` entries behind an `RwLock`.
   Not a table a thread: the pool has one queue, so the blocks of a stack
   go to different workers. A block computes a group when the key is absent
   and reads it when it is present.
2. **Verdict.** With the 64 groups of the block in hand, and no passage box
   crossing the block (`cuts.is_empty()`, `fjord.rs:502-507`):
   if `y_bottom ≥ max(height) + 24` fill the block with `+24`
   (`clear_channel_f(SDF, BAND)`, as `:487-492` does for the blocks outside
   the band); if `y_top ≤ min(height, floor) − 24` fill it with `−24`.

Invariant: every raw voxel of every block is bit-identical to today's, at
every channel depth. A memoized column is what `column_4` returns on the
same f32 inputs; `ψ` is unchanged; a block the verdict fills is what today's
voxel loop fills, since every one of its voxels is exactly `±24`.

Expected gain (this machine): the generation of an arrival at `low` from
**31.7 ms to 18.0–24.0 ms, 1.32–1.76 times**; the new bench
`generators/fjord_16_stack6` from 180.3 µs to 113–151 µs (1.19–1.59 times).
The first block of a footprint pays 2–4.6 µs more than today, for its
probes and its inserts.

## Derivation

**The key is exact.** The generator receives `origin_in_voxels = position ·
16 · 2^lod` (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:18437-18441`)
and derives the world coordinates of a group as

```
step    = 1 << lod                                                     fjord.rs:484
xs[k]   = origin.x as f32 + step * (p.x + k) as f32      k = 0..3       fjord.rs:524
world_z = origin.z as f32 + step * z as f32                            fjord.rs:513
```

`xs[k]` and `world_z` are functions of the four integers `(origin.x, step,
p.x, z)` and of nothing else, and each is computed by the same two operations
whoever asks. `column_4(xs, [world_z; 4])` reads `self.noise.seed` and the
constants of the field only. So two groups with the same `(step, origin.x +
step·p.x, origin.z + step·z)` get the same four columns in the same bits,
whatever their `origin.y`. The key is those integers. It includes `step`,
because the groups of two levels that start at the same world x hold
different columns (x, x+1, x+2, x+3 against x, x+2, x+4, x+6), and the seed,
because a reseeded field is a new `Fjord` (`fjord.rs:204-208`).

The existing test `four_columns_are_the_four_taken_one_at_a_time`
(`fjord.rs:633-676`) holds each column of a group to the scalar `column` in
all four of its numbers, on 42,496 positions taken twice (160 × 240 whole
positions around the cove and a 64 × 64 grid of fractions), 84,992 columns
compared. So a column stored from any
group equals the column of that position from any other group: there is
nothing group-specific in the bits.

**Why the stacks exist.** A level's mesh box is `ceil(distance / 16)` blocks
each way rounded outward to even sizes and merged with the padded parent of
the finer level's box; the data box is the mesh box and one block more each
way (`rust/voxel-core/src/terrain/lod_clipbox.rs:221-274`, `:340-370`,
`:372-410`; `rust/docs/HEADLESS.md:222-225`). At `low` every level's
distance is one chunk (`rust/demo/quality.gd:40-43`). The model of
[Reproducibility](#reproducibility) builds these boxes for the probe's home
pose `(11, 24, 20)` (`rust/demo/tools/stream_probe.gd:43`) inside the demo's
bounds (`rust/demo/world.gd:138`) and classifies every data block with the
emulated field:

| LOD | data box (x×y×z blocks) | blocks | footprints (x, z) | sampled layers of a footprint | outside the band (cleared today) | verdict `+24` | verdict `−24` |
|---|---|---|---|---|---|---|---|
| 0 | 6×6×6 | 216 | 36 | 6 | 0 | 1 | 0 |
| 1 | 6×8×8 | 384 | 48 | 8 | 0 | 41 | 0 |
| 2 | 6×7×8 | 336 | 48 | 6 | 48 | 42 | 0 |
| 3 | 6×4×7 | 168 | 42 | 4 | 0 | 36 | 0 |
| all | | **1104** | 174 | | 48 | **120** | 0 |

The total, 1104, is the number the Galaxy A16 record gives for the same
arrival (`rust/docs/benchmarks/android-1/README.md:118`, at `medium`, whose terrain
is `low`'s; quoted in `research/rd05-new-math/survey/generation.md:44-47`
and `:92-93`, and in `survey/measures.md:59`). That agreement is the check
of the box model.

So of the 1056 blocks that sample the field today, 882 (83.5 %) are not the
first sampled block of their footprint:

```
hits = Σ_levels footprints × (sampled layers − 1)
     = 36·5 + 48·7 + 48·5 + 42·3 = 180 + 336 + 240 + 126 = 882
```

**The verdict is exact.** In (3) the term `y − height` is at least 24 for
every row of the block when `y_bottom ≥ max(height) + 24`: `y` only grows
with the row. The maximum is then at least 24 and the clamp gives exactly
`24.0`. Rounding changes nothing: `y` and `height` are `f32`, the exact
difference is at least 24, and rounding to nearest is monotone with 24 a
representable value, so the rounded difference is at least 24 as well. No
NaN can arise: `height` is finite (`fjord.rs:271` clamps it to `[BED, PEAK]`
in the lane form too, `:412`) and `y` is finite.

For the `−24` side: if `y_top ≤ min(height, floor) − 24` then `y − height ≤
−24` and `y − floor ≤ −24` for every row, the inner minimum is at most
`−24`, the maximum of two values at most `−24` is at most `−24`, and the
clamp gives exactly `−24.0`. A passage can carve air into deep rock, so
this one needs `cuts.is_empty()`; the `+24` side holds with passages too,
because `excavate` is `min(max(base, cut), 24)` (`fjord.rs:210-214`) and a
cut of at most 24 leaves 24 alone — but the experiment takes the
conservative road and asks `cuts.is_empty()` for both.

Today a block is cleared without a sample only when it lies wholly outside
`[BED − BAND, PEAK + BAND] = [−59, 132]` (`fjord.rs:22-24`, `:487-492`): the
range of the whole field. The verdict uses the block's own columns, which is
why it reaches blocks inside the band: 120 of the 1056 sampled ones at the
home pose, 11.4 %, all air above the surface.

`GenResult` stays `GenResult::default()` for a block the verdict fills, as
it is for a sampled block today (`:539`); only the blocks outside the band
return `max_lod()` (`:491`). The buffer ends as today's voxel loop leaves
it: `compress_uniform_channels` (`:538`, `rust/voxel-core/src/storage/
voxel_buffer.rs:913-923`) turns a block of one value into a uniform channel
whose default is that value's raw form, which is what `clear_channel_f`
sets (`voxel_buffer.rs:648-651`).

**What the memo does not cover.** Blocks outside the band never compute a
column (`:487-492` returns before the loop). The first sampled block of a
footprint is a miss and costs today's price plus its probes and its
inserts, 2.0–4.6 µs. A viewer that moves horizontally meets new footprints:
those are misses, as today. The passages are not separable (`excavate`
reads `y` and the position) and stay per voxel. The scalar queries
(`height`, `column`, `sdf`, `:221-313`) do not change.
change.

**Which worker computes a block.** The pool has one queue: every worker
locks the same state and takes the next task
(`rust/voxel-core/src/tasks/threaded_task_runner.rs:591-593`; `worker_loop`
`:731-796`; `pick_prioritized_task`, `state.tasks.pop()`, `:982-984`). So
the blocks of a stack are taken by whichever workers wake first, and a
table that belongs to a thread meets a footprint again only by chance. If
each of the `L` sampled blocks of a footprint goes to a random worker among
`T`:

```
E[hits] = Σ_levels footprints × (L − T·(1 − ((T − 1)/T)^L))
T = 4: 492 (46.6 %)   T = 8: 295 (27.9 %)   T = 16: 162 (15.3 %)   T = 32: 85 (8.0 %)
```

against 882 (83.5 %) with one table for all the workers. A terrain's pool
has half the machine's threads (AGENTS.md), 16 on this machine. So the
table is shared: a read lock for the probes, the write lock only for a
block that has groups to insert. No lock a thread, and no `unsafe`.

**Capacity.** One arrival at `low` has 174 footprints × 64 groups = 11,136
groups. An entry is a key of four `i32` and `[Column; 4]` (64 bytes): 80
bytes. In a direct-mapped table a key is lost when a later key lands in its
slot, and the order the pool takes the blocks in was read only as far as "a
queue sorted by priority". The model of [Reproducibility](#reproducibility)
simulates three orders with Fibonacci hashing — each footprint's layers one
after the other, layer by layer, and all the levels shuffled — and counts
the groups a block after the first of its footprint finds:

| entries | size | stack by stack | layer by layer | shuffled |
|---|---:|---:|---:|---:|
| 2¹⁴ | 1.25 MiB | 1.000 | 0.986 | 0.797 |
| 2¹⁵ | 2.50 MiB | 1.000 | 1.000 | 0.899 |
| 2¹⁶ | 5.00 MiB | 1.000 | 1.000 | 0.989 |
| 2¹⁷ | 10.00 MiB | 1.000 | 1.000 | 1.000 |

So 2¹⁶ entries: the hit rate is the model's within 1.1 % in every order
simulated, and the table is 5 MiB once, not a thread. (The first version of
this note had 2¹⁴ entries a thread: 0.80 in the shuffled order, and 15.3 %
of the blocks meeting their footprint at all.)

## Cost model

All on this machine, one thread.

**Today.** `generators/fjord_16` is **30.05 µs**: the median the criterion
run of 2026-12-25 left in
`rust/target/criterion/generators/fjord_16/new/estimates.json`, read in this
session (the id is not in the ask's list; the gate had 29.87 µs at
`75eb5f78`, `rust/docs/RELEASE_GATE.md:92`, and four of the gate's ids in
today's list agree within one per cent: `ground_16_fbm` 112.8 → 112.91,
`block_task/single/sphere_16` 42.68 → 42.51, `parts/generate_16` 13.22 →
13.10, `parts/gather_16` 15.77 → 15.69). Of it:

```
T₀    = 30.05 µs
N     = nine noises = 2304 samples × 4.077 ns = 9.39 µs
        (noise_lanes/lanes_4/2d_fjord 16.702 µs / 4096 = 4.077 ns a sample, today)
T₀ − N = 20.66 µs  = A + V
A     = the column arithmetic: not measured. ≈ 490 f32x4 operations and
        12 sqrt per four columns (counted from fjord.rs:343-413 and :421-465:
        344 + 143), 64 groups a block = 31.2k operations; at one to three
        operations a nanosecond, A ≈ 1.5–4.5 µs. The model takes A ∈ [0, 5].
V     = the per-voxel loop (read_write_area's closure, :514-536) = 20.66 − A.
```

**After, with the table shared.** A hit block costs `V + L_h`, a first
block `T₀ + L_m`, a block the verdict clears 0.4 µs when its footprint is
already in the table and `N + A + L_m` when it is the first. `L_h` is a
read lock and 64 probes of a 5 MiB table, each a random cache line:
0.6–2.6 µs; `L_m` adds the write lock and 64 inserts: 2.0–4.6 µs
(**estimated**; `fjord_16_walk` in the Experiment measures `L_m` alone).

```
arrival generation today  = 1056 × T₀                             = 31.73 ms
after = 19·(N + A + L_m) + 155·(T₀ + L_m) + (882·k − 101·k)·(V + L_h)
        + 101·k·0.4 + 882·(1 − k)·(T₀ + L_m)
      (19 and 101: the 120 cleared blocks, the first ones and the hit ones;
       k = 0.989: the share of the keys the table kept, in the shuffled order)

A = 0,   L_h 2.6, L_m 4.6   hit 23.3 µs   31.73 → 23.97 ms   1.32×   the low end
A = 2.5, L_h 0.6, L_m 2.0   hit 18.8 µs   31.73 → 19.92 ms   1.59×
A = 5,   L_h 0.6, L_m 2.0   hit 16.3 µs   31.73 → 18.02 ms   1.76×   the high end
```

(`python3 -I /tmp/rd05_field/model_h1b.py` in the session; the listing is
under [Cost model arithmetic](#cost-model-arithmetic).)

The first version of this note had a table a thread, 0.6 µs a hit and
nothing on a miss: 17.67–21.48 ms, 1.48–1.80×. That table does not survive
the pool's queue. With 15.3 % of the sampled blocks meeting their
footprint, the same arithmetic gives 29.4–30.1 ms, **1.06–1.08×**.

**In voxels a frame.** One thread fills `16 667 / 30.05 × 4096 = 2.27`
million samples in a frame today; at the arrival's average block of
17.1–22.7 µs it fills 2.9–3.8 million.

**On the benches.**

* `generators/fjord_16_stack6` (new): six blocks of one footprint, all
  sampled — origins `(-160, 16·j, 64)`, j = 0..5, whose heights the model
  puts at 87.1–102.4. Today 6 × 30.05 = 180.3 µs. After `(T₀ + L_m) +
  5·(V + L_h)` = 113–151 µs: 1.19–1.59×. One thread: it shows that the memo
  works, not that the pool finds the entries — that is the next id.
* `generators/fjord_16_stack6_pool` (new): the 216 blocks of LOD 0 of the
  arrival (36 footprints × 6 layers) taken from one `Mutex<VecDeque>` by 16
  scoped workers, each with a buffer of its own, as the pool takes them.
  Today, if the work were even, 216 × 30.05 / 16 = 406 µs; after 255–360 µs,
  1.13–1.59×. With a table a thread the same model gives 411 µs, 0.99×.
* `generators/fjord_16` fills the same block every iteration
  (`rust/voxel-core/benches/generator_bench.rs:86-88`), so after the change
  it times the hit path: 16.3–23.3 µs. The miss path needs a new id that
  walks blocks, `generators/fjord_16_walk`: 32.1–34.7 µs after (30.05 today),
  which is `L_m` read off a bench.

**On a weak core.** Only the noise kernel has a number there: 22.1 ns a 2D
sample on a Cortex-A55 (`rust/docs/benchmarks/android-1/README.md:39`,
quoted in `survey/generation.md:65`), so N = 50.9 µs a block against 9.42 on
the desktop. The memo takes N and A off 83.5 % of the sampled blocks of an
arrival. The survey estimates the arrival's generation on an A55 at 178 ms
today (`survey/measures.md:295`, the desktop's block scaled by the kernel's
ratio). When every part of a block scales alike the memo's ratio is the
desktop's, 1.32–1.76; when the noise scales more than the rest, as the
kernel's 5.4 says it does and nothing says of the rest, the ratio is larger,
since the noise is what the hit blocks no longer pay. The split of a block
into A and V has a number on no core.

**What it does to the frame.** On K the arrival calms in 100.2 ms and the
benches explain 33 ms of generation in it (`survey/measures.md:59`,
`survey/generation.md:46-49`). The model removes 7.8–13.7 ms of worker CPU
from those 100 ms. Whether `PROBE arrival calm_ms` falls is not predicted:
the same structure takes five to six frames on a machine of 32 threads
(`survey/paging.md:32-33`). The gain is capacity of the worker: at `high`,
on a little core and at a teleport, where the worker is the limit
(`survey/measures.md:293-296`).

## Experiment

The smallest one that decides it, in this order:

1. Add a test-and-bench switch `set_column_memo(bool) -> bool` beside
   `set_noise_lanes` (`rust/voxel-core/src/generators/noise.rs:46-48`).
2. In `Fjord::generate_block` (`fjord.rs:512-537`) take the four columns of
   a group at `:523-526` from a table the workers share: inside the `Fjord`,
   `RwLock<Box<[Option<Entry>]>>` of 2¹⁶ entries (5 MiB, built once), keyed
   `(seed, step, xs[0] as i32 input, world_z input)` with a
   multiply-and-shift hash of the four `i32`; the 64 probes under the read
   lock; the groups not found computed by `column_4` as today and inserted
   under the write lock. Nothing else changes.
3. Add three ids to `rust/voxel-core/benches/generator_bench.rs`:
   `fjord_16_stack6` (the six blocks above, `b.iter` over the six),
   `fjord_16_walk` (origin x = −160 + 16·(i mod 4096) at `y = 0, z = 64`) and
   `fjord_16_stack6_pool` (the 216 blocks of LOD 0 from one queue on 16
   scoped workers; the switch exposes the counter of hits for it).
4. Run, before the change and after it:

```sh
cd rust
cargo bench --locked -p voxel-core --bench generator_bench -- 'fjord_16' --warm-up-time 1 --measurement-time 3
```

| id | before | predicted after | confirms | refutes |
|---|---|---|---|---|
| `generators/fjord_16_stack6` | 180 ± 2 µs (6 × 30.05) | 113–151 µs | ≤ 158 µs (≥ 1.14×) | ≥ 172 µs (< 1.05×) |
| `generators/fjord_16_walk` | 30.05 µs | 32.1–34.7 µs | ≤ 35 µs | ≥ 37 µs: a first block pays more than 23 % |
| `generators/fjord_16_stack6_pool` | 406 µs by the model; to measure before the change | 255–360 µs | ≤ 369 µs (≥ 1.10×) and 180 hits reported | ≥ 395 µs (< 1.03×) |
| `generators/fjord_16` | 30.05 µs | 16.3–23.3 µs (the hit path) | ≤ 24 µs | ≥ 27 µs |

The third row is the one to watch: a table a thread would read about
411 µs there. The second is what a viewer that meets new footprints pays on
every first block.

5. The verdict, after the memo: add the two tests of the block at
   `fjord.rs:485-492`. A unit test builds the 1104 data blocks of the table
   above (the boxes of `lod_clipbox.rs` with `quality.gd:40-43` and the
   bounds of `world.gd:138`, around `(11, 24, 20)`), fills each with the
   memo off and on, compares the raw voxels, and prints how many the verdict
   cleared: the model says 120.

## Correctness

The same bits, at every depth:

* New test `stacked_blocks_give_the_same_bits_with_and_without_the_memo`:
  for the footprints of the home pose and of `stack6`, the six to eight
  blocks of each stack at LOD 0, for three footprints at each of LOD 1, 2, 3
  (the stride enters the key), with the SDF at `Bit32` and at `Bit16`, the
  raw voxel of every position with the memo on equals the one with it off;
  0 different. Run on the lanes and off them, as the test at
  `rust/voxel-core/tests/end_to_end_pipeline.rs:607-608` does.
* The existing tests of the unit module, unchanged:
  `four_columns_are_the_four_taken_one_at_a_time` (`fjord.rs:633`),
  `blocks_are_the_single_samples_on_every_width_and_lod` (`:678`),
  `separate_passages_preserve_the_shelf_and_match_block_samples` (`:549`),
  `aligned_samples_match_across_lods_and_block_edges` (`:820`),
  `distant_vertical_blocks_are_uniform_even_on_reuse` (`:851`).
* `cargo test --locked -p voxel-core --test end_to_end_pipeline fjord_gives_the_same_bits_with_and_without_lanes`.
* For the verdict, a property test in the style of `:851`: a block the
  verdict fills has, with the verdict off, every voxel equal to
  `real_to_raw_voxel(±24, depth)` and `channel_compression(SDF) ==
  Compression::Uniform` after `compress_uniform_channels`.

The contract of `VoxelGenerator` is kept: "pure functions of their
parameters and `input`" (`rust/voxel-core/src/generators/base.rs:72-76`) —
a memo of a pure function is the same function.

The table is shared, so it has a lock: `RwLock<Box<[Option<Entry>]>>`, no
`unsafe`. Two workers never write one entry at once (the write lock), and a
reader sees an entry whole (the read lock). A worker that panics while it
holds the write lock poisons it; the entries are values of a pure function,
so the poison is lifted with `into_inner`. To add:
`stacked_blocks_give_the_same_bits_on_the_pool` in `rust/tsan/` — one
arrival's blocks generated from 16 threads over one `Fjord`, the raw voxels
equal to one thread's, under ThreadSanitizer.

## Prior art

* **Upstream computes the height once per column and once per block.**
  `VoxelGeneratorHeightmap::generate_template` at the pinned upstream commit
  `44ef4bf1e9914fed7c02b5577c494ff11342d2d2`,
  `generators/simple/voxel_generator_heightmap.h:74-91`: `float h =
  params.range.xform(height_func(gx, gz));` then `for (int y = 0; y <
  bs.y; ++y, gy += stride) { … out_buffer.set_voxel_f(sdf, x, y, z,
  channel); }`. Two early exits on the global range precede it (`:56-70`).
  The port is the same loop (`rust/voxel-core/src/generators/base.rs:242-282`).
  No block remembers the height of the column above it.
* **Upstream's graph caches XZ inside one block.** At the same commit
  `generators/graph/voxel_generator_graph.cpp:886-918` evaluates a section
  Y-slice at a time and passes `_use_xz_caching && ry != rmin.y` (`:913`),
  so what reads only X and Z is computed on the first slice of a section
  and kept for the next ones; the port has the same
  (`rust/voxel-core/src/generators/graph/generator_graph.rs:593-623`,
  `use_xz_caching` default true, `:119`). The cache ends with the block.
  The memo here is that cache continued across the blocks of a stack.
* **Upstream's uniform fill by range analysis.**
  `voxel_generator_graph.cpp:778-812` at the pin: a section whose SDF range
  lies beyond `sdf_clip_threshold` (upstream's default 1.5;
  [Voxel Tools, VoxelGeneratorGraph](https://voxel-tools.readthedocs.io/en/latest/api/VoxelGeneratorGraph/))
  on one side is `fill_area_f`'d. The range comes from interval arithmetic
  with slope bounds, which for a noise of a steep kind is the whole range
  (`rust/voxel-core/src/generators/noise_range.rs:5-21`). The verdict here
  is the same decision with an exact range: the block's own columns instead
  of a bound. `survey/prior-art.md` T16 lists range analysis as in place.
* **A column as the unit.** In Minecraft a chunk is a full vertical column,
  16 × 384 × 16 in the Overworld, divided into sections of sixteen "for
  display purposes" ([Minecraft Wiki, Chunk](https://minecraft.wiki/w/Chunk)).
  Work that reads only x and z is done once a column there by construction.
  Rivenfjord, like upstream, pages 16³ blocks at every height, which is why
  the column is recomputed; the memo gives the column back without changing
  the unit of paging.
* **In the repository.** `survey/generation.md:256-260` lists this as a seed
  ("Keep a column's nine noises (or its `Column`) from one Y-layer of blocks
  to the next") and `survey/measures.md:466` the same. What this note adds
  is the exact key, the proof of the verdict, the classes of the 1104
  blocks of the real arrival, and the numbers of the cost model.
* Not found, in the sources read: a published measurement of memoizing a
  generator's columns across vertically stacked blocks.
* **Beside this note.** `silicon-fjord-column-lanes.md` in this directory
  (the lens of layout and lanes, read 2026-12-25) proposes what a hit block
  then runs: the per-voxel closure of the Fjord as a column pass on four
  lanes. The two are complementary and were written independently: the memo
  takes the columns off 83.5 % of the sampled blocks, that note and
  `field-column-run-fill.md` take the cost out of what remains.

## Reproducibility

A float32 model of the crate's 2D OpenSimplex2 kernel
(`rust/vendor/fastnoise-lite/src/lib.rs:1180-1260`) and of `height_4` and
`column_4` (`fjord.rs:343-465`), operation by operation, and of the clip
boxes (`lod_clipbox.rs:221-274`, `:316-338`, `:340-370`, `:372-410`,
`:412-423`). It is not the engine; it is checked against the assertions of
the unit tests of `fjord.rs` that the noise decides: 18 of 18 hold (the pad
is 12.0 on its 15 × 13 for three seeds; `height(0, −13) > 10`,
`height(−21, −58) < 0`, `height(−91, −213) > 55` for each of the three
seeds; the three signs of `sdf` of the skylight test; sea, mountain and a
passage beyond the bay; the other seed differs). It lives outside the
repository (`/tmp/rd05_field/emulate.py`, `python3 -I emulate.py`), since
this ask allows no other file; the listing is here so that it can be
rebuilt. The gradient table is the first 56 literals of
`rust/voxel-core/src/generators/noise_lanes.rs:107-110` then `:137-138`,
the 48 repeated five times.

```python
import numpy as np                                   # numpy 2.5.5, python 3.14
f32, u32, i32 = np.float32, np.uint32, np.int32
PX, PY = u32(501125321), u32(1136930381)
SQRT3 = f32(1.7320508075688772935274463415059)
F2 = f32(0.5) * (SQRT3 - f32(1.0)); G2 = (f32(3.0) - SQRT3) / f32(6.0)
C1 = (f32(2.0) * (f32(1.0) - f32(2.0) * G2)) * (f32(1.0) / G2 - f32(2.0))
C2 = (-f32(2.0) * (f32(1.0) - f32(2.0) * G2)) * (f32(1.0) - f32(2.0) * G2)
SCALE2 = f32(99.83685446303647)
G24 = np.array([...48 literals of noise_lanes.rs:107-110...], dtype=f32)
G4 = np.array([...16 literals of noise_lanes.rs:137-138...], dtype=f32)
G = np.concatenate([G24] * 5 + [G4])

def grad(seed, xp, yp):
    h = (u32(seed) ^ u32(xp) ^ u32(yp)) * u32(0x27D4EB2D)
    h = h ^ (h >> u32(15)); idx = (h & u32(254)).astype(np.int64)
    return G[idx], G[idx | 1]

def live(a, g):
    return np.where(a > f32(0), (a * a) * (a * a) * g, f32(0)).astype(f32)

def simplex2(seed, x, y):
    t = (x + y) * F2; x = (x + t).astype(f32); y = (y + t).astype(f32)
    i = np.floor(x).astype(i32); j = np.floor(y).astype(i32)
    xi = (x - i).astype(f32); yi = (y - j).astype(f32)
    t = (xi + yi) * G2; x0 = xi - t; y0 = yi - t
    a = (f32(0.5) - x0 * x0) - y0 * y0
    gx, gy = grad(seed, i, j); n0 = live(a, gx * x0 + gy * y0)
    c = C1 * t + (C2 + a)
    gx, gy = grad(seed, i + i32(int(PX)), j + i32(int(PY)))
    x2 = x0 + (f32(2.0) * G2 - f32(1.0)); y2 = y0 + (f32(2.0) * G2 - f32(1.0))
    n2 = live(c, gx * x2 + gy * y2)
    up = yi > xi
    x1 = x0 + np.where(up, G2, G2 - f32(1.0)).astype(f32)
    y1 = y0 + np.where(up, G2 - f32(1.0), G2).astype(f32)
    b = (f32(0.5) - x1 * x1) - y1 * y1
    gxu, gyu = grad(seed, i, j + i32(int(PY))); gxd, gyd = grad(seed, i + i32(int(PX)), j)
    n1 = live(b, np.where(up, gxu * x1 + gyu * y1, gxd * x1 + gyd * y1).astype(f32))
    return ((f32(0.0) + n0 + n1 + n2) * SCALE2).astype(f32)

BED, PEAK, BAND = f32(-35.0), f32(108.0), f32(24.0)
def mix(a, b, t): return (a + (b - a) * t).astype(f32)
def smooth(a, b, x):
    t = np.clip(((x - f32(a)) / (f32(b) - f32(a))).astype(f32), f32(0), f32(1)).astype(f32)
    return (t * t * (f32(3.0) - f32(2.0) * t)).astype(f32)
def length(x, z): return np.sqrt((x * x + z * z).astype(f32)).astype(f32)

class Fjord:          # height_4 and column_4, fjord.rs:343-465, branch by np.where
    def __init__(self, seed): self.seed = i32(seed)
    def s(self, x, z, scale):
        return simplex2(self.seed, (x / f32(scale)).astype(f32), (z / f32(scale)).astype(f32))
    # height_4 (fjord.rs:343-413) and column_4 (:421-465): np.maximum/np.minimum
    # stand for fast_max/fast_min and np.where for a lane's blend.
    def height(self, x, z):
        x = np.asarray(x, f32)
        z = np.asarray(z, f32)
        hills = self.s(x, z, 83.0)
        rock = self.s(x + f32(154.0), z, 32.0)
        grit = self.s(x, z + f32(64.0), 12.0)
        u = (x + f32(7.0) * hills + f32(2.0) * rock).astype(f32)
        v = (z + f32(8.0) * self.s(x - f32(64.0), z, 106.0) + f32(1.5) * grit).astype(f32)
        coast = self.s(u, v, 330.0)
        fold = np.abs(self.s(u - f32(235.0), v, 157.0)).astype(f32)
        upland = smooth(0.07, 0.95, coast)
        h = (f32(7.0) + coast * f32(34.0) + f32(10.0) * hills
             + upland * (f32(61.0) - f32(48.0) * fold)).astype(f32)
        basin = length(x * f32(1.25), z + f32(102.0))
        outer = smooth(137.0, 220.0, basin)

        def peak(cx, cz, top, sx, sz):
            return (f32(top) - length((u - f32(cx)) * f32(sx), (v - f32(cz)) * f32(sz))).astype(f32)

        ridge = (np.maximum(np.maximum(peak(-91.0, -213.0, 106.0, 0.93, 1.39),
                                       peak(-30.0, -232.0, 84.0, 1.12, 1.05)),
                            peak(41.0, -189.0, 73.0, 0.88, 1.02)) - f32(17.0) * fold).astype(f32)
        west = np.minimum(np.maximum(peak(-68.0, -28.0, 42.0, 0.89, 0.71),
                                     peak(-114.0, -98.0, 56.0, 1.17, 0.83)),
                          ((-u - f32(37.0)) * f32(1.72) + f32(42.0) * smooth(-53.0, -23.0, z)).astype(f32))
        east = np.maximum(peak(66.0, -69.0, 45.0, 1.18, 0.83), peak(87.0, 8.0, 32.0, 0.74, 0.75))
        isles = np.maximum(peak(1.0, -83.0, 8.5, 0.48, 0.77), peak(-68.0, -127.0, 7.5, 0.49, 0.62))
        point = (f32(14.0) - f32(0.45) * length(u * f32(0.84), v - f32(4.0))).astype(f32)
        bay = np.maximum(np.maximum(np.maximum(np.maximum(np.maximum(ridge, west), east), isles), point),
                         f32(-22.0)).astype(f32)
        in_basin = basin < f32(220.0)
        h = np.where(in_basin, mix(bay, h, outer), h).astype(f32)
        relief = np.where(in_basin,
                          mix(np.full(h.shape, f32(0.36), f32), np.ones(h.shape, f32),
                              np.maximum(smooth(10.0, 45.0, h), outer)),
                          np.ones(h.shape, f32)).astype(f32)
        strata = ((h + f32(3.0) * hills + rock) / f32(9.0)).astype(f32)
        phase = (strata - np.floor(strata)).astype(f32)
        h = (h + f32(6.0) * (smooth(0.25, 0.75, phase) - phase) * smooth(3.0, 19.0, h)).astype(f32)
        h = (h + relief * (f32(4.5) * rock + f32(1.2) * grit)).astype(f32)
        ax = np.abs(x)
        az = np.abs(z)
        lip = length(np.maximum(ax - f32(7.0), f32(0)), np.maximum(az - f32(6.0), f32(0)))
        lawn = f32(12.0) - f32(0.13) * lip
        pad = mix(lawn, h, smooth(7.0, 23.0, lip))
        trail = np.abs(z + f32(6.0) + np.clip((-x - f32(8.0)) * f32(0.79), f32(0), f32(19.0)).astype(f32))
        path = smooth(8.0, 14.0, -x) * (f32(1.0) - smooth(3.0, 11.0, trail)) * (f32(1.0) - smooth(38.0, 46.0, -x))
        at_home = (ax < f32(48.0)) & (az < f32(40.0))
        pad = mix(pad.astype(f32), f32(12.0) - f32(7.0) * smooth(8.0, 32.0, -x), path.astype(f32))
        h = np.where(at_home, pad, h).astype(f32)
        return np.clip(h, BED, PEAK).astype(f32)

    def column(self, x, z):
        x = np.asarray(x, f32)
        z = np.asarray(z, f32)
        height = self.height(x, z)
        a = np.abs(self.s(x + f32(310.0), z, 125.0)).astype(f32)
        b = np.abs(self.s(x, z - f32(120.0), 98.0)).astype(f32)
        und = self.s(x, z, 52.0)
        radial = length(x, z)
        wall = np.minimum(f32(4.0) - np.minimum(a * f32(29.0), b * f32(23.0)), radial - f32(86.0)).astype(f32)
        floor = (f32(5.0) + f32(2.7) * und).astype(f32)
        roof = (f32(5.0) + f32(0.9) * wall).astype(f32)
        axis = (f32(-25.0) - f32(15.0) * smooth(47.0, 94.0, -x)).astype(f32)
        chamber = (f32(1.0) - smooth(3.0, 23.0, np.abs(x + f32(75.0)).astype(f32))).astype(f32)
        gallery = np.minimum(np.minimum((f32(6.0) + f32(5.0) * chamber + und - np.abs(z - axis)).astype(f32),
                                        (-x - f32(31.0)).astype(f32)), (x + f32(122.0)).astype(f32)).astype(f32)
        blend = smooth(-6.0, 0.0, gallery)
        gwall = np.maximum(wall, gallery).astype(f32)
        gfloor = mix(floor, f32(5.0) + (f32(0.65) * und) * smooth(42.0, 60.0, -x), blend)
        groof = mix(roof, (f32(6.0) + gwall * f32(0.65) + und).astype(f32), blend)
        ing = (x < f32(-7.0)) & (x > f32(-146.0)) & (np.abs(z) < f32(76.0))
        return dict(height=height,
                    floor=np.where(ing, gfloor, floor).astype(f32),
                    ceiling=np.where(ing, gfloor + groof, floor + roof).astype(f32),
                    wall=np.where(ing, gwall, wall).astype(f32))

def div_ceil(a, b): return -((-a) // b)
def boxes(viewer, max_view, lod_count=4):     # lod_clipbox.rs:221-274
    out, previous = [], None
    for lod in range(lod_count):
        stride = 16 << lod
        scalar = 1 if lod == 0 else max(1, (1 >> lod) + 1)          # :316-338, one chunk a level
        dist = [scalar] * 3
        last = lod + 1 == lod_count
        if last:
            dist = [max(d, int(div_ceil(v, stride))) for d, v in zip(dist, max_view)]
        lo, hi = [], []
        for axis in range(3):                                        # base_box_in_chunks :340-370
            vmin = viewer[axis] - dist[axis] * stride; vmax = viewer[axis] + dist[axis] * stride + 1
            a = int(np.floor(vmin / stride)); b = int(div_ceil(vmax, stride))
            if not last:                                             # round_outward_to_even :412-423
                a -= a & 1; b += b & 1
            lo.append(a); hi.append(b)
        if previous is not None:                                     # minimal_parent_box :372-410, merged
            plo = [p // 2 - 1 for p in previous[0]]; phi = [div_ceil(p, 2) + 1 for p in previous[1]]
            if not last:
                plo = [p - (p & 1) for p in plo]; phi = [p + (p & 1) for p in phi]
            lo = [min(l, p) for l, p in zip(lo, plo)]; hi = [max(h, p) for h, p in zip(hi, phi)]
        previous = (lo, hi); out.append((lo, hi))
    return out

BOUNDS = ((-8192, -256, -8192), (8192, 256, 8192))        # demo/world.gd:138, in voxels
def classify(viewer=(11, 24, 20), vertical_view=48):      # 48 = one chunk of LOD 3; 51 rounds to the same
    m = Fjord(731); rows = []
    px, pz = np.meshgrid(np.arange(16), np.arange(16), indexing="ij")
    for lod, (lo, hi) in enumerate(boxes(viewer, [128, vertical_view, 128])):
        stride = 16 << lod
        dlo = [l - 1 for l in lo]; dhi = [h + 1 for h in hi]
        blo = [b // stride for b in BOUNDS[0]]; bhi = [-((-b) // stride) for b in BOUNDS[1]]
        dlo = [max(a, c) for a, c in zip(dlo, blo)]; dhi = [min(a, c) for a, c in zip(dhi, bhi)]
        nbx, nby, nbz = dhi[0] - dlo[0], dhi[1] - dlo[1], dhi[2] - dlo[2]
        blocks = outside = air = rock = 0
        for by in range(dlo[1], dhi[1]):
            for bz in range(dlo[2], dhi[2]):
                bx = np.repeat(np.arange(dlo[0], dhi[0]), 256)
                xs = (bx * 16 + np.tile(px.ravel(), nbx)).astype(np.int64) * stride
                zs = (bz * 16 + np.tile(pz.ravel(), nbx)).astype(np.int64) * stride
                bottom = by * stride; top = bottom + 16 * stride
                blocks += nbx
                if bottom >= float(PEAK + BAND) or top <= float(BED - BAND):
                    outside += nbx; continue
                col = m.column(xs, zs)
                hmax = col["height"].reshape(nbx, 256).max(axis=1).astype(np.float64)
                hmin = np.minimum(col["height"], col["floor"]).reshape(nbx, 256).min(axis=1).astype(np.float64)
                air += int((bottom >= hmax + 24.0).sum()); rock += int((top <= hmin - 24.0).sum())
        rows.append((lod, nbx, nby, nbz, blocks, outside, air, rock, nbx * nbz, nby - (outside // (nbx * nbz))))
    return rows
```

Output of the run of the session (`python3 -I /tmp/rd05_field/emulate.py`,
exit 0), the rows of `classify` for the home pose: LOD 0 `6x6x6` 216 blocks,
0 outside, 1 air, 0 rock; LOD 1 `6x8x8` 384, 0, 41, 0; LOD 2 `6x7x8` 336, 48,
42, 0; LOD 3 `6x4x7` 168, 0, 36, 0; all levels 1104 data blocks, 1056 in
band, 120 cleared = 11.4 %. With the viewer 60 voxels up, the other reading
of the pose (24 m / 0.4), the total is 1008 and 129 are cleared: the shares
stand, the count then disagrees with the record's 1104.

The footprint of `stack6`: a scan of the block footprints x ∈ [−480, 176), z
∈ [−480, 176) for the highest minimum height gives x −160..−144, z 64..80
with heights 87.1–102.4.

## Cost model arithmetic

```python
g_fjord = 30.0507                                       # stored median, this machine
N = 2304 * 4.077 / 1000                                 # 9.39: the nine noises of a block
sampled, misses, hits, c_h, c_m = 1056, 174, 882, 101, 19
today = sampled * g_fjord / 1000                        # 31.73 ms
for A in (0.0, 2.5, 5.0):                               # the column arithmetic a hit block skips
    V = g_fjord - N - A
    for Lh in (0.6, 2.6):                               # a read lock and 64 probes, us
        for Lm in (2.0, 4.6):                           # the probes, the write lock and 64 inserts, us
            for k in (0.989, 1.0):                      # the share of the keys the table kept
                h = hits * k
                after = (c_m * (N + A + Lm) + (misses - c_m) * (g_fjord + Lm) + (h - round(c_h * k)) * (V + Lh)
                         + round(c_h * k) * 0.4 + (hits - h) * (g_fjord + Lm)) / 1000
# 31.73 -> 18.02 ms (A 5, Lh 0.6, Lm 2.0) ... 23.97 ms (A 0, Lh 2.6, Lm 4.6): 1.76x ... 1.32x

# the pool: a table a thread meets the footprint again only if a worker takes two of its blocks
E_hits = sum(f * (l - T * (1.0 - ((T - 1.0) / T) ** l)) for f, l in zip([36, 48, 48, 42], [6, 8, 6, 4]))
# T 16 -> 161.9 of 1056 = 15.3 %; the arrival then 29.44-30.06 ms = 1.08x-1.06x

# the keys a direct-mapped table keeps: one table for the arrival, Fibonacci hashing
def visit(table, seen, lod, fp, bits):                 # fp = (x, z) of the footprint
    keys = [((lod + 1) * K[0] + (fp[0] + 2**30) * K[1] + (fp[1] + 2**30) * K[2] + (g + 1) * K[3]) & (2**63 - 1)
            for g in range(64)]
    slots = [((k * 0x9E3779B97F4A7C15) & (2**64 - 1)) >> (64 - bits) for k in keys]
    if (lod, fp) in seen:
        return sum(1 for s, k in zip(slots, keys) if table.get(s) == k)
    seen.add((lod, fp))
    for s, k in zip(slots, keys):
        table[s] = k
    return 0
# three orders of the 1056 blocks -> found / (64 * 882):
# 2^14: 1.000, 0.986, 0.797   2^15: 1.000, 1.000, 0.899   2^16: 1.000, 1.000, 0.989   2^17: 1.000, 1.000, 1.000
```

## Not verified

* `generators/fjord_16` today: 30.05 µs is the stored median of the
  criterion run of 2026-12-25, not a run of this session; `fjord.rs` gained
  the passages since the gate (`5d19ba6d`), which the bench does not build
  (`generator_bench.rs:65`).
* The split of a block into the column arithmetic `A` and the per-voxel loop
  `V`: no bench isolates either; `A ∈ [0, 5]` is an op count, not a time.
* The hit rate in a running terrain: not measured. The model assumes every
  sampled block of a footprint meets the groups the earlier blocks left;
  with 2¹⁶ entries that holds within 1.1 % in the three orders simulated.
  The order the planner queues the loads in was read as far as a queue
  sorted by priority (`threaded_task_runner.rs:982-984`), not down to the
  priority a load of a level gets.
* `L_h` (0.6–2.6 µs) and `L_m` (2.0–4.6 µs): estimated from a lock pair and
  64 random cache lines. `fjord_16_walk` measures `L_m`; nothing measures
  `L_h` but the pool id itself.
* The wall time of `fjord_16_stack6_pool` assumes the work spreads evenly
  over the 16 workers; the real pool takes blocks in priority order and
  runs the mesh tasks between them.
* The passages of the demo's mine (`rust/demo/mine/mine.gd:77`): the model
  has none; a block a passage box crosses keeps the sampled path, and how
  many blocks of the home pose that is was not counted.
* Anything on a weak core: no generator but the noise kernel has a number
  there.
* Whether `PROBE arrival calm_ms` falls on K: not predicted (see the cost
  model).

## Screening

*Screened on 2026-12-25 at the same HEAD by a skeptic. Nothing was built;
cargo and Godot were not run. Run here: reads of the code at the lines
named; the stored medians under `rust/target/criterion/`
(`generators/fjord_16` 30.0507 µs, interval 30.042–30.056;
`noise_lanes/lanes_4/2d_fjord` 16.699 µs); `emulate.classify((11, 24, 20),
48)` of the note's listing, which prints `{'blocks': 1104, 'outside': 48,
'air': 120, 'rock': 0}`; and a discrete-event simulation of the pool written
for this screening and kept outside the repository
(`/tmp/skeptic_h1/pool_sim3.py`): the 1104 blocks classified with the note's
own emulation of the field, taken by W workers from a FIFO queue in the
order the terrain posts them, an entry visible only once the block that
computed it has ended, durations by class. It is a model: uniform or
jittered durations, one batch, no stream lookup, no mesh task.*

### Objections

1. **The model samples the wrong columns: the verdict is worth 2.7 times
   what the note says.** The listing under Reproducibility places a column
   at `(bx * 16 + x) * stride` with `stride = 16 << lod` (lines 605 and
   614-615; `/tmp/rd05_field/emulate.py:296`, `:313-314`). The generator
   uses the LOD step: `step = 1 << lod` (`fjord.rs:484`), `xs[k] = origin.x
   + step * (p.x + k)` (`:524`), `world_z = origin.z + step * z` (`:513`),
   with `origin = position * 16 * 2^lod`
   (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:18439`). At LOD 0
   the model reads x = 0, 16, 32 … of a block whose columns stand at x = 0,
   1, 2 …: the heights of ground 16 times farther out. With the step, the
   1056 blocks in the band are **729 sampled and 327 cleared by the verdict
   (31.0 %)**, not 936 and 120: at LOD 0 the blocks at y = 48 and y = 64 are
   air over a cove whose highest column is 27.4 (34 and 36 of 36); at LOD 1
   those at y = 32, 64, 96, 128 (3, 30, 48, 48 of 48); at LOD 2 those at y =
   64, 128 (21, 48 of 48); at LOD 3 that at y = 128 (41 of 42). The step 5 of the
   Experiment expects the test to print 120. The error is in the
   hypothesis's favour, but every number that uses 120 is wrong, and the
   verdict — which the note treats as the smaller half — is worth as much
   as the memo.
2. **83.5 % is what one thread meets. In the pool the blocks of a stack are
   in flight together, and a block that probes before the block below it has
   ended misses.** The terrain posts its loads in the order of a `BTreeMap`
   keyed `(lod, x, y, z)` (`voxel_terrain_core.rs:2016-2023`, `:2165-2177`;
   iterated at `:11839`, pushed at `:11977-11990`, one batch in vector
   order `:12579-12586`); the runner sorts by `(cached_priority,
   Reverse(sequence))` and pops the last (`rust/voxel-core/src/tasks/
   threaded_task_runner.rs:839-872`, `:940-943`, `:982-984`): the oldest
   first among equal priorities, and every load has one priority
   (`voxel_terrain_core.rs:18500-18510`). So the blocks of one footprint are
   6, 8, 8 and 7 tasks apart (the z size of the data box), and with W
   workers in flight the lower W / n_z layers of every stack are computed at
   the same time. Memo hits among the 729 blocks that run the voxel loop, in
   the simulation: **W = 1 and 4: 555 (= 882 − 327); W = 8: 487 (447–451
   with jitter); W = 16: 308 (254–270 with jitter).** In the note's "stack
   by stack" order, where its capacity table reads 1.000, the pool gives
   3–7: every block of a stack is taken at once. Only a y-major order keeps
   555 at every W. The note's three orders test how long a key survives in
   the table; none models that an entry exists only after the block that
   computes it has ended (Not verified says the hit rate was not measured,
   but the cost model takes 882 at any W). This machine's default pool is 16
   workers (AGENTS.md: half the machine's 32 threads; `lscpu`).
3. **The pool bench's order is not given, and its confirmation count cannot
   be met in the terrain's order.** `fjord_16_stack6_pool` is specified as
   216 blocks "taken from one queue on 16 scoped workers" with 180 hits as
   the confirmation (Experiment, step 3 and the table). Posted as the
   terrain posts them, the simulation gives 25–26 memo hits and 88 blocks
   the verdict clears, 251–295 µs against 406; posted stack by stack, 4
   hits; posted y-major, 92 and 88. The row's verdict is decided by the
   order the author of the bench happens to write.
4. **The verdict's comparison in `f32` is not the one the proof covers.**
   The proof (Derivation, lines 123-130) shows the block is `24.0` when the
   exact `y − height` is at least 24. `bottom >= height + 24.0` in `f32`
   admits heights for which the loop rounds below 24: with `height` the
   first `f32` above 104 (104.0000076) and `bottom` 128 the condition
   holds, and `Column::sdf` (`fjord.rs:82-87`) gives `y − height` =
   23.9999924 (bits `0x41bffffc`); found here with numpy `float32`, and 4
   of the 20 heights next to `bottom − 24` do the same. At `Bit32` the
   verdict and the loop then differ by two ulps; at `Bit16` and `Bit8` both
   quantise to one integer (`QUANTIZED_SDF_16_BITS_SCALE` 0.002,
   `voxel_buffer.rs:37`; `funcs.rs:223-225`). Compare in `f64` (both
   operands are `f32`-exact and the sum is exact) or add a margin. The
   proposed property test meets such a height with a probability of about
   10⁻⁶ a column, so it passes without the fix.
5. **A cleared block that hits is not 0.4 µs.** It needs `max(height)` over
   its 256 columns, so it probes the 64 groups: `L_h + 0.4`, or `N + A +
   L_m` as the first block of its footprint (the note has that one).
6. **The gain is generator CPU, and the frame may not see it.** K, where
   the arrival is measured, is one pool thread (`rust/docs/
   RELEASE_GATE.md:244-253`: `hardware_threads=1 pool_threads=1`), so there
   the single-thread model holds. The arrival calms in six frames, five to
   six of structure (`research/rd05-new-math/survey/measures.md:41-42`); a
   frame goes only if 16.9 ms do, which takes `A ≥ 5.2 µs` with the note's
   low lock costs and `A ≥ 9.1 µs` with its high ones — and `A` has no
   measurement. A load task is a stream lookup and then the generator
   (`voxel_terrain_core.rs:18416-18441`); the miss has no bench
   (`survey/measures.md:65`, row 7), so the memo's share of a load task is
   smaller than of the generator. On the only real weak device the frame is
   bound by the GPU (`survey/measures.md:44-48`). The change is to one
   generator of the demo (`rust/demo/world.gd:48`); the graph generator has
   its own XZ cache, which ends with the block.
7. **Nothing measures `A`, `L_h` or `L_m`, and the locks by none of the
   experiment's benches.** `fjord_16_stack6` and `fjord_16_walk` are one
   thread: an uncontended lock and a table the same core wrote. On 16
   workers the entries a block reads were written by another core's L2 (1
   MiB a core, 64 MiB of L3: `lscpu`), so `L_h` is more like 1.5–4 µs than
   0.6, and `L_m` holds the write lock for 64 line fills. In the
   simulation's worst corner (`A` 0, `L_h` 6, `L_m` 10) 16 workers get
   1.17×.
8. **The gate's id changes meaning.** `generators/fjord_16` fills one block
   every iteration (`rust/voxel-core/benches/generator_bench.rs:86-88`),
   and after the change times the hit path. `rust/docs/RELEASE_GATE.md:43`
   and `:92` (criterion 3, 29.87 µs, "≥ 1.12 times") would then gate a warm
   read and the cold path nothing. The Experiment does not re-point it.
9. **Smaller points.** (a) The table is sized for a shuffled whole
   arrival; in the terrain's order a key is needed 6–8 tasks after the first
   block of its footprint, so 2¹³–2¹⁴ entries would hold what is live and
   stay in cache — worth a variant, since `L_h` and `L_m` are the hit
   path's whole cost. (b) `generate_block` also gets buffers that are not
   16³: the gap fill of a mesh task
   (`rust/voxel-core/src/meshers/mesh_block_task.rs:1037-1070`) and the
   tests with a 9×17×7 buffer (`fjord.rs:823`) and a 1×1×1 one (`:786`):
   the probes are per group, not 64. (c) A worker's panic inside the write
   lock poisons it while the runner keeps the terrain alive
   (`threaded_task_runner.rs:1017`): the lock must be taken with
   `unwrap_or_else(PoisonError::into_inner)`, or every later block panics;
   that form also keeps the unwrap ratchet of AGENTS.md. (d) The main
   thread calls `generate_block` for an edit
   (`rust/voxel-core/src/edition/voxel_tool_terrain.rs:163`) and may wait
   a few µs for a writer. (e) 5 MiB once, touched lazily: soft page faults
   on a phone for the first arrivals.

### Gain estimate

Inputs of mine: `T₀` 30.05 µs (stored median), `N` 9.39 µs (2304 × 4.077 ns
from today's `lanes_4/2d_fjord`), 1104 blocks = 48 outside + 327 cleared +
729 sampled, 174 first blocks, the note's `A ∈ [0, 5]`, `L_h ∈ [0.6, 2.6]`,
`L_m ∈ [2.0, 4.6]`, a cleared hit at `L_h + 0.4`.

```
after = 174·(T₀ + L_m) + h·(V + L_h) + 327·(L_h + 0.4) + 48·0.5 + (555 − h)·(T₀ + L_m)
h = memo hits in the voxel loop;  V = T₀ − N − A
```

| pool | `h` | generator CPU of the arrival | ratio |
|---|---:|---|---|
| 1 thread (K) or 4, any order | 555 | 31.8 → **15.0–19.9 ms** | **1.59–2.12×**; worst corner 23.9 ms, 1.33× |
| 8 workers, terrain order | 487 | 31.8 → 16.0–20.7 ms | 1.53–1.98×; worst corner 24.8 ms, 1.28× |
| 16 workers, terrain order | 254–308 | 31.8 → 18.8–22.8 ms | 1.40–1.69×; worst corner 27.2 ms, 1.17× |

The verdict alone, with no table and no lock: 25.1–26.8 ms, 1.19–1.26×, the
same at every W. `fjord_16_stack6` is as the note says, 113–151 µs from
180.3 (1.19–1.59×; 99 µs if `A` is 10), because its six blocks are all
sampled. On K the arrival keeps its 100.2 ms unless `A ≥ 5.2–9.1 µs`, and
then has 83.3 ms. Against the claim (1.32–1.76×): better on one thread,
because of objection 1; worse on many, because of objection 2.

### Prior art

* The note's citations at upstream `44ef4bf1` hold, read here from
  `$GODOT_VOXEL` at that commit:
  `generators/simple/voxel_generator_heightmap.h:58-70` (two early exits on
  the global range) and `:82-86` (the height of a column once, inside one
  block); `generators/graph/voxel_generator_graph.cpp:778-805` (the range
  analysis and `fill_area_f` beyond the clip threshold, 1.5 at `.h:202`)
  and `:887-913` (`_use_xz_caching && ry != rmin.y`, the cache across the
  Y-slices of one block; default true at `.h:214`).
* Nearer than the note's list, found in this screening: the Terasology
  forum thread [Can we reduce (faceted) worldgen api
  complexity?](https://forum.terasology.org/threads/can-we-reduce-faceted-worldgen-api-complexity.1711)
  (oniatus) names the redundancy for cubic chunks — "If you have two chunks
  on top of each other, both will generate the same heightmap from the same
  noise, instead of reusing the data" — and proposes caching 2D data apart
  from 3D; in the same thread Josharias answers "While caching could save
  some CPU cycles, it will also add complexity and memory usage". No
  measurement. On the jMonkeyEngine Hub, [VoxelEngine Design
  Questions](https://hub.jmonkeyengine.org/t/voxelengine-design-questions/42194)
  (Samwise): "all chunks in a column are basic-terrain-generated at the
  same time since it allowed for some optimizations" — the structural
  answer, a column's blocks in one generation, which the pool simulation
  above also points to (a stack's blocks as separate tasks give 0 hits; in
  one task they would all share the columns). No measurement. A search
  summary also credits the Cubic Chunks mod with a `Column` object shared by
  its 16³ cubes; not read in its repository.
* `survey/prior-art.md`, section C (T14–T17), has no row on a column memo;
  T16 is the range analysis, of which the verdict here is the exact form.
  `survey/generation.md:256-260` names the seed.
* The novelty statement holds in its narrow form: no published measurement
  of a column memo across vertically stacked blocks in a cubic-block engine
  was found by the note or by this screening. The idea is published
  practice, as the note says ("a transfer of known means"); what is new
  here is at most the LOD stride in the key, the shared table and the exact
  verdict — engineering, not a result.

### Decisive experiment

As a skeptic would run it, in this order:

1. **The verdict alone, first.** No table, no lock. The unit test of the
   note's step 5, with the generator's own column positions, prints the
   blocks it clears: expect about 327 (300–335; the emulation is not the
   engine), not 120. The comparison in `f64`; a test plants the column of
   objection 4 at `Bit32`. Benches: the arrival's generator CPU is expected
   at 25.1–26.8 ms at every W.
2. **`A` measured, not assumed.** A `generators/parts/fjord_columns_16`
   id: 64 × `column_4` on the 256 columns of `fjord_16`'s block, black-boxed,
   no voxel loop. With `A` known, `V = T₀ − N − A`, and every prediction
   below is one number instead of a range.
3. **The memo, one thread:** `fjord_16_stack6` and `fjord_16_walk` as the
   note proposes (confirm ≤ 158 µs and ≤ 35 µs; refute ≥ 172 µs).
4. **The memo, the pool, in the terrain's order.** The 216 blocks of LOD 0
   posted sorted by `(x, y, z)`, the oldest taken first
   (`canonical_block_location_key`), at W = 1, 8 and 16, with two counters:
   memo hits in the voxel loop and blocks the verdict clears. Expected:
   W = 1: 92 and 88; W = 8: about 65, 396–501 µs; W = 16: about 25 (20–30
   with jitter) and 88, 251–295 µs against 406. The memo is confirmed when
   at W = 16 the wall is ≤ 369 µs and the hit count is within ±20 of the
   simulation; refuted when the wall is ≥ 395 µs. A y-major posting of the
   same blocks is the control: 92 hits at every W.
5. **Where the claim is strongest, end to end:** the stream probe
   (`rust/demo/tools/stream_probe.gd`) at K's setting (`--threads 1`)
   before and after: the arrival's `calm_ms` goes from 100.2 to 83.3 if `A
   ≥ 5.2–9.1 µs`, and stays at 100.2 otherwise. That is the one measurement
   that says whether a player sees anything.
6. **Re-point the gate:** criterion 3 of `rust/docs/RELEASE_GATE.md` to the
   cold id (`fjord_16_walk`), `fjord_16` kept as the warm one.

### Verdict

**Rework.** The mechanism stands: the column does not read `y`
(`fjord.rs:66-71`, `:81-88`, `:421-465`), the key is exact, and the memo
gives the same bits by construction; the gain on one thread is larger than
claimed (1.59–2.12× on generator CPU, half of it the verdict). What does
not stand: the 83.5 % in a pool of many workers in the terrain's order
(555 → 487 → about 270–310 memo hits at 1 → 8 → 16 workers), the pool
bench's 180 hits, the 120 cleared blocks, and the verdict's `f32`
comparison. The experiment as written would pass its single-thread rows and
judge the pool by a count the terrain cannot reach.
