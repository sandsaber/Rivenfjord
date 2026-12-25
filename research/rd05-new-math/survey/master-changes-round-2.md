# What master brought into `poc_new_math_formula`: a020a37f..cc6bc5c1

Read-only survey, second round, of the range the branch was just merged
with: R&D 4.7b (partial face publication), the close of R&D 4, and the
three Deep Shift commits (a streamed mine, chunk prefetch, chunk
activation). Method: `git log` / `git diff` over the range, reading the
touched files at HEAD (`cc6bc5c1`), and recomputing means and medians from
the CSV tables the commits add. Nothing was built, run or measured in this
session: by the rules of this survey no cargo, Godot or repository script
was started. Every number below is either quoted from a committed table or
recomputed from one by a command listed under *What it costs → Checks*.
The first round is [master-changes.md](master-changes.md).

## What came

### The range

A true merge, not a fast-forward: `git merge-base a020a37f cc6bc5c1` →
`a020a37f…`, which is also the first parent of `cc6bc5c1`; the second
parent is master's tip `c1ab835b`. `git rev-list --count
a020a37f..cc6bc5c1` → `6`, and `--no-merges` → `5`.
`refs/remotes/origin/poc_new_math_formula` is at `cc6bc5c1`; local
`master` is still `5d7ee930` and `origin/master` `c1ab835b`.

| Commit | 2026-12-25, +0200 | Subject |
| --- | --- | --- |
| `17f70e45` | 01:02:59 | Update compact face ranges and audit MultiMesh publication on three devices |
| `311793b5` | 01:05:24 | Close the R&D 4 trials with a reproducible check of paired decisions |
| `4fafb9df` | 01:43:38 | Stream the flooded mine and recover two roof collapses across process restarts |
| `90504053` | 02:05:34 | Prepare mine chunks off-thread and validate staged geometry before activation |
| `c1ab835b` | 02:28:12 | Warm mine collision shapes outside the live world and reuse stationary scenery |
| `cc6bc5c1` | 10:21:11 | Merge master into poc_new_math_formula |

65 files, +6038 / −61 (`git diff --shortstat a020a37f cc6bc5c1`;
`git diff --numstat` for the single files):

| Kind | Files |
| --- | --- |
| Production code, core (5) | `rust/voxel-core/src/destruction/mine.rs` (+547, new), `rust/voxel-core/src/edition/grouping/publication.rs` (+199, new), `rust/voxel-core/src/destruction/surface.rs` (+22 / −18), `rust/voxel-core/src/edition/grouping.rs` (+31 / −1), `rust/voxel-core/src/destruction/mod.rs` (+1) |
| Production code, binding (3) | `rust/voxel-gdext/src/mine_stream.rs` (+127, new), `rust/voxel-gdext/src/edit_journal.rs` (+47), `rust/voxel-gdext/src/lib.rs` (+1) |
| Registered surface | `rust/voxel-gdext/api/port_status.json` (+5), `rust/voxel-gdext/api/render_class_reference.py` (+2 / −1), `doc/source/api/class_reference.md` |
| Tests | `rust/voxel-core/tests/face_publication.rs` (+130), `rust/voxel-core/tests/streamed_mine.rs` (+184), `rust/voxel-gdext/smoke_test/api_test.gd` (+8 / −1), `rust/scripts/tests/test_face_lab.py` (+42), `rust/scripts/tests/test_shift_lab.py` (+88) |
| Demo scenes and labs | `rust/demo/mine/shift.gd` (+538), `shift.tscn`, `shift_store.gd` (+72), `rust/demo/tools/face_lab.gd` (+254), `face_lab.tscn`, `shift_lab.gd` (+269), `shift_lab.tscn` |
| Drivers and reports | `rust/scripts/physics/face_lab.py` (+87), `face_movie.py` (+101), `face_report.py` (+127), `shift_lab.py` (+192), `shift_prefetch.py` (+233), `shift_report.py` (+158), `shift_walk.gd` (+143) |
| Results | `research/rd04-7b-faces/` (8 files), `research/rd04-results/` (3), `research/streamed-mine/` (5), `research/mine-prefetch/` (6), `research/mine-activation/` (7) |
| Plans | `ROADMAP.md`, `research/PLAN.md`, `research/README.md`, `research/adaptive-grouping.md`, `research/rd04-plan.md`, `rust/docs/DESTRUCTION_PLAN.md`, `rust/demo/README.md` |

- No file under `generators/`, `meshers/`, `terrain/`, `storage/`,
  `streams/`, `tasks/`, `engine/`, `instancing/`, `modifiers/` or `format/`
  of `voxel-core` changed (`git diff --name-only a020a37f cc6bc5c1 | grep
  -E 'voxel-core/src/(generators|meshers|terrain|storage|streams|tasks|…)/'`
  → nothing).
- No manifest changed (`Cargo.toml`, `Cargo.lock`); the dependencies the
  new code uses were already there (`lz4_flex`, `serde`, `serde_json`,
  `bytemuck`, `rust/voxel-core/Cargo.toml:17-57`). No `AGENTS.md`,
  `scripts/verify.sh`, `.github/workflows/rust.yml` or `project.godot`
  changed. The two new Python tests join the gate by discovery
  (`.github/workflows/rust.yml:77`).
- Two files were changed on both sides of the merge, `research/PLAN.md`
  and `research/README.md`, text only. The merged files hold master's four
  new rows (`research/PLAN.md:33-36`) beside the branch's R&D 5 row
  (`:37`).
- The merge touches none of the six files under `rust/` that R&D 5's own
  commits change (`rust/demo/tools/stream_probe.gd`,
  `rust/voxel-core/benches/block_task_bench.rs`,
  `rust/voxel-core/src/meshers/mesh_block_task.rs`,
  `rust/voxel-core/src/terrain/voxel_terrain_core.rs`,
  `rust/voxel-core/src/terrain/voxel_terrain_core/tests/timings.rs`,
  `rust/voxel-gdext/src/terrain.rs`; `git diff --numstat c1ab835b
  cc6bc5c1 -- rust/`), and those six are not in master's 65. So the
  pipeline the R&D 5 metric times is, by code, what it was before the
  merge. That the tree builds and its tests pass on this machine was not
  checked here.

### 1. Partial face publication (`17f70e45`)

The renderer side of the 4.7 grid replay. The question of the round was
where the publication of face instances spends its time; the commit
answers it with a face cache and two opt-in publication arms.

- `World` gains `faces: Option<publication::FaceCache>`
  (`rust/voxel-core/src/edition/grouping.rs:39`). It is created only by
  `face_update` and dropped by `step` in three cases: a publication was
  skipped while work was pending (`grouping.rs:306-312`), the arm has no
  face reader or the step changed more than `cells / 8` cells, which
  takes the whole-volume mask pass (`grouping.rs:406-409`), and a reload
  (`grouping.rs:290-299` rebuilds the world).
- `step` now marks dirty slots for the cache: a finish-only change pushes
  its cell (`grouping.rs:315-320`), and the incremental mask pass pushes
  every cell whose mask changed (`grouping.rs:418-423`).
- `World::face_update(expected, capacity, adaptive)`
  (`rust/voxel-core/src/edition/grouping/publication.rs:112-176`). With
  no cache it rebuilds: a scan of all masks, refused above 524,288 faces
  (`publication.rs:35-65`, `LIMIT` at `:8`). With a cache it reconciles
  (`:76-106`): the dirty slots are sorted and deduplicated, and for each
  of the six faces of a dirty cell a record is removed or generated. A
  removal swaps the last live record into the freed slot
  (`:67-74`), so a removal is also a write.
- Writes are the changed slots, sorted, and joined into ranges when at
  most 16 clean records separate them (`GAP`, `publication.rs:9`,
  `:141-150`). The adaptive arm sends one range over the whole live
  prefix when there are more than 12 ranges or the ranges cover at least
  60 % of it (`:155-163`); every arm sends the whole prefix after a
  rebuild or when the buffer must grow (`force`, `:155`).
- The record is unchanged, 16 floats: three transform rows, then the
  cell, the face, the material and the side
  (`rust/voxel-core/src/destruction/surface.rs:78-95`). `emit_instances`
  now builds its records by the same function (`surface.rs:68-72`); by
  reading, the full path emits what it did, with the cell's centre
  computed per face where it was per cell (`surface.rs:79-83`). The same
  function serves `edition::selection`
  (`rust/voxel-core/src/edition/selection.rs:250`) and `RivenVolume`
  (`rust/voxel-gdext/src/destruction.rs:591`).
- The binding, `RivenEditJournal.coupled_face_update`, copies each range
  into a new `PackedFloat32Array` and returns counts, `cache_bytes` and
  `build_ns` (`rust/voxel-gdext/src/edit_journal.rs:48-86`);
  `coupled_faces_match` checks a GPU prefix against the world in any slot
  order (`:88-93`, `publication.rs:180-198`).
- Reachable from `rust/demo/tools/face_lab.gd:60`, `:107`, the smoke
  assertion (`rust/voxel-gdext/smoke_test/api_test.gd:84-86`) and
  `rust/voxel-core/tests/face_publication.rs`. No playable scene and no
  terrain calls it; "The default renderer is unchanged"
  (`research/rd04-7b-faces/README.md:3-6`).

With it came the lab (`face_lab.tscn`: one retained `MultiMesh` per arm,
growth by 25 % with a full resend, `face_lab.gd:66-79`; each range packed
to bytes and written by one `RenderingDevice.buffer_update` on the render
thread, `face_lab.gd:13-28`, `:82-90`), a validator that rejects wrong
threshold decisions and missing writes
(`rust/scripts/physics/face_lab.py`), the report
(`face_report.py`), four Rust tests and one Python test file. The owner packs
and writes through a render-thread callback and reads the buffer back
after every step on three devices.

**The verdict the commit records.** Partial publication cut the submitted
bytes by 78.9 % in the castle and 70.0 % in the mine; no arm reached the
gate. H came nearest on the A16 castle with 4.11 % elapsed against the
5 % required. "Keep F as the reference"
(`research/rd04-7b-faces/README.md:31-35`); "Keep the renderer opt-in"
(`research/README.md:95`).

### 2. The close of R&D 4 (`311793b5`)

No code. `research/rd04-results/` adds a review, `comparisons.csv` (24
paired contrasts of 4.7, 4.7a and 4.7b, 12 groups each; every
`timing_pass` is `False`) and `check.py`, which rebuilds the table from
the committed CSVs. It records four changes that reached engine defaults
earlier in the series (greedy cube builds, dry grains, mass queries,
bounded palette edits; `research/rd04-results/README.md:16-24`) and the
gate: at least 5 % median savings, ten wins and no more than 5 % median
regression on frame p95 or opening latency (`:70-73`). For this study it
writes: "Reserve R&D 5 for a measured limit in that workload"
(`research/PLAN.md:48-50`) and "Record which stage consumes the response
budget. Open a fifth research series if that workload exposes a specific
unresolved limit. The current data do not establish which of GPU
bandwidth, submission overhead, streaming or continuous physics would
justify it" (`research/rd04-results/README.md:94-99`).

### 3–5. Deep Shift: the streamed mine, its prefetch, its activation

A second, small pipeline beside the terrain, with its own paging, worker,
colliders, water, checkpoints and lab. It shares with the terrain the
`CubesMesher`, the `VoxelBuffer` and the binding's mesh builder, and
nothing of its paging.

- **The world**, `voxel_core::destruction::mine::Mine`
  (`rust/voxel-core/src/destruction/mine.rs:71-82`): 32 × 16 × 128 cells
  at 0.4 m, in sixteen 16 × 16 × 16 pages (`:16-22`). What is authoritative
  is small: a sparse set of cut indices per page
  (`Cuts = [BTreeSet<u16>; PAGES]`, `:447`), two release ticks, and a
  32 × 128 water grid with a four-float field per column (`:92-94`). Every
  cell is the pure function `original` (`:31-59`) minus the cuts
  (`cell`, `:451-460`); a page is refilled from that on demand into an
  18³ padded buffer (`fill_page`, `:462-475`; `page`, `:207-216`).
- **Paging.** `focus` keeps three bands, six pages, resident and returns
  drop, load and resident masks (`:185-201`). `dig` refuses a brush that
  reaches an unloaded page before changing any cell (`:220-230`), then
  marks the touched pages and their one-cell neighbours dirty and clears
  their tickets (`:240-246`).
- **The worker.** `prefetch` clones the cut sets and a mesher for the job
  (`:146-147`) and sends it to a private `std::thread` with a channel of
  one (`:499-504`); one job is in flight per mine (`:137-139`, `:153`).
  The thread fills the padded buffer and meshes it (`:512-516`) and hands
  back a `PreparedPage` of cells and `MesherOutput` (`:484-489`). `poll`
  takes it without waiting (`:158-171`); `claim` checks the ticket and
  the dirty bit again when the node enters the tree (`:173-181`). `Drop`
  joins the thread (`:540-547`). It is not the terrain's
  `ThreadedTaskRunner`, and `Mine` calls no generator and no
  `VoxelTerrainCore` (`grep`, below).
- **The binding**, `RivenMineStream`, a `RefCounted` with eleven
  functions (`rust/voxel-gdext/src/mine_stream.rs:5-127`). `poll_page`
  makes the Godot resources on the main thread: an `ArrayMesh` and a
  concave shape from the same triangles (`:39-66`).
- **The host**, `rust/demo/mine/shift.gd`. Per update it installs at most
  one prepared page and warms at most one shape (`:265-301`). A shape is
  warmed by putting its body into a detached `World3D` for a moment, so
  Jolt builds it outside the playable space (`:253-262`). Up to four
  scenery groups are kept for return visits (`:28`, `:229-241`), and the
  last two outgoing shapes with their padded bytes, reused only on an
  exact byte match (`:320-323`, `:197-199`). Both policies are on by
  default in the scene (`:26-27`). `shift_store.gd` writes a two-slot
  checkpoint through a temporary file and a rename (`:8-27`) and validates
  both slots on recovery (`:50-64`).
- Reachable from `shift.gd`, `shift_store.gd`,
  `rust/scripts/physics/shift_walk.gd:125`, the smoke assertion
  (`rust/voxel-gdext/smoke_test/api_test.gd:162-164`) and
  `rust/voxel-core/tests/streamed_mine.rs`. `shift.tscn` holds no
  terrain.

**The verdicts the commits record.**

- Streamed (`research/streamed-mine/README.md`): the streamed route kept
  six of sixteen pages live, loaded 44, evicted 38 and rebuilt 68; all
  1,800 ticks and the digests at ticks 369, 378 and 1,800 agreed with the
  resident run on all three devices; a kill before and after a published
  save resumed the same final state (`:3-8`, `:22-27`, `:64-90`).
- Prefetch (`research/mine-prefetch/README.md:12-25`): on the A16 the
  main-thread work at a crossing fell from 18.83 to 14.54 ms and the
  route still had 42 intervals over 33.333 ms against 38. "A16 needs more
  work."
- Activation (`research/mine-activation/README.md:15-28`): on the A16
  crossing work fell by 41 %, "while the interval p95 stayed near 33.5
  ms" (`ROADMAP.md:350-352`).

## What it costs

### By pipeline stage

| Stage | Code touched | Effect on the frame |
| --- | --- | --- |
| Generation | none in the engine | In the mine only: a pure function plus a set lookup per solid cell (`mine.rs:31-59`, `:451-475`). On the main thread in `page` (`:207-216`), on the worker for a prefetched page (`:512-514`). |
| Meshing | none in the engine (`meshers/` untouched; `CubesMesher` as it is) | Mine: an 18³ buffer per page, meshed on the worker (`mine.rs:515-516`) or on the main thread with its collision shape after an edit (`shift.gd:180-203`). Face stream: build and bridge −53 % (castle) and −83 % (mine) against full emission on the A16; elapsed time −4 % and 0 % (below). |
| Memory | `FaceCache`, counted at 3.21 MB (castle) and 0.30 MB (mine); `World` one `Option` more | Mine: about 160 KB of fixed state, four fresh vectors of 288 KiB per tick, up to two detached pages, four scenery groups, two shapes with 11,664 B (below). |
| Paging | none in the engine | The mine pages by itself: six of sixteen pages live, one private thread with one job in flight, its own checkpoint format. |
| Destruction / edit replay | `grouping.rs`, `publication.rs`, `surface.rs` | Opt-in partial publication: −79 % / −70 % bytes, 22× / 2.6× the writes, and a slower `step` (+4…+28 % on the phones). No arm passed the gate. |

### The face stream, as the tables give it

Medians of 12 groups per device, scene and arm from
`research/rd04-7b-faces/runs.csv`; the timers are over the whole
24-step replay, in ms. `p50` is the median step.

| Device | Scene | Arm | Build and bridge | Pack and allocate | Step (`core_ns`) | Enqueue | Buffer updates | Elapsed | p50 step |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Mac | castle | F | 11.00 | 8.05 | 2.07 | 0.59 | 0.47 | 196.76 | 8.32 |
| Mac | castle | P | 4.69 | 8.29 | 2.10 | 0.34 | 0.24 | 196.77 | 8.33 |
| Mac | castle | H | 5.03 | 8.52 | 2.14 | 0.56 | 0.44 | 196.76 | 8.32 |
| Mac | mine | F | 7.49 | 7.81 | 0.67 | 0.13 | 0.07 | 197.58 | 8.33 |
| Mac | mine | P | 0.99 | 8.22 | 0.68 | 0.12 | 0.06 | 197.63 | 8.32 |
| Mac | mine | H | 1.00 | 8.19 | 0.69 | 0.12 | 0.06 | 197.57 | 8.33 |
| A16 | castle | F | 86.48 | 35.37 | 20.61 | 10.69 | 8.93 | 649.53 | 22.59 |
| A16 | castle | P | 40.95 | 32.04 | 22.16 | 4.59 | 3.20 | 609.82 | 22.41 |
| A16 | castle | H | 45.92 | 37.48 | 21.38 | 10.18 | 8.50 | 588.08 | 22.47 |
| A16 | mine | F | 49.23 | 10.67 | 8.39 | 2.09 | 1.06 | 452.16 | 22.12 |
| A16 | mine | P | 8.54 | 14.12 | 8.98 | 1.66 | 0.80 | 452.65 | 22.16 |
| A16 | mine | H | 8.45 | 12.97 | 9.02 | 1.67 | 0.78 | 452.11 | 22.17 |
| S26 | castle | F | 40.78 | 3.46 | 9.04 | 2.56 | 2.29 | 195.29 | 8.31 |
| S26 | castle | P | 20.80 | 2.82 | 11.57 | 1.30 | 1.02 | 197.77 | 8.35 |
| S26 | castle | H | 22.28 | 3.93 | 11.40 | 2.71 | 2.40 | 197.81 | 8.34 |
| S26 | mine | F | 29.52 | 1.47 | 3.66 | 0.51 | 0.29 | 193.62 | 8.32 |
| S26 | mine | P | 4.85 | 4.39 | 4.64 | 0.50 | 0.25 | 193.63 | 8.33 |
| S26 | mine | H | 4.66 | 3.81 | 4.39 | 0.50 | 0.24 | 193.34 | 8.33 |

The README's two tables reproduce from these medians
(`research/rd04-7b-faces/README.md:45-72`). The README warns that the
timers overlap and are not to be added to the elapsed time (`:60-63`).
Summed only to see their size, build and bridge, packing, the step and
enqueue come to 153, 100 and 115 ms per replay on the A16 castle (F, P,
H), that is 6.4, 4.2 and 4.8 ms a step, while a step takes 27.1, 25.4 and
24.5 ms on average. About 20 ms of an A16 step is outside every timer
the lab keeps.

What each arm sent, one schedule per scene and arm (`steps.csv`, 105 rows;
totals agree with `runs.csv` and `README.md:15-22`):

| Scene | Arm | Records generated | Tail moves | Writes | Bytes | Bytes per publishing step | Full writes inside it |
| --- | --- | ---: | ---: | ---: | ---: | ---: | --- |
| castle | F | 420,802 | 0 | 19 | 26,931,328 | 1,417,438 | 19 |
| castle | P | 41,786 | 19,071 | 413 | 5,683,200 | 299,116 | 2 (2,908,160 B, 51.2 %) |
| castle | H | 41,786 | 19,071 | 19 | 25,458,752 | 1,339,934 | 19 |
| mine | F | 31,492 | 0 | 16 | 2,015,488 | 125,968 | 16 |
| mine | P | 5,349 | 3,396 | 42 | 604,032 | 37,752 | 2 (262,400 B, 43.4 %) |
| mine | H | 5,349 | 3,396 | 42 | 604,032 | 37,752 | 2 |

- **The cache works.** Ten times fewer records are generated in the
  castle (41,786 against 420,802) and six times fewer in the mine. Build
  and bridge falls accordingly: 86.48 → 40.95 ms and 49.23 → 8.54 ms on
  the A16.
- **A removal is a write.** The tail moves are 46 % of the generated
  records in the castle and 63 % in the mine. In a mid-fall castle step P
  generates about 1,430 records, moves about 1,270 and writes about
  190 KB in 18–21 ranges (`steps.csv`, steps 8–15 and 20–23): the
  swap-remove scatters the moves over the whole prefix.
- **The two full writes are half the payload.** Growth and the mid-fall
  reload resend everything; they are 51 % of P's castle bytes and 43 % of
  its mine bytes.
- **Packing did not follow.** Pack and allocate barely moved while the
  payload fell by 70–79 %: A16 castle 35.37 → 32.04 / 37.48 ms (P / H),
  A16 mine 10.67 → 14.12 / 12.97 ms, more for 30 % of the bytes, S26
  mine 1.47 → 4.39 / 3.81 ms (2.99× / 2.60×). Each range becomes a new
  `PackedFloat32Array` (`edit_journal.rs:68-73`) and then a new
  `PackedByteArray` (`face_lab.gd:82-84`); the mine's 42 small ranges
  cost more to pack than 16 whole ones.
- **The step got slower.** `core_ns` rises under P and H on every phone
  pair: A16 castle 20.61 → 22.16 / 21.38 ms, S26 castle 9.04 → 11.57 /
  11.40 ms, S26 mine 3.66 → 4.64 / 4.39 ms. By reading, the only work
  `step` gains is the cache's dirty bookkeeping
  (`grouping.rs:306-320`, `:419-421`); the tables hold no phase split for
  it, so the attribution is mine, not a measurement.
- **The frame did not follow.** Against F, the paired medians of elapsed
  time are P +0.06 % / H −0.01 % (Mac castle), P −0.02 % / H −0.03 % (Mac
  mine), P +4.08 % / H +4.11 % (A16 castle, 9 and 11 wins of 12), P −0.50
  / H +0.01 % (A16 mine), P −1.97 % / H −3.16 % (S26 castle), P +0.04 % /
  H −0.04 % (S26 mine); positive favours the candidate
  (`summary.csv`, recomputed from `paired.csv`). On the S26 both
  alternatives raised the castle's p95 by 7.8–10.6 %. A single A16 group
  ranges from −21.7 % to +13.4 % (castle, P) and from −1.4 % to +21.4 %
  (mine, P) — several times the 4 % claimed.
- **The images.** 854 of 864 JPEG pairs are byte-identical; in the mine
  each of P and H differs from F in three A16 frames (400 decoded pixels,
  maximum channel difference 13/255) and two S26 frames (67 pixels, 4/255),
  cause not identified (`README.md:85-91`, `images.csv`). The four mine
  rows of the two phones have `image_pass = False` in `summary.csv`.

### The mine, as the tables give it

The lab replays one route of 1,800 ticks in 600 batches (three ticks each
for 150, then nine for 150; `rust/demo/tools/shift_lab.gd:150-186`) with
38 crossings, two runs per policy and device, pooled. Means per crossing
from `crossings.csv`; the window timer contains staging, scenery and
terrain. `ms`.

| Device | Policy | Work at a crossing | Window update | Staging | Scenery | Terrain | Work outside the window | Route p95 interval | Longest interval | Batches over 33.3 ms | Stage max |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Mac | on demand | 5.80 | 4.61 | 0 | 1.75 | 2.43 | 1.19 | 9.32 | 11.87 | 0 | 0 |
| Mac | prefetch | 3.94 | 2.64 | 0.05 | 0.08 | 0.35 | 1.30 | 9.30 | 10.25 | 0 | 3.42 |
| Mac | control | 3.73 | 2.46 | 0.04 | 0.08 | 0.35 | 1.27 | 9.26 | 9.88 | 0 | 3.42 |
| Mac | warm + reuse | 1.75 | 0.40 | 0.03 | 0.001 | 0.07 | 1.35 | 9.29 | 9.90 | 0 | 3.49 |
| A16 | on demand | 18.83 | 16.17 | 0 | 8.33 | 5.56 | 2.66 | 33.40 | 41.25 | 38 | 0 |
| A16 | prefetch | 14.54 | 11.02 | 0.23 | 0.40 | 0.93 | 3.52 | 33.52 | 37.58 | 42 | 15.11 |
| A16 | control | 13.64 | 10.01 | 0.18 | 0.46 | 0.72 | 3.63 | 33.55 | 56.21 | 40 | 15.47 |
| A16 | warm + reuse | 8.05 | 2.07 | 0.20 | 0.002 | 0.27 | 5.98 | 33.43 | 36.68 | 38 | 17.09 |
| S26 | on demand | 11.47 | 9.34 | 0 | 3.84 | 4.47 | 2.13 | 13.29 | 17.32 | 0 | 0 |
| S26 | prefetch | 7.91 | 5.20 | 0.08 | 0.17 | 0.63 | 2.71 | 9.16 | 16.58 | 0 | 6.89 |
| S26 | control | 8.14 | 5.45 | 0.10 | 0.18 | 0.70 | 2.69 | 9.56 | 16.76 | 0 | 6.57 |
| S26 | warm + reuse | 3.79 | 0.94 | 0.07 | 0.001 | 0.17 | 2.85 | 8.69 | 10.94 | 0 | 8.04 |

Rows "on demand" and "prefetch" are `mine-prefetch/summary.csv`
(policies `sync`, `ahead`); "control" and "warm + reuse" are
`mine-activation/summary.csv` (`before`, `after`). "Control" is the
prefetch policy in a later session: 13.64 against 14.54 ms is the spread
of one policy between sessions on the A16.

- **Voxel work was not the crossing.** On demand, an A16 crossing spent
  16.17 ms in the window update, of which 8.33 scenery and 5.56 terrain;
  the rest of the 18.83 is outside the window timer. The worker took the
  terrain part down to 0.93 and the scenery cache to 0.40.
- **The shape was.** The diagnostic pass that attaches in sequence
  (`mine-activation/activation.csv`, A16, split pass): attaching the
  terrain shapes cost 128.11 ms over the route, fixtures 1.83, lights
  1.42, the terrain nodes 2.04. With warming the same probe spends
  0.89 ms on attaching and 165.74 ms on warming 40 shapes, the dearest
  single warm step 9.8–10.9 ms in its three A16 passes. Per shape that
  is 3.20 ms cold against 4.14 ms warmed: the cost moved off the
  crossings and grew by 30 %; it did not shrink. The README says so:
  "Speculation has a cost" (`research/mine-activation/README.md:48-52`).
- **The work moved, the tail barely did.** On the A16 the crossing work
  fell from 18.83 to 8.05 ms (−57 %); the route's p95 interval went
  33.40 → 33.43 ms, the batches over 33.3 ms 38 → 38, and the longest
  interval 41.25 → 36.68 ms, while the longest staging step rose from
  15.11 to 17.09 ms and the main-thread p95 over the route is 12.8–15.5
  ms in every policy (`work_p95_us`). The largest complete batch fell
  from 20.88 to 18.73 ms (`README.md:54-56`).
- **Streamed against resident**, one uncaptured pass each
  (`streamed-mine/summary.csv`): setup Mac 27.95 → 14.72 ms, A16
  112.67 → 187.28 ms, S26 26.86 → 77.02 ms; interval p95 Mac
  8.835 → 8.747 ms, A16 33.485 → 33.548 ms, S26 8.821 → 12.260 ms. The
  phone setups rose with streaming, which the table cannot explain: the
  prefetch runs show the setup following the run's order rather than its
  policy (S26 on demand 12.1 ms in the first order against 74.8 ms in the
  fourth; `mine-prefetch/runs.csv`). "These timings cannot establish
  gameplay FPS or a repeatable speedup" (`research/streamed-mine/README.md:100-105`).
- **An edit.** The lab's cuts are published synchronously on the main
  thread (`shift.gd:489-504` → `_publish` → `_rebuild`, `:180-203`): each
  dirty page gets its bytes, a buffer, a mesh and a shape in the same
  batch. On the A16 the streamed widening took 14.84 ms inside a page and
  21.18 ms at a seam, batch to probe (`routes.csv`, ticks 21 and 42;
  `README.md:36-37`).
- **A checkpoint.** Save 0.61–1.49 ms and restore 0.71–2.71 ms on the
  three devices, for a committed file of 18,859 bytes
  (`streamed-mine/recovery.csv`); the playable scene saves every 150
  ticks (`shift.gd:535-536`).

### What the two labs say together about the A16

- Cutting main-thread work by half to two thirds is worth 0–4 % of the
  A16's elapsed time: bytes −79 %, build and bridge −53 %, the timers
  −35 % (P; face lab, castle); crossing work −57 % (mine lab).
- In both labs the A16 step settles at 22.1–22.6 ms whatever the arm or
  policy, and the mine lab's p95 at 33.4–33.5 ms; the S26 is at about
  8.3 ms in both. 22.2 and 33.3 ms are two and three presents of an
  11.1 ms interval. That reads as a present interval, not as CPU. It is
  my inference from two tables: neither lab kept a GPU timestamp ("No
  GPU timestamps or physical bus counters were collected",
  `research/rd04-7b-faces/README.md:151-153`), and whether the A16
  presents at 90 Hz is not in the repository.
- It agrees with the measures survey, which found the A16 frame bound by
  the GPU, 32–48 ms against a 16.7 ms budget, with a node and a mesh a
  block and 660–1,040 draw calls a frame ([measures](measures.md),
  Summary and row 8). The master plan asks the same next step: "Measure
  actual presentation times and physics callbacks during a sustained
  first-person walk on A16" (`research/PLAN.md:76-79`).

### Memory accounting

- **Face cache**, by the counter of `publication.rs:152-154` (record
  capacity × 64 B, map capacity × 8 B, dirty capacity × 8 B): 3.21 MB in
  the castle and 0.30 MB in the mine, peak (`peak_cache_bytes`). The
  castle world's own arrays are 2,162,688 B for 64³
  ([master-changes](master-changes.md), *Memory accounting*), so the
  cache is about 1.5× its world. The buffer grew once to 28,860 slots
  with 7,212 spare (25 %; `face_lab.gd:76`). The counter leaves out
  control bytes, temporaries, bindings and the driver
  (`README.md:145-150`).
- **The mine**, by reading `Mine::default` (`mine.rs:84-106`): water
  4,096 × 8 B, field and surface 16,384 × 4 B each, about 160 KB, plus
  sixteen sets and the water `Header` clone a snapshot takes. Each
  `advance` replaces four vectors that `flood::solve` allocates fresh:
  surface 64 KiB, water 32 KiB, field 64 KiB, flux 128 KiB — 288 KiB a
  tick, 8.4 MiB/s at 30 Hz (`mine.rs:320-323`;
  `rust/voxel-core/src/destruction/flood.rs:221`, `:294-297`). Not timed.
- **What the scene holds.** Four to six active pages, up to two detached
  ones (`peak_staged = 2`), each an 18³ buffer of 5,832 B with its mesh
  and shape; up to four scenery groups (17 reused per run); two outgoing
  shapes with 11,664 B of padded bytes
  (`research/mine-prefetch/README.md:65-68`,
  `research/mine-activation/README.md:66-72`). No total memory was
  measured ("No claim about lower total memory or energy follows from the
  main-thread timings", `research/mine-prefetch/README.md:68`).
- **Streaming against resident** is a count of live pages, 16 → 6, not
  of bytes (`research/streamed-mine/README.md:25-27`).

### Costs by reading that no table times

- **A private thread per mine.** `Worker::start` spawns a `std::thread`
  (`mine.rs:502-504`) beside the terrain's pools. A page's generation and
  meshing on it are excluded from every timer
  (`research/mine-prefetch/README.md:41-48`). On K, one CPU for the
  process, such a thread competes with the pool; the mine scene holds no
  terrain, so nothing measures the two together.
- **Each job copies.** `prefetch` clones all sixteen cut sets and builds
  a mesher from the binding's configuration per request (`mine.rs:146-147`;
  `rust/voxel-gdext/src/meshers.rs:1543`). The route prepared 42 pages
  per run and discarded 8 predictions.
- **The tick's fixed tax.** `advance` runs the water solver over all
  4,096 columns whatever the working set, then hashes 96 KB byte by byte
  (water 32 KB, field 64 KB; `mine.rs:108-112`, `:344-356`) and sums the
  volumes, on the main thread, at 30 Hz. The hashes are diagnostics that
  the playable scene never reads (it reads `last[0]` at
  `shift.gd:379-382`, `last[1]` at `:538` and two heights at `:370-371`).
  The scene also rebuilds a 32 × 128
  texture each tick (`shift.gd:369-376`). None of it is a column of a
  table; it sits in the "work outside the window" above.
- **The record's limits.** The cell index travels as `f32`
  (`surface.rs:93`) and the key is `cell × 6 + face` in a `u32`
  (`publication.rs:30-32`): exact while cells number fewer than 2^24,
  that is a cube of side 256; `MAX_SIDE` is 128 (`surface.rs:2`) and the
  cap 524,288 faces (`publication.rs:8`).

### Checks

Run in this session, all read-only:

- `git status --short` → empty before this note was written, and only
  this untracked file after it; `git rev-parse --abbrev-ref HEAD`,
  `git rev-parse HEAD` → `poc_new_math_formula`,
  `cc6bc5c15b3d6f5589b9143cb73f47a6719f4e13`.
- `git log --oneline --first-parent a020a37f..cc6bc5c1` → one line, the
  merge; `git log --graph --oneline a020a37f..cc6bc5c1` → the five under
  it; `git log --no-merges --format=…` → subjects, authors, dates.
- `git merge-base a020a37f cc6bc5c1` → `a020a37f…`;
  `git rev-parse cc6bc5c1^1 cc6bc5c1^2` → `a020a37f…`, `c1ab835b…`;
  `git rev-list --count a020a37f..cc6bc5c1` → `6`, `--no-merges` → `5`;
  `git merge-base --is-ancestor c1ab835b HEAD` → exit 0.
- `git diff --shortstat`, `--stat`, `--numstat a020a37f cc6bc5c1`;
  `git show --stat` of the five commits; `git diff a020a37f cc6bc5c1`
  of every production file, of the plans, and of `research/PLAN.md` and
  `research/README.md`; the files added by the range read at HEAD.
- `comm -12 <(git diff --name-only a020a37f cc6bc5c1 | sort) <(git diff
  --name-only c1ab835b cc6bc5c1 | sort)` → `research/PLAN.md`,
  `research/README.md`.
- `git diff --name-only a020a37f cc6bc5c1 | grep -E
  'voxel-core/src/(generators|meshers|terrain|storage|streams|tasks|…)/'`
  → nothing; `git diff --stat … -- rust/Cargo.toml rust/*/Cargo.toml
  rust/Cargo.lock` → nothing.
- `grep -rn` over `rust/` for `RivenMineStream`, `destruction::mine`,
  `coupled_face_update`, `face_record`, `grid_step`,
  `edition::grouping`, `destruction::surface` → the callers listed above.
- `python3 -I` over `research/rd04-7b-faces/{runs,steps,paired,summary}.csv`:
  medians of 18 groups, the step schedule, the paired medians. The twelve
  `summary.csv` rows match my medians of `paired.csv` in `full_us`,
  `candidate_us`, `gain_pct` and wins; the README's tables reproduce.
- `python3 -I` over `research/{mine-prefetch,mine-activation}/{crossings,runs,summary,activation}.csv`
  and `research/{streamed-mine}/{summary,routes,flow,recovery}.csv`: the
  crossing means above, which equal the two `summary.csv` tables; the
  ledger of `flow.csv` sums to 53,760,000 ml in all 69 rows.
- `git for-each-ref` on the four branches → the pointers above.

Not run, by the rules of this survey: `cargo test --locked -p voxel-core
--test grouping --test face_publication --test streamed_mine`,
`python3 -m unittest discover -s scripts/tests -p 'test_*_lab.py'`,
`python3 research/rd04-results/check.py`, `scripts/verify.sh`, the smoke
driver, and every device run. The raw `trace.json` of the runs is not in
the repository, so per-batch work of the mine lab and per-phase `core_ns`
of the face lab could not be read. That `emit_instances` emits the same
bytes as before the refactor is a reading, not a test result.

## Ideas

For "more voxels per frame on a weak machine", in the order of the
evidence.

1. **Judge voxel work on K, and give the A16 a budget of its own.** Two
   A16 experiments in this range cut main-thread work by 2.1–2.3× and
   bought 0–4 % of elapsed time, with a step pinned at 22.1–22.6 ms in
   both. On that device the voxel pipeline is not what limits a frame;
   its GPU is ([measures](measures.md), row 8). So R&D 5's CPU
   hypotheses stay to be read on K's time to calm and worst update, where
   they were screened, and the A16 needs presented-frame times and draw
   calls in a sustained walk — the step master's plan already asks for
   (`research/PLAN.md:76-79`) — before any CPU win is promised there.
   The mine lab's replay interval, which waits for a physics callback,
   is not that measure (`research/streamed-mine/README.md:100-105`).
2. **Put the Godot boundary on the cost list; it is the one stage that
   did not follow the payload down, and no hypothesis stands there.**
   Pack and allocate stayed where it was or rose while bytes fell by
   70–79 % (A16 mine 10.67 → 14.12 ms for 30 % of the bytes; S26 mine
   2.99×), because each range becomes two fresh packed arrays
   (`edit_journal.rs:68-73`, `face_lab.gd:82-84`). The terrain's
   publication pays the same chain per surface: up to eight
   `Packed*Array::from(slice)` copies and then
   `add_surface_from_arrays` (`rust/voxel-gdext/src/terrain.rs:5299-5369`),
   which `poll_page` reuses for a mine page
   (`mine_stream.rs:41-63`). On K the main thread is what has a price —
   1.78 ms a frame of publication, 7.9 ms in the worst update
   ([measures](measures.md), Summary) — and the survey's hypotheses are
   all in generation, meshing, paging and destruction
   ([README](../README.md), *Question*). Split the probe's publication
   time into Rust-to-packed, mesh creation, collider creation and node
   attachment before choosing a candidate. The first candidate to test
   is the intermediate copy: the mesher's vectors are copied into packed
   arrays and again inside `add_surface_from_arrays`. Building the packed
   arrays on the worker would take that copy off the main thread; whether
   gdext allows it without the `experimental-threads` feature, whose
   guard `AGENTS.md` measures at 0.04 → 0.15 µs a call, I have not
   checked.
3. **Treat the collider as a stage of the block.** Cooking one concave
   shape for a mine page cost 3.20 ms on the A16, a fifth of a 16.7 ms
   frame each, and was the largest part of a crossing (128 of about
   518 ms). Warming it in a detached space moved the cost and added 30 %
   to it. The terrain's probe already names the collider — "up to 1.86 ms
   for one block with its collider" on K — without a timer of its own.
   Time it apart from the mesh upload in the publication fields, and
   carry the A16 number into
   [destruction-cubic-box-collider](../hypotheses/destruction-cubic-box-collider.md),
   whose premise it supports from a second scene: the box compound has to
   beat the warmed concave shape (`shift.gd:253-262`, cheap to try), not
   only the cold one.
4. **Do not compact on a delete, and do not resend on growth.** A removal
   is a write (46–63 % as many tail moves as generated records), and the
   moves scatter: 18–21 ranges of about 190 KB for a castle step that
   changed 1,430 records. The two mandatory full writes are 43–51 % of
   the partial arm's bytes. A free list of dead slots, hidden through the
   instance data and compacted only when holes pass a share of the
   prefix, would remove the tail moves and give the adaptive threshold a
   far less fragmented prefix to judge; a larger preallocation would
   remove the growth write. This is for the destruction area: the terrain
   publishes whole blocks and keeps no shared instance buffer.
5. **Keep the authority sparse and regenerate the rest — and count what
   runs outside the working set.** The mine holds sixteen pages as cut
   indices of two bytes and rebuilds any page from them: 62.5 % fewer
   live pages with the same state through 1,800 ticks on three devices.
   On K an edited terrain block costs seven copies of a 16³ buffer and
   three downscales, and an edit two frames
   ([measures](measures.md), row 6); an overlay of sparse edits on the
   generator's output is the same trade there. That is an analogy, not a
   measurement. The same file shows the other side: the water step, two
   diagnostic hashes over 96 KB and a texture rebuild run every tick
   whatever is in view, in no timer. A sparse authority pays only if what
   runs outside the working set is counted with it.
