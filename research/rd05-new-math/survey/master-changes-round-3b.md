# What master brought into `poc_new_math_formula`: af2bd535..8fc8e7bb

Read-only survey of the second merge of the round: the range
`af2bd535..8fc8e7bb`, which is two commits of master and the merge. Method:
`git log` / `git diff` over the range, the touched files read at
`8fc8e7bb`, and sums and medians recomputed from the CSV tables the commits
add. Nothing was built, run or measured in this session: by the rules of
this survey no cargo, Godot or repository script was started. Every number
below is either quoted from a committed table or recomputed from one by a
command listed under *What it costs → Checks*. What is only read from code
is marked *by reading*; what is my arithmetic on two numbers of the record
is marked *derived*. The survey of the first merge of the round is
[master-changes-round-3.md](master-changes-round-3.md); the earlier ones are
[master-changes-round-2.md](master-changes-round-2.md) and
[master-changes.md](master-changes.md).

**The tree moved while this was read.** HEAD was `8fc8e7bb` when the
reading began. A third merge (`10c8f1f`, master's `50b80e6`) and `1857329`
landed before it ended; HEAD is `1857329` now. They change no Rust source,
no scene or script of the demo, and none of the code files cited below
(`git diff --name-only 8fc8e7bb HEAD` → 67 files: all under `doc/`, the
root, `research/` and the documentation of `rust/`, beside two new Python
files under `rust/scripts/`, `rollin_chart.py` and its test). Line numbers below are
those of `8fc8e7bb`; for every file under `rust/` they are those of
`1857329` as well. `50b80e6` is outside the range named and is not surveyed
here: its one paragraph on costs repeats the C6 table
(`doc/source/performance.md`). The scenario's own entry on it is in
[facts/round-3.md](../facts/round-3.md).

## What came

### The range

A true merge. `git rev-list --parents -n 1 8fc8e7bb` gives the parents
`af2bd535…` (the branch) and `8685a24e…` (the tip that was merged);
`git merge-base af2bd535 8685a24` → `cd4acb11…`, the tip of the first merge
of the round. `git rev-list --count af2bd535..8fc8e7bb` → `3`, `--no-merges`
→ `2`. `git merge-base --is-ancestor 8685a24 HEAD` → exit 0.

**The merge is master's patch, verbatim.** `git diff cd4acb1 8685a24` and
`git diff af2bd535 8fc8e7bb` both give "54 files changed, 2348
insertions(+), 106 deletions(-)", and the two patches differ only in three
hunk headers and one context line of `research/README.md`, where the branch
has its own row (`diff` of the two with the `index` lines removed). Every
file master's two commits touched has in the merge the same blob as in
`8685a24`, except `research/PLAN.md` and `research/README.md`, which both
sides changed. No conflict was resolved by hand.

**Which "master".** The tip that was merged, `8685a24`, was where
`refs/remotes/origin/master` stood when the reading began; it is `50b80e6`
now, which the third merge took. The local `refs/heads/master` is at
`371572e`, six commits behind `8685a24` (`git rev-list --count
371572e..8685a24` → `6`); it was not moved.

| Commit | 2026-12-25, +0200 | Subject | Files, + / − | Engine code |
| --- | --- | --- | --- | --- |
| `5f07dce` | 18:19:57 | Verify coupled updates across collapse, checkpoint recovery and rendered passage checks | 25, +1341 / −25 | core: `edition/grouping.rs` (+46 / −1), `destruction/archive.rs` (+3 / −3, visibility only). Binding: `edit_journal.rs` (+26) |
| `8685a24` | 18:53:45 | Reuse anchor paths on repeated cuts and skip unused mine diagnostics | 39, +1012 / −86 | core: `destruction/mine.rs` (+68 / −27), `flood.rs` (+21 / −13), `volume.rs` (+42 / −7), `support/blocks.rs` (+1 / −1). Binding: `mine_stream.rs` (+9), `edit_journal.rs` (+2 / −2), `hybrid.rs`, `wet_deck.rs` (+1 / −1 each) |

| Kind | Files |
| --- | --- |
| Production code, core (6) | `rust/voxel-core/src/destruction/{archive,flood,mine,volume}.rs`, `destruction/support/blocks.rs`, `edition/grouping.rs` |
| Production code, binding (4) | `rust/voxel-gdext/src/{edit_journal,mine_stream,hybrid,wet_deck}.rs` |
| Tests | `rust/voxel-core/tests/{destruction_incremental,grouping,mine_updates}.rs` (+97 in all); one `#[test]` in `mine.rs`; smoke `api_test.gd` (+9 / −3) |
| Scenes and labs | `rust/demo/mine/shift.gd` (+3 / −2: the `report_flow` flag and the call); new `rust/demo/tools/rollin_check.gd`, `rollin_lab.{gd,tscn}`, `combined_lab.{gd,tscn}`; seven labs changed by one to eleven lines |
| Drivers and reports | new `rust/scripts/physics/{combined_lab,combined_report,rollin_lab,rollin_report}.py`; two tests under `rust/scripts/tests/` |
| Results | `research/c5-combined/` (7 files), `research/c6-rollout/` (2 files) |
| Plans and docs | `research/ADOPTION.md` (six scopes moved to Default, two rows added), `research/PLAN.md`, `ROADMAP.md`, `research/README.md`, `doc/source/mine.md` (+35 / −1), `doc/source/fracture.md` (+26 / −8), `rust/docs/DESTRUCTION_PLAN.md`, `rust/demo/README.md`, `research/rd01-1-adaptive/README.md` |

- **No file of the terrain pipeline changed.** The names of the range under
  `rust/voxel-core/src` are the six above. `generators/`, `meshers/`,
  `terrain/`, `storage/`, `streams/`, `tasks/`, `engine/` and the rest of
  `edition/` are not among them; `lod_terrain.rs` and the terrain's
  publication in `voxel-gdext/src/terrain.rs` are not either.
- **No manifest or gate file changed.** `git diff --name-only af2bd535
  8fc8e7bb -- rust/Cargo.toml rust/Cargo.lock 'rust/*/Cargo.toml'
  rust/rust-toolchain.toml rust/voxel-gdext/api/port_status.json AGENTS.md
  rust/scripts/verify.sh rust/scripts/unwrap_ratchet.py
  rust/scripts/unwrap_baseline.json .github rust/docs/RELEASE_GATE.md
  rust/docs/COAST_BENCH.md rust/voxel-gdext/smoke_test/run_smoke_test.sh
  rust/demo/project.godot` → nothing. The six `.unwrap()` lines the range
  adds to core code are all in the new `#[test]` at `mine.rs:670-690`.
  Whether `scripts/unwrap_ratchet.py` counts a bare `#[test]` function as
  test code I did not check: the ratchet is a repository script and was not
  run.
- **Master's plan keeps the two studies apart.** "R&D 5 remains a separate
  branch" (`research/PLAN.md:30` at `1857329`); "The R&D 5 branch studies
  kernel costs separately. Keep its baseline independent until the same
  inputs can be replayed on both branches" (`:41-42`). Its next goal is
  now "D1 · Independent host" (`:21`), a world loaded, rendered, cut and
  reloaded outside Godot.

### 1. `5f07dce`: a checkpoint of material only, and a negative result on coordination

- **The checkpoint.** `World` keeps cells, face masks, columns, the fixed
  set, the moving cells, the openings, the water and a journal
  (`rust/voxel-core/src/edition/grouping.rs:26-40`). `checkpoint()`
  (`:166-175`) writes the side, the gate, the tick, both water volumes and
  the cells, one byte each, and packs them with the magic `RCG1`
  (`destruction/archive.rs:63-68`: magic, a hash, lz4). `restore()`
  (`grouping.rs:177-193`) calls `World::new`, whose `rebuild()`
  (`grouping.rs:195-200`) recomputes the masks, the columns, the support
  (the detailed flood) and the apertures. The doc comment says why
  (`grouping.rs:164-165`): "Reconstruct support, movement and apertures
  from material cells rather than saving derived caches."
- **A passage query that does not read faces.** `passage()`
  (`grouping.rs:154-162`) returns 20 bytes: four columns for each of five
  depth slices, the low five occupancy bits of a column. "The host can
  replace a passage collider without inspecting rendered faces" (`:154-155`).
- **The binding**: `coupled_passage`, `coupled_checkpoint` and
  `coupled_restore` (`rust/voxel-gdext/src/edit_journal.rs:48-72`); an
  invalid archive returns −1 and leaves the existing world (`:64-72`).
- **The trial.** `combined_lab.gd` runs the 64³ castle and the mine through
  a fall, four close-and-reopen cycles at the passage and eight quiet
  updates, under four schedules: full, independent local readers, shared
  local readers and the adaptive selector
  ([C5](../../c5-combined/README.md)). Each timed arm encodes and loads a
  world at the same mid-fall boundary (`README.md:71-80`).
- **The verdict the commit records.** "The shared local pass changed median
  paired elapsed time by less than 0.7% in either direction in every scene
  and device pair. Neither shared dispatch nor adaptive selection passed
  the adoption test. Keep independent local updates as the comparison
  baseline" (`research/c5-combined/README.md:3-7`). The test it failed:
  at least 5 % median paired savings, 10 wins in 12 pairs and at most 5 %
  regression in frame p95 and first opening latency, on both scenes on each
  device (`research/c5-combined/protocol.md:33-37`).

### 2. `8685a24`: two engine paths, three API defaults, and C6's table

- **The playable mine tick asks for no diagnostics.** New
  `Mine::advance_play` (`rust/voxel-core/src/destruction/mine.rs:405-407`)
  and a new `flood::grid_surface_step`
  (`rust/voxel-core/src/destruction/flood.rs:127-136`); `advance` keeps the
  flux, the fingerprints and the regional volumes for audit replays
  (`mine.rs:409-438`). The scene calls `advance_play` unless a lab sets
  `report_flow` (`rust/demo/mine/shift.gd:24`, `:383-385`); the Haul Road
  inherits it (`rust/demo/mine/haul.gd:1`).
- **A direct cut queues only the roofs whose posts it touched.**
  `check_post` (`mine.rs:346-354`) replaces `pending_support = 0b11` on the
  direct path (`:287`; the diff of the commit).
- **Anchor paths are repaired on repeated cuts, by default.** A volume now
  carries a `SupportMode` (`rust/voxel-core/src/destruction/volume.rs:358-364`)
  and admits the index on its second anchored pass, under three conditions
  (`:782-803`). Before, incremental and adaptive support were opt-in
  (`research/ADOPTION.md`: "1 · Option", "1.1 · Option" → "Default").
- **Three API defaults, for callers that omit the argument only**:
  `RivenHybridRoom.instance()` → mode 2, the hybrid copy
  (`rust/voxel-gdext/src/hybrid.rs:30`); `RivenWetDeck.configure` → dense
  stepping (`rust/voxel-gdext/src/wet_deck.rs:31`);
  `RivenEditJournal.coupled_step` → arm 5, independent local readers, and
  no reload (`rust/voxel-gdext/src/edit_journal.rs:38-39`). "Existing
  explicit callers keep their choices. Their costs are outside the C6 tower
  and mine numbers" (`research/c6-rollout/README.md:78-80`).
- **The trial.** The previous engine commit (`5f07dce`) with its own
  scripts and native libraries against the new one, on a Mac M5 Pro, a
  Galaxy A16 and a Galaxy S26 Ultra: each device ran old, new, new again
  and old again, six fresh tower sequences and six mine sequences a launch,
  the median over the 12 samples of a build (`research/c6-rollout/README.md:5-6`,
  `:42-46`). The tower is Raven of the castle (`rust/demo/tools/support_lab.gd:33-56`),
  17 edits a sequence; the mine sequence is 480 simulation calls. Outputs
  were compared as well as timed: 1,224 timed tower states agreed on
  geometry and ownership, 720 pairs of mine frames matched, both builds
  rebuilt the same 21 mine pages (`research/c6-rollout/README.md:31-33`).
- **New regression scenes**: `rollin_check.gd` compares the engine's
  defaults with explicit controls (`rust/demo/tools/rollin_check.gd:10-28`,
  `:31-55`, `:57-96`); `rollin_lab.gd` "runs unchanged against both demo
  trees and native libraries" (`rust/demo/tools/rollin_lab.gd:2`).

## The places round 3 means to measure

| Place | Blob `af2bd535` → `8fc8e7bb` | What the merge did |
| --- | --- | --- |
| `rust/voxel-core/src/tasks/threaded_task_runner.rs` | `d137a50d6c` → `d137a50d6c` | Nothing. |
| `rust/voxel-gdext/src/lod_terrain.rs` | `4d78a57552` → `4d78a57552` | Nothing. |
| `rust/voxel-core/src/meshers/mesh_block_task.rs` | `0bc6005b7f` → `0bc6005b7f` | Nothing. |
| `rust/voxel-core/src/terrain/voxel_terrain_core.rs` | `e3cb4cffbe` → `e3cb4cffbe` | Nothing. |
| `rust/voxel-gdext/src/terrain.rs` (publication) | `7258527dd2` → `7258527dd2` | Nothing. |
| `rust/demo/tools/stream_probe.gd` | `0bfa5953e9` → `0bfa5953e9` | Nothing. |
| `rust/voxel-core/benches/block_task_bench.rs`, `streams_bench.rs` | `706ccc14a4`, `ef86c9b760` → the same | Nothing. |
| `rust/voxel-core/src/storage/voxel_data.rs`, `meshers/transvoxel/mod.rs`, `engine/mod.rs`, `generators/graph` | the same | Nothing. |

- **By code, the second merge prices nothing that round 3 measures.** The
  runner, the LOD terrain, the mesh-block task, the terrain core, the
  publication, the probe and the two benches are the same bytes. The library
  is another binary: six core files and four of the binding changed under
  it. A row measured before the merge is a row of another binary.
- **The base of round 3 was measured before this merge.** The bench rows at
  [facts/round-3.md](../facts/round-3.md) `:138-156` were recorded at
  19:04:56 and the probe's library was built from `69cb0ed5` (`:160-162`);
  the merge is recorded at 19:16:31 (`:180-188`). The file says so itself:
  "The base of the round is measured again after that merge, below"
  (`:178`). No row of that second base was in the file when this was read.
  (The lines are those of the working tree's copy, 204 lines, of which the
  last 26 were not committed; the committed file has 178.)
- **Citations in the R&D 5 notes that moved.** The merge inserted lines in
  six files that the notes cite. A citation that was right at `af2bd535`
  points this many lines low at `8fc8e7bb`:

| File | Lines | Old lines → shift |
| --- | --- | --- |
| `rust/voxel-core/src/edition/grouping.rs` | 472 → 517 | 150 and above: +45 |
| `rust/voxel-core/src/destruction/volume.rs` | 918 → 953 | 358–709: +8; 710–770: +12; 771 and above: +35 |
| `rust/voxel-core/src/destruction/mine.rs` | 649 → 690 | 403–422: +37; 423–428: +42; 448–453: +24; 458: +20; 461 and above: +19. Old 429–447 and 454–457 were rewritten or removed: the hashing the third survey cites as `mine.rs:446-457` is at `:425-435` now, inside `advance` |
| `rust/voxel-core/src/destruction/flood.rs` | 702 → 710 | 123–316: +12; 317 and above: +8 |
| `rust/voxel-gdext/src/edit_journal.rs` | 300 → 326 | 48 and above: +26 |
| `rust/voxel-gdext/src/mine_stream.rs` | 142 → 151 | 104 and above: +9 |
| `archive.rs`, `support/blocks.rs`, `hybrid.rs`, `wet_deck.rs` | the same | none |

  By a basename match over `research/rd05-new-math` (`python3 -I`, the
  ranges above as its rule) 57 such citations now point elsewhere:
  `grouping.rs` 21, `volume.rs` 18, `mine.rs` 8, `edit_journal.rs` 5,
  `flood.rs` 4, `mine_stream.rs` 1 — in `survey/destruction.md`,
  `survey/master-changes.md`, `survey/master-changes-round-2.md`,
  `survey/master-changes-round-3.md`,
  `hypotheses/destruction-projection-memo.md` and
  `hypotheses/destruction-subshape-tile-collider.md`. I did not re-anchor
  them: the notes are not this task's files. None of them is under the
  places of the table above.

## What it costs

### By pipeline stage

| Stage | Code the merge touched | Effect on a frame |
| --- | --- | --- |
| Generation | none (`generators/` untouched; the mine's `fill_page`, `mine.rs:583-596`, is the same) | None on the terrain, by code. |
| Meshing | none in the engine's meshers (`meshers/` untouched). On the destruction side the tower's fragments are rebuilt on the CPU inside C6's wider timer. | Terrain: none, by code. Tower, 17 edits with their CPU mesh rebuilds: 19.562 → 18.130 ms on the Mac, 70.921 → 69.939 on the A16, 50.505 → 45.205 on the S26. "Mesh work dominates that timer" (`research/c6-rollout/README.md:23`). |
| Memory | no terrain structure. New when admitted: the support index, one byte per grid sample, 239,580 B for Raven. Smaller: the mine tick allocates 192 KiB for 288 (by reading). The coupled checkpoint is 6,153 B for the castle and 1,363 for the mine. | `resident_mesh_bytes` and `retained_mesh_bytes` on K measure the same code. |
| Paging | none (`terrain/`, `tasks/`, `lod_terrain.rs` untouched) | None, by code. |
| Publication on the main thread | none on the terrain's path. In the scenes: `advance_play` returns 6 integers for 14 (`shift.gd:383-385`); `coupled_passage()` answers a collider from 20 bytes. | The terrain's publication is the same code. On K the update is the frame under strokes in flight: the worst is 8.44–9.16 ms, 51–55 per cent of it ([measures](measures.md), row 6). |
| Destruction, edits | `mine.rs`, `flood.rs`, `volume.rs`, `support/blocks.rs` | Where the measured effect is, below. |

**In one line.** For the pipeline R&D 5 measures the second merge changes
no price; it changes the binary. The prices it cuts are in the destruction
scenes, and on three real devices a unit of work fell by 3.9 to 10.6
times while the record either shows no frame following (C5) or reads no
frame at all (C6).

### Two ways of not doing the work, and where they stand

#### The reader names what it reads

*Where.* `Mine::advance_play` (`rust/voxel-core/src/destruction/mine.rs:405-407`)
calls `integrate(expected, false)`; `Mine::advance` (`:409-438`) calls
`integrate(expected, true)` and then adds the regional volume sums
(`:412-424`), the two flux sums (`:425-426`) and the two fingerprints
(`:427-435`). `integrate` picks the solver (`:459-463`). In
`rust/voxel-core/src/destruction/flood.rs` the solver is
`solve<const FLUX: bool, const SURFACE: bool>` (`:225`): `grid_step` is
`<true, true>` (`:116-124`), the new `grid_surface_step` is `<false, true>`
(`:127-136`) and `grid_state_step` is `<false, false>` (`:140-149`). The flux
is allocated only under `FLUX` (`:323-324`) and written only under it
(`:392-395`); the surface's second pass runs only under `SURFACE`
(`:412-422`). Because both are `const`, each caller has its own copy of the
function: the playable tick has no code for the flux, not a branch around
it. The scene's switch is `report_flow` (`rust/demo/mine/shift.gd:24`,
`:383`); the labs that read the flow set it (`rust/demo/tools/present_lab.gd:20`,
`rust/demo/tools/shift_lab.gd:44`). The binding is
`rust/voxel-gdext/src/mine_stream.rs:108-115`.

The same rule one size smaller: a direct cut used to set `pending_support`
to both roofs at every removal; `check_post` (`mine.rs:346-354`, called at
`:287`) sets a roof's bit only when the cut's columns are one of the four
post columns (x = 3, 4, 11, 12) within the two rows of that roof (z = r − 1
or r). The next tick tests a roof only for a set bit and only while it is
unreleased (`:447-451`).

*What it saves, on the mine grid of 32 × 128 = 4,096 cells (`mine.rs:16-18`),
by reading.* `grid_step` allocates four vectors a tick: the surface (4n f32,
65,536 B), the next water (n i64, 32,768 B), the state (4n f32, 65,536 B) and
the flux (4n i64, 131,072 B), 294,912 B = 288 KiB. `grid_surface_step`
allocates the first three, 192 KiB: 128 KiB fewer. `advance` then read the
4,096 water cells for four regional sums and hashed 98,304 B — the water and
the state — with a byte-at-a-time FNV-1a in one dependency chain
(`fingerprint`, `mine.rs:125-129`). The playable tick does neither. It keeps
the conservation check `self.water.iter().sum::<i64>() != TOTAL`
(`mine.rs:468-470`), a validation rather than a diagnostic.

*What it saves, measured* ([C6](../../c6-rollout/README.md), medians of 12
samples a build; the sequence is 468 ordinary ticks and 12 brush ticks):

| Device | 480 mine ticks, before → after | One tick, µs | Of its 33.33 ms slot at 30 Hz |
| --- | ---: | ---: | ---: |
| Mac M5 Pro | 57.851 → 7.888 ms (−86.4 %) | 120.52 → 16.43 | 0.36 % → 0.05 % |
| Galaxy A16 | 119.304 → 30.709 ms (−74.3 %) | 248.55 → 63.98 | 0.75 % → 0.19 % |
| Galaxy S26 Ultra | 58.336 → 8.877 ms (−84.8 %) | 121.53 → 18.49 | 0.36 % → 0.06 % |

*Derived from the README's table and `measurements.csv`; the per-tick and
slot figures are my divisions.* The brush tick costs what the ordinary one
does in both builds (120.7 against 120.5 µs on the Mac before; 16.4 after):
the timer "starts after each brush and ends when the step returns to
GDScript" (`research/c6-rollout/README.md:37-38`).

Which of the three terms the 104.07 µs the Mac lost came from was not
measured. *Derived, and my assumption:* 98,304 iterations of xor and
multiply at 3 to 5 cycles each are 0.30 to 0.49 million cycles, 74–123 µs at
4 GHz and 147–246 µs at 2 GHz — the order of what each device lost (104.07
µs on the Mac, 184.62 on the A16, 103.03 on the S26). The zeroed flux is
128 KiB; the volume sum reads 32 KiB. So the hash is the most of it, by
this arithmetic; the [third survey's](master-changes-round-3.md) guess that
the variant "would take 128 KiB of allocation a tick off it" named the
smaller term.

`check_post` has no number of its own. "Both builds rebuild 21 [mine pages]
here" (`research/c6-rollout/README.md:72`): the page work was already local
before this commit.

#### What was computed once is repaired, not rebuilt

*Where.* `SupportMode { Fresh, Repeated, Explicit, Blocks }`
(`rust/voxel-core/src/destruction/volume.rs:358-364`). A volume and its
children start `Fresh` (`volume.rs:349`, `:939`; `support/blocks.rs:152`).
The admission is in `detach_with_ground` (`volume.rs:782-803`):

- `anchored` means no ground contact, the largest island not kept and a
  fragment budget above zero (`:782`).
- A pass that is not anchored, or that exposes no face and has no anchor,
  or whose grid is above 512 × 1024 = 524,288 samples, returns to `Fresh`
  and drops the tracker (`:790-792`): "A one-shot fracture never needs a
  persistent parent map" (`:783-784`).
- Otherwise `Fresh` becomes `Repeated` (`:793-794`), so the first pass is
  still a whole scan; on the second a tracker is made with `adaptive = true`
  (`:795-802`).

The tracker itself, `rust/voxel-core/src/destruction/support/incremental.rs`,
is not changed by this range; what changed is that the volume now comes to
it. It stores one byte per sample, a direction to a parent
(`support/incremental.rs:1-3`, `:30-41`). `rebuild` (`:115-138`) floods
from the anchors. `repair` (`:140-203`) replays the journal of the cells
flipped since the last pass (`:70-79`, at most 65,536), sets the descendants
of the removed ones back to waiting and reattaches them from an intact
neighbour or an anchor; the work is what the cut touched, and it gives up
past a limit. In `detach` (`:216-288`):

- the limit is `max(len / 48, 64)` affected cells (`:267`), on a grid
  whatever the hardware (`:252-253`);
- hysteresis: while the solid count is a third of the grid or more, the
  full flood runs and `dense` is remembered; it is forgotten only below a
  quarter (`:254-262`);
- a repair that gives up costs a cooldown of four passes before another is
  tried (`:263-266`, `:281`);
- changed anchors or faces rebuild the index (`:271-276`); a failed pass, a
  ground contact or a cut that keeps the largest island resets it
  (`volume.rs:815-816`, `:822-825`).

The reasons are reported, not hidden: `stats()` gives `support_fallback` as
`dense`, `cooldown`, `budget` or `component budget`, with `support_cold`,
`support_flips`, `support_affected`, `support_checks`, `support_detached`
and `support_bytes` (`rust/voxel-gdext/src/destruction.rs:1132-1142`).
`set_incremental_support(false)` and `set_adaptive_support(false)` return to
full scans (`volume.rs:693-701`): the reference is one call away.

*What it saves, measured* ([C6](../../c6-rollout/README.md:15-19); the
support timer includes extraction, the tower sequences start from fresh
forks and include the cold build of the index, `:35`, `:124-126`):

| Device | Tower support, 17 edits | Per edit, µs | Share of the wider timer |
| --- | ---: | ---: | ---: |
| Mac M5 Pro | 2.737 → 1.231 ms (−55.0 %) | 161.0 → 72.4 | 14.0 % → 6.8 % |
| Galaxy A16 | 7.568 → 4.671 ms (−38.3 %) | 445.2 → 274.8 | 10.7 % → 6.7 % |
| Galaxy S26 Ultra | 7.941 → 3.411 ms (−57.1 %) | 467.1 → 200.6 | 15.7 % → 7.5 % |

*The per-edit figures and shares are my divisions.* The wider timer — the
brush, the support and the CPU rebuild through completion — moved by −7.3 %
on the Mac, −1.4 % on the A16 and −10.5 % on the S26. "On A16 the wider
tower result changed sign" between the two orders (69.68 → 70.84 ms and
72.08 → 69.19 ms), and the site says: "The evidence supports faster support
checks there, with no reliable gain for the whole edit"
(`doc/source/performance.md`, by the third merge).

*What it costs.* Memory: the index is one byte per grid sample including
air (`support/incremental.rs:224-227`), 239,580 B for Raven, "plus page and
queue overhead. The cap applies to each automatic index. Many volumes can
still add up" (`research/c6-rollout/README.md:71`). A broad cut can cost
more than a scan, and then the cooldown makes the next four scans
(`:108-109`). Saves omit the index; a loaded delta starts with the automatic
policy (`doc/source/fracture.md:1114`, `:1095-1101` at `1857329`).

The other side of the same rule is in the first commit: a checkpoint keeps
the material and rebuilds the derived. A 64³ world is 26 + 262,144 bytes of
cells and packs to 6,153 B (castle) and 1,363 B (mine)
(`research/c5-combined/model.csv`, `README.md:50-51`). So a cache is built
when queries repeat and is never carried across a save.

#### What holds both up: the reference stays in the tree

- **Every tick, the cheap path proves itself against the dear one.**
  `rust/voxel-core/tests/mine_updates.rs:77-94`: for 480 ticks the playable
  world's six events equal the full-rebuild world's first six (`:82`), its
  pages are the same (`:87`), every bit of its surface (`:88-91`), and its
  snapshots at each cut and every twelfth tick (`:92-94`); both reload at
  tick 312, in the middle of the first fall (`:83-86`).
- **The index is checked for what it does not do.**
  `rust/voxel-core/tests/destruction_incremental.rs:545-582`: no index on
  the first pass, a cold one on the second, nothing affected on the third;
  an explicit override turns it off for good; a dense grid twice records the
  fallback `dense` and stores no parents.
- **A checkpoint restores what was falling.**
  `rust/voxel-core/tests/grouping.rs:170-202`: 15 steps agree, the passage
  bits agree, six corruptions and truncations are refused.
- **In Godot, the default is compared with the explicit control.**
  `rust/demo/tools/rollin_check.gd:57-96` runs Raven, a bridge, a house and
  a solid block in mode `full` and in mode `default`, six fresh forks each,
  all 17 edits: the evidence (changed, wall, digest, mesh, vertices,
  fragments) must be equal, and an index must have been built only by
  `default` and never by the solid block (`:83-90`). `:31-55` checks the
  arch's default against full expansion and 40 steps of two coupled scenes
  against `coupled_step(i, edits, 0, false)`; `:10-28` checks 200 wet-deck
  steps against the explicit dense mode.
- **A default that moved leaves its old value one argument away.** The three
  API defaults are `#[opt(default = …)]` (`edit_journal.rs:38-39`,
  `hybrid.rs:30`, `wet_deck.rs:31`); the support modes are four setters
  (`volume.rs:693-725`); the diagnostics are a second entry point
  (`mine.rs:409-438`).

### How to carry them to the places R&D 5 measures

| The place | What is made there that its reader does not read, or makes again | Where, at `8fc8e7bb` | The way of master to carry |
| --- | --- | --- | --- |
| The mesh task and the mesher | Six transition passes behind one bit. On a variable-LOD terrain every mesh task gets `lod_hint: true`; the mesher then runs the pass for all six faces of every block whose regular mesh is not empty. The reader is the shader, which hides the faces outside the block's mask; on the last level the mask is always none. | the hint: `rust/voxel-core/src/terrain/voxel_terrain_core.rs:12137`, `:16932` (the fixed-LOD core sets `false`, `:8152`); into the mesher: `rust/voxel-core/src/meshers/mesh_block_task.rs:627`; the six passes: `rust/voxel-core/src/meshers/builtin.rs:487-498`, each resetting its reuse cells (`meshers/transvoxel/transition.rs:280-284`) and testing every 3 × 3 patch of the face for a sign change (`:330-356`); the reader: `rust/voxel-gdext/src/terrain.rs:5293-5298`; the mask: `rust/voxel-core/src/terrain/variable_lod_coverage/transitions.rs:61-85`, `NONE` on the last level (`:66-68`) | The reader names what it reads (`flood.rs:225`, `mine.rs:459-463`). The last level is the terrain's `grid_state_step`: a reader of none of it. |
| The same, on the main thread | The vertices of the hidden faces are copied into the packed arrays and uploaded with the rest; on the last level all six faces', on the others the faces outside the mask. By reading; no table times it. | `rust/voxel-core/src/meshers/mesh_block_task.rs:655-659` (`variable_lod: self.lod_hint`); `rust/voxel-gdext/src/terrain.rs:5298` | The same. The bound is one run of the probe with the switch that exists: `VoxelMesherTransvoxel.transitions_enabled` (`rust/voxel-gdext/src/meshers.rs:364-367`, `true` by default `:385`; `builtin.rs:333-335`). |
| The stroke on K | An edited LOD 0 block is copied twice over, each parent of every level is cloned whole and downscaled into an 8³ corner: seven copies of a 16³ buffer and three downscales for a block; then the touched blocks are meshed ([measures](measures.md), row 6). | `rust/voxel-core/src/storage/voxel_data.rs` (`update_lods_from_lod0_blocks_checked`, row 6 of the note) | What changed names what is recomputed (`check_post`, `mine.rs:346-354`); repair under a limit with the whole pass as the fallback (`support/incremental.rs:140-203`, `:267`, `:281`). |
| Anything R&D 5 keeps from one frame to the next | The retained geometry of meshes is reused under a byte cap of 8 MiB; the round's fourth threshold admits the prototype of the uniform mesh block at a share of 25 %, with one edge and no exit. | the cap: [the file of facts](../facts/round-3.md), `retained_mesh_bytes` (`:78`); the threshold: [the README](../README.md), *A fourth threshold, which the rule does not name* (`:765-768`) | Admit only what is bounded, sparse and repeated; two edges and a cooldown (`volume.rs:782-803`, `support/incremental.rs:254-283`). |
| The metric itself | The task timers of R&D 5 read a clock only while they are enabled. | `rust/voxel-core/src/meshers/mesh_block_task.rs:35-104`, `:680` | Already of master's shape. Master's timers split a sequence by what each includes (`research/c6-rollout/README.md:35-40`); what R&D 5 lacks is the split of the main thread, as the [third survey](master-changes-round-3.md), idea 2, asks. |

**The price of the hint, as R&D 5's own rows give it.** The base of round 3
([facts/round-3.md](../facts/round-3.md), `:142-149`; medians of three runs;
the differences are mine):

| Row of `block_task/single` | Without the hint | With it | The hint costs | Adds a vertex? |
| --- | ---: | ---: | ---: | --- |
| `sphere_16_halo` | 29.607 µs | 33.710 | +4.103 µs (+13.9 %) | No: the sphere stays inside its block (`rust/voxel-core/benches/block_task_bench.rs:485-487`, `:531-535`) |
| `fjord_16_halo` | 20.090 µs | 26.634 | +6.544 µs (+32.6 %) | Yes |
| `sphere_r12_halo` | 20.420 µs | 31.754 | +11.334 µs (+55.5 %) | Yes |
| `fjord_16_dense_halo` | 10.032 µs | 9.972 | −0.060 µs (−0.6 %) | The block has no regular mesh: the return before the passes |

Round 2 found the same three prices in its own session — 3.602, 6.501 and
11.217 µs ([5.3](../5.3-transitions.md)). So two sessions agree that a block
whose faces the passes leave untouched pays 3.6 to 4.1 µs for them, 12 to
14 % of the block.

*What that would be on K, derived and not measured.* After round 2 a mesh
costs K's worker 30.24 µs at the arrival; 432 meshes are 13.06 ms of the
100.3 ms of that phase ([5.3](../5.3-transitions.md), `:610-621`, `:631-636`).
If each of the 432 carried the price of `sphere_16_halo`, that is 1.77 ms,
1.8 % of the arrival; with the Fjord's, 2.83 ms, 2.8 %; with the crossed
sphere's, 4.90 ms, 4.9 %. Three things keep it from being a number: the
bench is Bit16 on the host and K's demo is Bit32 on one emulated CPU; the
crossed rows pay for vertices that a seam really shows; and no counter says
how many of K's meshes stand at a seam or on the last level. K runs the
probe's `VoxelLodTerrain` (`rust/demo/tools/stream_probe.gd:81`, `:140`)
under `low`: four levels, a level every 24 voxels, a view of 128
(`rust/demo/quality.gd:22`, `:40-41`); "`lod_distance` is the distance of
the finest level and `secondary_lod_distance` what each coarser one adds
… 128 is the chunk of the last level" (`:25-30`). So the last level
begins 72 voxels from the viewer, and its chunks are 128 voxels wide.

### As the tables give it

#### C5: a solver 7.7 to 10.6 times cheaper, and no frame

Medians of 12 rows each, recomputed from `research/c5-combined/runs.csv`;
the elapsed is a 40-step sequence through the last draw, waits included
([C5](../../c5-combined/README.md)).

| Device, scene | Solve per step, full → independent | The sequence's solve, full → independent | Elapsed per step, full → independent |
| --- | ---: | ---: | ---: |
| Mac, castle | 1.205 → 0.156 ms (7.7×) | 14.5 % → 1.9 % | 8.300 → 8.300 ms |
| Mac, mine | 0.751 → 0.079 ms (9.5×) | 9.0 % → 1.0 % | 8.306 → 8.303 ms |
| A16, castle | 5.769 → 0.711 ms (8.1×) | 17.2 % → 2.0 % | 33.457 → 35.293 ms |
| A16, mine | 3.606 → 0.380 ms (9.5×) | 16.4 % → 1.7 % | 22.032 → 22.261 ms |
| S26, castle | 2.474 → 0.303 ms (8.2×) | 29.4 % → 3.6 % | 8.419 → 8.408 ms |
| S26, mine | 1.782 → 0.168 ms (10.6×) | 21.4 % → 2.0 % | 8.335 → 8.343 ms |

- **On the A16's mine the solver lost 3.23 ms of a 22 ms step and the step
  took 0.23 ms longer.** The median paired difference agrees with the
  medians in sign there: −1.81 %, 3 wins in 12 (`research/c5-combined/comparison.csv`).
  "A difference of medians can have a different sign from the median paired
  difference" (`research/c5-combined/README.md:13-14`), and on the A16's
  castle it does: the medians say the independent arm is 5.5 % slower, the
  paired difference −1.99 %.
- **The same geometry went up in every arm**: 38,034,560 B of face records
  in a castle run and 2,989,312 B in a mine run (`README.md:35-37`; the
  medians of `submitted_bytes` in `runs.csv` are the same).
- **My reading of the step lengths, not a measurement:** 8.3 ms is one
  refresh of the 120 Hz displays of the Mac and the S26, 33.46 ms three of
  the A16's 90 Hz, 22.03 ms two. A post-draw interval "includes waiting and
  does not measure screen presentation or GPU time"
  (`research/c5-combined/README.md:95-96`). So in these scenes the CPU work
  that was removed was not what the step waited for.

#### C6, the tower: what a cut costs whole

| Device | 17 edits with CPU mesh rebuilds, before → after | Per edit |
| --- | ---: | ---: |
| Mac M5 Pro | 19.562 → 18.130 ms (−7.3 %) | 1.151 → 1.066 ms |
| Galaxy A16 | 70.921 → 69.939 ms (−1.4 %) | 4.172 → 4.114 ms |
| Galaxy S26 Ultra | 50.505 → 45.205 ms (−10.5 %) | 2.971 → 2.659 ms |

Support was 14.0, 10.7 and 15.7 % of this timer before and 6.8, 6.7 and
7.5 % after. The rest is the brush, the extraction and the rebuild of the
fragments, which the commit did not touch.

### Costs by reading that no table times

- **The state-only step still fills half a surface.** `grid_state_step`
  calls `solve::<false, false>`, but `solve` allocates the surface
  unconditionally (`rust/voxel-core/src/destruction/flood.rs:246`) and
  writes its first value for every cell (`:247-261`) before the first loop
  needs it for the levels (`:342-343`); `grid_state_step` then takes the
  water and the state and drops the surface with the `GridStep` (`:147-148`).
  On the mine's grid that is 65,536 B allocated and 4,096 values written for
  nothing; on a 384-cell deck of Underflow, 6 KiB. Unmeasured, and small.
- **The playable tick still allocates.** Three fresh vectors a tick, 192 KiB
  at 30 Hz, about 5.6 MiB of allocation a second on the scene's thread; no
  buffer is carried from one tick to the next (`flood.rs:246`, `:319`,
  `:321`; `mine.rs:464-467`). Unmeasured.
- **I found no diagnostic in the terrain's gather**, in the part of it I
  read (`mesh_block_task.rs:1034-1121`): it copies the channels the mesher
  names (`:1094-1104`) and plans the regions the generator must fill. What
  it makes again for every block is a fresh padded buffer
  (`:587`, `:1069-1070`) and a heap vector of at most eight channel indices
  (`:1071-1074`, returned in the plan at `:1116-1120`). There is a pool for
  the output arrays (`MeshArraysPool`, `:430-433`) and none for the input.
  I did not read `generate_missing_voxel_regions` (`:1123`) for one.
  [the README](../README.md) already lists "the heap allocation of a block
  replaced" among what is open (`:2089-2090`); unmeasured here.
- **A mask-driven cut is not free.** If the mesher built only the faces of
  the block's `TransitionMask`, a mask that changes without a remesh would
  leave a seam open: today "transition triangles can fade without a remesh"
  (`rust/voxel-gdext/src/terrain.rs:5296-5298`), and
  `topology_event_stores_transition_masks_and_refreshes_rendered_blocks_without_remesh`
  is a test of that (`:2578`). The mask changes when a neighbour's level
  changes, which is what a flight does. The last level is the exception
  that needs no such bargain: its mask is none by its level alone
  (`transitions.rs:66-68`), and a mesh of the last level is shown for no
  other level, its key carrying the level
  (`mesh_block_task.rs:129-132`). Two lines ask for that level already —
  the collision hint, `lod + 1 == lod_count`
  (`voxel_terrain_core.rs:12133-12135`, `:16928`) — but the features that
  make such a mesh current ask for `variable_lod: true` unconditionally
  (`:12054-12058`, and `:239-243`, which is to match the task's own
  `snapshot_output`; the test is `has_current_upload`, `:249-253`). A hint
  that says no on the last level must change with them, or the mesh is
  never current and is asked for again (`:12060-12073`).

### Checks

Run in this session, all read-only:

- `git status --short` → ` M research/rd05-new-math/facts/round-3.md`
  before and after (the scenario's file; not touched); `git rev-parse
  --abbrev-ref HEAD` → `poc_new_math_formula`; `git rev-parse HEAD` →
  `8fc8e7bb353921f6e29f2009edb02bc0c496da18` at the start of the reading
  and `185732965b34eb237dfc86c1dd329a727e5dbb7c` at its end.
- `git log --graph --oneline -14`; `git rev-list --parents -n 1` of
  `8fc8e7bb`, `af2bd535`, `dd516cb`; `git merge-base af2bd535 8685a24`;
  `git rev-list --count` with and without `--no-merges` over the range;
  `git rev-list --count 371572e..8685a24`; `git merge-base --is-ancestor
  8685a24 HEAD`; `git for-each-ref` on the four refs, at the start and at
  the end.
- `git diff --shortstat`, `--stat`, `--numstat`, `--name-only`,
  `--name-status` of `cd4acb1 8685a24`, `af2bd535 8fc8e7bb` and
  `8fc8e7bb HEAD`; `git show --no-patch --format=…` and `git show --stat`
  of the two commits; the full `git diff` of every production file, the
  tests, the smoke test, the demo scripts and the documents; `diff` of the
  two patches with their `index` lines removed; a blob comparison of every
  file master touched between `8fc8e7bb` and `8685a24`, and of the places
  of round 3 between `af2bd535` and `8fc8e7bb`, and of the files this note
  cites between `8fc8e7bb` and `1857329`.
- `git diff -U0 af2bd535 8fc8e7bb -- <file> | grep '^@@'` for the ten
  production files; `python3 -I` over `research/rd05-new-math/**/*.md` with
  the shifts of the table as its rule.
- `python3 -I` over `research/c6-rollout/measurements.csv` (72 rows: the
  medians of the README reproduce, and the medians of the per-sample sums
  are 57.851 → 7.888, 119.304 → 30.709 and 58.336 → 8.877 ms); over
  `research/c5-combined/runs.csv` (288 rows: the twelve medians of elapsed
  and of solve of the README reproduce, as do the submitted bytes and
  `peak_world_bytes`, 2,195,456 and 2,166,784 B). The other tables
  (`comparison.csv`, `model.csv`, `state.csv`) were read as committed.
- `python3 -I` over the rows `:142-149` of `facts/round-3.md`; `grep -n`
  for the line of every function and test cited; `sed -n` of the passages
  quoted.

Not run, by the rules of this survey: `cargo test --locked -p voxel-core
--test mine_updates --test destruction_incremental --test grouping`, the
smoke driver, `godot --headless --path demo --script
res://tools/rollin_check.gd`, `python3 -m unittest discover -s
scripts/tests`, `scripts/verify.sh`, `scripts/unwrap_ratchet.py`, and every
device run of C5 and C6. The traces and films of those runs are not in the
repository. What the playable tick, the repair or the tower's rebuild cost
on this machine was not measured; the split of the tick's saving into the
hash, the flux and the sums is my arithmetic on an assumed cycle count; the
share of K's meshes on the last level or at a seam is in no counter.

## Ideas

For "more voxels per frame on a weak machine", in the order of the
evidence.

1. **Let the reader name the faces; begin with the level that reads none.**
   The terrain gives every mesh task one bit for six passes
   (`voxel_terrain_core.rs:12137`, `:16932` → `builtin.rs:487-498`), keeps
   the per-block mask itself (`transitions.rs:61-85`) and hides in the
   shader what the mask does not name (`terrain.rs:5293-5298`). On the last
   level the mask is none by construction (`transitions.rs:66-68`), so
   those blocks pay six passes, their vertices, their copy on the main
   thread and their room in the mesh for geometry that is never drawn. The
   price is in the round's own rows: 3.6 to 4.1 µs on a block the passes
   leave untouched, 12 to 14 % of it, in two sessions; on K the update is
   51–55 % of a frame under strokes in flight ([measures](measures.md),
   row 6). Master's commit is the same shape solved in another module: the
   demand became a parameter of the solver (`flood.rs:225`), the dear path
   stayed as the control (`mine.rs:409-438`). Three steps, each cheap: a
   counter of `meshes_built` by level on K, a measuring change under rule
   1; one run of the probe with `transitions_enabled = false`
   (`meshers.rs:364-367`), which bounds what any per-face cut can give in
   `mesh_usec`, `publish_usec_*` and `resident_mesh_bytes` and is not a
   candidate, for it opens the seams; then the cut for the last level
   alone — the hint and the features that make such a mesh current,
   together (`voxel_terrain_core.rs:239-243`, `:12054-12058`, `:12137`,
   `:16932`) — which needs no remesh when a neighbour changes. The
   mask-driven cut for the other
   levels is to come last, if at all: a mask change becomes a remesh, and
   masks change in flight. The per-face cut that asks the data instead —
   the notes' `silicon-sign-words-skip` — is the one that needs no bargain.
2. **Keep the dear arm, and let the cheap one prove itself every step in
   one binary.** Nothing in these two commits is faster without its
   control beside it: `advance` beside `advance_play`, checked on 480 ticks
   (`tests/mine_updates.rs:77-94`); the full flood beside the repair,
   checked for what it does not build
   (`tests/destruction_incremental.rs:545-582`); `full` beside `default` in
   Godot (`rollin_check.gd:57-96`); and every default that moved is one
   argument from its old value. R&D 5's bench already has such a pair —
   `*_halo` and `*_halo_lod_hint` — and its round 2 asks for "the before
   and after in one session, or in one binary with a switch"
   ([README](../README.md), `:2092-2094`). The rule of round 3 can have it
   for every candidate: a switch in the tree for each default the round
   would flip, so that (b) and (c) of its second point are read from one
   build. Master's rollback is the model: three `#[opt(default = …)]` and
   four setters.
3. **Repair from what the stroke touched, under a limit, and count the
   frames rather than the microseconds.** The stroke on K costs seven
   copies of a 16³ buffer and three whole-block downscales before a mesh is
   made ([measures](measures.md), row 6), and its price is "Latency, not
   CPU: 2 frames (33 ms) on K, the least the loop allows". So the repair
   that master made default — what changed names what is recomputed
   (`mine.rs:346-354`), the work bounded by a limit with the whole pass as
   the fallback (`support/incremental.rs:140-203`, `:267`, `:281`) — would
   cut the stroke's work and, alone, buy no frame on K. It pays where it
   is paired with the change to the loop,
   [paging-inline-remesh-slice](../hypotheses/paging-inline-remesh-slice.md),
   or off K's worker. The evidence for the pairing is C1: locality turned
   176 page rebuilds into 21 for the same eleven edits
   (`research/c5-combined/findings.md:16`), and the A16's longest frame
   went from 66 to 35 ms ([the third survey](master-changes-round-3.md),
   idea 3) — my reading: because a page's publication, 2.8–8.8 ms on the
   A16, is inside the frame, while the cut's own Rust work is 10–66 µs.
   Take the limit as master wrote it — a grid's share, not a timing — and
   let the stroke that touches more fall back to the whole pass without
   shame.
4. **Index only what repeats, and give every threshold two edges.** Master's
   volume builds its index on the second anchored pass, keeps it only
   below 524,288 samples, enters at a third of the grid, leaves at a
   quarter and waits four passes after a failure
   (`volume.rs:782-803`, `support/incremental.rs:254-283`); "a preliminary
   implementation built the index on stroke 16 at 16,093 of 48,552 samples
   and discarded it on the next stroke" (`research/c6-rollout/README.md:105-107`).
   For R&D 5: a cache can only pay where a block comes back. On K the
   arrival is 1,104 loads and 432 meshes, the teleport 792 and 256, the
   step back 72 and 32 ([5.3](../5.3-transitions.md)); the counters count
   tasks, not repeats, and I do not know how many of them revisit a block
   the phase before had held. So the worth of a cache is to be read at the
   teleport and the step back, 82.8 and 66.5 ms, against its memory on K's
   2 GB. The round's
   own fourth threshold, a share of 25 % for the uniform mesh block
   ([README](../README.md), `:765-768`), has one edge: a share that sits
   near it would turn a default over between sessions. Give such a rule an
   exit below its entry and a count of passes to wait, and when a cheap
   path declines, say why in the counter, as `support_fallback` does
   (`rust/voxel-gdext/src/destruction.rs:1132-1134`).
5. **A cheaper unit has not bought a frame where a frame was read; order
   the candidates by what leaves K's update.** Master: the solver 7.7 to
   10.6 times cheaper, the elapsed within 0.7 %
   ([C5](../../c5-combined/README.md)); the mine tick 3.9 to 7.3 times
   cheaper, and that record reads no frame at all: "These figures cannot
   predict FPS" ([C6](../../c6-rollout/README.md), `:39-40`). R&D 5: a
   mesh 14 % cheaper after round 2 and the calm the same in frames
   ([5.3](../5.3-transitions.md)). The work that was cut sat off the
   frame's chain: a 30 Hz tick worth 0.75 % of its slot, a solver under a
   step that, by my reading of its length, waited for a refresh. So a
   bench row is a screen, not the verdict; the verdict is what a
   candidate takes off the main thread of K's update and off its chain of
   load, mesh and publication, which `publish_usec_op`, `publish_usec_upload`
   and `stream_starved_updates` already carry on the PROBE line
   ([facts](../facts/round-3.md), `:75-79`).
   When R&D 5 first goes to a real weak device, master's protocol is ready
   and costs no engine code: the same scripts against two libraries, old,
   new, new, old, the median of 12, and the outputs compared before they
   are timed (`research/c6-rollout/README.md:42-46`; `rust/demo/tools/rollin_lab.gd:1-2`).
   It is also the "same inputs … replayed on both branches" that master's
   plan asks for (`research/PLAN.md:41-42`).
