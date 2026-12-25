# silicon-transition-typed-stamped-cache — a typed transition pass and reuse caches that are stamped, not filled

Hypothesis note, R&D 5. Lens: memory layout, cache lines, vector lanes.
Area: meshing. Branch `poc_new_math_formula` at `97a074e5`, written
2026-12-25. Nothing was built or run for it: no `cargo`, no Godot, no script
of the repository. Every number is one of:

- **stored** — the criterion median the run of 2026-12-25 01:33–01:40 left in
  `rust/target/criterion/*/new/estimates.json`, read in this session;
- **counted** — read from the code at the lines given;
- **derived** — arithmetic on the two, by `python3 -I`;
- **estimated** — a cost model from an operation count that no bench confirms;
  the first step of the Experiment replaces it with a measurement.

Paths are from the root of the repository.

## Claim

Every non-uniform mesh block of a `VoxelLodTerrain` runs six transition
passes, and each pass is written in a way the rest of the mesher has left
behind. Two changes, each mechanical:

1. **Typed input.** `build_transition_mesh_with_textures` takes the SDF by
   type (`S: RegularMesherInput`), as the regular kernel does and as the C++
   template does. A sample of a cell's early-out becomes a typed load instead
   of a call through `&dyn`.
2. **No default writes.** The transition reuse cache holds the 64 cells a
   face has, not 361, and both reuse caches are stamped instead of filled: a
   cell counts as unused unless its stamp is the stamp of the current build
   (regular) or face (transition).

Invariant: the arrays the mesher returns are the same; a stale cell plays
the part an unused cell plays today.

## Derivation

**What a block pays today.** `lod_hint` is true for every mesh task of a
`VoxelLodTerrain` (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:12114`,
`:16905`), so `build_cells` runs the six passes after the regular kernel
(`rust/voxel-core/src/meshers/builtin.rs:437-448`) for every block that is
not uniform (`:481-487`). Counted, per such block:

| item | count | where |
|---|---|---|
| regular decks filled with unused cells | 2 × 361 × 20 B = 14,440 B | `structures.rs:175-182`, `ReuseCell` `:129-134` |
| 2D cache filled, once per face | 6 × 361 × 52 B = 112,632 B | `transition.rs:280-284`, `structures.rs:202-209`, `ReuseTransitionCell` `:228-231` |
| samples of the early-outs, every face uniform | 6 × 64 cells × 9 = 3,456 calls | `transition.rs:344-352` |
| total of default writes | 127,072 B = 9.3 × the 13,718 B of SDF the block reads | |

Every one of the 3,456 samples goes through `&dyn RegularMesherInput`
(`transition.rs:241`) into `VoxelBufferTransvoxelInput::sample_f32`
(`builtin.rs:136-143`) and `TypedSdfSampler::sample` (`:84-96`): an indirect
call, a match on the depth, a bounds check, the decode. The regular kernel
does not: it is monomorphized per depth (`builtin.rs:193-225`, `:460-477`),
and its header says why the other is left — "`&dyn` remains only where
callers pass the enum-dispatched adapter (transition passes, Bit64
fallback)" (`rust/voxel-core/src/meshers/transvoxel/regular.rs:7-9`).

**Why 64 cells are enough.** The pass visits `fx, fy ∈ {1, 3, …, 15}`
(`transition.rs:330-356`) and reads and writes the cache at `(fx, fy)` or at
the neighbour `(fx − 1, fy − 1)` (`:527-530`, `:594`, `:615-618`, `:670`).
Those are 64 distinct cells of a face's 8 × 8 grid, indexed today into
`y * face_width + x` of a 19 × 19 table (`structures.rs:212-221`): 5.6 cells
are filled for each that can be written.

**The stamp.** `ReuseCell` and `ReuseTransitionCell` get a `u32` field; the
`Cache` keeps the stamp it last handed out. `reset_reuse_cells` and
`reset_reuse_cells_2d` resize as today and add one to the stamp instead of
filling. A read at a cell is "unused" unless `cell.stamp == cache.stamp`; a
write sets the stamp. A read of a stale cell gives what a read of an unused
cell gives today, −1, and the vertex is created
(`transition.rs:535-536`, `:623-624`; `regular.rs:377-383`). When the stamp
wraps, the next reset fills the tables once, as a slot map's version wraps
after 2³¹ reuses of a slot. The 2D table is indexed `((fx − 1) >> 1) *
8 + ((fy − 1) >> 1)`: 64 cells, 3.3 KiB, against 18.4 KiB. The tables are
filled once — when they are first sized, when they grow, at the wrap — and
not per build: the terrain keeps its cache in the thread-local
`TRANSVOXEL_CACHE` (`builtin.rs:31-33`) from build to build, so a build
writes no defaults. (`transvoxel_bench.rs:99` makes a fresh `Cache` each
iteration, and would keep paying the one fill.)

No bench times a block with its transition faces: `lod_hint` is false in
every harness (`block_task_bench.rs:198`, `mesh_block_bench.rs:79`;
`MesherInput::new`, `voxel_mesher.rs:78`), and `meshers/transvoxel/*` build
through that constructor.

## Cost model

**Today (stored).** `block_task/single/sphere_16_halo` 29.10 µs with
`lod_hint: false`; `meshers/transvoxel/fjord_lod1` / `2` / `3` 45.26 / 41.42
/ 40.89 µs, none with transition faces. The terrain's block costs more than
any of them, and by how much is in no record.

**Estimated, on this machine (to be replaced by Step 1).** For a block whose
six faces are uniform — a block with its surface inside, or one in the band
of the Fjord without a crossing:

- the fills: 127,072 B; at 32 B a cycle of store 0.77 µs, at 16 B a cycle
  1.53 µs (5.187 GHz, the top of `lscpu`; the fill of a 52-byte pattern is
  not a `memset`, so nearer the second);
- the calls: 3,456 through `&dyn`; at 6, 9 and 12 cycles each, 4.0, 6.0 and
  8.0 µs.

So 5–10 µs a block, 17–34 % on top of the 29.10. A face that carries cells
short-circuits its early-out, so a block with geometry pays less of the
calls and all of the fills.

**After.** Six early-outs of typed loads: 6 × 64 × 9 × about 1.2 cycles =
0.8 µs; fills: none. The block as a terrain gives it: `29.10 + T_tr` today,
`29.10 + 0.8` after, where `T_tr` is what Step 1 measures. With the sign
words of [silicon-sign-words-skip](silicon-sign-words-skip.md) the faces
without a crossing cost about twenty operations each.

One thread of this machine, a 16.67 ms frame, on the estimate: the halo
block with its faces is 437–504 blocks a frame today, 557 after.

## Experiment

**Step 1 — one line, the premise.** In a throwaway copy of
`rust/voxel-core/benches/block_task_bench.rs`, `lod_hint: false` (`:198`)
becomes `true` for `sphere_16_halo`:

```sh
cargo bench --locked -p voxel-core --bench block_task_bench -- sphere_16_halo --warm-up-time 1 --measurement-time 3
```

`T_tr = T(lod_hint: true) − 29.10 µs`. The sphere of radius 6 lies inside the
16³ block, so its six faces are uniform and the case is the largest.

| outcome | `T_tr` |
|---|---|
| premise confirmed | ≥ 3.0 µs: the six passes are worth a change |
| refuted | ≤ 1.5 µs: they are not, and the rest of this note is void |

Expected on the estimate: 4–9 µs.

**Step 2 — the change.** `build_transition_mesh_with_textures<S:
RegularMesherInput + ?Sized, T: TextureSampler>` (`transition.rs:240-247`),
called with the typed input as `run_typed_mesher` does (`builtin.rs:460-477`);
the `&dyn` adapter stays for Bit64 and for `build_transition_mesh_for_direction`
(`:327-368`). `ReuseCell::default()` and `ReuseTransitionCell::default()`
lose their meaning; `Cache` gets the stamp; `get_reuse_cell_2d` takes the
halved indices. Then the same command, and:

```sh
cargo bench --locked -p voxel-core --bench meshers_bench -- transvoxel --warm-up-time 1 --measurement-time 3
```

with `lod_hint: true` added to the constructor call at `meshers_bench.rs:216-219`
(`MesherInput { lod_hint: true, ..new(...) }`), for the three fjord blocks.

| outcome | `T' − 29.10 µs` |
|---|---|
| confirmed | ≤ 0.25 × `T_tr` |
| refuted | ≥ 0.6 × `T_tr`: the passes cost something other than the fills and the calls |

## Correctness

The arrays are the same bytes: the arithmetic of a cell is not touched; a
stamped-out cell returns what a filled cell returns. No tolerance.

```sh
cargo test --locked -p voxel-core --lib meshers::
cargo test --locked -p voxel-core --test transvoxel_parity --test transvoxel_sphere
cargo test --locked -p voxel-core --test end_to_end_pipeline
```

The unit tests on these paths: `transvoxel_typed_input_matches_dyn_input_per_depth`
(`builtin.rs:1151`), `transvoxel_lod_hint_produces_transition_geometry`
(`:1223`), `transvoxel_transitions_disabled_suppresses_transition_geometry`
(`:1293`), `transvoxel_transition_only_build_covers_single_direction`
(`:1322`), `collision_prefix_excludes_transition_indices` (`:1380`), and the
seven of `transition.rs:782-915`. One test is to add: the six faces of the
sphere and of the three fjord blocks built by the typed pass and by the
`&dyn` pass kept under `#[cfg(test)]`, every array compared equal — the
goldens cover the regular mesh only (`transvoxel_parity.rs:380-387`). In
Godot, the LOD seam of the smoke scene `lod_terrain_api.tscn`
(`rust/voxel-gdext/smoke_test/run_smoke_test.sh:335`). None of these was run
in this session.

The rules of `AGENTS.md`: no `unsafe`; the noise engine is not touched; no
new `unwrap` or `expect`. The stamp wrap is handled by a fill, not by a
larger integer.

## Prior art

- **Upstream, at the pin.** The C++ the port follows is typed
  (`template <typename TSdf, typename TMaterialProcessor>` —
  `void build_transition_mesh(Span<const TSdf> sdf_data, …)`,
  `meshers/transvoxel/transvoxel.cpp:705-715` at `44ef4bf1`)
  and its early-out reads `sdf_data[data_index + fn10] > isolevel` straight
  from the span (`:795-806`). Its 2D cache is two rows:
  `FixedArray<StdVector<ReuseTransitionCell>, 2>` (`transvoxel.h:155`), and
  `reset_reuse_cells_2d` fills `2 × 19` cells' vertices (`:129-136`) — 1,824
  B a face, where the port fills 18,772 (`structures.rs:202-209`). So the
  first change is a return to the reference and to the port's own regular
  kernel; the second is a smaller table than the reference's.
- **Versioned slots.** The stamp is the version of a slot map's key:
  "Behind the scenes each slot in the vector is a (value, version) tuple …
  Only when the stored version and version in a key match is a key valid"
  ([slotmap 1.1.1, docs.rs](https://docs.rs/slotmap/latest/slotmap/)), which
  also notes that after 2³¹ reuses of one slot "the version wraps around".
  There the version guards against a stale key; here against a stale vertex
  index. A transfer.
- **In the repository.** The regular kernel's typed path and its reason
  (`regular.rs:7-9`, `builtin.rs:193-225`).
- **Sibling note of this run.** `meshing-transition-raw-sign-typed.md` counts
  the same 3,456 calls and 112,632 B, reads the calls as calls in the binary
  the scenario built (`objdump`, its section *Static*), and adds two things:
  the reference's return before the passes when the regular mesh is empty
  (`voxel_mesher_transvoxel.cpp:326-330` at the pin, by its reading) and the
  six boundary planes as words. Its estimate of the passes is 3.7–7.7 µs a
  block against the 5–10 here, and its first experiment is the same line.
  What this note adds is the reference's own two-row cache, the stamp with
  its wrap, and the figures that confirm and refute the change once the
  premise is measured. The two notes are one hypothesis with two experiments
  of the first step.

## Checks run for this note

- Stored medians: a `python3 -I` script over `rust/target/criterion/*/new/estimates.json`.
- The counts: `/tmp/silicon_checks/transition_faces.py` replays the loop
  bounds and `face_to_block` of `transition.rs` and prints the bytes:
  `2D cache cells per face: 361 bytes: 18772; six faces: 112632; regular
  decks bytes: 14440; total: 127072; SDF16 bytes: 13718; ratio: 9.26;
  virtual samples: 3456`.
- The upstream lines: `curl -L` of `raw.githubusercontent.com/Zylann/godot_voxel/44ef4bf1…/meshers/transvoxel/transvoxel.{h,cpp}`
  (200 on 2026-12-25); the header is byte-identical to the harness's local
  copy (`cmp`).
- `lscpu`: up to 5187 MHz, L1d 48 KiB a core.
- `docs.rs/slotmap`: 200 on 2026-12-25; the sentences quoted are its text.

## Not verified

- Everything in the cost model that is marked estimated: no bench has a
  block with transition faces. Step 1 is the measurement.
- The cost of one call through `&dyn` on this machine.
- How many of a terrain's non-uniform blocks have a face that carries
  transition cells: the ones that do keep their early-outs, typed.
- Anything on a phone, on K, or on Apple Silicon.

## Screening

Skeptic's review on 2026-12-25, same branch and commit. **Run in this
session:** no `cargo`, no Godot, no script of the repository; nothing in the
tree changed but this section. **Read:** every line the note cites, and the
rest of the cell body of `transition.rs:358-706`. **From the tree, without
building:** `nm -C -n` and `objdump -d -C --no-show-raw-insn` of the two bench
binaries the scenario built at 01:31
(`rust/target/release/deps/block_task_bench-a8fd7d55878db059`,
`meshers_bench-6526174e42d1f3b7`); the stored medians (`python3 -I` over
`rust/target/criterion/*/new/estimates.json`: 29.100 µs for
`block_task_single/sphere_16_halo`, 45.265 for `meshers_transvoxel/fjord_lod1`,
as the ask says). **The pin:** `curl` of
`raw.githubusercontent.com/Zylann/godot_voxel/44ef4bf1…/meshers/transvoxel/{transvoxel.h,transvoxel.cpp,voxel_mesher_transvoxel.cpp}`,
three times 200, into a scratch directory outside the repository.
**Outside the repository, with `rustc 1.96.1 --edition 2021 -C opt-level=3
-C codegen-units=1`** (the release profile without LTO): one file holding a
copy of the expression of `transition.rs:487-488`, and one **probe of the
primitives** — a replica of the early-out of `transition.rs:330-356`, of the
decode of `builtin.rs:84-96` and of the fills of `structures.rs:175-209`,
timed with `Instant` on one core under `taskset -c 3`, nine runs of 40,000
blocks each, medians below. The probe is not the repository's code and not its
bench: it replaces no step of the Experiment, and a replica can differ from
the built pass. `/tmp/skeptic_rustc_probe/probe.rs` is scratch.

Machine: AMD Ryzen AI Max+ 395 (Zen 5, 16 cores, 32 threads, L1d 48 KiB a
core, 5187 MHz top), `lscpu`.

### Objections

1. **Sixty-four cells are not enough, and the proposed index changes the
   arrays.** The note counts the writes and the diagonal read. The pass also
   reads one axis at a time: `get_reuse_cell_2d(fx - (reuse_direction & 1),
   fy - ((reuse_direction >> 1) & 1))` (`transition.rs:527-530`, `:615-618`),
   for `reuse_direction` 1, 2, 3, 9, 10 and 11. With `fx, fy` odd those reads
   land on cells with an even coordinate: `(even, odd)`, `(odd, even)`,
   `(even, even)`. Writes go only to `(fx, fy)`, both odd (`:594`, `:670`).
   The pass can address `x, y ∈ [0, 15]`: 256 cells, 64 of them written and
   up to 192 only read — four times the note's 64. Under the note's index
   `((x - 1) >> 1) * 8 + ((y - 1) >> 1)` an even `x = 2m` maps to column
   `m - 1`, which is the column of `x - 1`: the read of the cell at `fx = 3`
   lands on the cell at `fx = 1`, a cell that was written. *Today a
   neighbour read always misses:* its cell has an even coordinate, no pass
   writes it, and the face has just reset it, so it returns −1 and the vertex
   is created (`:535-540`, `:623-628`). With the compact index it can return
   the left cell's vertex instead, and the vertex is reused: another
   `cell_vertex_indices`, fewer `add_vertex` calls, other index arrays. So
   "the arrays are the same bytes" does not follow from "the arithmetic of a
   cell is not touched": the *addressing* changes which cell a read reaches.
   The note's own test cannot see it, since both of its arms would use the new
   table. (The screening of the sibling note `meshing-transition-raw-sign-typed.md`
   found the same cells, 289 by its bound.) What is exact: either keep 361
   cells and stamp them (a neighbour cell is never touched in a face, so a
   stamp makes it read as unused), or leave the neighbour reads out of the
   table altogether — they are provably always misses — and keep 64. The
   second turns the deduplication of shared transition vertices off for good;
   doing it would be its own, not bit-exact, hypothesis.

   *Side finding, outside this note.* That neighbour reads never hit is a
   defect the port shares with the pin: upstream indexes `[y & 1][x]` with
   `x = fx - (reuse_direction & 1)` (`transvoxel.h:146-150`, `transvoxel.cpp:969`,
   `:1036`), also an unwritten column. Every shared edge of a transition face
   carries its vertex twice. Unchanged by this hypothesis; it is why the 64
   count looked right.

2. **The cost model names the wrong cost, and undercounts on both sides.**
   In the built binary the 3,456 "calls through `&dyn`" are not virtual: the
   `NoTextures` instance of `build_transition_mesh_with_textures` (10,464 B at
   `0x24f2e0` in `block_task_bench`, the one a terrain without texturing
   runs, `builtin.rs:498-499`) has 18 `call`s to
   `VoxelBufferTransvoxelInput::sample_f32` and not one `call *`; LLVM
   devirtualized them. (The `Textures` instance, 21,872 B at `0x255240`:
   7 direct calls and 9 `call *`, which the sibling note's screening resolves
   to `memmove` and PLT stubs; not re-resolved here.) The callee is 240 B:
   `push`, two loads, a jump table, a bounds check, `movswl`, `cvtsi2ss`,
   `divss`, `maxss`, `mulss`, `pop`, `ret`. What is dear is a *non-inlined
   call whose result feeds the short-circuit compare and branch* of
   `transition.rs:344-352`. Probe, one uniform face of 64 cells, medians of
   nine runs:

   | shape | per face | per block, six faces |
   |---|---|---|
   | non-inlined call + the `&&` chain, true `&dyn` (vtable unknown to LLVM) | 2.10–2.13 µs | 12.6–12.8 µs |
   | the same, direct `#[inline(never)]` call — the binary's shape | 2.13–2.14 µs | 12.8 µs |
   | the same, leaf callee without the enum match | 2.10–2.11 µs | 12.6 µs |
   | the same calls, no `&&` chain (bitwise combine) | 0.65–0.76 µs | 3.9–4.6 µs |
   | call + chain, integer callee | 0.53–0.54 µs | 3.2 µs |
   | typed, inlined, division kept — the note's "after" | 0.37 µs | 2.2 µs |
   | the enum adapter with `#[inline]` on the sample — one line, no generics | 0.32 µs | 1.9 µs |
   | raw `i16` sign, inlined (not in the note) | 0.25 µs | 1.5 µs |

   Per sample: 19 cycles in the binary's shape, 3.4 inlined, 2.3 by raw sign
   (at the nominal 5.187 GHz). The note's 6–12 cycles a call gives 4–8 µs;
   the replica gives 12.7. And the "after" is not 0.8 µs: the nine loads,
   their conversions and the chain remain, 2 µs by the replica. The fills
   the replica confirms: **1.19–1.21 µs** per block for the 127,072 B (inside
   the note's 0.77–1.53), of which the regular decks are 0.14 (14,440 B) and
   the six 2D resets 1.05. The divide of `s16_to_snorm`
   (`storage/funcs.rs:201`) is not the limit: 3,456 of them take 0.42 µs.

3. **The stamp as written reads foreign vertices.** Every write site writes
   *one slot*: `cell.vertices[reuse_vertex_index] = vi`
   (`regular.rs:422-423`, `transition.rs:594-595`), `cell.vertices[0] = vi`
   (`regular.rs:452-453`, `transition.rs:670-671`); with texturing the cell's
   packed indices are written first, before any vertex (`regular.rs:270`,
   `transition.rs:420-422`). Every read takes one slot (`regular.rs:377-383`,
   `transition.rs:527-537`, `:615-625`), and a slot not written in this build
   is read as −1, after which the vertex is created (`regular.rs:386-387`,
   `transition.rs:540`, `:628`). "A write sets the stamp" at the level of a
   cell leaves the other three (or eleven) slots holding an older build's
   indices, on a cache that is `thread_local!` (`builtin.rs:31-33`) and sees a
   different block every time: a later read returns a vertex of another mesh.
   No listed test can see it: the seven of `transition.rs:782-915` each make
   a fresh `Cache::default()` (`:788`, `:811`, `:835`, `:858`, `:882`,
   `:899`). `transvoxel_typed_input_matches_dyn_input_per_depth`
   (`builtin.rs:1151-1220`), the model for the test the note proposes, is the
   regular kernel through two fresh caches (`:1167-1174`): it touches neither
   the passes nor the thread-local cache, and a transition copy of it would
   be blind to both the stamp and the table. The two textured tests
   (`texturing.rs:436-437`, `simplify.rs:400-405`) do go through that cache,
   but build the *same* buffer more than once, where a stale slot holds what
   this build would write. Required: the whole cell is reset at its first
   touch of a build (or of a face), and a test that meshes different blocks
   in a row through one cache.

4. **The stamp on the regular decks is worth 0.14 µs and risks every
   terrain's hot kernel.** The decks cost 0.14 µs of the 1.2; the note's gain
   from stamping them is 0.5 % of the 29.10 µs block, below the 1–3 % a day
   moves. It is paid for with a load, a compare and a branch at
   `regular.rs:377-383` and with 4 B a cell (20 → 24; 3.2 → 2.7 cells a cache
   line), in a kernel that fixed-LOD `VoxelTerrain` runs too
   (`voxel_terrain_core.rs:8131`, `lod_hint: false`) and that `transvoxel/regular/*`
   measures at 25.9 µs, 139.7 µs and 1.03 ms. No arm of the Experiment runs
   that kernel with `lod_hint: false` after the change. Separate A/B, or
   leave the decks as they are.

5. **The Experiment.** Step 1 measures the right thing — the passes on six
   uniform faces, the most calls a face can take — and its 3.0 µs line is
   clear of noise: at two cycles a call, which no x86 call-and-return pair
   undercuts, the passes cost 1.3 µs plus the measured 1.2 µs of fills, 2.5
   µs, before any replica. Four faults:
   (a) `T_tr = T − 29.10` takes the base from the record of 01:34, not from
   the session; a day's 1–3 % of 29 µs is 0.3–0.9 µs, and the pair belongs in
   one run; (b) Step 2 judges by a ratio to a `T_tr` nobody has, with an
   expected rest of 0.8 µs that the replica puts at 2.2: at the note's own
   `T_tr` of 5 µs the typed pass lands at 0.44·`T_tr`, neither confirmed nor
   refuted; (c) Step 2 bundles three changes, so a miss has no author, and
   its second command sets `lod_hint: true` only — nothing shows the regular
   kernel and the fixed-LOD path undisturbed; (d) uniform faces are the
   terrain's exception: a block with the surface in it has faces the surface
   crosses, whose cells are built (9 + 9 + 54 samples each) and whose cost
   the note's "Not verified" lists and no arm measures. The hardware is this
   desktop; the price of a call that feeds a branch is a property of the
   microarchitecture and is not known for the A78, the A55 or Apple Silicon.

6. **Where the gain goes.** See Gain estimate: a real block pays its
   generator first, and K's arrival is six frames with one pool thread.

7. **Code size.** The pass is 10.5 KB without texturing and 21.9 KB with it
   per instantiation. Typed over three depths with the `&dyn` copy kept for
   Bit64 and `build_transition_mesh_for_direction` (`builtin.rs:327-368`)
   makes eight instances, about 130 KB for 32 KB. Compile time and binary
   grow; the hot loop does not. `#[inline]` on the adapter (objection 2)
   adds none.

8. **Small corrections.** The bench's sphere has radius 5.6
   (`block_task_bench.rs:76`, `block_size as f32 * 0.35`), not 6; the faces
   are uniform all the same. "A smaller table than the reference's" is not
   so: the reference keeps 38 cells a face, the note 64. "64 cells" is a 16³
   data block's figure: a 35-wide face visits 16 × 16. The port's
   `direction_validity_mask` (`transition.rs:487-488`) parses as intended in
   Rust — the copy compiled here gives masks 0, 1, 2, 3 — while the C++ it
   mirrors, `(fy > min_fpos_y ? 1 : 0) << 1` (`transvoxel.cpp:919`), never
   sets bit 1: another place where the port and the pin differ on transition
   meshes, which no golden covers (`transvoxel_parity.rs:379-387` is the
   regular mesh).

### Gain estimate

**Measured (replica, this machine).** Fills 1.19–1.21 µs a block. The
early-out of a uniform face: 2.10–2.14 µs in the shape the binary has; 0.37
µs with the sample typed into the pass; 0.32 µs with `#[inline]` on the
adapter; 0.25 µs by raw sign.

**Derived.** `T_tr` ≈ 6 × 2.12 + 1.2 ≈ **13.9 µs** (the note: 5–10). The block
as a terrain gives it: 29.10 + 13.9 = 43.0 µs, of which the passes are 32 %.
After the typed pass (or the one line) and a stamp on the 2D table alone: 6 ×
0.32…0.37 + 0.14 ≈ **2.1–2.4 µs**. **Saving ≈ 11.5–11.8 µs a non-uniform
block**: 27 % of the block with its faces, 40 % on top of the 29.10. One
thread, a 16.67 ms frame, the bench's halo block: 388 → 534 blocks (+38 %).
If the replica flatters the calls by the note's own factor, the saving is
3–8; so **3–12 µs, best estimate 11.5**. Split: the sample calls ≈ 10.6, the
2D fills ≈ 1.05, the regular decks 0.14. The note's split was 4.2–9.2 in
all.

**Where it goes.** A block also pays its generator: `graph/single/ground_16_fbm`
112.9 µs and `generators/parts/fjord_noise_16` 22.85 µs against a mesh of
about 13.4 µs (29.10 less the 15.7 of `gather_16`) to 45.3 µs
(`meshers/transvoxel/fjord_lod1`). Generate + gather + mesh + passes is
22.9 + 15.7 + 45.3 + 13.9 = 97.8 µs on the fjord block, of which the 11.7 are
**12 %**; 112.9 + 15.7 + 13.4 + 13.9 = 155.9 µs on the graph block, **7 %**.
In K (`rust/docs/RELEASE_GATE.md:253`: `pool_threads=1 calm_ms=100.2
publish_usec_sum=10703 render_uploads=152`) the arrival is six frames of
16.67 ms with one pool thread; if each of the 152 uploads is one meshed
block, 152 × 11.7 µs = **1.8 ms** of them: nothing there crosses a frame.
The gain is worker time per block; it shows where many blocks are meshed in
a frame on several threads, and no measurement in hand covers that.
Memory: the thread-local cache shrinks by 4 B × 722 (the stamp) and grows by
nothing if the 361-cell table stays — about 3 KiB a thread; nothing.
Main thread, I/O: untouched.

### Prior art

- **Upstream at the pin — confirmed.** `transvoxel.cpp:705-715` templates
  the pass on `TSdf`; `:795-806` compares raw samples in the early-out;
  `voxel_mesher_transvoxel.cpp:353-372` runs all six directions for
  `_transitions_enabled && input.lod_hint` — "This only requires a vertex
  shader trick to discard them when neighbors change" (`:354-355`) — and
  `:326-333` returns on an empty regular mesh. The 2D cache is two rows:
  `transvoxel.h:129-136` resizes each to `p_block_size.x` and fills its
  `vertices` with −1, `:146-151` indexes `[y & 1][x]`, `:155` declares the
  two: 38 cells, 1,824 B a face, as the note says.
- **The stamp is older than slotmap.** Matthieu M.'s answer to *How to zero
  out array in O(1)?* ([Stack Overflow 10797284](https://stackoverflow.com/questions/10797284/how-to-zero-out-array-in-o1),
  2012-05-29): "we define an epoch using the `generation` attribute … only
  items of the current epoch can be seen … clearing is thus equivalent to
  incrementing the epoch counter"; its two named issues are "storage
  increase" and "generation counter overflow", and its `get` returns the
  default when the epochs differ — the note's stale cell, cell for cell. The
  same thread points to Aho, Hopcroft and Ullman's initialized arrays
  (Bendersky's page of 2008, named there and not opened here). The slotmap
  sentences the note quotes are on docs.rs as quoted (1.1.1, read here). So
  "a transfer" is right and the ancestor is wrong; nothing is claimed as new.
- **`survey/prior-art.md`** has no row for the transition passes, for reuse
  caches or for stamped scratch arrays; its nearest is T10 (bit-packed
  occupancy: "today the regular mesher tests every cell").
- **Not found:** any published timing of a transition pass. The search
  returned Lengyel's dissertation and *Transvoxel in Practice* by title;
  neither was opened. The search's summaries are not used above.

The claim of novelty stands only as the note makes it: a return to the
reference (typed pass, small 2D table) and a textbook stamp. Not research;
worth doing for the 11 µs, not for novelty.

### Decisive experiment

1. **Premise, one session**, in a throwaway copy of
   `rust/voxel-core/benches/block_task_bench.rs`. Keep `sphere_16_halo`; add
   `sphere_16_halo_lod_hint` (`lod_hint: true`) and a crossed pair,
   `sphere_r12_halo` and `sphere_r12_halo_lod_hint`, with the sphere of
   radius 12 of `builtin.rs:1229`, which crosses all six faces as a terrain's
   surface block does.
   `cargo bench --locked -p voxel-core --bench block_task_bench -- sphere --warm-up-time 1 --measurement-time 3`.
   `T_tr_u` and `T_tr_c` are the two differences, each inside the session.
   Predicted `T_tr_u` 12–14 µs; confirmed at ≥ 3 µs, the note's line.
2. **Arm 0, one line:** `#[inline]` on
   `VoxelBufferTransvoxelInput::sample_f32` (`builtin.rs:136`). Same command.
   Confirm: both differences fall by ≥ 70 %, and the uniform one is left at
   about 3.3 µs (2 of samples, 1.2 of fills). Check with `objdump` that the
   `NoTextures` instance has no `call …sample_f32` left; if fat LTO keeps the
   calls, **Arm 1** is the note's generic pass, with the same check.
3. **Arm 2: stamp the 2D table only.** 361 cells kept, no index changed; a
   cell is reset whole at its first touch of a face and reads count only for
   cells touched by this face. Confirm: the uniform difference drops by a
   further ≈ 1.0 µs; `block_task/single/sphere_16_halo`,
   `transvoxel/regular/*` and `meshers/transvoxel/fjord_lod*` — all
   `lod_hint: false` — stay within the session's scatter (≤ 0.5 %) of their
   values before the arm.
4. The regular decks change only if a separate A/B on the same benches shows
   more than that scatter.
5. **In the suite:** one thread meshes, in a row, at least 64 blocks that
   differ — the two spheres, the three fjord blocks, random SDF16 — 19- and
   35-wide, `lod_hint` on, with `TexturingMode::None`, `Mixel4S4` and
   `SingleS4`, through the thread-local cache; every array is compared with
   the same block through a fresh `Cache::default()`, and for arms 0–1 with
   arrays recorded before the change. Then the note's three `cargo test`
   commands and the `lod_terrain_api.tscn` smoke
   (`rust/voxel-gdext/smoke_test/run_smoke_test.sh:335`).
6. **Not done:** the 64-cell index. If the deduplication of shared transition
   vertices is wanted, it is its own hypothesis, with a vertex count before
   and after.
7. **End to end, optional:** the stream probe K before and after. Expect no
   change in its phases (objection 6); it would show the gain is not eaten
   elsewhere.

### Verdict

**rework.** Keep the typed pass — or try the one line of Arm 0 first, which
the replica says is enough and which costs no code size — and a stamp on the
2D table with the whole-cell reset. Drop the 64-cell index: it counts a
quarter of the cells the pass touches and it changes the arrays. Take the
regular decks out of the change. Judge by µs saved inside one session, not by
a ratio to an unmeasured `T_tr`, and add the differential test through one
reused cache, with texturing, before any of it is trusted. Confidence 0.8
that a real gain shows; the size of it is what Step 1 is for.
