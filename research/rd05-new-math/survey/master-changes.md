# What master brought into `poc_new_math_formula`: 5d7ee930..97a074e5

Read-only survey of the range the branch was just synced with (R&D 4.7a,
"transient dispatch"). Method: `git log` / `git diff` over the range, reading
the touched files at HEAD, and recomputing medians from the CSV tables the
commit adds. Nothing was built, run or measured in this session: by the rules
of this survey no cargo, Godot or repository script was started. Every number
below is either quoted from a committed table or recomputed from one. The
commands are listed under *What it costs → Checks*.

## What came

One commit: `97a074e5` "Dispatch transient voxel edits once and compare
against retained and independent readers" (2026-12-25 00:42 +0200).
`git rev-list --count 5d7ee930..97a074e5` → `1`;
`git merge-base --is-ancestor 5d7ee930 97a074e5` → exit 0, so the branch
was fast-forwarded, not merged.

29 files, +2212 / −60 (`git diff --shortstat`):

| Kind | Files |
| --- | --- |
| Production code (one file) | `rust/voxel-core/src/edition/grouping.rs` (+30 / −17) |
| Tests | `rust/voxel-core/tests/grouping.rs` (+64 / −3), `rust/voxel-gdext/smoke_test/api_test.gd` (+4), `rust/scripts/tests/test_transient_lab.py` (+39) |
| Lab and runners | `rust/demo/tools/grouping_lab.gd` (+37 / −15), `rust/demo/tools/transient_lab.tscn` (+7), `rust/scripts/physics/grouping_lab.py` (+23 / −9), `grouping_report.py` (+2 / −2), `transient_lab.py` (+39), `transient_report.py` (+180), `transient_movie.py` (+94) |
| Results | `research/rd04-7a-transient/` (README, protocol and eight CSV tables) |
| Plans | `ROADMAP.md`, `research/PLAN.md`, `research/README.md`, `research/adaptive-grouping.md`, `research/rd04-plan.md`, `rust/docs/DESTRUCTION_PLAN.md`, `rust/demo/README.md` |

No file under `generators/`, `meshers/`, `terrain/`, `storage/`, `streams/`
or `tasks/` changed (`git diff --name-only 5d7ee930..97a074e5 | grep -E
'/(generators|meshers|terrain|storage|streams|tasks)/'` → nothing).

### The code change

`edition::grouping::World` is the synchronous grid replay of R&D 4.7: a cube
of `n ∈ {16, 32, 64}` cells with face masks, bit-packed columns, a support
flood, a water aperture and a change journal (`grouping.rs:23-36`,
`grouping.rs:123-124`). One `step` applies the edits, then lets four
consumers read the change batch: faces (`G`), columns (`P`), support (`F`)
and aperture (`W`) (`grouping.rs:9-12`).

- A ninth arm is accepted. `POLICIES` grows from 8 to 9 entries and arm 8
  gets mode 15, all four consumers on the shared path
  (`grouping.rs:13-16`, lookup at `grouping.rs:273`).
- The shared loop is one closure, `dispatch`: for every change with the
  occupancy bit it marks the cell and its four side neighbours plus the cell
  below, flips the column bit and tests the aperture window
  (`grouping.rs:322-332`).
- **Arm 8, transient.** If the world holds a private journal
  (`self.logged != 0`) it is dropped, then `dispatch` runs over the writer's
  batch `changes` in writer order. Nothing is recorded, cloned, sorted or
  retained (`grouping.rs:336-343`).
- Arm 7, retained, records the batch and dispatches from the journal's
  entries (`grouping.rs:344-351`). Arm 6 still clones the batch into the
  journal and then runs the independent readers (`grouping.rs:353-377`).
- `retain` now reads `matches!(arm, COLLECT | RETAINED) && (1..=65536).contains(&count)`
  (`grouping.rs:335`); the retained arms fall back to independent readers
  above 65,536 changes in one step. The transient arm has no such limit.
- Before the commit, arm 7 dispatched inline and arm 8 was rejected
  (`git show 5d7ee930:rust/voxel-core/src/edition/grouping.rs`, lines
  319-367 of that revision).

### Where it is reachable

- `World::step` is bound as `RivenEditJournal.coupled_step`
  (`rust/voxel-gdext/src/edit_journal.rs:33-46`). `edition::grouping` is
  imported only there (`edit_journal.rs:4`) and by the test
  (`rust/voxel-core/tests/grouping.rs:1`).
- Callers of `coupled_step`: the lab scene `rust/demo/tools/grouping_lab.gd`
  (lines 47, 64, 88) and the smoke assertion
  (`rust/voxel-gdext/smoke_test/api_test.gd:84-87`, "Transient dispatch
  consumes a removal once"). The other users of `RivenEditJournal`
  (`rust/demo/mine/vein.gd:88`, `rust/demo/mine/patch.gd:13`, `:39`, the
  journal and selection labs) call `apply_palette`, `plan_patch`, `accept`,
  `floor_support` and `selection_*`, never the `coupled_*` functions
  (`edit_journal.rs:65-252`).
- So the change is not on the terrain paging or meshing path. It is an
  opt-in arm of a lab world.

### Lab, validators and tests that came with it

- `transient_lab.tscn` reuses `grouping_lab.gd` with `transient_trial =
  true`: timed arms `[5, 7, 8]`, audit arms `[0, 5, 7, 8]`
  (`grouping_lab.gd:5-22`). The per-update sample gains the tracking timer
  `row[13]` (`grouping_lab.gd:106-109`). A `settle_capture` diagnostic holds
  the initial state through eight draws (`grouping_lab.gd:76-81`).
- `validate_transient` refuses a timing sample where the retained path fell
  back, work or resident bytes differ between A and T, A or T shows journal
  time, or C does not hold more than T when there are changes
  (`rust/scripts/physics/grouping_lab.py:38-42`, wired at `:45-48`,
  `:68-71`).
- `transient_report.py` builds the tables and reuses the 4.7 gate
  (`rust/scripts/physics/transient_report.py:83-157`);
  `grouping_report.decision` takes the order list as a parameter
  (`grouping_report.py:26`).
- Rust tests: the nine-world reload test (`tests/grouping.rs:18`), the
  transient world in the adversarial comparison with `z[12] == 0`
  (`:87-90`), arm 9 rejected (`:110`), history dropped only on an accepted
  step (`:115`), 65,536 and 65,537 changes across arms `[0, 5, 7, 8]`
  (`:142-149`).

### The verdict the commit records

- Against the retained journal, T saved 19.61–26.72 % of CPU replay time in
  the castle and 5.86–6.07 % in the mine (`research/rd04-7a-transient/README.md:5-6`).
- Against independent readers, no device and scene pair passed the gate:
  `passed = False` in all 12 rows of `summary.csv`. "Keep the default
  unchanged" (`README.md:8`).
- Next step written into the plan: 4.7b, "measure how much time goes into
  emitting, copying and publishing face instances … Compare full
  publication, changed ranges and a whole-buffer fallback"
  (`research/PLAN.md:41-45`, `research/rd04-plan.md:70`).

## What it costs

### By pipeline stage

| Stage | Code touched | Effect on the frame |
| --- | --- | --- |
| Generation | none | none. The lab world has no generator; its cells come from boxes (`rust/demo/tools/grouping_trace.gd:8-21`, `:57`). |
| Meshing | none in the engine (`meshers/` untouched) | In the lab: face masks are rewritten only on marked cells, 6–8 % of the step CPU; a whole-volume mask pass when a step changes more than `cells / 8` cells (`grouping.rs:384-397`). Instance emission is a full rescan per publication and is outside every timer (below). |
| Memory | `self.logged` stays 0 for T | T holds the same resident bytes as A at every step; C holds 658,656 B more at peak in the castle and 61,824 B in the mine (`models.csv`, `peak_retained_extra_bytes`). |
| Paging | none | none. The journal that delayed readers use (`since`, `request` and `accept` in `edition/journal.rs:96-236`, `plan_patch` in `edition/patch.rs:24`) is untouched; "Streamed mine edits and recovery remain open" (`ROADMAP.md:54`). |
| Destruction / edit replay | `grouping.rs` | The measured change. Dispatch without retention is 19.6–26.7 % cheaper than the journal in the castle, equal to independent readers within noise, and under 0.4 % of rendered time in every arm but C. |

### CPU of the replay, without rendering

Medians over 12 groups per device, scene and arm. `ms` is the committed
`total_us / 1000` from `models.csv`; the phase columns are my medians of
`core_ns`, `reload_ns` and `support_ns` from `cpu.csv`, in µs.

| Device | Scene | A (ms) | C (ms) | T (ms) | C − T (µs) | A − T (µs) | reload, T (µs) | support, T (µs) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Mac M5 Pro | castle | 1.619 | 2.163 | 1.572 | 585 | 47 | 600 | 475 |
| Mac M5 Pro | mine | 0.513 | 0.544 | 0.517 | 29 | −3 | 345 | 66 |
| Galaxy A16 | castle | 5.667 | 7.027 | 5.661 | 1,355 | 17 | 2,666 | 1,277 |
| Galaxy A16 | mine | 2.310 | 2.433 | 2.316 | 116 | 5 | 1,771 | 160 |
| Galaxy S26 Ultra | castle | 1.714 | 2.291 | 1.685 | 605 | 28 | 733 | 443 |
| Galaxy S26 Ultra | mine | 0.626 | 0.665 | 0.627 | 37 | −1 | 461 | 67 |

A 24-step replay of the 64³ world. Where the step CPU goes, as a share of
`core_ns` (arm T, medians from `cpu.csv`):

| Device | Scene | tracking | face masks | support flood | water | reload |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Mac | castle | 5.5 % | 7.7 % | 30.6 % | 0.2 % | 38.7 % |
| Mac | mine | 4.6 % | 8.0 % | 13.2 % | 0.5 % | 68.4 % |
| A16 | castle | 4.3 % | 7.0 % | 23.3 % | 0.3 % | 48.6 % |
| A16 | mine | 2.0 % | 6.0 % | 7.2 % | 0.5 % | 79.6 % |
| S26 Ultra | castle | 5.2 % | 7.0 % | 26.5 % | 0.1 % | 43.9 % |
| S26 Ultra | mine | 3.0 % | 6.7 % | 10.8 % | 0.4 % | 74.8 % |

`tracking` is the dispatch loop the commit changes (`grouping.rs:381`).
In arm C the journal timer is nested inside it, and the share is 24.8–29.1 %
in the castle and 7.0–11.9 % in the mine. `reload` is the one mid-fall
rebuild, at step index 6 of the 24 (`Trace.RELOAD`,
`rust/demo/tools/grouping_trace.gd:5`; the rebuild itself is
`grouping.rs:285-295`).

In the scale controls (the same 64 writes spread over 1, 8 and 64 of 64
resident blocks) support is 72.5–86.6 % of the step CPU on all three
devices; on A16 273–285 µs of 351–386 µs per eight-step trial, against
3.5–3.7 % for tracking (`cpu.csv`, scenes `64x1`, `64x8`, `64x64`, arm A).

### Rendered time

- Tracking share of the elapsed time through the last post-draw, medians of
  `tracking_share_pct` from `frames.csv`: A 0.055–0.397 %, C 0.184–2.786 %,
  T 0.049–0.250 %. This reproduces the README table (`README.md:117-124`).
- Paired savings of T against A, medians of 12 groups from `paired.csv`:
  Mac castle −0.16 % (5 wins), Mac mine −2.27 % (4), A16 castle −2.96 % (4),
  A16 mine +2.21 % (7), S26 castle +1.00 % (9), S26 mine +0.14 % (6). The
  gate needs 5 % and ten wins (`protocol.md:26-28`).
- Median cadence per update (`p50_us` of `frames.csv`): A16 castle
  31.2–32.7 ms, A16 mine 23.8–24.3 ms; S26 Ultra 8.33 ms for every arm in
  both scenes; Mac 0.82–1.44 ms except T in the castle (5.01 ms), because
  five groups (A, C) and six groups (T) of the twelve castle groups of the
  first process ran at about 196 ms per replay (`paired.csv`,
  `README.md:55-60`). The separate repeat ran both scenes at 194.7–198.1 ms
  for all three policies and found T vs A +0.02 % in the castle and −0.13 %
  in the mine (`repeat.csv`).

### What this means on the weak device

- The simulation step is under 1 % of the frame. On A16 the step costs
  0.229 ms (castle) and 0.093 ms (mine) per update (`core_ns / 24`, arms A
  and T), against a cadence of 23.8–32.7 ms.
- The rest of the frame is outside `step`. On every update that changes a
  cell (`grouping_lab.gd:93-99`):
  - `coupled_instances` scans all 262,144 masks, allocates a fresh `Vec`
    and emits every exposed face (`grouping.rs:247-249`,
    `rust/voxel-core/src/destruction/surface.rs:54-91`);
  - `PackedFloat32Array::from` copies the vector once more
    (`edit_journal.rs:60`);
  - `draw_faces` creates a new `MultiMesh` and assigns the whole buffer
    (`rust/demo/tools/selection_stage.gd:77-85`).
- The payload is 26,931,328 B over 19 castle updates, that is 1,417,438 B
  or 22,147 faces × 64 B per publishing update, and 2,015,488 B over 16
  mine updates, 125,968 B or 1,968 faces (`frames.csv`, `face_bytes`).
  The cap is 524,288 faces per publication (`surface.rs:56`).
- The commit does not split emission, copying and submission: "Profile
  emission, copying and submission separately before attributing any delay
  to GPU bandwidth" (`README.md:128-130`).

### Memory accounting

- Resident bytes of one world, by the counter at `grouping.rs:416-419`:
  for 64³, cells 1,048,576 + masks 1,048,576 + columns 32,768 + fixed
  32,768 = 2,162,688 B, 8.25 B per cell, plus the `moving` vector. The
  committed peak is 2,166,784 B for the castle and 2,162,688 B for the
  controls (`cpu.csv`, `peak_payload_bytes`, which is this counter's
  maximum).
- The retained journal adds up to 65,536 changes (`journal.rs:14`) of 24 B
  by layout (`journal.rs:23-29`) and 256 entries (`journal.rs:13`) of
  region updates; `payload_bytes` counts the change and update arrays only
  (`journal.rs:80-89`). The measured peak excess is 658,656 B (castle),
  61,824 B (mine), 9,792–46,080 B (controls) (`models.csv`). It excludes
  the region map, scratch space and the allocator (`README.md:94-96`).
- The transient arm saves that excess and nothing else: A and T have equal
  resident bytes at every step, and the validator rejects a run where they
  differ (`grouping_lab.py:41`).

### Cold rebuild

- `reload` builds a fresh world: a full face-mask pass, a repack, the
  reference support flood `detailed` (not the bit-packed `grouped`) and the
  aperture (`grouping.rs:141-150`, `:158-163`). No mask, body or cache
  survives it (`grouping.rs:286-287`).
- Cost for 64³: A16 2.67 ms (castle) and 1.77 ms (mine), Mac 0.60 and
  0.35 ms, S26 Ultra 0.73 and 0.46 ms (`cpu.csv`, arm T). Cold setup
  medians agree: A16 2.93–3.02 ms and 1.71–1.85 ms (`cold.csv`, arms A, C
  and T).
- Per cell that is 10.2 ns (A16 castle) and 2.3 ns (Mac castle). A linear
  extrapolation to 128³, the largest side `surface.rs` accepts
  (`surface.rs:2`), gives 21 ms and 4.8 ms. This is my estimate from a
  linear law, not a measurement.

### Checks

Run in this session, all read-only:

- `git rev-parse --abbrev-ref HEAD; git rev-parse HEAD` →
  `poc_new_math_formula`, `97a074e5de71b8cde50401aa01c1115fd862be37`.
- `git log --oneline 5d7ee930..97a074e5` → one line.
- `git rev-list --count 5d7ee930..97a074e5` → `1`;
  `git merge-base --is-ancestor 5d7ee930 97a074e5` → exit 0.
- `git diff --numstat 5d7ee930..97a074e5` → 29 files, +2212 / −60.
- `git diff 5d7ee930..97a074e5 -- rust/voxel-core/src/edition/grouping.rs`
  and the per-file diffs; `git show 5d7ee930:rust/voxel-core/src/edition/grouping.rs`.
- `grep -rn … 'edition::grouping|grouping::World|RivenEditJournal|coupled_step|coupled_instances|coupled_matches' rust/ scripts/`
  and a second `grep -rn 'coupled' rust/ scripts/` → the callers listed
  above.
- `python3 -I` over `research/rd04-7a-transient/{cpu,frames,paired,repeat,cold,models}.csv`:
  medians per device, scene and arm, shares of `core_ns`, per-cell and
  byte arithmetic. `summary.csv` agrees with the medians of `paired.csv`
  on all six T-vs-A gains and win counts.
- `git status --short` → empty before; after, only the untracked
  `research/rd05-new-math/` that holds this note.

Not run, by the rules of this survey: `cargo test --locked -p voxel-core
--test grouping` and `python3 -m unittest discover -s scripts/tests -p
test_transient_lab.py` (the commit's own reproduce commands,
`README.md:185-186`), `scripts/verify.sh`, the smoke driver, and every
device measurement. The raw `trace.json` runs are not in the repository,
only the derived CSV tables, so the tables could be checked against each
other, not against raw samples. Emission, copying, upload and GPU time are
not separated anywhere in the committed data.

## Ideas

For "more voxels per frame on a weak machine", in the order of the evidence.

1. **Publish only what changed.** The step is under 1 % of the A16 frame
   while every publishing update re-emits and re-submits the whole face
   set: 1.42 MB in the castle, three hand-offs (fresh `Vec`, packed-array
   copy, new `MultiMesh`). Emit and upload only the changed ranges, with a
   whole-buffer fallback, and keep one resident `MultiMesh` whose buffer is
   updated in place. The changed cells are already marked by `consider`
   (`grouping.rs:303-314`), and the journal already groups a batch by
   16³ region (`journal.rs:139`). This is the 4.7b the plan asks for
   (`research/PLAN.md:41-45`); time emission, copy and submission
   separately, and judge it on A16 by time to calm and bytes per frame,
   since the S26 cadence is set by the display and hides any CPU gain.
2. **One transient batch for the consumers of the same frame, the journal
   only for readers that lag.** T costs the same as independent readers
   (A − T within −3…+47 µs per replay) and saves 585–1,355 µs per castle
   replay plus 658 KB against the retained journal. Fusing readers buys no
   frame; dropping retention where no worker, late subscriber or recovery
   reads it does buy CPU headroom and memory. Keep the journal for those
   readers, as `research/rd04-plan.md:69` already concludes.
3. **Make support local to the edit.** Any occupancy change re-floods the
   whole world (`grouping.rs:326`, `:403-405`, flood at `:90-120`), so a
   64-cell edit spends 72–87 % of its CPU on support. Re-flood from the
   changed cells and the components they touch, or maintain the anchored
   set incrementally, so the cost follows the edit and not the volume.
   This is what makes a bigger world affordable at the same edit rate.
4. **Cut the cold rebuild into regions and budget it.** The rebuild of a
   64³ world is 1.8–2.7 ms on A16, half to four fifths of the replay CPU,
   and by linear estimate 14–21 ms at 128³. Rebuild per 16³ region across
   frames instead of in one synchronous step, keep derived data resident
   where a snapshot allows it, and try the bit-packed `grouped` flood in
   `rebuild` instead of the reference `detailed` (`grouping.rs:148`).
   The split between the mask pass and the flood inside `reload` is not
   measured yet; measure it first.
5. **Narrow the per-cell arrays.** The face mask uses six bits
   (`surface.rs:5`, `:25-38`) but is stored as `i32`, and the cell value is
   a palette byte (`grouping.rs:131`, `:221`) stored as `i32`. For 64³ the
   two arrays are 2,097,152 B of the 2,162,688 B core bytes; `u8` for both
   would free 1,572,864 B per world (72.7 %). Computed, not measured: the
   effect on speed is unknown, and `surface::` takes `&[i32]` because it
   is shared with the compute reference (`surface.rs:6`, `:54`), so it
   needs a generic or a separate path.
