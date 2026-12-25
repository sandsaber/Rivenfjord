# What master brought into `poc_new_math_formula`: fb47de3d..dd516cb2

Read-only survey, third round, of the range the branch was just merged
with: the mine experiments of 2026-12-25 — a frame-presentation study on
a live walk, Stage A (a tile collider built without a read-back and
cheaper water steps), Underflow, the Rift cave, the Jolt contact replay
and region eviction, the Haul Road, and the four C trials. Method:
`git log` / `git diff` over the range, reading the touched files at HEAD
(`dd516cb2`), and recomputing sums and medians from the CSV tables the
commits add. Nothing was built, run or measured in this session: by the
rules of this survey no cargo, Godot or repository script was started.
Every number below is either quoted from a committed table or recomputed
from one by a command listed under *What it costs → Checks*. What is
only read from code is marked *by reading*. The earlier rounds are
[master-changes.md](master-changes.md) and
[master-changes-round-2.md](master-changes-round-2.md).

## What came

### The range

A true merge. `git log -1 --format='%H %P' dd516cb2` gives the parents
`fb47de3d…` (the branch) and `cd4acb1…` (the tip that was merged);
`git merge-base fb47de3d cd4acb1` → `f0c768ef…`, which is also the
second parent of the branch's previous merge (`b2aa307^2`).
`git rev-list --count fb47de3d..dd516cb2` → `13`, `--no-merges` → `12`.
`git merge-base --is-ancestor cd4acb1 HEAD` → exit 0.

**Which "master".** The tip that was merged is `cd4acb1`, and that is
where `refs/remotes/origin/master` and `refs/remotes/origin/HEAD` stand.
The local `refs/heads/master` is at `371572e`, the eighth of the twelve:
`git rev-list --count 371572e..cd4acb1` → `4`. The branch was merged with
the remote tip, not with the local ref; the local ref was not moved.
`refs/heads/poc_new_math_formula` and `refs/remotes/origin/poc_new_math_formula`
are both at `dd516cb`.

| Commit | 2026-12-25, +0200 | Subject | Files, + / − | Engine code |
| --- | --- | --- | --- | --- |
| `b34c1a7` | 11:24:34 | Measure displayed mine frames, VSync and Android GPU waits during a real-time walk | 18, +940 / −13 | none |
| `39a2742` | 12:18:07 | Simulate three flooded mine levels and recover water falling through cut rock | 29, +1757 / −22 | `destruction/mine_levels.rs` (new), `mod.rs`; binding `mine_levels.rs` (new), `lib.rs` |
| `4bc93aa` | 12:48:45 | Replay Jolt through a committed mine impact and rejoin live clients | 18, +1739 / −7 | `voxel-jolt`: `bin/mine_server.rs`, `session.rs` (new), `checkpoint.rs`, `impacts.rs` |
| `1288eeb` | 13:15:31 | Consolidate tile collision and mine water updates and track research adoption | 43, +1300 / −82 | `flood.rs`, `mine.rs`, `mine_levels.rs`; binding `meshers.rs`, `mine_levels.rs`, `mine_stream.rs`, `terrain.rs`; demo `destructible.gd`, `shift.gd` |
| `7931cf1` | 13:40:06 | Simulate connected cave water through cuts, terrain eviction and restart | 31, +2557 / −35 | `destruction/cave.rs` (new), `mod.rs`; binding `cave.rs` (new), `lib.rs` |
| `e12de43` | 15:19:00 | Recover an evicted Rift region across two Jolt server restarts | 19, +1992 / −24 | `voxel-jolt`: `bin/rift_server/main.rs`, `region.rs` (new) |
| `9568170` | 15:55:35 | Check miner footing and cart clearance through streamed mine collapses | 19, +1051 / −39 | none (demo: `haul.gd`, `haul_lab.gd`, `harbour_walk.gd`) |
| `371572e` | 16:03:01 | Document the Godot Voxel import and reconnect historical benchmark references | 54, +230 / −210 | none (documentation) |
| `76a0b7f` | 17:42:53 | Compare independent and shared updates during flooded mine collapses | 25, +1535 / −25 | `mine.rs`; binding `mine_stream.rs` |
| `7686426` | 17:50:00 | Verify stepped arch cuts and moving debris against dense support and inertia | 14, +645 / −8 | none |
| `06d26c3` | 17:56:41 | Measure sediment erosion and gate reopening across wet deck schedules | 15, +898 / −7 | none |
| `cd4acb1` | 18:01:46 | Evaluate an adaptive voxel update policy on held-out workloads | 16, +1475 / −7 | none |

228 files, +15953 / −313 (`git diff --shortstat fb47de3d dd516cb2`).
Engine code is in five of the twelve commits; the rest is scenes, labs,
results and text.

| Kind | Files |
| --- | --- |
| Production code, core (5) | `rust/voxel-core/src/destruction/cave.rs` (+479, new), `mine_levels.rs` (+296, new), `mine.rs` (+115 / −13), `flood.rs` (+38 / −15), `mod.rs` (+2) |
| Production code, binding (6) | `rust/voxel-gdext/src/cave.rs` (+92, new), `mine_levels.rs` (+82, new), `mine_stream.rs` (+17 / −2), `terrain.rs` (+9 / −2), `meshers.rs` (+5 / −2), `lib.rs` (+2) |
| Production code, servers (6) | `rust/voxel-jolt/src/bin/mine_server.rs` (+246, new), `mine_server/session.rs` (+267, new), `rift_server/main.rs` (+367, new), `rift_server/region.rs` (+277, new), `checkpoint.rs` (+12), `impacts.rs` (+5) |
| Registered surface | `rust/voxel-gdext/api/port_status.json` (+10: `RivenCaveWater`, `RivenMineLevels`), `render_class_reference.py` (+4 / −2), `doc/source/api/class_reference.md` (+44 / −5) |
| Tests | `rust/voxel-core/tests/cave_water.rs` (+170), `mine_levels.rs` (+160), `mine_updates.rs` (+107), `streamed_mine.rs` (+23); smoke `api_test.gd` (+18 / −2), `mesher_api.gd` (+8); eleven new files under `rust/scripts/tests/` |
| Playable scenes | `rust/demo/mine/cave.gd` (+280), `levels.gd` (+401), `haul.gd` (+246), `update_policy.gd` (+33), `mine.gd`, `shift.gd`; `rust/demo/addons/rivenfjord/destructible.gd` |
| Labs | eleven new scenes under `rust/demo/tools/` (`present_lab`, `mine_updates`, `policy_lab`, `consolidation_lab`, `haul_lab`, `levels_lab`, `cave_lab`, `sluice_lab`, `member_cut`, `eviction_lab`, `rejoin_lab`), `update_policy_check.gd`, `harbour_walk.gd` changed |
| Drivers and reports | 22 new `.py` under `rust/scripts/physics/`, `present.pbtxt`, `present_metal.m` |
| Results | eleven new directories under `research/`: `mine-pacing` (3 files), `mine-haul` (3), `mine-rejoin` (4), `mine-levels` (5), `cave-water` (5), `rift-eviction` (4), `stage-a` (6), `c1-mine` (7), `c2-arch` (5), `c3-sluice` (6), `c4-policy` (6) |
| Plans and docs | `research/ADOPTION.md` (new, +110), `research/PLAN.md` (+140 / −19), `ROADMAP.md` (+72 / −24), `doc/source/mine.md` (new, +174), `multiplayer.md` (+40), `rust/docs/DESTRUCTION_PLAN.md` (+29 / −11), and 43 documents whose only change is a renamed commit ID |

- **No file of the terrain pipeline changed.** `git diff --name-only
  fb47de3d dd516cb2 | grep -E 'rust/voxel-core/src/(generators|meshers|terrain|storage|streams|tasks|engine|instancing|modifiers|format|edition|render|string|net|utils)/'`
  → nothing. The only core files are the five under `destruction/`.
- **No manifest or gate file changed.** `git diff --stat … -- rust/Cargo.toml 'rust/*/Cargo.toml' rust/Cargo.lock`
  → nothing. The two servers are found under `rust/voxel-jolt/src/bin/`
  (`rust/voxel-jolt/Cargo.toml` declares no `[[bin]]`), and that crate
  is not a member of the `rust/` workspace (`rust/Cargo.toml:4-10`).
  No `AGENTS.md`, `rust/scripts/verify.sh`, `.github/workflows/rust.yml`,
  the smoke driver, `rust/demo/project.godot` or `rust/rust-toolchain.toml`
  changed. The eleven Python tests join
  the gate by discovery (`.github/workflows/rust.yml:76-77`).
  `rust/scripts/unwrap_baseline.json` and `flood.rs`'s twelve `.unwrap()`
  are the same before and after; `cave.rs` and `mine_levels.rs` have none.
- **The documentation commit renamed IDs, it did not re-measure.** Of the
  55 files under `rust/docs`, `doc/source` and the root, 43 differ only by
  a 7–10-digit hexadecimal run (my classification: a changed line counts
  as a rename when it equals a removed one after masking such runs).
  `COAST_BENCH.md` (+24 / −24), `RELEASE_GATE.md` (+21 / −21),
  `performance.md`, `benchmarks/runtime/README.md` are among them;
  `rust/docs/benchmarks/revisions.tsv` (new, 22 rows) maps the recorded
  IDs to the rewritten history. The new text is `doc/source/mine.md`,
  `multiplayer.md`, `status.md` and the paragraphs that
  `rust/docs/DESTRUCTION_PLAN.md` adds beside its renamed IDs.
- **Three files were changed on both sides of the merge** (`comm -12` of
  the two name lists against the merge base): `research/PLAN.md`,
  `research/README.md`, `rust/voxel-gdext/src/terrain.rs`. None holds a
  conflict marker; `research/PLAN.md:110` keeps the branch's R&D 5 row
  beside master's new rows.
- **Master's plan asks the two studies to stay apart**: "The R&D 5 branch
  studies kernel costs separately. Keep its baseline independent until
  the same inputs can be replayed on both branches"
  (`research/PLAN.md:33-34`).

### 1. Frame presentation on a live walk (`b34c1a7`)

The step the second round asked for: presented frames of a sustained
first-person walk on the A16, beside the controller's work.

- **The probe**, `rust/demo/tools/present_lab.gd`, extends the playable
  Deep Shift scene (`shift.gd`). It opens both gates and the lake before
  timing (`:44-50`), then walks: three simulated seconds standing, then
  480 physics ticks (`START = 180`, `:4-5`). The half-scale control sets
  `scaling_3d_scale = .5` (`:54`), which renders the 3D pass at 640 × 360
  into the same 1280 × 720 viewport. GPU and CPU render times come from
  `RenderingServer.viewport_get_measured_render_time_gpu` and
  `…_cpu` (`:55-56`, `:111-112`); the update's cost is the time of the
  scene's own `_physics_process` (`:92-99`). No frame cap, no fixed FPS
  (`research/mine-pacing/README.md:74-77`).
- **On Android** presentation times come from SurfaceFlinger, polled
  about every 550 ms; GPU waits from Perfetto slices of the game process
  (`waits.csv`). On the Mac a test-only Metal extension records
  `presentedTime`.
- **The record**: `pacing.csv` (32 rows), `route.csv` (32),
  `waits.csv` (34), the README, and a validator that checks all 660
  controller samples across devices (`research/mine-pacing/README.md:80-82`).

**The verdict the commit records.** "Galaxy A16 showed **43.00 fps** on
its 90 Hz display. Most frames lasted two refreshes" and "The resolution
control and the similar idle rate point to GPU load as the main limit in
this scene" (`research/mine-pacing/README.md:3-4`, `:38-39`). "Keep
Swappy enabled" (`:69`). Master's plan: "Leave the default 3D scale
unchanged" (`research/PLAN.md:158`); "Keep intermediate A16 render
scales, shadows and frame pacing in the Godot integration backlog"
(`:177-178`).

### 2. Stage A (`1288eeb`): the tile collider, the mine's water, the register

Four transfers of earlier findings into defaults, each with a paired
comparison on three devices.

- **The tile collider without a read-back.** Before, the add-on's
  `_tile` built an `ArrayMesh` with `build_mesh`, then took its triangles
  back with `geometry.get_faces()` and scaled them in GDScript. Now
  `destructible.gd:152` calls `_build_pair` →
  `_mesher.build_mesh_with_collision(voxels, _pitch)` (`:172-173`). In the
  binding, `build_mesh_with_collision` gained `#[opt(default = 1.0)]
  collision_pitch` (`rust/voxel-gdext/src/meshers.rs:1365-1368`) and
  hands it to `PendingRenderSurface::cube_faces`, which expands the
  indexed CPU vertices and scales each once
  (`rust/voxel-gdext/src/terrain.rs:227-244`): a refused pitch (not
  finite, or ≤ 0) and a non-finite vertex return `None`. The visual mesh
  stays in voxel units. The lab's reference arm is the old code
  (`rust/demo/tools/consolidation_lab.gd:12-20`).
- **Deep Shift opens one bed cell per changed column.** `Mine::dig` now
  goes through `cut(_, None)` (`rust/voxel-core/src/destruction/mine.rs:237-239`):
  for each column of the brush that lost a cell it marks the 3 × 3 page
  halo (`invalidate_page`, `:328-338`), opens the water bed if level 1
  was cut (`open_bed`, `:340-344`) and sets `pending_support = 0b11`
  (`:284-288`). Before, `dig` ended with `refresh()` over all 4,096
  columns (`fb47de3d:…/mine.rs:252`). `advance` tests a roof's support
  only when an edit marked it (`mine.rs:410-414`); before, both roofs
  were tested on every tick (`fb47de3d:…/mine.rs:310`). `restore` still
  rebuilds the whole bed and checks it (`mine.rs:529-539`).
- **The host checks the cached bytes before building a collider.**
  `shift.gd:191-199`: when the page's bytes, halo included, equal the
  last one's, it builds only the mesh and reuses the cooked shape.
- **Underflow skips a pool at rest and omits unused outputs.** Each deck
  carries `resting` (`rust/voxel-core/src/destruction/mine_levels.rs:30`),
  true only for a freshly constructed level; an arrival or a withdrawal
  clears it (`:210`, `:229`), nothing sets it again, and it does not
  enter the archive. A deck that rests is not solved (`:237-239`).
- **`flood::grid_state_step`** (`rust/voxel-core/src/destruction/flood.rs:128-138`)
  runs the uniform solver without the flux array (`solve::<true>`,
  `:312-316`) and without the final surface pass (`:404-414`). Callers
  that read transfers keep `grid_step`; Deep Shift is one of them
  (`mine.rs:422`, it sums `next.flux` at `:442-445`).
- **One switch for the reference paths**: `rust/demo/mine/update_policy.gd`,
  `--reference-updates` (`:14-21`), applied by `mine.gd:122-123`,
  `shift.gd:26-28`, `levels.gd:10`, `:256`.
- **The register**, `research/ADOPTION.md`: 66 rows, each with its scope
  (Default, Scene, Option, Trial, Evidence) and its consumer
  (`grep -c '^| \['`).

### 3. Underflow (`39a2742`) and the Rift (`7931cf1`): two more water worlds

Two `RefCounted` classes beside `RivenMineStream`, each with a scene, a
lab and a restart test. Neither calls a generator, a mesher of the
terrain or `VoxelTerrainCore`.

- **`RivenMineLevels`** (`rust/voxel-gdext/src/mine_levels.rs`, seven
  `#[func]`) over `MineLevels` (`rust/voxel-core/src/destruction/mine_levels.rs`):
  three floors, each a 32 × 12 grid of 0.5 m cells (`:7-12`); each cell
  has a water volume, four floats of field and a rock thickness of 0–2
  layers (`:22-31`). `strike` removes one layer in a rectangle (`:105-133`);
  `slab` writes a padded 34 × 4 × 14 colour buffer from the thickness map
  (`:136-152`); `step` delivers the packets that landed 30 ticks ago,
  pours through every open cell by Torricelli's law, and solves each
  floor (`:198-261`). The checkpoint holds the water in flight
  (`:263-295`).
- **The host**, `rust/demo/mine/levels.gd`. A strike rebuilds one slab's
  mesh and collider on the main thread (`:93-103`, `:247-252`). Every
  30 Hz tick `_display` copies three water surfaces, converts and
  uploads three 32 × 12 textures, and sets one transform per falling
  packet and per splash (`:205-244`). It saves every 150 ticks (`:398-399`).
- **`RivenCaveWater`** (`rust/voxel-gdext/src/cave.rs`, eleven `#[func]`)
  over `Cave` (`rust/voxel-core/src/destruction/cave.rs`): a bounded
  domain of at most 262,144 cells and 64 layers (`:5-8`, `:39-42`) in
  which rock has no node and each air cell is 40 bytes — an index, a
  volume, six neighbours, a region and a head (`:10-17`). `connect`
  rebuilds neighbours and labels every cavity by flood fill (`:109-149`);
  `edit` fills a dense scratch of the whole domain, applies the box,
  moves displaced water up its column and builds a new `Cave`
  (`:153-204`); `advance` makes three passes over the cells and
  `equalize` (`:208-319`); `page` writes a padded 16-cell slice along X
  (`:339-362`).
- **The host**, `rust/demo/mine/cave.gd`. Four of six pages are resident
  (`_focus`, `:144-171`): entering a page creates a `StaticBody3D`, a
  mesh, a collider and its decoration, synchronously; leaving frees them.
  An edit rebuilds every page that overlaps it (`:174-183`). Each frame
  `_display` asks for all wet columns and sets one instance transform
  per run (`:186-205`).

### 4. C1 and C4 (`76a0b7f`, `cd4acb1`): what an edit costs, and a selector that was not adopted

- **C1** adds `Mine::dig_tracked(lo, hi, policy)` with `MineUpdate::{
  Full, Independent, Shared}` (`rust/voxel-core/src/destruction/mine.rs:71-77`,
  `:243-326`) and `RivenMineStream.dig_tracked`
  (`rust/voxel-gdext/src/mine_stream.rs:84-97`). The brush records each
  changed column once as a `CutColumn` with a 16-bit mask of its removed
  levels (`:79-84`, `:265-282`). *Full* marks every resident page dirty
  and refreshes the bed (`:298-303`); *Independent* runs three loops over
  the list, one per consumer (`:304-314`); *Shared* one loop (`:315-321`).
  The playable `dig` takes none of these arms: it does what it did,
  invalidate the halo of what changed (`:284-288`). The lab is
  `rust/demo/tools/mine_updates.gd`: all 16 pages resident, 480 ticks,
  twelve brushes of which tick 62 repeats one (`:7-20`), two simulation
  steps and one `_publish` per frame (`:93-121`).
- **C4** changes no engine code. `rust/demo/tools/policy_lab.gd` drives
  `RivenEditJournal.coupled_step` (`rust/voxel-gdext/src/edit_journal.rs:34`)
  on a 64³ palette grid: arms 0 (full passes), 5 and 8 (the two local
  paths of R&D 4.7). It fits six cost buckets on a synthetic slab, then
  chooses an arm per step by the command count and the previous loose
  cells (`:50-62`, `:71-78`), charging for a switch. The held-out
  workloads are an arched bridge and a spread sequence. `edition/` and
  `edit_journal.rs` are untouched by the merge.

### 5. The servers, the Haul Road, C2 and C3

- **Contact replay** (`4bc93aa`): `rust/voxel-jolt/src/bin/mine_server.rs`
  and `session.rs`, a loopback authority for three Godot clients;
  `Checkpoint::verify_replay` (`rust/voxel-jolt/src/checkpoint.rs:178-189`)
  serialises the replayed and the committed checkpoint and refuses to
  publish on any difference; `Server::contacts` (`impacts.rs:105-108`)
  exposes the pairs of the last step.
- **Region eviction** (`e12de43`): `rust/voxel-jolt/src/bin/rift_server/{main,region}.rs`,
  an authority that releases its Jolt world and hydraulic graph when the
  last viewer leaves and catches up from a checkpoint on return.
- **The Haul Road** (`9568170`): `rust/demo/mine/haul.gd`, a miner, a
  loaded cart, a lift gate and a headlamp on a fresh Deep Shift map; nine
  modes add them one at a time (`:4`, `haul_lab.gd`).
- **C2** (`7686426`) replays a stepped arch in the baked room and times
  the hybrid graph against the dense one (`member_cut.gd`); **C3**
  (`06d26c3`) replays wet sand and gravel through a sluice with dense and
  active schedules (`sluice_lab.gd`). Neither changes engine code:
  `destruction/hybrid.rs`, `wet_deck.rs` and `deck_dispatch.rs` are not in
  the diff.

### 6. What each record says

| Record | Verdict, in its words |
| --- | --- |
| [Pacing](../../mine-pacing/README.md) | A16 43.00 fps at full 3D scale, 59.70 at half; "point to GPU load as the main limit in this scene" (`:38-39`) |
| [Stage A](../../stage-a/README.md) | Each default "won all twelve pairs for each listed measure" (`:42-43`) |
| [Underflow](../../mine-levels/README.md) | 100,800 L kept through a kill while water fell, on three devices (`:16-45`) |
| [Contact restart](../../mine-rejoin/README.md) | 481 states after a server kill, "no difference in any subsequent authoritative payload" (`:30-31`) |
| [Rift](../../cave-water/README.md) | 168,125 L kept through a cut, a plug, a restart and two evictions; "Measure synchronous page creation, shape installation and scenery separately before adopting prefetch" (`:97-98`) |
| [Eviction](../../rift-eviction/README.md) | 361 states byte for byte through two process deaths (`:8-9`) |
| [Haul Road](../../mine-haul/README.md) | The miner keeps his footing; "Repeat these three in alternating order before changing the lighting profile" (`:53-57`) |
| [C1](../../c1-mine/README.md) | "Local updates rebuilt **21 pages instead of 176**"; "Keep the interactive scene on its direct dig path" (`:3`, `:6-7`) |
| [C2](../../c2-arch/README.md) | The two graphs agree; "On A16 the graph saving is small next to the cost of making fragments" (`:57`) |
| [C3](../../c3-sluice/README.md) | "Keep dense stepping for this channel. The active queue reduced visits but usually took longer" (`:6-7`) |
| [C4](../../c4-policy/README.md) | "It failed the adoption rule against both local policies on all three devices. The full path never won a decision" (`:4-6`) |

## The places round 3 means to measure

| Place | At `fb47de3d` → at `dd516cb2` | What the merge did |
| --- | --- | --- |
| `rust/voxel-core/src/tasks/threaded_task_runner.rs` (2,347 lines) | blob `d137a50d6c` → `d137a50d6c` | Nothing. |
| `rust/voxel-gdext/src/lod_terrain.rs` (3,061 lines) | blob `4d78a57552` → `4d78a57552` | Nothing. |
| The mesh-block task, `rust/voxel-core/src/meshers/mesh_block_task.rs` (2,258 lines) | blob `0bc6005b7f` → `0bc6005b7f` | Nothing. |
| `rust/voxel-core/src/terrain/voxel_terrain_core.rs` | blob `e3cb4cffbe` → `e3cb4cffbe` | Nothing. |
| `rust/demo/tools/stream_probe.gd`, `rust/voxel-core/benches/block_task_bench.rs` | blobs `0bfa5953e9`, `706ccc14a4` → the same | Nothing. |
| Publication in `rust/voxel-gdext/src/terrain.rs` | changed, +9 / −2 | One function, by `1288eeb`: `PendingRenderSurface::cube_faces` (`:227-244`) takes a pitch, refuses one that is not finite or positive, and scales each vertex as it expands it. |

(`git rev-parse fb47de3d:<path>` against `git rev-parse dd516cb2:<path>`.)

- **`cube_faces` is not on the terrain's publication path.** Its two
  callers are `rust/voxel-gdext/src/mine_stream.rs:53` (a mine page) and
  `rust/voxel-gdext/src/meshers.rs:1394`
  (`build_mesh_with_collision`). The terrain's own path —
  `PendingRenderSurface::from_surface` (`terrain.rs:267`), the pending
  render ops (`:1208-1330`), `PendingCollisionGeometry::from_output`
  (`:416-440`), `apply_pending_render_op` (`:4874`) and
  `array_mesh_from_surfaces` (`:5306-5376`) — is what it was.
- **The file was changed on both sides, and both changes are in.** The
  branch's R&D 5 hunk — the `load_task_usec` and `mesh_task_usec`
  statistics, their doc (`:516-519`), their two `dictionary.set`
  (`:578-579`) and the method's doc (`:3327-3328`) — is at HEAD beside
  master's. Master's hunk as merged is identical to master's own (`diff`
  of `git diff f0c768ef cd4acb1 -- terrain.rs` and `git diff fb47de3d
  dd516cb2 -- terrain.rs`, the `index` lines aside → no difference).
- **Seven lines were added above everything after line 244.** Any
  citation of `terrain.rs` after that line that was right at `fb47de3d`
  points seven lines high at `dd516cb2`: `apply_pending_render_op` was at
  4,867 and is at 4,874; `array_mesh_from_surfaces` was at 5,299 and is
  at 5,306. Of the 86 `terrain.rs:<line>` citations in the R&D 5 notes,
  81 are above line 227: `survey/binding.md` (23), `survey/measures.md`
  (20), `survey/paging.md` (13), `survey/meshing.md` (8), six hypothesis
  notes (11), `5.1-measure.md` (2), and one each in `5.2-fjord-column.md`,
  `survey/prior-art.md`, `survey/generation.md` and
  [master-changes-round-2.md](master-changes-round-2.md) (`:5299-5369`
  there is `:5306-5376` now). I did not re-anchor them: the notes are not
  this task's files.
- **By code, round 3 measures what it meant to measure.** The runner,
  the LOD terrain's publication, the mesh-block task, the terrain core and
  the probe are the same bytes. What differs is around them: the library
  gained two modules in `voxel-gdext` and two in `voxel-core`
  (`destruction/cave.rs`, `mine_levels.rs`), so the next build is another
  binary: a number measured before the merge is a number of another
  binary, and the three runs of a base that
  [After round 2](../README.md#after-round-2), item 8, asks for have not
  been made on this tree. That the merged tree builds and its tests pass
  was not checked here.

## What it costs

### By pipeline stage

| Stage | Code the merge touched | Effect on a frame |
| --- | --- | --- |
| Generation | none in the engine (`generators/` untouched). In the scenes: `MineLevels::slab` from a thickness map (`rust/voxel-core/src/destruction/mine_levels.rs:136-152`); `Cave::page` (`cave.rs:339-362`); Deep Shift's `fill_page` unchanged (`mine.rs:564-577`). | Only the mine scenes. A Rift page makes one binary search per padded cell among the air cells (`cave.rs:354`, `:96-105`): about 2,600 for a full page. Not timed apart. |
| Meshing | none in the engine's meshers (`rust/voxel-core/src/meshers/` untouched). `VoxelMesherCubesGD::build_mesh_with_collision` takes a pitch (`rust/voxel-gdext/src/meshers.rs:1365-1368`). | The cube mesh stays in voxel units and only the collision vertices are scaled, on the CPU (`terrain.rs:236`). An 18³ page of Deep Shift is meshed on its private thread as before (`mine.rs:614-618`). |
| Memory | no terrain structure. New: `Cave` (sparse cells), `MineLevels` (three decks), one byte in `Mine` (`mine.rs:97`). | Rift: 4 of 6 pages peak instead of 6; sampled peak RSS 468.5 → 293.2 MiB on the Mac, 362.9 → 320.3 on the A16, one run each. `grid_state_step` drops 32 B a cell a step of flux (below). |
| Paging | none in the engine: `terrain/`, `tasks/`, `lod_terrain.rs` untouched. | The Rift pages by itself, synchronously (`rust/demo/mine/cave.gd:144-171`): route p95 unchanged on the A16, crossing p95 doubled on the S26. |
| Publication on the main thread | `cube_faces` (`terrain.rs:225-244`); `destructible.gd:152`, `:172-173`; `shift.gd:191-199`. | Not on the terrain's path. In the add-on the tile collider is expanded from CPU arrays: twelve tile updates −82 % on the A16 (below). |
| Destruction, edits | `mine.rs`, `flood.rs`, `cave.rs` (new), `mine_levels.rs` (new). | The edit's own Rust work is 10–66 µs on the A16; its pages' publication is 2.8–8.8 ms a page. A quiet Deep Shift tick no longer tests the two roofs. A Rift edit rebuilds the connectivity of its whole domain. |

### The walk, as the tables give it

The middle 6.8 s of each eight-second walk (`research/mine-pacing/pacing.csv`,
rows `walk`); ms. "Refreshes" counts frames by the display periods they
lasted.

| Device | 3D scale | fps | Interval median | Interval p95 | Refreshes 1 / 2 / 3+ | GPU median | GPU p95 | Render CPU median | Update p95 | Ready to present, median |
| --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Mac M5 Pro, 120 Hz | full | 120.00 | 8.33 | 8.33 | 815 / 0 / 0 | 1.52 | 2.17 | 0.16 | 0.42 | — |
| Mac M5 Pro | half | 120.00 | 8.33 | 8.33 | 815 / 0 / 0 | 0.88 | 1.29 | 0.17 | 0.43 | — |
| Galaxy A16, 90 Hz | full | 43.00 | 22.23 | 33.34 | 4 / 256 / 31 | 21.36 | 24.23 | 0.77 | 2.85 | 19.97 |
| Galaxy A16 | half | 59.70 | 22.17 | 22.29 | 200 / 206 / 0 | 13.72 | 15.10 | 0.77 | 2.93 | 13.97 |
| Galaxy A16 | full, repeat | 43.01 | 22.23 | 33.34 | 4 / 257 / 31 | 21.30 | 24.32 | 0.76 | 2.81 | 20.08 |
| Galaxy S26 Ultra, 120 Hz | full | 119.26 | 8.33 | 8.33 | 805 / 5 / 0 | 5.54 | 6.18 | 0.36 | 1.48 | 14.62 |
| Galaxy S26 Ultra | half | 119.71 | 8.33 | 8.33 | 811 / 2 / 0 | 3.33 | 3.67 | 0.36 | 1.47 | 15.14 |

- **The A16 frame is the GPU's.** Its GPU median is 21.36 ms against an
  11.1 ms refresh, and 256 of 291 frames lasted two refreshes
  (`research/mine-pacing/README.md:26-27`). Standing still the scene ran
  at 42.63 fps with a GPU median of 22.01 ms (`pacing.csv`, A16 `native`
  `idle`). A quarter of the pixels took the GPU to 13.72 ms and the rate
  to 59.70 fps; with Perfetto off the repeat gave 43.44 and 59.75
  (`A16Clean` rows; `README.md:30-32`).
- **The controller is a small part of it.** On the A16 the five updates
  that loaded a page took a median of 4.30 ms and at most 6.21 ms; the
  other 475 a median of 1.39 ms, a p95 of 2.33 ms and at most 16.35 ms,
  "and include work staged ahead of a crossing" (`route.csv`;
  `README.md:34-37`). The Mac's medians are 0.62 and 0.22 ms, the S26's
  2.47 and 0.81 ms.
- **Swappy's CPU side of an A16 frame is 5.60 ms** (median; p95 7.08;
  `waits.csv`, `native`), and 4.78 ms at half scale. Its GPU side is
  23.0 ms. The present call held a median 17.11 ms, 15.26 of it in
  nested waits, and a separate thread waited 15.89 ms for GPU
  completion; the record warns that these overlap (`README.md:59-65`).
- **VSync could not be switched off.** Godot read back "enabled" after
  the off request on both phones, and the rate did not move (43.08 fps;
  `README.md:52-54`). Without Swappy the rate held (43.38 fps) and a
  ready buffer waited 43.41 ms instead of 19.97 (`README.md:49-50`).
- **Half of the A16's GPU time does not follow the 3D scale** — my
  inference from two medians, not a measurement with a model: if the GPU
  time were a fixed part plus a part proportional to the pixels of the 3D
  pass, 21.36 and 13.72 give 11.2 ms fixed and 10.2 ms for a full-scale
  pass. The record names no pass: "The data cannot isolate a specific
  shader, shadow pass or bandwidth limit" (`README.md:39-40`).
- **One lamp costs the A16 a refresh.** In the Haul Road the p95 interval
  went from 23.17 ms on the bare track to 33.51 with the headlamp and
  33.55 with its shadows; of 600 intervals, 19, 129 and 153 lasted over
  25 ms (`research/mine-haul/runs.csv`; `README.md:53-57`). The S26 stayed
  at 8.59–8.77 ms and the Mac at 0.59–0.71 ms.

| Haul Road, p95 interval | Mac M5 Pro | Galaxy A16 | Galaxy S26 Ultra | A16 intervals over 25 ms, of 600 |
| --- | ---: | ---: | ---: | ---: |
| Track only | 0.593 | 23.174 | 8.769 | 19 |
| Walking cycle | 0.598 | 22.941 | 8.809 | 17 |
| Loaded cart | 0.627 | 22.928 | 8.687 | 20 |
| Moving gate, collision on | 0.619 | 23.100 | 8.775 | 26 |
| Headlamp | 0.656 | 33.509 | 8.744 | 129 |
| Headlamp and roof fall | 0.648 | 33.406 | 8.755 | 116 |
| Headlamp with shadows, intact roof | 0.705 | 33.545 | 8.593 | 153 |

These are eight-second trials in fresh processes: "do not measure
sustained thermal behaviour" (`research/mine-pacing/README.md:108-110`).

### An edit and its pages, as the tables give it

C1, all 16 pages resident, the same eleven brushes in every policy
(`research/c1-mine/events.csv`, `runs.csv`); sums over the eleven edited
frames, recomputed.

| Device | Policy | Pages rebuilt | Work of 11 edited frames | Per edited frame | Of which publication | Interval p95 | Longest interval | Through the last draw |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Mac M5 Pro | full | 176 | 145.1 ms | 13.2 ms | 141.8 ms | 1.14 ms | 14.17 ms | 0.325 s |
| Mac M5 Pro | independent | 21 | 17.1 ms | 1.6 ms | 14.1 ms | 1.01 ms | 2.31 ms | 0.182 s |
| Mac M5 Pro | shared | 21 | 17.0 ms | 1.5 ms | 14.0 ms | 0.99 ms | 2.32 ms | 0.180 s |
| Galaxy A16 | full | 176 | 552.0 ms | 50.2 ms | 539.3 ms | 34.2 ms | 66.2 ms | 5.936 s |
| Galaxy A16 | independent | 21 | 139.8 ms | 12.7 ms | 118.9 ms | 33.5 ms | 35.4 ms | 5.531 s |
| Galaxy A16 | shared | 21 | 127.5 ms | 11.6 ms | 107.6 ms | 33.5 ms | 35.2 ms | 5.632 s |
| Galaxy S26 Ultra | full | 176 | 374.3 ms | 34.0 ms | 365.2 ms | 15.5 ms | 43.3 ms | 2.333 s |
| Galaxy S26 Ultra | independent | 21 | 69.8 ms | 6.3 ms | 58.4 ms | 9.0 ms | 15.5 ms | 2.009 s |
| Galaxy S26 Ultra | shared | 21 | 64.7 ms | 5.9 ms | 53.9 ms | 8.9 ms | 16.0 ms | 2.010 s |

- **The brush is not the cost; the pages are.** The brush itself
  (`edit_us`) took 24–66 µs on the A16 under *full* and 10–66 µs under
  the local arms. Publication — the page's bytes, its buffer, its mesh
  and collider (`shift.gd:181-203`) — came to a median of 3.02 ms a page
  when 16 were rebuilt and 5.7 / 5.4 ms when one or two were
  (independent / shared; per-event ratios, `events.csv`).
- **The long frame, not the p95.** On the A16 the p95 interval is
  33.4–34.2 ms under all three policies — three refreshes — while the
  longest fell from 66.2 to 35.2–35.4 ms. On the S26 the p95 fell from
  15.5 to 9.0 ms and the longest from 43.3 to 15.5–16.0 ms; on the Mac
  the longest from 14.2 to 2.3 ms.
- **The run follows, by less.** Through the last draw the A16 took 5.94 s
  under *full* and 5.53 / 5.63 s under the local arms; "Faster edited
  frames alone do not establish a faster run"
  (`research/c1-mine/README.md:49-50`). Setup rose on the phones: A16
  147.2 → 233.9–247.1 ms, S26 31.6 → 91.4–93.2 ms (`setup_us`); the
  tables do not say why.
- **Separate against fused readers of the same list: no winner.** The
  isolated brush, 32 replicas × 12 brushes, shared minus independent:
  Mac −2 µs (middle 50 % −3 to +1.25), A16 −93 µs (−330 to +36), S26 +5
  µs (−77.25 to +128.5); shared was faster in 4, 4 and 3 of six orders
  (`dispatch.csv`, recomputed; `README.md:60-64`). The protocol says to
  treat a disagreement in sign as inconclusive
  (`research/c1-mine/protocol.md:38-39`).
- **Bytes and state.** The local arms copied 122,472 bytes of page
  buffers per run against 1,026,432 for *full*. All 480 rows of `flow.csv`
  sum to 53,760,000 ml; the last row holds 5,037,431 ml in the side
  gallery (`README.md:26-28`). Sampled peak RSS: A16 373.5 MiB under
  *full*, 331.3–332.3 under the local arms; S26 384.9, 334.7–335.0; the
  Mac's rose, 500.5 → 513.5–523.5 (`runs.csv`, KiB / 1024; 2–53 samples a
  run).
- **What the playable path gained is smaller than this table.** It
  published one or two pages per edit before the merge too: the old `dig`
  already marked only the halo of the brush (`fb47de3d:…/mine.rs:229-245`).
  The *full* arm is a control built for the trial. What the merge took out
  of the playable path is `refresh()` — 4,096 set lookups per dig, by
  reading — and the two support tests of every quiet tick. Neither is
  timed: "The Deep Shift checks are functional only"
  (`research/stage-a/README.md:71-72`).

### The selector, as the tables give it

C4, `RivenEditJournal.coupled_step` on a 64³ palette grid, a bridge and a
spread sequence together, medians of twelve runs (`research/c4-policy/runs.csv`,
recomputed; the README's table `:16-20` differs by the rounding of an
even count at the third decimal). ms.

| Device | Full passes | Independent | Shared | Adaptive | Hindsight | p95 of a step, full → local | Calibration, once a launch |
| --- | ---: | ---: | ---: | ---: | ---: | --- | ---: |
| Mac M5 Pro | 20.967 | 3.131 | 3.047 | 3.049 | 3.025 | 1.35 → 0.60 | 106.0 |
| Galaxy A16 | 77.049 | 12.576 | 12.480 | 12.761 | 12.006 | 5.06 → 2.81–2.89 | 417.1 |
| Galaxy S26 Ultra | 27.095 | 3.842 | 3.733 | 3.755 | 3.720 | 1.70 → 0.75 | 131.8 |

- **Local beat full by 6.2–7.3× in time**; the selector saved 83.5–86.2 %
against full and lost to *shared* by 0.083, 2.316 and 0.562 %, winning 5,
2 and 1 of twelve pairs (`comparison.csv`). "The full path never won a
decision" (`research/c4-policy/README.md:6`).
- **Full costs the same whatever the edit.** Per step by bucket on the
  A16 (`fit.csv`, second launch; independent and shared together): *full*
  1.87 ms with no command, 1.87 with 1–64, 1.88 with 65–1,024, 1.94 with
  1,025–8,192, 1.90 above, 4.43 at the reload; the local arms 3.0–3.5 µs,
  83.5–87.0 µs, 85.5–86.0 µs, 203–207.5 µs, 893.5–896 µs and 2.66–2.68 ms.
  They follow the edit; full follows the world. The p95 of the table is
  over the per-step times of both workloads
  (`rust/scripts/physics/policy_report.py:58`).
- **The calibration is not free.** 417 ms on the A16 is 33 local
  sequences' worth, charged once per launch and left out of the five
  columns (`README.md:14`, `:29-35`). The comparison "covers neither
  drawing nor Jolt" (`:42`).

### Stage A, as the tables give it

Two fresh processes per device, six pairs each, medians and the median
of the twelve paired savings (`research/stage-a/pairs.csv` →
`summary.csv`, reproduced to the digit).

| Work per run | Mac M5 Pro | Galaxy A16 | Galaxy S26 Ultra |
| --- | ---: | ---: | ---: |
| 12 tile updates | 95.53 → 18.93 ms (80.22 %) | 539.16 → 91.49 ms (82.45 %) | 172.90 → 53.44 ms (68.14 %) |
| 12 corresponding frame intervals | 111.85 → 99.53 ms (10.78 %) | 570.37 → 232.72 ms (55.10 %) | 183.23 → 105.35 ms (40.41 %) |
| 600 water steps | 5.00 → 2.80 ms (43.75 %) | 22.66 → 10.82 ms (52.35 %) | 17.72 → 9.34 ms (49.72 %) |

- **A read-back from the render server cost the A16 37 ms a tile
  state** — (539.16 − 91.49) / 12, my division; 6.4 ms on the Mac and
  10.0 ms on the S26. The only difference between the arms is where the
  collider's triangles come from: `geometry.get_faces()` and a GDScript
  transform, or the CPU arrays (`rust/demo/tools/consolidation_lab.gd:12-20`;
  `research/stage-a/README.md:59-64`). Twelve states include the full
  initial and final rebuilds (`:57-58`).
- **The frame intervals followed on the phones**: 47.5 → 19.4 ms each on
  the A16, 15.3 → 8.8 on the S26, 9.3 → 8.3 on the Mac. The timer "spans
  publication to the next process callback" and "include[s] waiting":
  not a presented frame (`:66-68`), and "These comparisons do not
  establish a general FPS improvement" (`:72-73`).
- **The water timer combines two changes**, sleeping pools and the state
  only, over four strikes and 600 calls through the binding: 37.8 → 18.0
  µs a call on the A16 (`:70-72`).
- **One all-features test run reported a world lock** in
  `lock_taken_by_a_thread_of_the_process_is_waited_for_and_not_refused`;
  the isolated rerun and the next run passed; "The cause remains unknown"
  (`:77-80`). Stage A left region locking unchanged.

### The other scenes, as the tables give it

**The Rift**, resident → streamed, one uncaptured run per mode
(`research/cave-water/runs.csv`; `README.md:85-89`).

| Device | Median two steps | Route p95 | Crossing p95 | Highest RSS sample |
| --- | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 0.102 → 0.100 ms | 7.38 → 7.10 ms | 7.03 → 7.02 ms | 468.5 → 293.2 MiB |
| Galaxy A16 | 0.613 → 0.595 ms | 25.69 → 26.27 ms | 26.96 → 28.07 ms | 362.9 → 320.3 MiB |
| Galaxy S26 Ultra | 0.363 → 0.355 ms | 8.79 → 11.38 ms | 9.32 → 19.80 ms | 382.1 → 331.6 MiB |

Peak pages 6 → 4, ten evictions. The worst streamed crossing on the S26
was the page activation at tick 490 (`crossings.csv`: 19,800 µs against
8,400 resident). The RSS is sampled every 150 ms or so and includes all
of Godot: "RSS differences cannot be attributed entirely to page
eviction" (`README.md:91-95`). A fresh process from tick 64 matched the
digest on all three devices (`recovery.csv`).

**Underflow**, the cascade, 200 updates of three ticks
(`research/mine-levels/runs.csv`; `README.md:82-86`): on the A16 the
solver's p95 is 0.514 ms per three ticks, the main thread's work 3.141 ms,
the batch interval 26.322 ms; on the Mac 0.045, 0.272 and 8.607 ms; on the
S26 0.458, 1.785 and 8.742 ms. One run per mode: on the A16 the sealed run,
whose decks all rest, shows a higher solver median than the cascade — 434
against 209.5 µs a batch — and the record gives no reason; the controlled
comparison of the sleeping is Stage A's water row, not this sample.

**The Haul Road** (`research/mine-haul/events.csv`, A16, collapse run):
the two cuts with their collider rebuilds took 10.502 and 10.466 ms; a
page change cost 0.9–3.0 ms in streaming and 0.19–0.50 ms in attaching
across the 27 page events of its nine A16 runs; the p95 update is 2.3 ms
and the p95 motion 0.43 ms
(`README.md:59-65`). "They occur too rarely to show up in the p95 update
cost" (`:64`).

**C2**: the hybrid graph expanded 1,920 cells in a member where the dense
one expanded 20,448; medians over 18 pairs, A16 2.808 → 0.1885 ms, Mac
0.752 → 0.058, S26 1.4665 → 0.078; one synchronous Voronoi slice and drain
61.644 ms on the A16 (`research/c2-arch/README.md:45-49`). **C3**: over
540 ticks dense and active took 37.87 and 39.67 ms on the A16, 9.55 and
10.35 on the Mac, 16.61 and 17.32 on the S26 — single runs, visits 343,192
→ 120,682 (`research/c3-sluice/README.md:59-63`).

**The servers** are recovery costs, not a frame's: 9.088 ms to save and
2.159 ms to read, replay and validate (`research/mine-rejoin/server.csv`);
9.166 and 8.757 ms to save and drop the region, 7.634 and 12.248 ms to
validate after a start, 34.937 ms to return with the audit
(`research/rift-eviction/server.csv`). Clients saw 477–1,056 ms from a
loss to the next packet, 400 ms of it a deliberate pause.

### Memory accounting

- **`Cave`**, by reading `rust/voxel-core/src/destruction/cave.rs`: the
  quarry of 96 × 24 × 6 cells has 4,080 air cells — my replica of the
  carving (`:440-478`) gives 168,125,000 ml, the ledger's total — at 40 B
  each, 160 KiB. Each `edit` allocates a dense scratch of 13,824 `i32`
  (`:157`, 54 KiB), a new cell vector, and `connect` an index of 13,824
  `u32` (`:111`, 54 KiB). Each `advance` allocates a `bool` per cell in
  `equalize` (`:273`) and a stack.
- **`MineLevels`**: three decks of 384 cells at 8 + 16 + 1 B, about 29
  KiB, and thirty groups of packets. Each deck step still allocates fresh
  — `surface` (`flood.rs:234`), `state` (`:309`), `next` (`:307`) — 40 B
  a cell, 15 KiB for a deck; the state-only path drops the flux, 32 B a
  cell (`:312-316`).
- **`Mine`** is as in the second round plus one byte (`mine.rs:97`), and
  still takes the full step: four fresh vectors of 288 KiB a tick at 30 Hz.
- **The scenes**: the Rift holds 3–4 of 6 pages, each an 18 × 26 × 8
  buffer of 3,744 B with its mesh, shape and decoration
  (`rust/demo/mine/cave.gd:131-141`); Underflow three slabs of 34 × 4 × 14
  (`levels.gd:93-103`). No total was measured in either; the Rift's RSS
  samples are above.

### Costs by reading that no table times

- **The Rift's page is logarithmic where it could be flat.** `page`
  asks `region` for each padded cell, and `region` is a binary search
  over the cells (`cave.rs:96-105`, `:354`): about 2,600 searches of up
  to 12 steps for a full page. A dense index — 4 B a cell of the bounded
  domain, 54 KiB for the quarry — which `connect` already builds and
  drops (`:111`), would make it linear.
- **A Rift edit rebuilds everything.** `edit` refills the domain, then
  `from_cells` and `connect` rebuild the cells, the neighbours and every
  region (`cave.rs:153-204`), by design: a union-only repair would leave
  a path through a plugged shaft (`:107-108`). Bounded by `LIMIT`.
- **Per-frame work outside any timer.** Rift: `columns` walks every cell
  each frame and `_display` sets one instance per run
  (`rust/demo/mine/cave.gd:190-205`). Underflow: three surface copies,
  three image conversions and three texture uploads a tick
  (`levels.gd:205-214`). Deep Shift's tick still hashes 96 KB for a
  fourteen-number line of which the scene reads four
  (`mine.rs:446-457`; `shift.gd:373`, `:384`, `:540`).
- **The cave solver by division**: 613 µs for two steps on the A16 is
  about 75 ns per air cell per step, binding calls included — an upper
  bound by division, not a timer per pass.

### Checks

Run in this session, all read-only:

- `git status --short` → empty before this note was written; `git
  rev-parse --abbrev-ref HEAD`, `git rev-parse HEAD` →
  `poc_new_math_formula`, `dd516cb2010b454b4cf258ef8aef56c1287046ad`.
- `git log --oneline fb47de3d..dd516cb2`, `git log --graph --oneline -20
  dd516cb2`, `git log --no-merges --format=…`; `git log -1 --format='%H
  %P' dd516cb2`; `git merge-base fb47de3d cd4acb1`; `git rev-parse --short
  b2aa307^2`; `git rev-list --count` with and without `--no-merges` over
  the range; `git merge-base --is-ancestor cd4acb1 HEAD` → exit 0;
  `git for-each-ref` on the branches; `git rev-list --count 371572e..cd4acb1`.
- `git diff --shortstat`, `--stat`, `--numstat`, `--name-only`,
  `--name-status fb47de3d dd516cb2`; `git show --shortstat` and
  `git show --name-status` of the twelve commits; `git diff fb47de3d dd516cb2` of
  every production file, the smoke tests, `research/PLAN.md`,
  `research/README.md`, `port_status.json`, `streamed_mine.rs`; the new
  production files, `research/*/README.md`, `doc/source/mine.md` and
  `research/ADOPTION.md` read at HEAD.
- `comm -12 <(git diff --name-only f0c768ef fb47de3d | sort) <(git
  diff --name-only f0c768ef cd4acb1 | sort)` → `research/PLAN.md`,
  `research/README.md`, `rust/voxel-gdext/src/terrain.rs`; `grep` for
  conflict markers in the three → none.
- `git rev-parse fb47de3d:<path>` and `dd516cb2:<path>` for the six files
  of the table under *The places round 3 means to measure*; `diff` of
  master's own `terrain.rs` hunk with the merged one → identical.
- `git diff --stat … -- rust/Cargo.toml 'rust/*/Cargo.toml' rust/Cargo.lock
  rust/rust-toolchain.toml`, `… -- AGENTS.md rust/scripts/verify.sh
  rust/scripts/unwrap_ratchet.py rust/scripts/unwrap_baseline.json
  .github/workflows rust/voxel-gdext/smoke_test/run_smoke_test.sh
  rust/voxel-gdext/smoke_test/project.godot rust/demo/project.godot`,
  `… -- rust/voxel-gdext/src/edit_journal.rs rust/voxel-core/src/edition`
  → nothing; the grep of the engine directories → nothing;
  `git diff --name-only … -- rust/scripts | grep -v 'physics/\|tests/'`
  → nothing.
- `python3 -I` over `rust/docs`, `doc/source` and the root with `git diff
  -U0`: 55 files, 43 of them renamed IDs only.
- `grep -rn` over `rust/` for `cube_faces`, `build_mesh_with_collision`,
  `get_faces`, `surface_get_arrays`, `PendingRenderSurface::from_surface`,
  `array_mesh_from_surfaces`, `coupled_step`; `grep -n` for the line
  numbers of every function cited; `grep -o 'terrain\.rs:[0-9]+'` over
  `research/rd05-new-math` → 86 citations, 81 above line 227.
- `python3 -I` over `research/stage-a/{pairs,summary}.csv` (the nine rows
  of `summary.csv` reproduce from `pairs.csv`); over
  `research/mine-pacing/{pacing,route,waits}.csv`; over
  `research/c1-mine/{events,runs,dispatch,flow}.csv` (the sums equal
  `runs.csv`, the dispatch quartiles equal the README, every row of
  `flow.csv` sums to 53,760,000 ml); over
  `research/c4-policy/{runs,comparison,fit,steps}.csv`; a replica of
  `Cave::quarry` written from the code → 4,080 air cells, 168,125,000 ml.
  The other tables were read as committed.
- `git show fb47de3d:rust/voxel-core/src/destruction/mine.rs | grep -n`
  for the old `dig`, `refresh` and `supported` lines;
  `git show fb47de3d:…/flood.rs | grep -c '.unwrap()'` → 12, as at HEAD.

Not run, by the rules of this survey: `cargo test --locked -p voxel-core
--test cave_water --test mine_levels --test mine_updates --test
streamed_mine`, `python3 -m unittest discover -s scripts/tests`, the
smoke driver, `scripts/verify.sh`, and every device run. The raw Perfetto
traces, the presentation histories and the films of the runs are not in
the repository, so no frame of the walk could be read beyond the
committed summaries. That the merged tree builds was not checked. What
the playable Deep Shift path gained from `refresh()` and the support
tests being dropped has no number anywhere. The split of the A16's GPU
time into a fixed and a pixel part is my inference from two medians.

## Ideas

For "more voxels per frame on a weak machine", in the order of the
evidence.

1. **Keep two records for the weak machine, and let the A16's be the
   GPU's.** The step the second round asked for is in: on the A16 a frame
   of the mine is 21.4 ms of GPU and 5.6 ms of CPU, the streaming and
   simulation controller 2.9 ms at p95, and a quarter of the pixels buys
   39 % more frames — while an off request for VSync, a build without
   Swappy and, in the second round, a crossing's CPU work cut by half to
   two thirds bought 0–4 %
   ([measures](measures.md), row 8, said the same of the older record).
   R&D 5's CPU hypotheses therefore stay to be judged on K's time to calm
   and worst update, as the round's rule has it; nothing measured in this
   range says a worker-side gain shows on the A16. What would let R&D 5
   speak of the A16 is the probe `present_lab.gd` already has, on the
   terrain's route: the viewport's GPU time
   (`rust/demo/tools/present_lab.gd:55-56`, `:111-112`), the update's own
   cost (`:92-99`) and the frames counted by refreshes, each at full and
   half 3D scale. Half of that GPU time did not follow the pixels here,
   and one shadow-casting lamp cost a refresh — so the voxel lever on that
   device is what a visible block costs in triangles, draws and shadow
   casters, which R&D 5's endpoint cannot see: K renders nothing
   ([measures](measures.md), row 8). A terrain route whose GPU time does
   not fall at half scale would overturn this.
2. **Keep the Godot boundary free of read-backs, and time the four parts
   it still has.** Stage A is the one change of this range that cut a
   weak machine's time by most — 82 % of a tile update on the A16, 37 ms
   a state — and the whole difference is where the collider's triangles
   come from: out of the `ArrayMesh` the scene had just built, by
   `geometry.get_faces()` and a transform in GDScript, or from the
   mesher's CPU arrays in the binding
   (`rust/demo/addons/rivenfjord/destructible.gd:152`, `:172-173`). The
   record does not say whether the time went to a wait or to a copy. The
   terrain never reads back: its mesh comes from the
   mesher's arrays (`terrain.rs:5306-5376`) and its collider from the
   mesher's collision surface (`:416-440`). Two paths of the add-on still
   do (`rust/demo/addons/rivenfjord/fracture_tiles.gd:41`,
   `mesh_stamp.gd:32`), untouched by this range. What the terrain's
   publication still pays is the double copy — `Packed*Array::from` per
   array and again inside `add_surface_from_arrays_ex` — and the
   collider; neither has a timer. The second round's request stands and
   is now cheaper to justify: split `publish_usec` of
   [the probe](../../../rust/demo/tools/stream_probe.gd) into the packed
   arrays, the mesh, the collider and the node's attachment, and read
   that split before choosing among the paging notes. C1 gives the size
   of the whole for a cube page on the A16 — 3.0 ms among sixteen, 5.4–5.7
   alone — unsplit.
3. **Make the local path the only path; do not buy a selector.** Two
   trials of this range agree from opposite sides. Locality turned 176
   page rebuilds into 21 for the same eleven edits with the same 480
   states, and took the A16's longest frame from 66 to 35 ms
   ([C1](../../c1-mine/README.md)). A selector trained on one slab and
   chosen per step lost to the fixed local path on all three devices,
   never once preferred full, and its calibration cost 33 sequences'
   worth on the A16 ([C4](../../c4-policy/README.md)). For R&D 5: the
   notes that remove a pass for every block unconditionally
   (`silicon-sign-words-skip`, `meshing-transition-raw-sign-typed`) come
   before any that adds a decision per block (`paging-plan-same-tick`),
   and a decision must prove its own cost in one binary. The passes on a
   block without a surface already fell from 13.9 to 3.6 µs by one line
   of `#[inline]`, and the return before them has no measurement of its
   own (`research/PLAN.md:110`; [the README](../README.md), *Round 2: the
   return has no measurement of its own*): that return is the first
   unconditional removal to time. C1's other half is a caution for
   the fusion notes: separate and fused readers of one change list are
   within the noise of six orders on each device, so a gain expected at
   the 100 µs scale on a phone needs more than six orders to be seen.
4. **Charge an edit for what it touched, and a quiet tick nothing.** The
   playable Deep Shift path now writes one bed cell per changed column
   instead of rescanning 4,096 (`mine.rs:284-288`, `:340-344`), tests a
   roof only after an edit (`:410-414`), and Underflow leaves a pool
   alone until water moves and asks the solver for no output it will not
   read (`mine_levels.rs:237-239`; `flood.rs:128-138`) — the two
   together halve the water step on the A16. For the terrain the
   analogue is the edited block, which costs seven copies of a 16³
   buffer, three downscales and two frames on K
   ([measures](measures.md), row 6): a list of the changed columns read
   by each consumer is the shape of
   [paging-inline-remesh-slice](../hypotheses/paging-inline-remesh-slice.md),
   and no table times it yet. The same files show the other direction:
   Deep Shift still runs the full `grid_step` and sums a flux the scene
   never reads (`mine.rs:422`, `:442-445`) and hashes 96 KB a tick for a
   line it mostly discards (`:446-457`) — a variant without flux but
   with the surface would take 128 KiB of allocation a tick off it, by
   reading; unmeasured. The task timers of R&D 5 made the opposite
   choice, sums only while a script reads them (`terrain.rs:516-519`);
   keep diagnostics out of every timed loop the round adds.
5. **Streaming is paid for at the crossing: time activation in parts
   before streaming more.** The Rift keeps its water in 160 KiB of sparse
   state and shows 3–4 pages of 6; its sampled RSS fell 175 MiB on the
   Mac and 43 on the A16, its route p95 held on the A16 (25.69 → 26.27
   ms) and rose on the S26 (8.79 → 11.38), and its crossing p95 doubled
   on the S26 — 9.32 → 19.80 ms at one page activation — because the page
   is built, dressed and given a collider in the frame the player crosses
   ([Rift](../../cave-water/README.md), `rust/demo/mine/cave.gd:144-171`).
   Deep Shift bought its crossing back only by preparing the page on a
   thread and warming the shape, and at +30 % per shape
   ([round 2](master-changes-round-2.md)); a cut and its rebuild still
   cost 10.5 ms on the A16 ([Haul Road](../../mine-haul/README.md)). Master's plan asks for the split
   itself: "Separate graph expansion, mesh construction, shape activation
   and scenery" (`research/PLAN.md:219`). For the terrain the same
   split — bytes to a mesh against mesh to the scene — belongs in the
   publication fields of round 3 (idea 2), because on a weak phone it is
   the activation that a crossing shows and no `calm_ms` says so. For
   the Rift by reading: a dense cell index would make `page` linear
   (`cave.rs:339-362`), and it is the one place in this range where the
   generation of a page is logarithmic in the world.
