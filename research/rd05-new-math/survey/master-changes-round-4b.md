# What master brought into `poc_new_math_formula`: 5ca02fa1..1c926044

Read-only survey of the two merges made at the owner's request on
2026-12-26: the range `5ca02fa1..1c926044`, which is eight commits of
master — `957cd3ca` to `4fd8388f` through `92be0d92`, then `328a4ed7`
through `1c926044` — and two commits of the branch's own between the
merges, which touch no engine code. Method: `git log`, `git diff` and
`git merge-tree` over the range, restricted to the 166 files the ask
names; the touched files read at `1c926044`; ratios recomputed from
numbers the commits document. Nothing was built, run or measured in this
session: by the rules of this survey no cargo, no Godot and no script of
the repository was started. Three kinds of statement are kept apart: a
number **quoted** from a committed document, with its line; my arithmetic
on two such numbers, marked *derived*; and what is read from code,
marked *by reading*, which no table times. The earlier surveys of the
same kind are [round 3](master-changes-round-3.md),
[round 3b](master-changes-round-3b.md), [round 2](master-changes-round-2.md)
and [round 1](master-changes.md).

**The tree.** HEAD was `1c926044fa1179f7028ce40da015e34945db69ea` when the
reading began and when it ended; `git status --short` gave
` M research/rd05-new-math/facts/round-4.md` both times (the scenario's
file; not touched). Under `rust/`, `doc/` and `scripts/` the working
tree equals HEAD (`git diff --stat HEAD -- rust doc scripts` → nothing),
so every line below is a line of `1c926044`.

**Scope.** `git diff --name-only 5ca02fa1 1c926044 -- rust doc scripts`
→ 166 paths; `diff` of that list with the list of the ask, both sorted →
empty. The whole range is 188 files, +10 427 / −3023; the other 22 are
`.github/`, four root files and `research/`.

**Not read.** The bodies of the two lockfiles in the list
(`rust/fuzz/Cargo.lock`, `rust/standalone-world/Cargo.lock`): their added
package names only. Outside the list and not opened:
`research/f3-recovery/measurements.csv` and the READMEs of E5 and F1–F4
that the documents of the range cite. They hold the measured cost of the
castle's recovery by replay, which below is therefore given as code and
not as time.

## What came

### The range

| Commit | 2026-12-26, +0200 | Subject | Files, + / − | Engine code, main files |
| --- | --- | --- | --- | --- |
| `957cd3ca` | 01:03:25 | Recover the falling bridge on Jolt and share verified replay across worlds | 29, +1611 / −154 | `voxel-jolt/src/{checkpoint,lib}.rs`; new `bin/bridge_server.rs`, `bin/bridge_server/{geometry.json,session.rs}`, `bin/shared/rejoin.rs`; `bin/mine_server.rs`, `bin/mine_server/session.rs`, `bin/rift_server/region.rs` |
| `bec79e97` | 01:19:28 | Verify the standalone Rust world API and prepare compact castle saves for replay | 37, +1229 / −184 | `voxel-core/Cargo.toml`, `edition/voxel_tool{,_terrain}.rs`, `generators/noise.rs`, `examples/headless_server.rs`; `voxel-jolt/src/{checkpoint.rs,bin/castle_server/world.rs}`; `scripts/verify.sh`; new `standalone-world/` |
| `520658e1` | 02:10:15 | Replay committed castle commands and verify both recovery slots against Jolt | 23, +765 / −250 | `voxel-jolt/src/{checkpoint,town,town/rooms,town/support}.rs`, `bin/castle_server{.rs,/live.rs,/world.rs}`; `scripts/physics/{check_rooms,check_world}.py` |
| `b912eaec` | 10:36:55 | Measure long castle recovery and compare cold and shared replay | 16, +487 / −21 | `voxel-jolt/src/bin/castle_server{.rs,/live.rs,/world.rs}`; new `scripts/physics/measure_castle_recovery.py` |
| `ba93b975` | 10:52:28 | Verify compatible castle saves in one live Jolt replay | 15, +548 / −149 | `voxel-jolt/src/bin/castle_server/world.rs`; new `scripts/physics/check_castle_rejoin.py` |
| `a62d4f22` | 11:25:36 | Document the G–N engine proposal and material migration plan for review | 6, +224 / −2 | none under the list but `rust/docs/` |
| `4fd8388f` | 13:17:03 | Address review 01 across terrain, Godot bindings and native hosts | 102, +3545 / −1763 | core: `terrain/`, `tasks/`, `thread/`, `engine/`, `storage/`, `meshers/`, `streams/`, `edition/`, `modifiers/`, `generators/`, `io/`; binding: ten files under `src/`, `terrain.rs` not among them (`voxel_buffer.rs`, `voxel_tool.rs`, `instancer.rs`, `script_callbacks.rs`, …); `riven-host/`; `voxel-jolt/src/{lib,terrain}.rs` and its binaries; `scripts/` |
| `92be0d92` | 14:17:31 | Merge master into `poc_new_math_formula` at the owner's request, between the plan-wait and the physics baseline | 163, +8193 / −2303 | the first merge |
| `328a4ed7` | 13:53:36 | Address review 02 across terrain persistence, paging and Godot demos | 38, +2075 / −729 | core: `terrain/voxel_terrain_core{.rs,/tests.rs,/tracked_save.rs}`, `storage/voxel_data{,_map}.rs`, `meshers/builtin.rs`, `destruction/service/workers.rs`, `streams/region/region_file.rs`; binding: `terrain.rs`, `lod_terrain.rs`, `destruction.rs`, `instancer.rs`, `script_callbacks.rs`; the demo |
| `1c926044` | 14:36:47 | Merge master into `poc_new_math_formula` at the owner's request, the second time, before the physics baseline | 38, +2072 / −729 | the second merge |

`git rev-list --count 5ca02fa1..1c926044` → 12, `--no-merges` → 10. The
two that are not master's are `90e0b68d` (13:34:17,
`doc/source/api/class_reference.md`, +6 / −1) and `1644adb3` (14:17:33,
`research/rd05-new-math/facts/round-4.md`, +166), both the branch's own.
The counts of a row are the whole commit's (`git show --shortstat`); the
last column is a choice and not a list.

- **The paging and publication changes are the two reviews'**; the
  physics changes on the Jolt side are the five earlier commits' plus
  the staging order of review 01.
- **Which "master".** The tips merged are where the remote
  `refs/remotes/origin/master` stands (`328a4ed7`). The local
  `refs/heads/master` is `371572e3`, an ancestor of `328a4ed7`
  (`git merge-base --is-ancestor master 328a4ed7` → exit 0;
  `git rev-list --count 328a4ed7..master` → 0); it was not moved.
  `refs/remotes/origin/poc_new_math_formula` is at `1c926044`.
- **The merges are master's patch with twelve conflict hunks resolved in
  two hot files.** `git merge-tree 118c8d85 90e0b68d 4fd8388f` (the
  legacy form, which prints and writes nothing) lists nine files changed
  on both sides and conflict markers in two of them: six in
  `rust/voxel-core/src/tasks/threaded_task_runner.rs` and six in
  `rust/voxel-core/src/terrain/voxel_terrain_core.rs`. I read all
  twelve: each is the branch's instrumentation set against master's
  rewrite, and each is resolved by keeping both — the branch's
  `.with_task_times(…)` and its `SpanTimer` beside master's
  `.with_priority_viewers(…)` and its new worker loop. At HEAD both calls
  are there: side by side at `voxel_terrain_core.rs:8313-8314`,
  `:12392-12393` and `:17303-17304`, and with `.with_resident_world`
  between them at `:12258-12260` and `:16301-16303`; the loop at
  `threaded_task_runner.rs:1205-1274` carries the spans at `:1256`,
  `:1264`, `:1269-1271`. The second merge has five files
  changed on both sides and two conflict hunks, both in
  `doc/source/api/class_reference.md`. Of the files master touched, 154
  of 163 have master's blob after the first merge and 33 of 38 after the
  second (`git rev-parse <rev>:<path>` compared file by file); the others
  carry the branch's own code as well.
- **Master's verification is of its tip, not of the merge.** The counts
  in [REVIEW_01](../../../rust/docs/REVIEW_01.md) and
  [REVIEW_02](../../../rust/docs/REVIEW_02.md) were taken on `4fd8388f`
  and `328a4ed7`; no test was run on `92be0d92` or `1c926044` in this
  session, by its rules.

| Area, of the 166 files | Files | + / − |
| --- | ---: | ---: |
| `rust/voxel-core/src/terrain/` | 6 | +1143 / −357 |
| the rest of `rust/voxel-core/` (35 under `src/`, 2 tests, 1 manifest, 1 example) | 39 | +2018 / −1056 |
| `rust/voxel-gdext/src/` | 13 | +809 / −775 |
| `rust/voxel-gdext/` outside `src/` (the port manifest and ten smoke files) | 11 | +296 / −116 |
| `rust/voxel-jolt/` | 20 | +1937 / −383 |
| `rust/riven-host/` | 3 | +66 / −15 |
| `rust/scripts/` | 17 | +815 / −101 |
| `rust/demo/` | 14 | +388 / −89 |
| `rust/docs/` and `doc/` | 17 | +540 / −53 |
| `rust/standalone-world/`, `rust/tsan/`, `rust/fuzz/`, `rust/vendor/`, `rust/Cargo.toml` | 26 | +977 / −29 |

(`git diff --numstat 5ca02fa1 1c926044 -- rust doc scripts`, summed by
path; the rows add to 166 files, +8989 and −2974.)

### 1. Paging: a step of the viewer, and the order of the queue

**The fixed-LOD walk visits only what enters and leaves.** The draft of a
fixed-LOD transaction used to walk every cell of the viewer's old box and
every cell of its new box and add a delta to each; now it walks the
slabs of each that the other does not retain
(`voxel_terrain_core.rs:6417`, `:6460`; the iterator `difference_slabs`
at `:18233-18298`), and a change of demand adds its delta to the overlap
alone (`:6471-6472`). The variable-LOD path keeps its slabs and loses
the vector they were collected in (`:15202-15233`). Review 02 counts what
this took off one step: the table under *What it costs*.

**Viewers keep their identity.** A `VoxelViewer` takes its id once, from
an atomic counter, and never again ("Never narrow a Godot instance ID or
reuse a paging identity after a viewer has been removed",
`rust/voxel-gdext/src/terrain.rs:6030-6038`); before, ids were 1, 2, 3…
in child order at every frame, so removing the first viewer renamed the
second and the core saw a viewer it had never held.

**The terrain keeps the children paging uses.** `TerrainChildren`
(`terrain.rs:1136-1211`) is filled by `child_entered_tree` and
`child_exiting_tree` and holds the viewers and the instancers; meshes
stay direct children and are not in either map (`:1140-1142`).
`VoxelTerrain::process` takes its viewers from it (`:2059-2060`), the
instancer takes the same list (`rust/voxel-gdext/src/instancer.rs:2026-2050`),
and so does the LOD terrain (`rust/voxel-gdext/src/lod_terrain.rs:873-886`).
Before, each frame cast every child of the terrain — every mesh block
among them — to `VoxelViewer`.

**Loads and meshes are ordered by the committed position of the
viewers.** The core owns one `PriorityViewersData`
(`engine/priority_dependency.rs:16-95`; `voxel_terrain_core.rs:3453`),
written when a transaction commits (`:10842`); every load and mesh task
is given it (`mesh_block_task.rs:504-512`;
`voxel_terrain_core.rs:18809-18814`, `:8313`, `:8401`, `:12258`, `:12392`,
`:16301`, `:17303`) and computes its priority from the nearest viewer at
the block's centre (`priority_dependency.rs:113-126`, `:140-166`;
`mesh_block_task.rs:706-711`; `voxel_terrain_core.rs:18941-18946`).

**The pool wakes once and sorts outside the lock.** The semaphore of the
runner is replaced by a version counter and a condition variable
(`threaded_task_runner.rs:717-745`): a publication makes one
notification where it posted one permit a task (`:98-99`, `:195-205`).
One worker detaches the queue, gives the new tasks their priority before
their first pick, and re-evaluates the rest only when the period of 32 ms
has elapsed (`:53`, `:1223-1253`, `:1331-1392`); it then takes a task
before another refresh may begin. A worker is counted by a guard that
also counts it off on unwind (`:1190-1203`), a resize happens under one
lock (`:297-329`), and a pool of zero threads keeps its queue until an
explicit persistence drains it with one temporary worker
(`voxel_terrain_core.rs:14226-14238`).

**One lookup where there were three.** `VoxelDataMap` sets a block
through one `Entry` (`storage/voxel_data_map.rs:212-231`, `:637`) where
it looked the key up, inserted and looked it up again; the fixed-LOD
draft finds a resident dirty block by a hash index
(`voxel_terrain_core.rs:6555-6560`, `:6593`, `:6745-6757`) where it
scanned `data_snapshots` and `data_operations` with `find`; the dirty
copies are taken in one walk of each LOD's map, its read guard released
after the walk (`storage/voxel_data.rs:3012`, `:3052`); a refresh visits
its targets and not the dense box a coarse target expands to
(`voxel_data.rs:2076-2092`); an edit invalidates the smaller of the box's
cells and the resident map (`voxel_terrain_core.rs:5325-5348`); and a
spatial guard releases its own slot in constant time where it scanned the
slots for its bounds (`thread/mod.rs:608-628`).

**A refresh probe runs on a worker.** `try_refresh_generated_area` on a
stream of the filesystem hands its stream lookups to `RefreshProbeTask`
on the serial lane — one probe at a time, of at most 8 blocks
(`voxel_terrain_core.rs:4198-4241`, `:13713`), each a whole
`load_voxel_block` into a scratch buffer, a failed lookup counting as
stored (`:18742-18751`) — and the owner checks each entry's target and
revision again before it applies anything (`:4294-4301`). On a memory
stream the refresh stays on the main thread: up to four slices of 8
blocks under the old 3 ms budget (`:13715-13718`).

**Replication scans less.** The server rescans LOD 0 when an edited
payload changes and not when a viewer count or a save does
(`storage/voxel_data_map.rs:23`, `:57-62`; `terrain/replication.rs:1051`),
and the client's catch-up compares decoded bytes, so another envelope of
the same block is a hit (`replication.rs:1424-1435`).

### 2. Publication: what waits for what, and what a save costs

**An edit waits for topology only when it would remove what the topology
needs.** Before the range `holds_back`
(`terrain/publication_gate.rs:239-280`) kept an edit's mesh behind the
events of its own block and behind nothing else: a
`RenderTopologyChanged` event has no block of its own (`:211-221`), so
it held no edit, and the edit's mesh went ahead of the topology of its
block. Now such an event holds the edit only if the mesh the edit brings
would leave the block without the visual or the collision payload that
the event activates, masks or deactivates (`:248-270`). A mesh that
still supplies the payload goes ahead; an edit that is not an updated
mesh — a block that becomes empty — waits for any topology that touches
its block. For the other events of its block the rule is as before
(`:271-277`). Two tests pin it
(`an_edit_waits_for_its_topology_and_then_passes_unrelated_stream_events`,
`an_edit_that_replaces_visual_geometry_can_show_before_its_topology`).
A blanket barrier was tried and rejected: it "delayed the smoke fixture
from one update to 110" (`rust/docs/REVIEW_01.md:48-49`).

**Transition cells share their seam vertices.** `build_face`
(`meshers/transvoxel/transition.rs:251`, reached through
`build_transition_mesh_with_textures` at `:240-249`) keys the reuse
cache by cell and not by sample — its grid is now
`(without_padding / 2)²` where it was the padded face whole
(`:292-294`) — and reuses a neighbour's vertex when the packed material
and the LOD border mask agree (`:556-570`). The golden counts changed
with it: `rust/voxel-core/tests/parity_suite.rs:842-890`.

**A uniform block makes no mesh.** `CubesMesher` returns its empty
material slots for a uniform type channel and borrows the palette
(`meshers/builtin.rs:719-728`, `:737`); `BlockyMesher` skips the dense
id buffer and the occlusion walk for uniform air (`:1010-1024`).

**Less allocation on the way to a block.** The graph's slice outputs
reuse their capacity instead of a vector a slice
(`rust/voxel-core/src/generators/graph/runtime.rs:2887-2901`, called per
section at `rust/voxel-core/src/generators/graph/generator_graph.rs:629`);
a zstd block decodes into the destination and not into a scratch vector
(`streams/compressed_data.rs:213-221`); a buffer operation copies its
source only when the source is itself (`rust/voxel-gdext/src/voxel_buffer.rs:1526-1545`);
decode limits charge dense bytes as they are read and nothing for a
uniform channel (`streams/block_serializer.rs:400-405`).

**A journal phase is synced.** `StdVoxelFile::flush` is `sync_data`
(`io/voxel_file.rs:169-171`), where master's own comment, removed in the
range, said it "Hands the bytes to the system, and no more"; a
publication syncs the directory after its rename, best effort on Unix
(`:120-127`).

**A failed shutdown is a state and not a wedge.** Both terrain nodes
expose `shutdown_and_flush()` and keep their core while it fails
(`rust/voxel-gdext/src/terrain.rs:3764-3777`, `:1669`;
`lod_terrain.rs:150`); the first uncertain write is reported and can be
resolved by a ticket tied to one attempt (`terrain.rs:3740-3762`;
`voxel_terrain_core.rs:14243`, `:14341`); a script stream must implement
`_save_voxel_block` and may confirm through `_flush() -> bool`
(`rust/voxel-gdext/src/script_callbacks.rs:594-636`). The demo exits
through them (`rust/demo/world.gd:66`, `:616`, `:625`).

### 3. Destruction physics: recovery by replay, and the order of a swap

**Recovery replays instead of loading cold.** `Checkpoint::replay_verified`
(`rust/voxel-jolt/src/checkpoint.rs:228-256`) advances a private world
from a trusted base one fixed step at a time, with the inputs the owner
supplies, checks the clock after each step, and returns the solver with
its warm contacts only when the whole checkpoint, the game payload
included, matches the durable target. A static checkpoint keeps the
tick-zero seed (`:43`, `:58-95`), and `with_static` pairs a compact state
with its geometry before either a restore or a replay (`:282`). The
castle loader orders the two slots by tick, verifies the older and
continues with the same solver through the newer
(`rust/voxel-jolt/src/bin/castle_server/world.rs:221-300`, `:263`),
rebuilds the earlier state when the second check fails, and has a
diagnostic that measures both ways without publishing (`probe_replay`,
`:662`). Every accepted command is journaled with its tick
(`bin/castle_server/live.rs:382`, `:461`, `:1087`;
`world.rs:330-336`, `:442`); a command forces a commit on the next step
(`rust/docs/LIVE_CASTLE.md:51-53`). The mine, the Rift and the new bridge
server use the same helper (`bin/mine_server/session.rs`,
`bin/rift_server/region.rs`, `bin/bridge_server/session.rs:228`), and
`Town` is silent while it replays (`town.rs:5-10`). Parsing is bounded:
at most 64 commands a poll, and a peer is dropped at 16 rejections in a
second (`live.rs:27-31`).

**The server stages, then retires, then adds.** `Server::replace` creates
the bodies detached, retires the old ones, and adds the new only then,
"so it cannot wake fresh sleeping bodies", and one that was asleep
without activation (`rust/voxel-jolt/src/lib.rs:239-243`); a refused
retirement releases what was staged (`:221-265`, `:277-288`). A terrain
body is added with `Activation::DontActivate` (`:291-345`,
`:311`, `:320-321`); a compound gets its centre and its diagonal inertia
from its collision geometry (`fit_compound_mass`, `:95-112`); a member's
pose is validated before it reaches Jolt. A terrain cooked to empty keeps
its record revision, so a bridge can be reattached while no collider is
there (`rust/voxel-jolt/src/terrain.rs:52`;
`rust/voxel-core/src/terrain/collision_sync.rs:30`).

**A refused cut keeps its batch.** `Workers::submit_owned` returns the
input it was given (`destruction/service/workers.rs:152-185`), and the
volume's reduction puts it back and reports `failed`, `done` false and
no bytes (`rust/voxel-gdext/src/destruction.rs:184-200`, `:1808-1812`).
Before, the batch was taken and lost, and the tiles were built again.

**The host copies a frame only when it saves** (`rust/riven-host/src/gpu.rs:479`)
and skips the draw of an empty water range (`:27`, `:343`); a checkpoint
takes a file lock (`rust/riven-host/src/checkpoint.rs:103`) and a save
syncs its directory (`rust/riven-host/src/wall.rs:216`).

**A ray walks the grid in doubles** (`edition/raycast.rs:41-95`) and a
brush reports the error of its publication (`edition/voxel_tool_terrain.rs:96`).

### 4. The gate, the dependencies and the demo

- `scripts/verify.sh` runs the three independent packages —
  `standalone-world`, `riven-host`, `voxel-jolt` — with their own fmt,
  test and Clippy (`rust/scripts/verify.sh:116-124`), names the members
  of the workspace for `fmt` instead of `--all` (`:116`), builds locked
  (`:134`), runs TSan on the host with one test thread (`:170`) and
  audits five lockfiles (`:185-189`).
- The core depends on the vendored FastNoiseLite by path
  (`rust/voxel-core/Cargo.toml:30`; `rust/Cargo.toml:3`), so a consumer
  in another workspace gets the kernel of the C++ and not the copy of
  the registry. Its configuration types are re-exported
  (`generators/noise.rs`).
- The core forbids unsafe code (`rust/voxel-core/src/lib.rs:13`), and
  the compact graph import moved from the binding to the core
  (`generators/graph/json.rs:13`, `:142`); the binding has its own unwrap
  baseline (`rust/scripts/unwrap_gdext_baseline.json`; the core's went
  from 43 to 34 in `storage`, 7 to 4 in `tasks`, 91 to 90 in `terrain`).
- Ten fuzz targets where there were five; `rust/standalone-world/` edits
  and reopens a world through the public API.
- One automatic profile for the three scenes: the desktop is classified
  by CPU, memory and adapter (`rust/demo/quality.gd:132-138`); low and
  medium share four levels and a 128-voxel request
  (`rust/demo/README.md:478-481`).

## What it costs

### The numbers the commits carry

| What was measured | Before | After | Source | What it is not |
| --- | ---: | ---: | --- | --- |
| Block snapshot reads of the fixed-LOD transaction for one 16-voxel step along X, visuals and collisions on, view distance 128 | 6,156 | 648 | `rust/docs/REVIEW_02.md:36-46` | frame time: "These counts describe map accesses" |
| The same at 256 | 40,460 | 2,312 | same | same |
| Seam vertices of the half-space fixture | 120 | 84 | `rust/voxel-core/tests/parity_suite.rs:878-890`; `rust/docs/REVIEW_01.md:24-33` | "This fixture measures vertex count only. There is no general factor-of-two or frame-time claim." |
| Vertices of that LOD mesh; its triangles | 796; 72 + 338 | 760; 72 + 338 | `parity_suite.rs:871-890` | any other mesh |
| One mesh block on macOS arm64, 100 samples: `block_task/single/sphere_16`, the two columns being its two inputs — padding generated, then resident halo — on one mesher | 32.724 µs | 24.411 µs | `rust/docs/REVIEW_02.md:48-59` | a version against a version: "It does not measure a code speedup" |
| `graph/parts`: `row_16`, `noise3d_16`, the lane case | — | 8.966 µs for 2 rows; 50.372 µs for 16; 62.515 µs for 16 | `rust/docs/REVIEW_02.md:61-64` | "Their raw times cover different work" |
| Rockfall, final displacement in metres of one route: previous demo ZIP vs updated project, three runs each | 0.184, 1.256, 0.627 | 2.437, 2.057, 2.797 (cascade 1.886) | `rust/docs/REVIEW_02.md:99-111` | an effect of the patch: "These trials cannot attribute a change in physics to the patch" |
| A blanket barrier of edits behind topology | 1 update | 110 updates | `rust/docs/REVIEW_01.md:48-49` | kept: rejected |
| Tests master ran on its tip | — | workspace 3,466 (default) and 3,469 (all features); 481 Python; Godot 4.8 headless 20 checks, 21 with script callbacks; on `4fd8388f` also standalone 2, host 14, Jolt 66 | `rust/docs/REVIEW_02.md:66-73`; `rust/docs/REVIEW_01.md:95-106` | the merged tree: not run here |

*Derived*, on those numbers:

- The step's reads fell to 10.5 % of what they were at 128 (9.5 times
  fewer) and to 5.7 % at 256 (17.5 times). By the code, a step of one
  block along an axis walks `2·s³` cells before and `2·s²` after, with
  `s` the box's side in blocks: 8,192 → 512 at `s = 16`, 65,536 → 2,048
  at `s = 32`, a ratio of `s` in both. Those are cells of the walk; the
  review's numbers are map accesses of the whole transaction, another
  thing, and the two are not set against each other.
- The seam keeps 70 % of its vertices and the LOD mesh 95.5 %; at 40
  bytes a vertex in draw order — 8,640 B over 72 triangles, the review's
  two numbers — that is 1,440 B less on that seam.
- The halo costs 74.6 % of the generated padding on macOS. On this
  machine the round's own rows say the same in direction:
  `block_task/single/sphere_16` 42.509 µs against `sphere_16_halo`
  29.109 µs, 31.5 % less ([`research/rd05-new-math/README.md:643-644`](../README.md)).
- Per row on macOS the graph's noise case is 3.15 µs, the lane case
  3.91 µs and the row case 4.48 µs. The review's caution is kept: the
  raw times cover different work.

### Paging, by reading

- **The step of the viewer is cheaper by what it no longer touches.**
  The walk is on the main thread, inside `try_process`, once a frame the
  viewer moves. What it costs now is two slabs and their hash entries;
  what it freed is the cube around them. The counts above are accesses
  and not time, and the branch's own counters — `publish_usec_op`,
  `publish_usec_upload`, the thread times — are where the time would
  show on K; none was read here.
- **The queue's order changed, and that is a price of its own.** Before
  the range every load and every mesh task carried one priority,
  `(0, 0, 10, 0)`, and equal tasks ran oldest first
  (`threaded_task_runner.rs:1376`, `:1426`). Now a paging task is
  `(band0, band1, 10, 0)`: `band1 = MAX_LOD − lod`, so the finer level
  first, and `band0 = 255 − (distance >> (4 + lod))`, so the nearer block
  first, in steps of 16·2^`lod` voxels (`engine/priority_dependency.rs:140-155`;
  the bands order as band3, band2, band1, band0,
  `rust/voxel-core/src/tasks/task_priority.rs:5-7`). Two consequences by
  reading. (i) A level is worth more than distance: every mesh of LOD 0
  in the queue goes before any of LOD 1, however far. (ii) `priority()`
  folds over every viewer under a read lock
  (`priority_dependency.rs:180-190`); it runs for each new task once and
  for the whole queue when the 32 ms period elapses — where before every
  ingress re-ran it over the whole queue (`tasks_sorted`, a field the
  range removed). Saves keep band 3 (`save_block_data_task.rs:421-423`;
  `constants/mod.rs:38`, `:41`) and paging has it set to 0
  (`priority_dependency.rs:164`): under load, a save goes before any
  load or mesh.
- **A wake is one where it was one a task.** A batch published one
  permit per task and each refresh one more per runnable task; both are
  one notification now (`threaded_task_runner.rs:195-205`, `:1389-1390`),
  and one notification is a `notify_all` on the workers' one condition
  variable (`:734-738`, `:1270`): every parked worker wakes; how many
  wake to find nothing is not counted.
- **The frame no longer casts the meshes to viewers.** The gain is one
  `try_cast` per child of the terrain per frame on the main thread — one
  per mesh block. It is not timed.
- **A postponed task wakes no worker** (`threaded_task_runner.rs:1507-1520`):
  the worker that postponed it picks it again at its next pick — at once
  when nothing else is queued, else every second pick (`:1394-1422`) —
  so the spin it always was is unchanged; I found no
  other producer of a postponed task than the terrain's load
  (`voxel_terrain_core.rs:18845`, `:18862`, `:18884`).
- **The refresh probe has no priority of its own**, so it takes the
  trait's `TaskPriority::max()` (`rust/voxel-core/src/tasks/threaded_task.rs:293-295`)
  and runs ahead of saves on the serial lane. It is bounded — at most 8
  block loads a probe (`voxel_terrain_core.rs:13713`, `:4212`) — but each
  is a load from the stream, on the lane the saves and the checkpoint
  use.
- **A terrain with a modifier stack clones the list for every block it
  generates** (`rust/voxel-core/src/modifiers/stack.rs:437`): one vector
  and one reference count a modifier, that the hint and the writes may
  read one snapshot. A terrain without modifiers does not go through
  `ModifierGenerator` and pays nothing.
- **The pool's size is the engine's, re-read every tick**
  (`voxel_terrain_core.rs:5736-5748`, `:13825-13827`): a core told a count
  directly is set back at its next `process_tick`. The demo and the
  stream probe go through `VoxelEngine.set_thread_count`
  (`rust/demo/world.gd:108`, `rust/demo/tools/stream_probe.gd:324`), which
  stands; a bench or probe that calls `set_task_thread_count` on a paging
  core and then `try_process` does not get the count it asked for. Each
  terrain has a pool of its own and the automatic count is cached for the
  process (`doc/source/terrain_setup.md:270-274`).

### Publication, by reading

- **A saved block syncs twice.** One save of a block in a region file is
  two journal phases and each ends in `flush()`
  (`rust/voxel-core/src/streams/region/region_file.rs:1256-1258`,
  `:1265-1274`); since the range each is `sync_data`
  (`io/voxel_file.rs:169-171`). The public `flush` of the file is a third
  (`streams/region/region_file.rs:1366-1372`). Before, a phase ended in
  `File::flush`, which hands the bytes to the system. Saves run on the
  serial lane
  (`save_block_data_task.rs:91`, `:509`;
  `streams/flush_voxel_stream_task.rs:150`), and the checkpoint too
  (`voxel_terrain_core.rs:9149`). So on a stroke that edits N blocks the
  serial lane spends 2N device syncs before the next checkpoint or probe
  can run; loads and meshes are parallel and are not held
  (`voxel_terrain_core.rs:8317`, `:8406`). What a sync costs on K, on the
  A16 or on this machine was not measured here.
- **The hold on an edit is new in one case and bounded in the other.**
  An edit whose mesh would empty a payload that a waiting topology of its
  block needs now waits for it, where before it went ahead of that
  topology; one that keeps the payload does not wait, where the blanket
  barrier would have held it 110 updates for one. For the other events
  of its block the rule is as before. By the two tests, not by a time.
- **A seam is a third lighter to upload and to hold**, by the fixture;
  on a variable-LOD flight the seams are where the transition meshes are.
  How many of K's meshes are transition meshes I did not count.
- **Less copying**: the graph's outputs, a zstd block, a tool that reads
  its own buffer. Each is one allocation a call.
- **More allocation in one place**: an instance block now decodes into a
  fresh structure and swaps it in at the end
  (`rust/voxel-core/src/streams/instance_data.rs:253`, `:323`), so a
  malformed input leaves the destination as it was, and a good one no
  longer reuses the destination's capacity.

### Physics, by reading

- **A recovery is a replay: its price is the distance between the base
  and the target.** `replay_verified` steps every tick from the base to
  the target (`rust/voxel-jolt/src/checkpoint.rs:245-251`), one fixed
  step of the whole world at a time, then verifies once. The castle's
  long-session capture goes out to tick 23,250
  (`rust/scripts/physics/measure_castle_recovery.py:18`) at 60 ticks a
  second (`rust/voxel-jolt/src/lib.rs:17`, `:398`;
  `rust/docs/LIVE_CASTLE.md:41`) — 387 s of simulated time; a shared
  replay pays only the suffix after the older slot, a cold-compatible one
  the whole way from zero
  (`rust/voxel-jolt/src/bin/castle_server/world.rs:263-300`, `:662`). The
  driver reads `step_us` and `verify_us` of each `REPLAY` line and
  `read_us`, `setup_us` of each
  `VERIFIED` (`measure_castle_recovery.py:86-112`); its tables are
  outside the list and were not read, so no time is quoted. What is
  known from the list: the clients of the Godot castle must each be
  acknowledged by the replacement within four seconds of the kill
  (`rust/scripts/physics/check_castle_rejoin.py:57-69`), and a command
  costs a commit on the next step (`rust/docs/LIVE_CASTLE.md:51-53`).
- **The demo's debris does not repeat itself.** One route, one script,
  fresh saves, 60 fixed frames a second: 0.184, 1.256 and 0.627 m in one
  build, 2.437, 2.057 and 2.797 m in another
  (`rust/docs/REVIEW_02.md:99-111`), and "The previous ZIP also fails
  intermittently". Where the variation enters I did not find: by reading
  only, it is not in the Jolt servers, which compare their decoded frames
  byte for byte with an uninterrupted run
  (`rust/scripts/physics/bridge_rejoin_report.py:22-23`, `:67`;
  `rust/scripts/physics/check_rooms.py:137-139`).
- **The cut's reduction is one job on a pool of one to four.**
  `Workers` takes `thread_count().clamp(1, 4)` threads
  (`rust/voxel-gdext/src/destruction.rs:167`), at most 32 jobs and 256 MiB
  waiting (`destruction/service/workers.rs:9-10`), and a reduction is one
  closure over the batch (`rust/voxel-gdext/src/destruction.rs:188`)
  whose loop is tile by tile
  (`rust/voxel-core/src/destruction/publication.rs:76-84`). It looks
  like parallelism left on the table; round 3's reading has the cut's own
  Rust work at
  10–66 µs ([round 3b](master-changes-round-3b.md), idea 3), so it is not
  where K's time is, and by the strand's rule it is no candidate without
  a number.
- **A swap that does not wake.** The server adds its bodies after
  retirement and its terrain without activation
  (`rust/voxel-jolt/src/lib.rs:257-265`, `:320-321`). What Jolt does to a
  sleeping body when the body under it is removed and another is added is
  Jolt's, and I did not read it; the comment says what master intended.
- **A refused cut is no longer built twice**
  (`rust/voxel-gdext/src/destruction.rs:184-200`): a saving where the queue
  was full, and nowhere else.

### Checks

Run in this session, all read-only; copies of the diff and two throwaway
scripts — one listing, one checking the citations of this note — were
kept in a private directory under `/tmp`, outside the repository.

- `git status --short`, `git rev-parse --abbrev-ref HEAD`,
  `git rev-parse HEAD`, at the start and at the end.
- `git log --oneline -12`; `git log -1 --format='%H %P%n%s'` of the two
  merges; `git rev-list --count 5ca02fa1..1c926044` and with
  `--no-merges`; `git merge-base 90e0b68d 4fd8388f` → `118c8d85…`,
  `git merge-base 1644adb3 328a4ed7` → `4fd8388f…`;
  `git for-each-ref` on `refs/heads/master` and `refs/remotes/*`;
  `git merge-base --is-ancestor master 328a4ed7` → exit 0;
  `git rev-list --count 328a4ed7..master` → 0.
- `git diff --name-only 5ca02fa1 1c926044 -- rust doc scripts` → 166;
  `diff` of it with the ask's list → empty; `git diff --shortstat`,
  `--stat`, `--numstat` of the range, whole and by area.
- The full `git diff 5ca02fa1 1c926044` of thirteen groups of paths —
  17,643 lines — read whole, but the bodies of the two lockfiles.
- `git show --stat` and `--name-status -- rust doc scripts` of the eight
  commits of master; `git show --stat` of the branch's two;
  `git ls-tree` of `rust/fuzz/fuzz_targets/` at both ends of the range.
- `git diff --shortstat 118c8d85 4fd8388f` against
  `git diff --shortstat 90e0b68d 92be0d92`, and `4fd8388f 328a4ed7`
  against `1644adb3 1c926044`; a blob comparison of every file master
  touched, `git rev-parse <rev>:<path>` against `<merge>:<path>`.
- `git merge-tree 118c8d85 90e0b68d 4fd8388f` and
  `git merge-tree 4fd8388f 1644adb3 328a4ed7`, the twelve and the two
  conflict hunks printed and read; `comm` of the two sides' changed
  files.
- `git diff --stat 328a4ed7 1c926044 -- rust doc scripts` → 20 files:
  what the branch has that master has not.
- `grep -n` and `sed -n` for the line of every function, test and
  document cited, at HEAD; `python3 -I -c` for the ratios marked
  *derived*.

Not run, by the rules of this survey: `scripts/verify.sh` and every
command it names — the workspace tests, Clippy, the three independent
packages, the Python tests, the smoke driver, TSan, the audits — and the
drivers of the physics (`measure_castle_recovery.py`,
`check_castle_rejoin.py`, `bridge_rejoin.py`). No frame, no update, no
sync and no replay was timed; the share of K's mesh tasks that find their
halo resident, the count of device syncs in a stroke, the number of
debris bodies a collider swap wakes and the span of a castle replay in
which every body is asleep are in no counter I read.

## Ideas

For "more voxels per frame on a weak machine" (1–3) and for a fast,
many-threaded physics of destruction (4–5), in the order of the evidence.

1. **A halo that is already there is a quarter of a mesh task: let the
   order find it, and count it first.** Two benches on two machines say
   the same: a block whose halo is resident meshes in 74.6 % of the time
   of one whose padding is generated (`rust/docs/REVIEW_02.md:48-59`),
   68.5 % on this machine by the round's own rows
   ([`research/rd05-new-math/README.md:643-644`](../README.md)). Master
   made the queue's order depend on the viewer
   (`mesh_block_task.rs:706-711`), which is what an order can do on K,
   where the queue outlives the frame. Three steps, each cheap. (a) One
   counter in the mesh task: how many of the halo blocks a task copied
   and how many it generated — the generating half is
   `generate_missing_voxel_regions` (`mesh_block_task.rs:1136`). On K's
   arrival and teleport, that share says what any order can reach.
   (b) A switch that pins a paging task's `band0` and `band1` to zero —
   master's old order, oldest first, which is still what a task built
   without the viewers' data takes (`mesh_block_task.rs:706-711`;
   `voxel_terrain_core.rs:18941-18946`) — so that nearer-first is read
   against it in one binary: time to calm, frames over 18 and 25 ms,
   `stream_starved_updates`. The same switch carries the other reading of
   the bands, that a level is worth more than distance
   (`priority_dependency.rs:147-149`): the coarse ring, cheap and wide,
   could be let ahead of the fine one at an arrival. (c) If the share of
   (a) is low and the pool is K's bottleneck, one bit more in the
   priority — the halo resident — so that a task which must generate its
   padding waits for one that need not. The bit has to be read before
   the task runs, one lookup a halo block in the data map, at a price I
   did not measure. The bound is the bench's quarter, and a bench row
   is a screen and not the verdict ([round 3b](master-changes-round-3b.md),
   idea 5).
2. **Two device syncs a saved block, ahead of every load and mesh: count
   them, then buy them back by the batch.** A save is two journal phases
   and each is now `sync_data`
   (`rust/voxel-core/src/streams/region/region_file.rs:1256-1274`;
   `io/voxel_file.rs:169-171`); saves run on the serial lane with band 3
   and paging has none (`save_block_data_task.rs:421-423`;
   `priority_dependency.rs:164`). On a stroke of N blocks that is 2N syncs
   that no mesh waits for and the next checkpoint does. First the
   number, as the rule asks: a count of syncs and their nanoseconds in an
   update, beside `publish_usec_*` in the stream probe, on K and on the
   Android stand. If a stroke's saves are on the frame's chain, two ways
   are open and the choice is the owner's, for the sync is a decision
   master took on purpose (`rust/docs/REVIEW_01.md:50-55`;
   `rust/docs/REVIEW_02.md:14`): one sync after the journals of a batch
   and one after their commits, each block keeping the undo record the
   region's tests pin
   (`same_size_neighbor_must_not_erase_the_only_undo_for_a_lost_slot`,
   `rust/voxel-core/src/streams/region/region_file.rs:4241`, added in
   the range); or, for an interactive session, the saves of a stroke
   held until the stroke pauses.
3. **The main thread's copy is named and not measured: a packed path
   from the mesher to Godot.** Review 02 kept the upload snapshots and
   said why: "The binding converts core vectors and attributes into Godot
   types. Unique ownership alone cannot transfer those typed buffers. A
   direct packed-array path remains a separate measured change."
   (`rust/docs/REVIEW_02.md:25`.) Publication is on the main thread of
   the update — 2.8–8.8 ms a page on the A16, by round 3's reading
   ([round 3b](master-changes-round-3b.md), idea 3) — and the range's own
   savings are of this shape elsewhere — a source copied only when it is
   the destination (`rust/voxel-gdext/src/voxel_buffer.rs:1526-1545`), a
   slice's output kept
   (`rust/voxel-core/src/generators/graph/runtime.rs:2887-2901`). Two
   steps. (a) One counter around the conversion of an upload in the
   binding, split from the upload itself, read on K: the share of
   `publish_usec_upload`. (b) If it is the tail,
   the mesher emits its streams in the byte layout Godot takes for a
   surface, and the binding hands them over as bytes. Whether Godot's
   `mesh_add_surface_from_arrays` accepts a stream as bytes I did not
   verify here; that is the first question of (b), and the second is the
   boundary — the core stays without Godot, as the conventions require.
4. **A fall that does not repeat cannot be made faster: a digest a tick,
   before `to_idle_ms`.** The same route gives 0.184 m in one run and
   2.797 m in another of the same build (`rust/docs/REVIEW_02.md:99-111`),
   and the strand's rule accepts a candidate when "the outcome is the
   same" while "No code compares the bodies, the fall or the rest of a
   candidate with those of the base"
   ([`research/rd05-new-math/README.md:1858-1865`](../README.md)). The
   session holds when the first and the last flight of one cell agree
   within 10 % on two times, `first_motion_ms` and `to_idle_ms`
   ([`research/rd05-new-math/README.md:1798-1802`](../README.md)); what
   the two falls did is not in that check. Master's own physics
   experiments are compared by digests of decoded frames against the
   uninterrupted run
   (`rust/scripts/physics/bridge_rejoin_report.py:22-23`, `:67`;
   `rust/scripts/physics/check_rooms.py:137-139`). So the probe of the
   strand writes, for each physics tick, a hash of the debris — their
   count and their poses at a stated precision — into `facts/round-4/`;
   the first and the last series of the base cell are compared by their
   first divergent tick. If the base diverges from itself, that tick
   says where to look — the tick the cut lands in against the physics
   tick, or the workers of the physics — and a candidate is read on the
   same fall or not at all.
5. **What sleeps costs nothing: keep it asleep, and skip it in a
   replay.** On the server master keeps a swap from waking a sleeper
   (`rust/voxel-jolt/src/lib.rs:239-243`, `:257-265`, `:320-321`), and the
   strand's `to_idle_ms` ends when the last body sleeps
   ([`research/rd05-new-math/README.md:1779-1781`](../README.md)). Two
   readings, one on each side of the demo. (a) In the probe: the debris
   awake just before and just after each collider a stroke installs and
   each terrain collider a remesh replaces. A body at rest outside the
   cut that wakes there is work the collapse did not need; what Godot's
   physics server does to a sleeping body whose ground is replaced I did
   not read. (b) In the castle's loader: the span of a replay in which
   every body is asleep. `replay_verified` steps every tick
   (`rust/voxel-jolt/src/checkpoint.rs:245-251`), and the snapshots
   already carry each body's `sleeping`
   (`measure_castle_recovery.py:119-120`). If the asleep span is most of a
   long session, a replay may step to the end of it instead of through
   it — and still stop at every journaled command, which is queued at
   its own tick (`rust/voxel-jolt/src/bin/castle_server/live.rs:1120-1127`)
   — and the comparison master already has, the byte for byte check
   against the durable target, is the test that it was right.

**A note for the baseline, not an idea.** The physics strand measures its
base on this tree, after both merges. Twelve hunks of the two hot files
were resolved by hand in the first merge, all "keep both"; master's counts
are for its tip. The base is well taken here and would not have been the
same on `5ca02fa1`: the queue's order, the sync of a save and the step of
a viewer all changed under it.
