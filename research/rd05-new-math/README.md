# R&D 5 · More voxels a frame on a weak machine

Opening record of 2026-12-25 on `poc_new_math_formula`, revised after its
first, second and third rounds, and read a second time after the
synchronisation that followed the rewrite of the history. What stood at the
opening: a base that passed the check with three optional steps skipped, what
one block of each kind of work costs on this machine and what the paging
costs on the emulated weak machine K, a survey written from the code and the
committed records, and fifteen hypotheses that came through a skeptical
screening — one to keep, thirteen worth a changed version, one to drop. At
the opening nothing was prototyped and no default changed. **The state now
is under *The state after round 3*, below the states after rounds 2 and 1,
which are kept as they stood.** Round 4 began on 26 December 2026, and its
first half is in the next block, **Round 4, first half.**

**The state after round 1**, as it stood when that round was recorded; what
round 2 changed is in the next block. The sections below keep the record of
the opening as it was written; what round 1 added is marked *Round 1*, and
where a sentence of the opening no longer holds, its Round 1 sentence says
so. In short:

- **In the tree:** the metric of [5.1](5.1-measure.md) — a block with
  transition faces in the bench, the time of a task on the worker, four
  counters on the PROBE line — committed as `f605c77f…`. Nothing of any
  prototype. No default changed.
- **Measured on the base:** the seven ids of the block task and three runs
  of the probe on K with the counters
  ([Baseline](#the-probe-of-the-base-with-the-counters-round-1)).
- **Measured of a prototype:** one A/B of the column of the Fjord — the
  scalar control against the lanes, by the facts, the lanes 40.0 % under
  the control ([5.2](5.2-fjord-column.md)). By the files on this machine
  the patched bench also timed the engine's own arm in the same passes,
  which the facts say it did not.
- **Judged by the rule of the round:** nothing. E1 has no value measured by
  the rule — no row of the generator in the facts of the round and no value
  of the acceptance threshold — and E2 ran for no candidate.
- **Decided:** the prototype was taken out of the tree, and the confirmer's
  verdict on it is *drop*. The hypothesis it was built from,
  silicon-fjord-column-lanes, is not re-judged: the list of fifteen stands
  as the screening left it.
- **Not decided:** **which hypothesis is prototyped next**, against which
  endpoint, and whether the Fjord column is tried again.
- **Not verified:** none of the facts' numbers matches a file on this
  machine, the whole check's verdict is the scenario's word without a log,
  and whether the worker's thread on K has room is open
  ([What failed](#what-failed-or-could-not-be-done)).

**The state after round 2.** The round began with master merged into the
branch, applied the patch of the column again and kept the lanes, then
changed the transition passes and kept that too. Every number and verdict
below is from the facts of the round, and each is recorded in one of its
two notes — [5.2](5.2-fjord-column.md#round-2) and
[5.3](5.3-transitions.md#round-2) — with what is measured and what is not.
In short:

- **In the tree, committed and on `origin`:** the merge of master
  (`cc6bc5c1…`), the column of the Fjord filled on lanes by default
  (`9316da6a…`), and the return before the transition passes of a block
  without a regular mesh, with one line of `#[inline]` (`f7d7d55d…`).
  **Two defaults changed:** how a block of the Fjord is filled, and the
  mesher's path on a block with an empty regular mesh.
- **Measured by the scenario's rule — once; by the endpoint, never.** One
  A/B in one binary: A 30.386 → C 16.790 µs a block, −44.7 %. The threshold
  is passed by the facts' word; its value is in no record of the repository
  and is in the scenario's code — the lanes a fifth under arm A
  ([Method](#round-2-the-scenario-in-its-code-and-in-the-journal-of-its-run)).
  **The endpoint E1 + E2 judged nothing**, neither the column nor the
  passes.
- **Measured, by no rule.** The probe of K, three runs after the column
  against the three of round 1's base: a load cheaper in all twelve pairs
  of run and phase — by the median of each phase 26.5–29.9 % a block — a
  frame off the teleport and none elsewhere, `mesh_usec` higher in eleven
  of the twelve. The bench before and after the passes, in two sessions:
  the price of the hint 13.887 → 3.602 µs on the block of uniform faces
  (−74 %), 21.592 → 11.217 µs on the one a sphere crosses (−48 %) and
  8.613 → 6.501 µs on the Fjord's (−25 %) — all of it the `#[inline]`'s;
  and K three times after the passes: a mesh 30.2 µs at the arrival
  against 35.2 at the base of round 1, and no frame.
- **The passes were kept by the scenario's rule too** — one the facts did
  not name, and which the code holds
  ([Method](#round-2-the-scenario-in-its-code-and-in-the-journal-of-its-run)).
- **Kept by the confirmer:** the column, *keep* at 0.85 with eleven
  objections; the passes, *keep* at 0.8 with seven. A verdict that gates
  nothing: by the code the commit and the push follow it whatever it is.
- **Not measured.** A block that a passage crosses — the mine; ARM, Apple
  Silicon and WASM; Bit8 and Bit64 on the arms; **Bit32 — the depth of the
  demo and of K — on a bench: the 44.7 % is at Bit16**; the return's own
  gain; E1 and E2 by the endpoint's rule.
- **The whole check at the end of the round:** `verify: OK, 12 steps run,
  3 skipped` — the scenario's word; no log of it was written, **and the
  tail of its output is in the journal of the run**. Once more after the
  history was rewritten, from a cold build and with its log kept: the same
  verdict
  ([The synchronisation after the history rewrite](#the-synchronisation-after-the-history-rewrite)).
- **Not covered:** ThreadSanitizer, the render bench, real weak devices,
  ARM and Apple Silicon. The whole check builds for this machine alone.
- **Not decided:** **which hypothesis is prototyped next**.

**The state after round 3.** Master was merged into the branch four times in
the round; **no default changed**; two measuring changes were committed and
each is on `origin`. A rule for the round was written down before its first
measurement and is kept as written
([Method](#the-rule-of-round-3-written-before-measuring)). Every number and
verdict below is from the facts of the round, and each is recorded in
[5.2](5.2-fjord-column.md#round-3-the-arms-at-the-depth-of-the-demo) or
[5.4](5.4-counters.md), or in the scenario's own
[file of facts](facts/round-3.md), with what is measured and what is not.
In short:

- **In the tree, committed and on `origin`:** three rows of the generator at
  Bit32, the depth of the demo (`e8e3a00…`), and the counters of the round
  (`eee46da…`) — ten fields on the PROBE line: the three sums of the pool's
  threads, the queue's peak and the publication in three parts. **No
  default changed: the engine computes what it computed at the end of
  round 2.**
- **Measured — by the scenario, three runs.** The Fjord column at Bit32: A
  26.264, B 23.913, C 16.169 µs a block — **at the depth of the demo the
  lanes are 38.4 % under the closure**; the same session gives 43.2 % at
  Bit16 ([5.2](5.2-fjord-column.md#round-3-the-arms-at-the-depth-of-the-demo)).
  The depth itself was read from the code, not off a running terrain.
- **Measured — the base of the round on K**, three runs after the third
  merge: the time to calm 100.4, 83.2, 0 and 65.8 ms at the arrival, the
  teleport, the flight and the step back; no frame over 25 ms; a loaded
  block 28.1 µs and a mesh 29.9 µs at the arrival
  ([Baseline](#the-base-of-round-3-and-the-rows-at-two-depths-round-3)).
- **Measured — the counters on K.** At the arrival the one thread of the
  pool spends 44.7 ms inside its tasks, 534.9 ms waiting for work and 1.1 ms
  in the loop of the runner: inside the tasks 8 % of the three. The
  publication of the arrival, in the worst update of each part — the three
  maxima are not one update's: 6284 µs on colliders, 21 on freeing and
  5272 on meshes. **The share of uniform blocks was not
  counted**, for meshes or for loaded data
  ([5.4](5.4-counters.md#what-came-of-it)).
- **Judged by the rule of the round — once.** Its first point, on the
  counters: the price of a loaded block moved by 1.8 % against the base,
  over the rule's 1.5 % — by the rule's letter *the instrument distorts,
  and that is written down*; what follows from that the rule does not say.
  A mesh moved by 0.4 %. **The counters are in the tree** (`eee46da`). By
  the code of the run they stayed because its conditions held — green quick
  checks, the reviewer's list empty or the repair after it green, three runs
  of K passed and a green smoke run — and none of the five points the
  reviewer was given names a distortion: the reviewer is asked before the
  probe that computes it. **The reviewer's verdict is in no record**, and
  the decision to keep a change that distorts was written down by nobody
  ([5.4](5.4-counters.md#decision)). **Its second point judged nothing**: no
  speed-up was tried. **The endpoint E1 + E2 judged nothing**, as before.
- **Not made: the uniform mesh block without the gather.** The scenario's
  code makes the prototype only when the share of uniform mesh blocks at the
  arrival is at least 25 %; not counted, it was not made, no confirmer was
  asked, and **there is no `5.5`** — the "drop" among the facts is a value
  the code holds for that case
  ([Hypotheses](#hypotheses), its last block).
- **What master brought** — read, not built or run: after its first merge
  nothing of the pipeline the round measures, and in that one a single
  function off the publication path of a terrain; and two methods to carry
  to the places R&D 5 measures, named and not built
  ([Survey](#survey)).
- **The whole check at the end of the round:** `verify: OK, 12 steps run, 3
  skipped` — the scenario's entry in the file of facts, with the command and
  no tree beside it; not run by the scribe. On which tree it ran the entry
  does not say: by the order of the code it was `092f4ca…` with the file of
  facts uncommitted, an inference; the five tests of the counters' commit
  are in its second step, and no line names them
  ([The full check](#the-full-check)). **From the first
  merge to 19:28 one test of the gate's Python suite was red**, by the file
  of facts, and no check saw it.
- **Not covered:** ThreadSanitizer — the counters add state shared between
  threads —, the render bench, real weak devices, ARM and Apple Silicon.
- **Not decided:** **which hypothesis is prototyped next**, and whether the
  rule of round 3 stands for the next round ([After round 3](#after-round-3)).

**Round 4, first half.** Began 2026-12-26: the rule written down before one
measurement ([Method](#the-rule-of-round-4-written-before-measuring)), master
merged once at the opening (`2962a64…`); **no default changed**. The numbers
are the scenario's, from [facts/round-4.md](facts/round-4.md) or 5.6's counts;
the theorists' and the skeptic's words are theirs. In short:

- **In the tree, on `origin`:** the instruments (`d148abd…`) — of code the
  probe script alone (`rust/demo/tools/stream_probe.gd:73-94`): a line to a
  frame under `--trace=<file>`, a ladder under `--sweep=<speeds>`, neither at
  work without its flag (`:239-240`); three traces in `facts/round-4/`.
- **With the instruments three runs on K passed** (the scenario's word).
  **The rule's first point, once — three prices outside the 3 %, each lower:**
  a loaded block at the arrival 29.0 → 20.8 µs, a mesh 31.4 → 23.0, a teleport
  mesh 32.2 → 30.4. By its letter *the instrument distorts, and that is written
  down* — nothing follows in the code. That the instruments cause it is not
  established: each price at one of two values ([5.6](5.6-capacity.md), §2).
- **The ladder on K**, three runs — medians, tails over the three:
  **the step 2 alone holds, 3 of 3** — tail 33.2–33.3 ms; at 1, 2.5 and 4 no
  frame over 25 ms but the tail 66–67 ms; at 3, 100 ms; at 5 and 6, 82–84 ms;
  at 8, 10 and 12 the worst frames 34.5, 50.2, 49.6 ms and the frames over
  25 ms 3/3/2, 4/2/4, 10/10/5 — **44 in all**, one of them at step 6 (run 1).
- **The capacity of K (E3) by the second point: no value** — no run holds at
  the step 1, its tail 66.3–66.7 ms over the 50: **n/a, n/a, n/a; the median
  n/a**; what it is worth once the instrument distorts, the rule does not
  say. **The third point judged nothing** (no speed-up tried), **nor E1 + E2.**
- **Two lenses — the theorists' words: a reading and a model, not an
  experiment.** *Frames to calm:* three idles at hand-overs make the time to
  calm; the rule's 50 ms is three K frames — one transition off is a coin toss,
  two a capacity of 5 in each run, 6 in two of three; the 44 frames, most
  likely, freezes of K's CPU quota. *The main thread:* 77.2–80.9 % of the
  publication is colliders, and the three-frame tail straddles the 50 ms —
  **a question to the lead and the owner of the rule, not to the engine.**
- **The skeptic — its words as the scenario gave them; the scribe found
  them in no file; [Hypotheses](#hypotheses) keeps the older two notes at *rework*.**
  *To prototype:* [paging-plan-same-tick](hypotheses/paging-plan-same-tick.md), first;
  [binding-publish-budget-tail](hypotheses/binding-publish-budget-tail.md), second; *rework*:
  `paging-inline-remesh-slice`, `paging-k-quota-freeze-frames`,
  `binding-collider-build-on-need`, `binding-collider-physics-pump-thread`.
  Six notes under `hypotheses/`. **Not decided:** which goes next.
- **Not measured.** K is an emulation — one CPU on two cores, a Godot that
  renders nothing; real weak devices, ARM, Apple Silicon and the render were
  not measured. No bench, smoke run or whole check in the file of facts, and
  the scribe ran no `cargo`, Godot nor script. Unverified, the theorists say:
  the scheduler's time on K, the frames in a flight's tails, the freezes of the
  quota — `cpu.stat` not read, no rerun with `CPUQuotaPeriodSec=10ms`.

**Round 4, the arms.** The second half of round 4, 2026-12-26: the
supplement to the rule — after the base of the ladder, before the first arm;
the lead's decision, the owner not asked
([Method](#the-rule-of-round-4-second-half--a-supplement-written-after-the-base-of-the-ladder-and-before-any-arm));
**no default changed, nothing adopted.** The numbers are the scenario's,
from the [facts](facts/round-4.md) or 5.7's counts ([5.7](5.7-arms-of-round-4.md)). In short:

- **In the tree, on `origin`:** the supplement (`0182246…`), the instruments
  (`1f48390…`, the probe script alone), the session (`4813604…`), the
  prototype's record (`27f67a8…`); 33 traces more in `facts/round-4/`.
- **Measured — one session on K, eight arms of three runs; the session
  holds.** A and A′: phases 5/5/0/4 frames, (a) 0, (b) 2, (c) 25. **B**
  (`--plan=inline`), **C** (`--budget-msec=12`) and **D** (both) win by the
  ladder — (a) 2.5, 2, 6; (c) 16, 22, 13 — none by the standing phases; **E**
  (physics on a separate thread) wins the ladder and fails *not worse* (step
  5: 2 frames over 25 ms against 0). C and E are levers, measured as they are.
- **The stand:** of A's 45 frames over 25 ms all 45 lie on steps where the
  cgroup froze; at 10 ms 1, at 1 ms 0, the worst frame 57.3 → 28.0 → 18.8 ms
  — with the same tails at the steps 1–3 and the same three counts, longer
  tails at 8–12, a dearer publication. The period of K is the owner's to
  change; numbers and advice in [5.7](5.7-arms-of-round-4.md#the-stand).
- **The prototype** of [paging-plan-same-tick](hypotheses/paging-plan-same-tick.md)
  — the plan awaited when the pool is idle — built, flown base ×3, candidate
  ×3, base ×3: the base's counts in every run, no win, reverted, the
  confirmer not asked. **By its traces and the engineer's word the candidate
  flew with the wait off**: the wait, on, is not measured on K
  ([5.7](5.7-arms-of-round-4.md#the-prototype)).
- **Not measured.** K is an emulation — one CPU on two cores, no rendering;
  the budget of publication with rendering; real weak devices, ARM, Apple
  Silicon. **Not decided:** the period of K, which hypothesis goes next.

**Round 4, the wait and the physics baseline.** 2026-12-26: the prototype's
second attempt, adopted with the default 0, and the base of the physics
([5.8](5.8-plan-wait-and-physics-baseline.md); the numbers are the
scenario's, in the [facts](facts/round-4.md)). In short:

- **Built, in the tree:** the wait in the core, **off by default** — its
  setter in the binding, four counters, the probe's `--plan-wait=`
  (`c2e2930c…`); the physics probe (`ac0f454a…`) and the baseline
  (`f2b66799…`). **No default changed.**
- **Measured — the wait on K, one library, three series, the session holds:
  a win by the rule and the supplement** — (a) 0 → 2.5, (b) 2 → 12,
  (c) 25 → 16; not the standing phases, 4/5/0/3 against 5/5/0/4. **The wait
  stood and hit**: 3271 waits, 3256 hits in a run. *Keep* stands on a second
  series — by the lowered code and the traces, flown after the confirmer's
  *rework* on a library built again; the base's six did not fly again.
- **The owner decides** whether the wait is on by default or in the demo on
  the weak profile. **The physics: the base is taken, nine cells, and the
  session does not hold** (`to_idle_ms` 8907.1 against 7702.2); the cells
  with the physics thread on passed no run. First motion 369 ms on K1, 154
  on K4 with the port's pool 4.
- **Not measured.** The wait with a render, on a slower core, after two
  merges of master; real weak devices, ARM, rendering and the GPU — K1 and
  K4 are quotas of a cgroup. **Not decided:** the wait's default, the period
  of K, which hypothesis goes next.

The lines this note cites in the three files the metric changed —
`rust/demo/tools/stream_probe.gd`,
`rust/voxel-core/benches/block_task_bench.rs` and
`rust/voxel-core/src/terrain/voxel_terrain_core.rs` — are those of the tree
at `f605c77f`; the notes under `hypotheses/` and `survey/` keep those of
`97a074e5`, as their headers say. The notes of round 2 cite the trees of
their own commits, `9316da6a…` and `f7d7d55d…` — SHAs from before the
rewrite of the history; what they name now is the table under
[The synchronisation after the history rewrite](#the-synchronisation-after-the-history-rewrite).
A second reading of the
notes of round 1 revised them; what it found unverified is marked in
[5.1](5.1-measure.md) and in the part of [5.2](5.2-fjord-column.md) that
round 1 wrote, and the questions put to that round are answered under
[The owner's questions after round 1](#the-owners-questions-after-round-1).
*The records of round 3 were read a second time too*: the passages that
reading changed are marked *Second reading* in this note and in
[5.4](5.4-counters.md), and the questions it put in the owner's name are
answered under [The owner's questions after the second reading of round
3](#the-owners-questions-after-the-second-reading-of-round-3).
The notes of round 3 cite SHAs of the clone — `e8e3a00…` for
[5.2](5.2-fjord-column.md#round-3-the-arms-at-the-depth-of-the-demo) and
`eee46da…` for [5.4](5.4-counters.md) — and each says so. **One file moved
twice in the round:** `rust/voxel-gdext/src/terrain.rs` took seven lines at
`:227` in the first merge of master and more from the counters, so a line of
it that a note of an earlier round cites is that many lines higher in the
tree now ([After round 3](#after-round-3), item 11).

Names used in this note:

- **The run** is the scripted workflow that opened the study. It synced the
  branch, ran the check, ran the nine bench targets and the stream probe,
  and had the survey and the hypotheses written and screened. From round 1
  on the same workflow is called **the scenario**: it builds, measures and
  commits the round, and **the facts** of a round are what it hands the
  scribe with the task of writing the round's notes — the text of that
  task, not a file; no raw output comes with it. *Second reading:* that
  text and the raw output of every call are in the journal of the run,
  which is kept outside the repository
  ([the scenario in its code](#round-2-the-scenario-in-its-code-and-in-the-journal-of-its-run))
  — still in no file of the repository. *Round 3, second reading:* for the
  runs of this round no such journal was found. The text of every ask the
  scenario gave is in the client's model IO logs, outside the repository,
  for the three actors that have one — the scribe of [5.4](5.4-counters.md),
  the reader and the scribe of the record — and for no other: what the
  engineer, the reviewer and the confirmer were asked and answered is in
  none ([Checks of round 3](#checks-of-round-3)).
- **The reading** is the independent reader's list of what was unclear or
  unsupported in the first version of the notes of the round; each item the
  scribe could check, it checked. *Round 2:* the second such list, on the
  records of the round, is answered under
  [The owner's questions after round 2](#the-owners-questions-after-round-2).
  *Round 3:* the third, on the records of that round, under
  [The owner's questions after the second reading of round
  3](#the-owners-questions-after-the-second-reading-of-round-3).
- **The confirmer**, and in round 2 **the engineer** and **the reviewer**,
  are steps of the scenario, known to the facts only by what the facts
  quote of them: the engineer's work and what it ran, the confirmer's
  verdict, objections and reading of novelty. *Second reading:* in the
  scenario's code the confirmer is an agent with the skeptic's persona,
  and its confidence is a field of its answer with no formula behind it;
  and by the journal of the run every step of round 2 — the engineer, the
  reviewer, the confirmer, the chronicler and the reader — ran on one and
  the same model, so their independence is of task and of not seeing one
  another's work, not of model
  ([Method](#round-2-the-scenario-in-its-code-and-in-the-journal-of-its-run)).
  **By what rule the confirmer sets its confidence is in no record.**
- **The file of facts** (round 3) is what the fourth point of the round's
  rule asked for: a file in the repository,
  [`facts/round-3.md`](facts/round-3.md), that the scenario fills itself
  with what its commands printed — the PROBE lines of every run verbatim,
  the HEAD each library was built from, the medians and the last run's row
  of each bench session, and the last line of the whole check. What it does
  not hold — the rows of the other runs, a log of the check — its own
  introduction says. **The scout** is the step that inventories what a merge
  of master brought, in a note under `survey/`; **the code of the run** is
  the lowered form of the scenario's draft that a run actually executed,
  kept on this machine alone under `.zcode/workflow-runs/`, where git does
  not look ([Checks of round 3](#checks-of-round-3)). **Two numberings of
  one draft.** The rule's section and the introduction of the file of facts
  cite the draft as it stood at 19:01, when the rule was committed; the
  draft was written again at 19:08:41, and from the base of the round on
  every line is 86 lines lower, because the section of the second merge of
  master was put in before it. The rule's section is left as it was
  written — the scenario's own order — so its numbers are the old ones;
  every other citation names the file and gives the new number
  ([Checks of round 3](#checks-of-round-3)).
- **The run's record** is the list of facts the run handed to the scribe
  with the task of writing this note: the base commit, the verdict of the
  check, the Criterion table, the four probe runs, the list of the survey
  notes, and the hypotheses as one JSON with their verdicts, confidences
  and changed versions. It is not a file in the repository. Its tables are
  copied into [Baseline](#baseline) and its verdicts, confidences and
  changed versions into [Hypotheses](#hypotheses); nowhere else are they
  kept.
- **The survey** is the set of read-only notes under `survey/`, one to an
  area.
- **The notes** are the fifteen hypothesis notes under `hypotheses/`: a
  claim by one author and, appended to it, a screening by another.
- **The skeptics** are the authors of the screenings — the *Screening*
  section of a note: its objections, its gain estimate, its decisive
  experiment and its verdict.
- **The scribe** wrote this note and the lines of the experiment log and
  the plan, and ran only the read-only checks listed under
  [Commands](#commands).

## Question

What keeps the engine from holding more voxels in one frame on a weak
machine, and which change buys the most of it for the least risk?

- **A frame** is the 16.67 ms of 60 frames a second. The stream probe runs
  under `--max-fps 60` and refuses another cap
  (`rust/demo/tools/stream_probe.gd:129`).
- **A weak machine** is two things here. **K** is the release gate's
  emulation: one CPU on two cores from a systemd scope (`CPUQuota=100%`,
  `MemoryMax=2G`, `taskset -c 0-1`) around a Godot that renders nothing. In
  it the demo takes the `low` profile and its pool has one thread
  (`rust/docs/RELEASE_GATE.md:10-17`, `:224-228`). K shows what the paging
  costs on one thread and nothing of a weak GPU, slow memory, a throttling
  phone or a seeking drive (`rust/docs/RELEASE_GATE.md:14-17`). The one
  real weak device on record, a Galaxy A16, is bound by its GPU
  ([measures](survey/measures.md), Summary).
- **The measure is not settled.** No probe, benchmark or workload of the
  repository prints how many samples a frame loads, meshes or re-meshes; the
  survey could only derive a count by joining two records
  ([measures](survey/measures.md), Summary and *What is missing*). What is
  measured is time: a probe phase's time to calm, its worst frame, its
  frames over 18 and 25 ms (`rust/docs/COAST_BENCH.md:389-392`), and the
  time of one block at each stage of the pipeline. *Round 1:* the probe
  prints the blocks a phase loads and meshes now; samples a frame is still
  derived from them, not printed, and by two formulas that are not to be
  set side by side ([5.1](5.1-measure.md#question)).
- **The endpoint is not frozen.** The experiment log (`research/README.md`)
  says the [4.0 protocol](../rd04-method/protocol.md) defines the controls
  for subsequent measurements, and the protocol asks to freeze the controls,
  the workload and the primary endpoint before a candidate runs
  (`research/rd04-method/protocol.md:6-7`). For this study the endpoint is
  an open item under [Next](#next). *Round 1:* the endpoint and the rule of
  a win were frozen for the round, in their form
  ([Method](#the-endpoint-and-the-rule-of-a-win-frozen-for-round-1)); the
  value of the acceptance threshold is in no record, so the rule has judged
  nothing. *Round 2:* the endpoint still judged nothing. The scenario's own
  rule of three conditions took the column once — the lanes a fifth under
  arm A, a threshold set in the scenario's code and not in the repository —
  and its rule of three other conditions took the passes
  ([Method](#round-2-the-parsing-corrected-and-the-rule-as-it-was-applied),
  [the scenario in its code](#round-2-the-scenario-in-its-code-and-in-the-journal-of-its-run)).
  *Round 3:* a rule for the round was written down **before** its first
  measurement — thresholds on the target rows, on the control rows and on
  the rows that are not targets, the probe of K and a confirmer
  ([Method](#the-rule-of-round-3-written-before-measuring)); its second
  point has judged no speed-up, because none was tried, and the endpoint
  judged nothing in that round either.

The survey took six areas of the engine — generation, meshing, storage,
paging, destruction and the Godot boundary — one note on the measures and
the open leads, and one on prior art. The hypotheses fall in four of the
areas — generation, meshing, paging and destruction — and none in storage
or at the Godot boundary. *Round 2:* seven notes more under `survey/` —
an inventory of what master's merge brought,
[master-changes-round-2](survey/master-changes-round-2.md), and five web
studies of other engines with an [index](survey/engines.md). None of the
seven was read by the scribe of this revision, and none is summarised here.
*Round 3:* two inventories more, of what master's first and second merges of
the round brought, summed up under [Survey](#survey).

## Baseline

### The tree

| What | Value | How it is known |
| --- | --- | --- |
| Branch | `poc_new_math_formula` | `git rev-parse --abbrev-ref HEAD` |
| Base commit | `97a074e5de71b8cde50401aa01c1115fd862be37` | `git rev-parse HEAD` |
| Sync with master | a fast-forward to `origin/master` that brought in 1 commit of master | `git reflog`: `merge origin/master: Fast-forward`, 2026-12-25 00:59:04 +0200; `git rev-list --count 5d7ee930..97a074e5` → `1`; `git merge-base --is-ancestor 5d7ee930 97a074e5` → exit 0 |
| `master` and `origin/master` | `5d7ee930` (the tip at the clone) and `97a074e5` | `git for-each-ref refs/heads/master refs/remotes/origin/master` |
| Working tree | before this note: only the untracked `research/rd05-new-math/`. After it: that directory and two modified files, `research/README.md` and `research/PLAN.md`. None of it is committed. | `git status --short` |

The tip of the branch is the tip of `origin/master`: the branch has no
commit of its own. What the master commit brought is inventoried in
[master-changes](survey/master-changes.md): one production file,
`rust/voxel-core/src/edition/grouping.rs`, and nothing under `generators/`,
`meshers/`, `terrain/`, `storage/`, `streams/` or `tasks/`. The sync changed
none of the code the benchmarks below time.

*Round 1.* The scenario committed the opening record as
`ce1bcc91972231304b067ce6e812090795011e8d` (2026-12-25 05:07:14 +0200) and
the metric as `f605c77f850bb1d74e759c06470e44872722d500` (06:35:31), which
changes six files under `rust/` and nothing of a generator
([5.1](5.1-measure.md)). At the scribe's check, 2026-12-25 09:29, `ce1bcc91`
was the tip of `origin/poc_new_math_formula` and `f605c77f` one commit ahead
of it (`git ls-remote origin poc_new_math_formula`;
`git rev-list --left-right --count origin/poc_new_math_formula...HEAD` gives
`0 1`). The prototype of [5.2](5.2-fjord-column.md) is in no commit.

*Round 2.* **Master was merged into the branch**: `cc6bc5c1…`, 2026-12-25
10:21:11 +0200, "Merge master into poc_new_math_formula" — a true merge,
whose first parent is `a020a37f…` (the record of round 1) and whose second
is master's tip `c1ab835b…`. It brought five commits of master, from 01:02
to 02:28 — `17f70e45`, `311793b5`, `4fafb9df`, `90504053`, `c1ab835b` —
and 65 files; none of them under `generators/`, `storage/`, `terrain/`,
`meshers/` or in the probe script (`git diff --name-only cc6bc5c1^1 cc6bc5c1`,
and a `grep` for those paths over it: 0). What the merge brought is
inventoried in [master-changes-round-2](survey/master-changes-round-2.md).
After it the round committed:

| Commit | Time | What |
| --- | --- | --- |
| `331bef93…` | 11:11:22 | the inventory of master's changes |
| `9316da6a…` | 11:56:04 | **the column of the Fjord filled on lanes by default** — five files, 944 insertions, 53 deletions (`git show --stat 9316da6a`) |
| `2bb48e4f…`, `21621fd4…`, `1d3a51d2…`, `be47253d…`, `7d791365…` | 12:23 to 12:35 | five surveys of other engines and their index |
| `cbf9eab6…` | 12:56:30 | [5.2](5.2-fjord-column.md), the record of the column |
| `f7d7d55d…` | 14:44:30 | **the return before the transition passes, and the sampler inlined** — two files, 1 089 insertions, 18 deletions (`git show --stat f7d7d55d`) |
| `c3e2d672…` | 15:20:56 | [5.3](5.3-transitions.md), the record of the passes |

At the scribe's check, 2026-12-25 15:29, `HEAD` was `c3e2d672…` and so was
the tip of `origin/poc_new_math_formula`
(`git ls-remote origin poc_new_math_formula`;
`git rev-list --left-right --count origin/poc_new_math_formula...HEAD` gives
`0 0`); the working tree was clean and no stash existed. Two commits after
the merge touch `rust/`: the two of the table in bold
(`git log cc6bc5c1..HEAD -- rust`).

*Round 3.* **Master was merged into the branch four times** — the first by
the scenario at the opening of the round; the second, the third and the
fourth at the owner's request, the second by the scenario and the last two
by hand while steps of the round were reading (the file of facts, `:180-204`
and `:269-282`):

| Merge | Time | Second parent | Commits of master brought | Files |
| --- | --- | --- | ---: | --- |
| `dd516cb2010b…` | 18:22:01 | `cd4acb1…` | 12 | 228, +15 953/−313 |
| `8fc8e7bb…` | 19:16:28 | `8685a24…` | 2 | 54, +2 348/−106 |
| `10c8f1f…` | 19:23:01 | `50b80e6…` | 1 | 66, +1 363/−174 |
| `e86b220…` | 20:33:18 | `4376541…` | 3 | 53, +8 334/−31 |

— the scribe's `git log -1 --format='%p'`, `git rev-list --count
<merge>^1..<merge>^2` and `git diff --shortstat <merge>^1 <merge>`
([Checks of round 3](#checks-of-round-3)); the first parent of the first is
the record of round 2, `fb47de3…`. **What the merges touched of what the
round measures.** By `git diff --stat <merge>^1 <merge> -- rust/voxel-core
rust/voxel-gdext rust/demo`: the first changed the add-on —
`rust/voxel-core/src/destruction/`, the mine's scenes and scripts under
`rust/demo/` — and six files of the binding's sources: `cave.rs`, `lib.rs`,
`meshers.rs`, `mine_levels.rs`, `mine_stream.rs` and `terrain.rs`, the last
by eleven lines in one function, `cube_faces`
(`rust/voxel-gdext/src/terrain.rs:227-244`), called from
`build_mesh_with_collision` (`rust/voxel-gdext/src/meshers.rs:1365`, the
call at `:1394`) and from the add-on's `poll_page`
(`rust/voxel-gdext/src/mine_stream.rs:53`) — and no terrain's publication
calls it. **None of the other three changed a file under
`rust/voxel-core`.** In all four the files of the pipeline the round times
are the same blobs — `threaded_task_runner.rs`, `lod_terrain.rs`,
`mesh_block_task.rs`, `voxel_terrain_core.rs`, `stream_probe.gd`,
`fjord.rs`, the two benches, `world.gd` and `quality.gd`, and `terrain.rs`
in the last three — and no merge touched `rust/Cargo.toml` or
`rust/Cargo.lock`.
What master brought is inventoried by the scout in
[master-changes-round-3](survey/master-changes-round-3.md) and
[master-changes-round-3b](survey/master-changes-round-3b.md)
([Survey](#survey)). The round then committed:

| Commit | Time | What |
| --- | --- | --- |
| `a71e8a9…` | 18:47:07 | the inventory of master's first merge |
| `69cb0ed…` | 19:01:17 | **the rule of round 3 and the file of facts opened** — this note and `facts/round-3.md`, 224 lines; pushed at 19:01:18, and the first entry of a measurement in the file is of 19:04:56 |
| `af2bd53…` | 19:08:53 | the file of facts: the rows measured before the second merge, kept |
| `1857329…` | 19:28:26 | the study registered in `research/ADOPTION.md` — one row |
| `0b06a49…` | 19:47:38 | the inventory of master's second merge |
| `e8e3a00…` | 20:36:44 | **three rows of the generator at Bit32** — one file, 72 insertions, 42 deletions |
| `4f6c0fc…` | 20:57:49 | [5.2](5.2-fjord-column.md), its section of round 3 |
| `eee46da…` | 22:26:50 | **the counters** — eight files, 1 067 insertions, 31 deletions |
| `092f4ca…` | 22:47:48 | [5.4](5.4-counters.md) |

At the scribe's check, 2026-12-25 23:12, `HEAD` was `092f4ca…` and so was
the local `origin/poc_new_math_formula` (`git rev-list --left-right --count
'HEAD...@{u}'` gives `0 0`; not fetched), and its reflog shows every commit
of the table pushed within seconds of being made. The working tree held one
modified file at that check — the file of facts, 126 lines uncommitted,
everything after the entry of 19:08:53 — and no stash existed. *Second
reading, 2026-12-26 00:01:* the same `HEAD` and the same `0 0`, and six
modified files — that file and the five of this record, which the scenario
commits after the revision (the lowered code, `:2501-2505`); still no
stash. The local `master` is at
`371572e…`, behind the tip that was merged; nothing of master is outside
the branch (`git rev-list --count HEAD..origin/master` gives `0`). Of the
round's own commits two touch `rust/`: the two in the table in bold.

### The full check

`scripts/verify.sh --with-godot` on the base gave **`verify: OK, 12 steps
run, 3 skipped`**: the twelve steps that ran passed, and three that run
only under a flag the run did not give were left out. It is the run's
result; the scribe did not run it again. The log the run kept outside the
repository (`/tmp/rivenfjord-verify-warm.log`, local, not committed) ends
with the three steps it left out — the API dumps and comparison
(`--with-api` not given), the ThreadSanitizer tests (`--with-tsan` not
given) and `cargo audit` (`--with-audit` not given) — then `verify: OK, 12
steps run, 3 skipped` and `verify rc=0 01:07:15`; its line 8829 has the
smoke test passing on the commit the library was built from, `97a074e5…`.
The script moves into `rust/` itself (`rust/scripts/verify.sh:38`), so
`rust/scripts/verify.sh --with-godot` from the root of the repository is
the guide's `scripts/verify.sh --with-godot` from `rust/` (`AGENTS.md:108`).

*Round 2.* At the end of the round the scenario reports **`verify: OK, 12
steps run, 3 skipped`** — its word, given with the facts of the passes. The
scribe found no log of it: the only log of the check under `/tmp` is the
opening's. What fits it is on this machine: the smoke project's log,
`~/.local/share/godot/app_userdata/voxel_gdext_smoke_test/logs/godot.log`,
written at 15:28:49 and ending `=== result: 0 failure(s) ===`, and test
executables under `rust/target/debug/deps` built from 15:21 to 15:26, after
the last commit of the round. By the script's counting
([5.1](5.1-measure.md#correctness)) the three skipped steps were the API
dumps, ThreadSanitizer and `cargo audit`, and the smoke driver ran. The
scribe ran nothing.

*Second reading.* The tail of that check's output — its last 65 536
characters, exit 0, from 15:20:58 to 15:28:49 — is in the journal of the
run and ends with the three skipped steps by name and the verdict line; so
the three are read now, not counted. A full log of it was not written.
*And after the history was rewritten* the whole check ran again in the
fresh clone from a cold build, with its log kept: the same verdict, from
16:42:52 to 16:54:21
([The synchronisation after the history rewrite](#the-synchronisation-after-the-history-rewrite)).
The scribe ran nothing either time. **The check builds for this machine
alone**: `aarch64` and Android occur in the workflow only in the job
`android-smoke` (`.github/workflows/rust.yml:155-192`), which the script
of the check does not run.

*Round 3.* By the fifth point of the round's rule the whole check ran at
the end of the round, before this record: **`verify: OK, 12 steps run, 3
skipped`** — the scenario's entry in the [file of facts](facts/round-3.md)
(`:298-304`), written at 22:55:44, with the command and no HEAD beside it.
The scribe ran nothing and found no log of it. What fits it on this
machine: the debug library of the smoke project, built at 22:53:49; test
executables and libraries under `rust/target/debug/deps` written from
22:47:51 — three seconds after the commit of [5.4](5.4-counters.md) — to
22:53:49; and the smoke project's log of 22:55:44, 38 lines of the
shutdown-failure check alone, ending `=== result: 0 failure(s) ===`. By
the script's counting the three skipped steps were again the API dumps,
ThreadSanitizer and `cargo audit`; the script did not change in the round
(`git diff --stat b9c434f HEAD -- rust/scripts/verify.sh` gives nothing).

*Second reading.* **The tree of that check is named nowhere.** The entry
holds the command and the last line alone. By the order of the code the
check runs after the commit of [5.4](5.4-counters.md) and before the record
of the round (the lowered code, `:2447`, between `:2286-2288` and `:2455`),
so it ran on `092f4ca…` with the file of facts uncommitted — an inference
from the code, not a record. **The five tests the counters' commit added**
stand in the lib targets of three crates, so the step that runs them is the
script's second, `cargo test --locked --workspace`
(`rust/scripts/verify.sh:115`):
`rust/voxel-core/src/tasks/threaded_task_runner.rs:2674`, `:2762` and
`:2807`,
`rust/voxel-core/src/terrain/voxel_terrain_core/tests/timings.rs:273` and
`rust/voxel-gdext/src/terrain.rs:3023`, each under a `#[test]`. That they
ran and passed is read off the verdict line and the script's steps, not off
a list of tests; the scribe ran none.

**And one thing the round found about the gate.** After the first merge of
master the gate's Python tests were red for an hour, and no check saw it —
the scenario's own entry in the file of facts (`:198`), **not run by the
scribe**: `python3 -m unittest discover -s scripts/tests` from `rust/` gave
449 tests, 1 failure —
`test_consolidation.Consolidation.test_every_study_names_a_consumer_and_scope`:
the register `research/ADOPTION.md`, which master brought with `1288eeb`,
named no consumer for this study. The checks the scenario runs after a
merge are the four quick ones, and the whole check waits for the end of the
round. A row was added in `1857329…` — the scribe read the commit: six
lines, the study with the scope `Default` and the generator of the Fjord
as its consumer — and by the same entry the command then gave 449 tests,
OK; after the fourth merge, 456 tests, OK (`:277`).

### Cost of one block, this machine, today

Criterion, lower — median — upper, in the unit of the row. *Round 2, a
note on the name:* in every table of Criterion's rows in this note the
middle figure is the estimate of Criterion's `time:` line — a point
estimate from its model — and not the median of its samples, which
Criterion prints on a line of its own
([below](#the-rows-the-openings-table-had-not-round-2)). The machine is
an AMD Ryzen AI Max+ 395 with 32 threads (`lscpu`); the Godot on it reports
`4.8.stable.arch_linux.6b1d9928d` (`godot --version`). The run marks three
targets as noisy while it measured them; what that means, which rows it
touches and what follows from it is under
[Where the numbers come from](#where-the-numbers-come-from).

| Benchmark id | Unit | Lower | Median | Upper |
| --- | --- | ---: | ---: | ---: |
| `transvoxel/regular/sphere_16` | µs | 25.942 | 25.946 | 25.949 |
| `transvoxel/regular/sphere_32` | µs | 139.75 | 139.78 | 139.81 |
| `transvoxel/regular/sphere_64` | ms | 1.0320 | 1.0323 | 1.0326 |
| `mesh_block/single/sphere_16` | µs | 34.980 | 34.991 | 35.007 |
| `mesh_block/multi/sphere_16/32` | µs | 473.68 | 475.89 | 478.16 |
| `block_task/single/sphere_16` | µs | 42.498 | 42.509 | 42.521 |
| `block_task/single/sphere_16_halo` | µs | 29.102 | 29.109 | 29.118 |
| `block_task/parts/generate_16` | µs | 13.095 | 13.102 | 13.112 |
| `block_task/parts/gather_16` | µs | 15.651 | 15.692 | 15.754 |
| `graph/single/ground_16_no_noise3d` | µs | 9.5029 | 9.5808 | 9.6603 |
| `graph/single/ground_16_fbm` | µs | 112.87 | 112.91 | 112.94 |
| `graph/single/ground_16_fbm_no_noise3d` | µs | 9.4663 | 9.4891 | 9.5128 |
| `graph/parts/noise3d_16_lanes` | µs | 30.138 | 30.141 | 30.144 |
| `generators/simple_noise_16` | µs | 52.706 | 52.719 | 52.732 |
| `generators/parts/fjord_noise_16` | µs | 22.838 | 22.854 | 22.881 |
| `noise_lanes/crate_api/2d_block` | µs | 35.327 | 35.337 | 35.347 |
| `noise_lanes/lanes_4/2d_block` | µs | 16.702 | 16.705 | 16.708 |
| `noise_lanes/crate_api/2d_fjord` | µs | 35.279 | 35.288 | 35.299 |
| `noise_lanes/lanes_4/2d_fjord` | µs | 16.699 | 16.702 | 16.705 |
| `noise_lanes/crate_api/2d_random_signs` | µs | 31.376 | 31.381 | 31.389 |
| `noise_lanes/lanes_4/2d_random_signs` | µs | 16.700 | 16.703 | 16.706 |
| `noise_lanes/crate_api/3d_block` | µs | 72.524 | 72.545 | 72.565 |
| `noise_lanes/lanes_4/3d_block` | µs | 30.033 | 30.035 | 30.037 |
| `noise_lanes/crate_api/3d_block_at_origin` | µs | 65.643 | 65.752 | 65.918 |
| `noise_lanes/lanes_4/3d_block_at_origin` | µs | 30.039 | 30.041 | 30.043 |
| `noise_lanes/crate_api/3d_random_signs` | µs | 69.618 | 69.696 | 69.865 |
| `noise_lanes/lanes_4/3d_random_signs` | µs | 30.028 | 30.034 | 30.040 |
| `noise_lanes/crate_api/2d_fbm_block` | µs | 116.64 | 116.70 | 116.78 |
| `noise_lanes/lanes_4/2d_fbm_block` | µs | 46.726 | 46.731 | 46.736 |
| `noise_lanes/crate_api/3d_fbm_block` | µs | 223.53 | 223.57 | 223.61 |
| `noise_lanes/lanes_4/3d_fbm_block` | µs | 86.335 | 86.401 | 86.476 |
| `noise_lanes/crate_api/3d_fbm_5_block` | µs | 356.11 | 356.31 | 356.65 |
| `noise_lanes/lanes_4/3d_fbm_5_block` | µs | 140.66 | 140.69 | 140.74 |
| `noise_lanes/crate_api/3d_ridged_block` | µs | 227.04 | 227.07 | 227.10 |
| `noise_lanes/lanes_4/3d_ridged_block` | µs | 86.874 | 87.331 | 87.882 |
| `noise_lanes/crate_api/3d_pingpong_block` | µs | 251.93 | 252.47 | 253.17 |
| `noise_lanes/lanes_4/3d_pingpong_block` | µs | 91.282 | 91.289 | 91.294 |
| `noise_lanes/crate_api/3d_block_improve_xy` | µs | 81.141 | 81.219 | 81.334 |
| `noise_lanes/lanes_4/3d_block_improve_xy` | µs | 29.955 | 29.958 | 29.962 |
| `noise_lanes/crate_api/3d_block_improve_xz` | µs | 79.104 | 79.217 | 79.377 |
| `noise_lanes/lanes_4/3d_block_improve_xz` | µs | 30.210 | 30.212 | 30.214 |
| `meshers/blocky/lodge_library` | µs | 59.524 | 59.807 | 60.261 |
| `meshers/transvoxel/fjord_lod1` | µs | 45.442 | 45.702 | 46.006 |
| `meshers/transvoxel/fjord_lod2` | µs | 41.570 | 41.723 | 41.900 |
| `meshers/transvoxel/fjord_lod3` | µs | 40.934 | 41.008 | 41.105 |
| `streams/region_block/save_block_lz4` | µs | 12.935 | 12.976 | 13.036 |
| `streams/region_block/load_block_lz4` | µs | 1.4492 | 1.4494 | 1.4495 |
| `streams/region_4/save_all_lz4` | µs | 607.73 | 610.90 | 614.84 |
| `streams/region_4/load_all_lz4` | µs | 129.26 | 129.43 | 129.57 |
| `streams/block_codec/serialize_compress_lz4` | µs | 4.9719 | 4.9725 | 4.9733 |
| `streams/block_codec/decompress_deserialize_lz4` | µs | 1.0471 | 1.0474 | 1.0478 |
| `variable_lod/steady_state_tick/3-LOD converged` | ns | 421.29 | 423.93 | 427.38 |
| `variable_lod/steady_state_tick/3-LOD converged, timings on` | ns | 642.85 | 645.71 | 648.97 |
| `variable_lod/octree_motion_same_frontier` | µs | 5.0583 | 5.1423 | 5.2445 |
| `variable_lod/enter_burst_tick/3-LOD first tick` | ms | 1.4374 | 1.4504 | 1.4645 |
| `packed_array/voxel_access/set_voxel 16³ block` | µs | 2.6994 | 2.7038 | 2.7093 |
| `packed_array/voxel_access/fill 16³ block` | ns | 67.526 | 67.620 | 67.714 |
| `packed_array/voxel_access/get_voxel_f 16³ block` | µs | 2.2700 | 2.2717 | 2.2734 |
| `buffer_lifecycle/create + fill + compress + decompress` | ns | 155.63 | 155.89 | 156.16 |

### The rows the opening's table had not (Round 2)

*Round 2.* Before the patch of the column was written, the scenario ran
each of three bench binaries once on the merged tree `cc6bc5c1…` — the
base of round 2 — `generator_bench` (built 10:42:20), `graph_bench`
(10:42:48) and `block_task_bench` (10:44:15), and parsed their output with
its parsing **corrected**. In round 1 that parsing had read only the ids
Criterion prints on a line of their own: an id of 23 characters or fewer
is printed beside `time:` and was lost
([5.2](5.2-fjord-column.md#round-2-why-round-1-had-no-row-of-a)). The
table above shows it: its 59 ids are all of 26 characters or more, and the
16 saved ids it never held
([Where the numbers come from](#where-the-numbers-come-from)) are every
one of 23 or fewer — the scribe's count of the characters. The corrected
parsing is the scenario's; its parser is in no file the scribe has seen.

The run holds 30 rows. Ten are rows of the table above. The other twenty
the table never had: fourteen of the sixteen it lacks (the two
`meshers/cubes/*` are of a fourth binary, not run), and the six ids the
metric added in round 1, which [5.1](5.1-measure.md#the-block-with-transition-faces)
records. Every number is from the facts of the round: lower — median —
upper of that one run, in the unit of the row.

| Id | Unit | Lower — estimate — upper |
| --- | --- | --- |
| `generators/fjord_16` | µs | 29.960 — 29.965 — 29.971 |
| `graph/single/ground_16` | µs | 43.587 — 43.611 — 43.645 |
| `graph/threads/1` | ms | 3.1634 — 3.2042 — 3.2480 |
| `graph/threads/2` | ms | 3.4540 — 3.5145 — 3.5759 |
| `graph/threads/4` | ms | 3.8335 — 3.8651 — 3.8965 |
| `graph/threads/8` | ms | 3.9153 — 3.9476 — 3.9786 |
| `graph/threads/16` | ms | 5.1631 — 5.1976 — 5.2315 |
| `graph/parts/row_16` | µs | 5.7534 — 5.7540 — 5.7547 |
| `graph/parts/analysis_16` | ns | 130.78 — 131.53 — 132.36 |
| `graph/parts/noise3d_16` | µs | 74.755 — 74.831 — 74.926 |
| `block_task/single/sphere_16_halo_lod_hint` | µs | 43.604 — 43.609 — 43.615 |
| `block_task/single/sphere_r12_halo` | µs | 20.450 — 20.486 — 20.533 |
| `block_task/single/sphere_r12_halo_lod_hint` | µs | 41.951 — 41.990 — 42.045 |
| `block_task/single/fjord_16_halo` | µs | 20.844 — 20.873 — 20.913 |
| `block_task/single/fjord_16_halo_lod_hint` | µs | 29.601 — 29.606 — 29.610 |
| `block_task/single/fjord_16_dense_halo` | µs | 11.015 — 11.021 — 11.025 |
| `block_task/mt/1_threads` | µs | 971.89 — 991.11 — 1 035.5 |
| `block_task/mt/2_threads` | ms | 1.2463 — 1.3336 — 1.4214 |
| `block_task/mt/4_threads` | ms | 1.6672 — 1.7337 — 1.7990 |
| `block_task/mt/8_threads` | ms | 1.1416 — 1.1652 — 1.1751 |

The facts give the upper bound of `block_task/mt/1_threads` in ms; here it
is in µs, multiplied by a thousand. What the facts call the *median* is
the middle value of Criterion's `time:` line — the point estimate of the
slope, or of the mean where the bench has none — as the scribe read in the
files of this run; Criterion's own median lies elsewhere, percent-wise
apart on the ids of several threads.

The ten rows the table above has, run once more; all µs, both columns
lower — estimate — upper:

| Id | The opening's table | This run |
| --- | --- | --- |
| `generators/simple_noise_16` | 52.706 — 52.719 — 52.732 | 52.710 — 52.765 — 52.838 |
| `generators/parts/fjord_noise_16` | 22.838 — 22.854 — 22.881 | 22.844 — 22.875 — 22.920 |
| `graph/single/ground_16_no_noise3d` | 9.5029 — 9.5808 — 9.6603 | 9.4163 — 9.4341 — 9.4528 |
| `graph/single/ground_16_fbm` | 112.87 — 112.91 — 112.94 | 112.18 — 112.21 — 112.25 |
| `graph/single/ground_16_fbm_no_noise3d` | 9.4663 — 9.4891 — 9.5128 | 9.5910 — 9.6016 — 9.6122 |
| `graph/parts/noise3d_16_lanes` | 30.138 — 30.141 — 30.144 | 30.128 — 30.162 — 30.213 |
| `block_task/single/sphere_16` | 42.498 — 42.509 — 42.521 | 40.515 — 40.526 — 40.537 |
| `block_task/single/sphere_16_halo` | 29.102 — 29.109 — 29.118 | 29.499 — 29.545 — 29.609 |
| `block_task/parts/generate_16` | 13.095 — 13.102 — 13.112 | 11.232 — 11.296 — 11.363 |
| `block_task/parts/gather_16` | 15.651 — 15.692 — 15.754 | 14.036 — 14.041 — 14.046 |

**What is on disk.** Unlike round 1's numbers, twenty of these thirty rows
are still in Criterion's folder as the run left them, figure for figure —
the scribe's comparison, under [Checks of round 2](#checks-of-round-2):
the thirteen of `graph_bench` (written 10:42:53 to 10:43:51),
`block_task/single/sphere_16` (10:44:19), the four of `block_task/mt`
(10:44:58 to 10:45:12) and the two of `block_task/parts` (10:45:17 and
10:45:22). The three of `generator_bench` were overwritten at 11:24 by the
run after the decision on the column
([5.2](5.2-fjord-column.md#round-2-the-ab-in-one-binary)), and the seven
of `block_task/single` with the halo at 14:16 to 14:17 by the "after" of
the passes ([5.3](5.3-transitions.md#round-2-before-and-after)). Of those
ten Criterion holds no copy; **the journal of the run holds every line of
them**, as it holds the base run's thirty
([the scenario in its code and in the journal of its run](#round-2-the-scenario-in-its-code-and-in-the-journal-of-its-run)).
And since the synchronisation after the rewrite re-ran eleven of the ids in
the clone, Criterion's folder there holds rows of 16:57 to 16:58 for them;
the rows of 11:24 and of 14:16 to 14:17 are in the copy from before the
rewrite.

### The base of round 3 and the rows at two depths (Round 3)

*Round 3.* Every number in this subsection is the scenario's, from its
[file of facts](facts/round-3.md) or from the facts of the round; the
scribe ran no bench and no probe. A session is now three runs of one binary
for the target rows and two for the control rows, under `--warm-up-time 1
--measurement-time 3`; an entry of the file gives the median over the runs
of the estimate of each id and the triple of the last run — lower —
estimate — upper. **The rows of the other runs are not in the file.**

**The base of the round was taken twice.** Under `halo` at 19:04:56, on the
tree after the first merge of master; then master came twice more, and it
was taken again at 19:51:21 — the base every comparison of the round reads.
Both are in the file (`:138-149`, `:206-224`); the second, in µs:

| Id | The median of the 3 runs' estimates | The last run: lower — estimate — upper |
| --- | ---: | --- |
| `block_task/single/sphere_16_halo` | 29.594 | 29.560 — 29.611 — 29.663 |
| `block_task/single/sphere_16_halo_lod_hint` | 33.456 | 33.513 — 33.517 — 33.521 |
| `block_task/single/sphere_r12_halo` | 20.178 | 20.156 — 20.162 — 20.167 |
| `block_task/single/sphere_r12_halo_lod_hint` | 31.450 | 31.370 — 31.373 — 31.376 |
| `block_task/single/fjord_16_halo` | 19.838 | 19.834 — 19.838 — 19.842 |
| `block_task/single/fjord_16_halo_lod_hint` | 26.357 | 26.234 — 26.236 — 26.239 |
| `block_task/single/fjord_16_dense_halo` | 9.916 | 9.8942 — 9.8976 — 9.9041 |
| `block_task/single/fjord_16_dense_halo_lod_hint` | 9.916 | 9.9079 — 9.9098 — 9.9115 |

The control rows, two runs each: `streams/block_codec/serialize_compress_lz4`
4.877 µs (the last run 4.8667 — 4.8680 — 4.8703) and
`decompress_deserialize_lz4` 1.030 µs (1.0323 — 1.0332 — 1.0340). The
price of the hint — the row with it minus its twin — is on this base +3.862,
+6.519 and +11.272 µs on `sphere_16_halo`, `fjord_16_halo` and
`sphere_r12_halo`, and on the first base +4.103, +6.544 and +11.334 (the
scribe's subtraction; [Checks of round 3](#checks-of-round-3)). **No
speed-up was put against this base**: the rule's second point judged
nothing.

**The base on K** — three runs on the library built from `0b06a49…`, with
the flags of [The stream probe](#the-stream-probe) as the file of facts
gives them (`:103-130`). The medians — the scribe's, of the raw lines in
the file (`:236-238`), the same as the facts of the round give them:

| Phase | `calm_ms` | `worst_ms` | > 25 ms | loaded | meshed | `load_usec` | `mesh_usec` |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| arrival | 100.4 | 17.2 | 0 | 1 104 | 432 | 30 977 | 12 930 |
| teleport | 83.2 | 17.3 | 0 | 792 | 256 | 22 608 | 8 264 |
| flight | 0 | 17.6 | 0 | 4 992 | 2 272 | 182 350 | 98 096 |
| step back | 65.8 | 17.2 | 0 | 72 | 32 | 3 194 | 1 182 |

The worst frame is 17.1–17.8 ms over the twelve lines, and no frame went
over 25 ms. A loaded block costs 28.1 µs and a mesh 29.9 µs at the arrival,
by the medians of the three runs. **Run by run the base itself swings by a
frame at two phases**: the arrival calmed in 84.2, 100.4 and 100.4 ms, the
teleport in 83.2, 99.3 and 82.7. The rows against these are
[5.4](5.4-counters.md#measurements), the counters' three runs.

**The rows at two depths** — the generator of the Fjord at Bit16 and at
Bit32 and the four rows of the block task on the Fjord, one session, three
runs each — are in [5.2](5.2-fjord-column.md#round-3-the-rows-at-two-depths);
the six rows of the generator stand once more under
[Hypotheses](#hypotheses), in the block *Round 3 · silicon-fjord-column-lanes*.
**What is on disk.** Criterion's folder on this machine still holds the
last pass of that session and nothing newer: no file under
`rust/target/criterion` is newer than 20:34:11, and the slope's interval
saved for the three Bit32 ids is the facts' last run, figure for figure
([Checks of round 3](#checks-of-round-3)). The medians of the three runs
are the scenario's figures; of the two runs before the last Criterion keeps
no row.

### The stream probe

The [stream probe](../../rust/demo/tools/stream_probe.gd) under
`--max-fps 60`, as the guide's section
[Probe the paging without rendering](../../rust/docs/COAST_BENCH.md#probe-the-paging-without-rendering)
gives it: three runs on K (the scope, `--threads=1`), then one on the whole
machine with eight threads.

**The profile of the whole-machine run is not recorded.** In the scope the
demo's `auto` is `low` (`rust/docs/COAST_BENCH.md:434-436`). Without
`--profile` the probe takes the profile the machine picks for itself
(`rust/demo/tools/stream_probe.gd:148-149`, `:153`), and a machine that
gives the process as many threads as `high` asks and as much memory is
`high` unless the name of its adapter caps it
(`rust/demo/quality.gd:97-101`, `:140-145`, `:69-70`, `:115-123`). `high`
streams more than `low`: one level more, a longer view distance and
colliders on one level more (`rust/demo/quality.gd:39-46`). The line of the
run, which prints `profile=`
(`rust/demo/tools/stream_probe.gd:359`), was not kept and the run's command
is not recorded, so this is a reading of the code. It agrees with the
guide's table of the profiles on an older build
(`rust/docs/COAST_BENCH.md:612-619`): its row of `high` without the scope
is the one this run resembles, its row of `low` is not. **So the last row of
the table most likely shows another machine under another load. It cannot
be set against the three rows of K until it is run again with
`--profile=low`.**

Each phase cell is *time to calm / worst frame / frames over 25 ms*. The
run reports all four as passed — by its word; the scribe saw no log. The
guide's rule is exit status 0, one `PROBE` line each for `arrival`,
`teleport`, `flight` and `back` with `max_fps=60`, ten `PROBE edit` lines
and neither `SCRIPT ERROR` nor `ERROR` (`rust/docs/COAST_BENCH.md:468-470`).

| Run | Result | Arrival | Teleport | Flight | Step back | A stroke, frames |
| --- | --- | --- | --- | --- | --- | --- |
| K, run 1 | passed | 100.2 ms / 17.1 ms / 0 | 82.9 ms / 17 ms / 0 | 0 ms / 17.3 ms / 0 | 66.4 ms / 16.8 ms / 0 | 2, in each of the ten |
| K, run 2 | passed | 117.3 ms / 17 ms / 0 | 99.6 ms / 17.1 ms / 0 | 0 ms / 17.4 ms / 0 | 66.4 ms / 16.8 ms / 0 | 2, in each of the ten |
| K, run 3 | passed | 100.3 ms / 17.2 ms / 0 | 99.5 ms / 16.8 ms / 0 | 0 ms / 17.5 ms / 0 | 66.4 ms / 16.8 ms / 0 | 2, in each of the ten |
| The whole machine, eight threads | passed | 150.4 ms / 17.3 ms / 0 | 116.4 ms / 17.3 ms / 0 | 0 ms / 17.5 ms / 0 | 66.4 ms / 17 ms / 0 | 2, in each of the ten |

What the table says, and no more:

- On K no frame went over 25 ms and the worst was 16.8–17.5 ms; the flight
  left the pool nothing to finish; the step back calmed in 66.4 ms; every
  stroke showed in 2 frames.
- K's three runs differ by one frame at the arrival (117.3 − 100.2 = 17.1 ms
  against the 16.67 of a frame) and at the teleport (99.6 − 82.9 = 16.7 ms).
  A time to calm on K moves by a frame or not at all.
- The whole machine with eight threads took longer than K to calm at the
  arrival (150.4 against 100.2–117.3 ms) and the teleport (116.4 against
  82.9–99.6 ms), and the same time as K in the flight (0 ms) and the step
  back (66.4 ms). It is one run, and if its profile was `high`, as the code
  and the guide's table suggest, the longer calm is that of another load,
  not of the machine.

### Where the numbers come from

The two tables are the run's record. The scribe measured nothing, and it
could not tie the tables to files in every case:

- **Criterion.** The saved results of Criterion,
  `rust/target/criterion/<group>/<id>/new/estimates.json`, hold another
  series of the same ids, written 2026-12-25 01:33–01:40 by the nine bench
  binaries built at 01:31 (`ls rust/target/release/deps`; *round 2:*
  `generator_bench`, `graph_bench` and `block_task_bench` were rebuilt in
  the round and are on disk in their later builds only; the other six are
  still there as built at 01:31, `streams_bench` beside a build of
  14:17). The medians of
  the two differ by 0.00–3.36 %; the largest are
  `variable_lod/octree_motion_same_frontier` (5.1423 in the table, 4.9696
  saved) and `graph/single/ground_16_no_noise3d` (9.5808 against 9.4253).
  So the table and the saved series are two runs; which run the table is,
  and the filters and times it was run with, are not in what this note was
  written from. The saved series holds 75 ids — the 59 of the table and 16
  more, among them `generators/fjord_16` (30.05 µs, 30.042–30.056): the
  generator of the demo (`rust/demo/world.gd:48`), absent from the table,
  and the "before" of four notes — field-separable-column-memo,
  field-column-run-fill, silicon-fjord-column-lanes and
  paging-stream-miss-negative-cache. *Round 1:* the passes of the round
  rewrote the saved samples of `block_task/single/sphere_16_halo` and of
  `generators/fjord_16`, and wrote the six ids the metric added; the
  01:33–01:40 figures of the first two are no longer on disk. What the files
  hold now, against the facts of the round:
  [5.1](5.1-measure.md#the-facts-against-the-files-on-disk). *Round 2:* the
  base was run once more with the parsing corrected, and twenty of that
  run's thirty rows are on disk as it left them
  ([The rows the opening's table had not](#the-rows-the-openings-table-had-not-round-2)).
- **The guide's bench commands do not give the table.** The six commands
  the guide lists, copied under [The benches](#the-benches), call five
  targets (`transvoxel_bench`, `block_task_bench`, `graph_bench`,
  `generator_bench` and `noise_lanes_bench`) with filters that take fewer
  ids of them than the table holds. The rows of the other four targets
  (`mesh_block_bench`, `meshers_bench`, `streams_bench`,
  `variable_lod_bench`) have no command in the guide.
- **Noisy.** The run's remark names three targets — `transvoxel_bench`,
  `block_task_bench` and `graph_bench` — and says nothing more: not how
  noisy, nor in which id, nor against what. That is all the record holds.
  The rows concerned are the eleven of the groups `transvoxel/*`,
  `block_task/*` and `graph/*`, by a count of the table. At least six notes
  take the "before" of an estimate from rows of these groups:
  silicon-sign-words-skip, meshing-transition-raw-sign-typed,
  meshing-regular-rawsign-gradmemo and silicon-transition-typed-stamped-cache
  (the `block_task/*` rows and `transvoxel/regular/sphere_16`),
  paging-inline-remesh-slice (`block_task/single/sphere_16_halo`) and
  field-lane-graph-rows (`graph/single/*`). **What the noise does to their
  estimates is not established**: the run recorded no spread and no repeat,
  and the only other series, the saved one, differs from the table by the
  range above.
- **The probe.** The lines of the four runs were not kept as a file the
  scribe could find (a search of `/tmp` for `PROBE build=` and
  `PROBE arrival` finds only an earlier copy of a hypothesis note). They are
  known from the run's record, without the `profile=` each line carries and
  without the publication times. The library the demo loads,
  `rust/demo/bin/libvoxel_gdext.so`, is of 01:01, and no source of
  `voxel-core` or `voxel-gdext` is newer than it — the guide's check
  (`rust/docs/COAST_BENCH.md:449`).
- **Not re-run.** The scribe ran no `cargo` and no probe; what it ran is
  under [Checks run for this note](#checks-run-for-this-note).

### The probe of the base with the counters (Round 1)

The metric of [5.1](5.1-measure.md) gives the PROBE lines four fields —
`blocks_loaded`, `meshes_built`, `load_usec` and `mesh_usec` of a phase —
and the base was run three times on K with them. The range is over the three
runs; the rows are in
[5.1](5.1-measure.md#the-probe-of-the-base-with-the-counters).

| Phase | Calm, ms | Worst frame, ms | `blocks_loaded` | `meshes_built` | `load_usec` | `mesh_usec` | Samples a frame |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| arrival | 100.6–117 | 17.1–17.2 | 1 104 | 432 | 32 346–45 694 | 11 099–15 442 | 896 237–1 042 343 |
| teleport | 99.2–116.1 | 17.2–17.4 | 792 | 256 | 27 059–32 771 | 7 441–9 166 | 616 235–721 219 |
| flight | 0 | 17.4–17.6 | 4 992 | 2 272 | 245 885–254 256 | 101 842–115 120 | — |
| step back | 65.4–66.6 | 17.1–17.3 | 72 | 32 | 4 214–4 593 | 1 436–1 664 | 106 605–108 561 |

No frame went over 25 ms in any run. *Samples a frame* is derived from the
counters and is not printed by the probe; the flight calms at once and has
no frames to divide by. What the counters say is in
[5.1](5.1-measure.md#what-the-numbers-say): the loads are 68–78 % of the
worker's task time, and the pool's one thread is inside a task for
43.1–59.8 % of the arrival's calm and outside any task for the rest.
**Whether that time outside tasks is room the engine could use is not
shown:** the scope gives the whole process one CPU, and how it was split
among the threads nobody measured. Three things about these rows the facts
do not hold: the flags of the runs, their time, and the raw lines — which
also print the publication times and the profile. *Round 2:* K ran six
times more, three times after the column and three times after the passes;
the rows are in [5.2](5.2-fjord-column.md#round-2-the-probe-of-k-before-and-after)
and [5.3](5.3-transitions.md#round-2-the-probe-of-k), and again no raw line
of them is on this machine. *Round 3:* K ran six times more — three times
for the base of the round and three with the counters — **and this time
every raw line is in the repository**, in the [file of facts](facts/round-3.md)
(`:236-238`, `:294-296`), by the fourth point of the round's rule.

## Method

The order of the opening stage, who did what and under what rules.

1. **Sync and check** (the run). The branch was fast-forwarded to
   `origin/master` and the check ran on the result, with `--with-godot`:
   [Baseline](#baseline).
2. **Measure the base** (the run). Criterion over the nine bench targets of
   `voxel-core` (`rust/voxel-core/Cargo.toml:78-129`), then the stream
   probe: three runs on K, one on the whole machine with eight threads.
3. **Survey** (read-only). Seven notes on the areas and the measures and one
   on prior art, as the run lists them — a ninth on disk,
   [master-changes](survey/master-changes.md), inventories the commit the
   sync brought — under one rule: nothing built, run or measured — no
   `cargo`, no Godot, no script of the repository; every number quoted from
   a committed record with its build and its machine, or recomputed from
   quoted numbers by a command the note lists (`survey/measures.md:3-9`,
   `survey/prior-art.md:3-9`).
4. **Hypotheses.** Fifteen notes, each with a claim, a derivation, a cost
   model, an experiment, a correctness section, prior art and a list of
   what is not verified. Their headers carry the same rule: nothing was
   built or run.
5. **Screening by skeptics.** Each note was read against the code, the saved
   measurements and — where it mattered — the disassembly of the bench
   binaries and stand-alone models outside the repository. Each verdict is
   *keep* (to prototype), *rework* (worth a changed version) or *drop* (not
   worth it), with a confidence. Each screening says of itself that it
   built and ran nothing of the repository: every estimate of theirs is a
   recount, a model, a replica built and timed outside the repository, or a
   reading of a binary, and each note says which.
6. **This record** (the scribe). Written from the run's facts and from
   reading the notes. It ran only read-only checks, listed under
   [Commands](#commands).
7. **The metric** (round 1; the scenario). Committed as `f605c77f…`: ids of
   a block with transition faces in the bench of the block task, the time of
   the load and the mesh tasks of a terrain on its workers, and four
   counters on the PROBE line. The base was measured with them
   ([5.1](5.1-measure.md)).
8. **The first prototype** (round 1; the scenario). Of
   silicon-fjord-column-lanes, by the A/B method of the changed version of
   field-column-run-fill: three arms in one binary, a switch that only the
   benches and the tests have, an oracle of bits. One A/B was measured — by
  the facts, of the scalar control against the lanes; no arm was made the
  default; the prototype was taken out of the tree, its patch is kept
  outside the repository, and the confirmer's verdict on it is *drop*
  ([5.2](5.2-fjord-column.md#round-1-as-written-before-round-2-not-rewritten)).
9. **Master merged, the parsing corrected, the base run once more** (round
   2; the scenario). A true merge of five commits of master
   ([The tree](#the-tree)); then each of three bench binaries once, with the
   parsing of Criterion's output corrected, which gave the base of round 2
   the row of arm A that round 1 had lost
   ([The rows the opening's table had not](#the-rows-the-openings-table-had-not-round-2)).
10. **The column of the Fjord, again** (round 2; the scenario). The patch of
    round 1 applied again, with the lanes the arm of a plain build; one
    A/B in one binary, three runs, A beside B and C; the oracle run; the
    probe of K three times before and three times after; the confirmer's
    verdict *keep* at 0.85; **kept in the tree** as `9316da6a…`
    ([5.2](5.2-fjord-column.md#round-2)).
11. **The transition passes** (round 2; the engineer, the confirmer). The
    return before the passes of a block without a regular mesh, and one
    line of `#[inline]` on the sampler; a differential test of 88 blocks
    through one cache; the bench in two sessions; K three times after; the
    confirmer's verdict *keep* at 0.8; **kept in the tree** as `f7d7d55d…`
    ([5.3](5.3-transitions.md#round-2)).
12. **The whole check at the end of the round** (round 2; the scenario):
    `verify: OK, 12 steps run, 3 skipped` — its word; the scribe found no
    log of it ([The full check](#the-full-check)).
13. **This record, revised again** (round 2; the scribe), from the facts of
    the round and by read-only checks under
    [Checks of round 2](#checks-of-round-2).
14. **Master merged, and the rule of the round written down** (round 3;
    the scenario, the scout, the scribe). The first merge of master
    ([The tree](#the-tree)); the scout's inventory of what it brought; and
    then, **before one bench or one probe of the round ran**, the rule of
    round 3 with the file of facts opened — committed as `69cb0ed…` and
    pushed at 19:01:18; the first entry of a measurement in the file is of
    19:04:56. The rule is kept as it was written, in the section that
    follows this list.
15. **The base of the round, taken twice** (round 3; the scenario). Under
    `halo` and on K at 19:04; then master came a second and a third time,
    and both were taken again at 19:51 on `0b06a49…`
    ([Baseline](#the-base-of-round-3-and-the-rows-at-two-depths-round-3)).
16. **The column of the Fjord at the depth of the demo** (round 3; the
    engineer, the reviewer). The depth read from the code; three rows of the
    generator at Bit32 added to the bench and timed in one session with the
    three at Bit16; a measuring change — **no default changed** — kept as
    `e8e3a00…` ([5.2](5.2-fjord-column.md#round-3-the-arms-at-the-depth-of-the-demo)).
17. **The counters** (round 3; the engineer, the reviewer). Ten fields on
    the PROBE line and seven keys in the statistics; K three times with them
    against the base; the price of a loaded block moved by 1.8 % — by the
    first point of the rule *the instrument distorts, and that is written
    down* — and they stayed by the conditions of the scenario's code, not by
    a judgement on that move; **no default changed**; kept as `eee46da…`
    ([5.4](5.4-counters.md#decision)).
18. **The uniform mesh block — not made** (round 3; the scenario). Its gate
    was the share of uniform mesh blocks at the arrival, which was not
    counted; so there is no note `5.5`
    ([Hypotheses](#hypotheses), its last block).
19. **The whole check at the end of the round** (round 3; the scenario):
    `verify: OK, 12 steps run, 3 skipped` — its entry in the file of facts,
    with the command and no tree: which tree it ran on is an inference; not
    run by the scribe ([The full check](#the-full-check)).
20. **This record, revised for round 3** (round 3; the scribe), from the
    facts of the round, the file of facts and read-only checks under
    [Checks of round 3](#checks-of-round-3).

### The rule of round 3, written before measuring

**Written before the first measurement of round 3, and not after it.**
The scenario handed this rule to the scribe with the task of writing it
down, before it ran one bench or one probe of the round — that is the
scenario's word. What the scribe checked itself, reading only: the tree
was `a71e8a9` and clean when the scribe began; no file
`facts/round-3.md` existed; under `rust/target/criterion` no file is
newer than 16:58:51 of 2026-12-25, and the demo's library is of 16:55:59
— both before master was merged for the round (`dd516cb`, 18:22). The
scenario commits and pushes this record as its next step and measures
after it, and it tells the scribe that will record the end of the round
not to rewrite this section afterwards (the draft, `:2419-2425`,
`:2861`).

**The rule**, as the scenario gave it — in English here, with its numbers
as it gave them:

1. **A measuring change** — counters, timers, new rows of a bench —
   stays in the tree when the quick checks are green and an independent
   reviewer has not found that it measures something else, or distorts
   the measurement itself. On K it is compared with the base: if the
   price of a loaded block or of a built mesh has moved by more than
   **1.5 %**, the instrument distorts, and that is written down.
2. **A speed-up becomes the path by default** when all five hold: (a)
   the quick checks are green, and the smoke run of Godot is green after
   the change; (b) the median of three runs on each target row is not
   above **0.90** of the base of the same tree; (c) the control rows are
   within **1.5 %**, and no row that is not a target is dearer by more
   than **2 %**; (d) on K, by the median of three runs, no phase takes
   longer than the base by more than one frame (**16.7 ms**), and the
   median of the edits is not worse than the base by more than two
   frames; (e) an independent confirmer has given *keep*, or *rework*
   after whose repairs (a) is green again.
3. **The thresholds are the scenario's**, set before the measurement and
   not changed after it. The owner may change them; then the decisions
   are reviewed again by the new numbers, and that is written down. In
   rounds 1 and 2 there was no value: the condition about the whole check
   was met by the scenario's word, and both records of round 2 say so
   ([5.2](5.2-fjord-column.md#round-2-after-this-section-was-written),
   [5.3](5.3-transitions.md#round-2-what-is-not-verified)).
4. **Every number a decision rests on lies in the file of facts
   verbatim**: the PROBE lines of all three runs, the criterion lines of
   all the runs, the outcome of the whole check — with the tree (HEAD)
   and the flags. The scenario keeps that file itself, no model taking
   part: it appends to it what the commands printed. The file of round 3
   is [`facts/round-3.md`](facts/round-3.md).
5. **Every accepted change passes the smoke run before the push**; the
   whole check runs at the end of the round, before the closing record.

**Where the values are.** In the scenario's draft,
`.zcode/workflow-drafts/poc-new-math-seed.dwf.ts` — ignored by git and on
this machine alone, as for round 2
([Round 2: the scenario in its code](#round-2-the-scenario-in-its-code-and-in-the-journal-of-its-run))
— set once for the round: `R3_ADOPT_BELOW = 0.9`, `R3_MACHINE_DRIFT =
0.015`, `R3_NO_REGRESSION = 0.02` (`:2112-2114`); the frame is `16.7` in
the comparison of the phases (`:2296`) and the two frames a `2` in that
of the edits (`:2301`). The quick checks are the four of round 2
(`:991-996`); the smoke run is
`rust/voxel-gdext/smoke_test/run_smoke_test.sh --script-callbacks`
(`:2146`). **The code this run executes was not compared with the
draft**: the one file under `.zcode/workflow-runs/` for this run, of
17:32, holds no round 3. The line numbers are the draft's.

**What the draft holds beside the rule.** Four places where it does
more, or less, than the rule says — written down now, before anything is
measured, so that a decision of the round can be read against both:

- **A fourth threshold, which the rule does not name.** The prototype of
  the uniform mesh block is made only when the share of uniform mesh
  blocks at the arrival on K is at least 25 % — `R3_UNIFORM_SHARE = 0.25`
  (`:2115`, `:2693`).
- **On K, a run that did not pass fails the change**, beside the rule's
  medians (`:2292`); and a measuring change is taken out when fewer than
  three of its runs on K pass (`:2580`, `:2601-2609`).
- **The confirmer's verdict gates less than (e) says.** Only *rework*
  with objections sends the engineer back (`:2777-2784`). On *drop* the
  draft goes on to the smoke run, the commit and the push
  (`:2786-2791`). **By the rule a *drop* keeps the change from the
  default; by the draft it does not.**
- **The file of facts holds less than point 4 says.** The PROBE lines
  are there verbatim, all three runs (`:2222-2224`), and so is the HEAD
  the library of each probe was built from (`:2210-2211`). A criterion
  entry is not a line of each run: it is the median over the runs and
  the row of the last one (`:1591-1614`). The entry of the whole check
  is its command and its summary line, and no HEAD (`:2847`). How to
  read the file is in its own introduction.

### The rule of round 4, written before measuring

**Written before the first measurement of round 4, and not after it.**
The scenario handed this rule to the scribe with the task of writing it
down, before it ran one bench or one probe of the round — that is the
scenario's word. What the scribe checked itself, reading only, at 00:44
and at 00:49 of 2026-12-26: the tree was `d837e1a` and clean when the
scribe began; no file `facts/round-4.md` and no folder `facts/round-4/`
existed; under `rust/target/criterion` no file is newer than 20:34:11 of
2026-12-25 and the demo's library is of 22:23:29 — both of round 3; and
the probe prints no `TRACE` and no `sweep` line yet: neither word is in
`rust/demo/tools/stream_probe.gd` (418 lines) at `d837e1a`. The
scenario's code stops the round before any measurement if this section
or the file of facts is not in the tree, and commits and pushes both
before it merges master and takes the base (the draft, `:3441-3465`,
`:3470`, `:3564`). It does not tell the two scribes it calls later in
the round to leave this section as written (`:3692-3705`,
`:3797-3815`). The scribe ran none of the quick checks: whether the five
are green on `d837e1a` is not said here.

**The rule**, as the scenario gave it — in English here, with its numbers
as it gave them:

1. **Instruments.** A measuring change — counters, tracing, new phases
   of the probe, rows of a bench — stays in the tree when the quick
   checks are green — and from this round the gate's Python tests are
   among them, `python3 -m unittest discover -s scripts/tests` from
   `rust/` — and an independent reviewer, reading the code, has found
   that it measures what it claims and does not change what the engine
   computes. The instruments are off while their flags are not given,
   and they do not touch the standing lines, those the probe printed
   before. If, with the instruments, the price of a loaded block or of a
   built mesh on K has moved by more than **3 %**, or the time to calm by
   more than a frame, it is written down: *the instrument distorts*; its
   lines of the four standing phases are then not compared with the
   base. In round 3 the tolerance of 1.5 % was smaller than the spread
   of the base's own runs — 20.9, 28.1 and 28.3 µs against 21.6, 28.6
   and 28.7.
2. **The capacity of K (E3).** The ladder of speeds of the flight: 1, 2,
   2.5, 3, 4, 5, 6, 8, 10, 12 — the multiplier of the viewer's step a
   frame (the step is 4 blocks along -Z), **300** frames to a step, each
   step starting from a calm terrain at one point. A step holds when its
   flight has no frame longer than **25 ms** and the tail after the last
   frame of motion is no longer than **50 ms**. The capacity is the
   largest step up to which every step holds; over three runs, the
   median. The samples a frame at the step of the capacity are **4096 ×
   the loaded blocks ÷ 300**.
3. **A speed-up becomes the path by default** when all of these hold:
   (a) the quick checks are green and, if the change touches the
   library, the smoke run of Godot is green; (b) for a change to the
   core — the generator, the mesher, the stream — the median of three
   runs on each target row of the bench is not above **0.90** of the
   base of the same tree, the control rows are within **3 %**, and no
   row that is not a target is dearer by more than **2 %**; (c) on K, by
   the median of three runs, no phase takes longer than the base by more
   than a frame and the median of the edits is not worse than the base by
   more than two frames — and over and above that: for a change to the
   paging or to the publication, a capacity above the base, or a time to
   calm at the arrival and at the teleport under the base's by at least
   a frame in both phases; for a change to the core, only "not worse",
   because its gain is judged by the bench, and what it gave on the
   ladder is written beside its rows; (d) an independent confirmer has
   given *keep*, or *rework* after whose repairs (a) is green again.
4. **The thresholds are the scenario's**, set before the measurement and
   not changed after it. The owner may change them; then the decisions
   are reviewed again by the new numbers, and that is written down.
   **What the lead decided herself, without asking the owner
   (2026-12-26, night)** — set down here as her decision: on the
   question of round 3 about the number of runs, three again; the
   tolerance of the instrument **3 %** instead of 1.5 %; the ladder
   itself and its thresholds of **25** and **50 ms**.
5. **Every number a decision rests on lies in the file of facts
   verbatim**, `facts/round-4.md`: the PROBE lines of all the runs, the
   lines of the ladder, the outcome of the whole check with the tree
   (HEAD) and the flags; the traces as files in `facts/round-4/`. The
   scenario keeps the file itself, with no model taking part.
6. **Every accepted change passes the smoke run before the push**, if it
   touches the library; the whole check runs at the end of the round,
   before the closing record.

**Readings of the rule's words, the scribe's.** *The two triples of the
first point* are a loaded block at the arrival, run by run: the base's
three runs give 20.875, 28.059 and 28.332 µs and the runs with the
counters 21.596, 28.568 and 28.725 — `load_usec / blocks_loaded` of each
line of [`facts/round-3.md`](facts/round-3.md), by a `python3 -I` count
over the file; the medians are 28.1 and 28.6 µs, a move of 1.81 %. The
second triple is the counters', then, not the base's. The question of
round 3 about the number of runs is the first item under [the owner's
questions after the second reading of round
3](#the-owners-questions-after-the-second-reading-of-round-3), which that
record left to the owner: more runs, or a threshold read against the
spread. *"The lead"* is the word of the task: the names of this note have
no such one, and which step of the run it is the scribe was not told.
*E3* is named in this note for the first time; it has E1 and E2
([the endpoint](#the-endpoint-and-the-rule-of-a-win-frozen-for-round-1)),
and E3 is what the second point measures — the capacity of K.

**Where the values are.** In the scenario's draft,
`.zcode/workflow-drafts/poc-new-math-seed.dwf.ts` — ignored by git and on
this machine alone, as for rounds 2 and 3 — as it stood at 00:48:39 of
2026-12-26: `R4_INSTRUMENT_DRIFT = 0.03`, `R4_TAIL_MS = 50`,
`R4_FLIGHT_FRAMES = 300` and `R4_SWEEP = "1,2,2.5,3,4,5,6,8,10,12"`
(`:3136-3141`); the frame is `16.7` in the comparison of the time to
calm (`:3412`); the quick checks are the four of round 2 (`:991-996`)
and, pushed at the opening of the round, the gate's Python tests, run
from `rust/` (`:3045`, `:1021`); the smoke run is
`rust/voxel-gdext/smoke_test/run_smoke_test.sh --script-callbacks`
(`:2146`). **The 25 ms of the ladder and the 0.90, 3 % and 2 % of the
third point are in the rule's text alone**: no constant of the draft
holds them for round 4. The step is held in the code by `over25`, the
probe's own count of frames longer than 25 ms
(`rust/demo/tools/stream_probe.gd:262`; the draft, `:3326`); the nearest
constants are round 3's (`:2112-2114`). The 300 frames and the step of 4
blocks along -Z are the probe's own
(`rust/demo/tools/stream_probe.gd:79`, `:76`), and every step starts at
`HOME + (0, 0, 8000)` (`:3589`). **The draft changed twice while the
scribe wrote** — at 00:43:30 and at 00:48:39 — and the lines of its
round 4 moved by 88 to 100: the numbers here are the latter's, and the
lines of the draft's before `:3034` did not move. **The code this run
executes was compared with the draft at the values, not line by line.**
It is the lowered form under `.zcode/workflow-runs/`,
`dwfrun-c77f9b39….mjs`, of 00:49:35 — its payload says `resumedFrom:
dwfrun-88984c40…`, the run of round 3. In it the four constants, the
Python gate, the hold of a step, `judgeInstrumentR4` with its `16.7` and
the absence of a bench, a smoke run and a `verify.sh` after the round
begins are as in the draft, and its text of this scribe's task is this
task's: the six points equal, character for character, those the
scenario gave (the lowered code, `:2550`, `:2581-2586`, `:2704`,
`:2765-2787`, `:2796-2805`; none of the three after `:2540`; by a
`python3 -I` count over the file). What the draft does between those
points — the merge, the instruments' asks, the retry of the runs, what
goes into the file — was read in the draft alone.

**What the draft holds beside the rule.** What its round 4
(`:3034-3875`) does more, or less, than the rule says — written down
now, before anything is measured:

- **The third and the sixth point have no code yet.** The draft's round 4
  ends where its first half is recorded and handed to a next part that is
  not written (`:3791-3820`, `:3854-3875`); after `:3034` it calls no
  bench, no smoke run and no `verify.sh`. Whether a speed-up will be
  judged by the third point cannot be read until that part is.
- **A strand the rule does not cover.** Beside the round the draft starts
  a reading of the physics of destruction — two scouts who read and
  write nothing to the tree (`:3047-3133`) — by a word of the owner's on
  2026-12-26, which it puts into the file of facts (`:3556-3560`); and
  it says that that strand's rule is written before its first
  measurement. **The six points above are of the instruments, the ladder
  and the speed-ups on K; of the physics they say nothing.**
- **A run that did not pass fails the instruments**, beside the rule's
  tolerance, as in round 3. Three runs on K, each with both flags; one
  passes when its exit status is 0, it printed four phase lines, ten
  edit lines and a line for each of the ten steps, and neither `SCRIPT
  ERROR` nor `ERROR` (`:3261-3266`). On a failed run the engineer
  repairs and all three run again, twice at most (`:3633-3645`); if they
  fail still, the instruments are taken out, their traces deleted, and
  only the end of each run's output — its last 4000 characters — goes
  into the file (`:3272`, `:3665-3673`).
- **The distortion is written down, and nothing follows from it in the
  code.** Whatever the judge says, the instruments are committed and
  pushed and the ladder and the capacity are recorded (`:3649-3666`),
  and the numbers of the instrumented runs are handed to the note of the
  capacity, to the theorists and to the skeptic alike (`:3698-3700`,
  `:3713`, `:3758-3760`). That is the rule's letter — it says the
  distortion is written down, and what is then not compared with the
  base. **The capacity is the instrument's own number, and what becomes
  of it when the instrument distorts the rule does not say.**
- **The tolerance judges the two instruments together, and the price in
  two phases.** Every instrumented run has both flags (`:3632`,
  `:3644`): the trace is never measured without the ladder, nor the
  ladder without the trace. `judgeInstrumentR4` reads the price of a
  block at the arrival and the teleport only and the time to calm in all
  four phases, each as a median of three against a median and by the
  absolute move (`:3394-3415`, `:1617-1628`, `:2227-2237`) — so a block
  cheaper by more than 3 % is a distortion too.
- **The reviewer is asked once, and before the probe.** After its list is
  repaired, the instruments go on the green of the quick checks alone,
  with no second reading (`:3613-3621`); and the reviewer is asked
  before any run computes whether they distort — as in round 3.
- **The file of facts holds less than the fifth point says.** A run's
  lines go in without the `PROBE build=…` line and without its flags
  (`:2222-2224`, `:3653-3656`); the base's runs leave no trace
  (`:3565`); the lines of an attempt that was repeated are not written
  and its traces are overwritten, the names carrying the tag and the
  number of the run only (`:3289`, `:3644`). In round 3 the same
  appender left the lines of a run on one line, joined by commas
  ([`facts/round-3.md`](facts/round-3.md); `:3210-3221` as
  `:2131-2142`) — why, the scribe did not find.

Each bullet was looked for in the lowered code too, and found — its
lines: the gate of a run and its retry at `:2644` and `:2964`, the
reviewer's single repair at `:2948-2951`, both flags on every
instrumented run at `:2963` and `:2974`, the judge and the commit that
follows it at `:2980` and `:2986`, the reading of the physics at
`:2551`, `:2910` and `:3151`, and the hole at `:3154`.

### The rule of round 4, second half — a supplement written after the base of the ladder and before any arm

**Written after the base of the ladder was taken, and before the first arm
flew.** The rule of round 4 — [the section above](#the-rule-of-round-4-written-before-measuring)
— was written down before the first measurement of the round, and **it does
not change**. The base of the ladder has been taken: three runs with the
instruments, their lines in
[`research/rd05-new-math/facts/round-4.md`](facts/round-4.md). This
supplement is written after that base and before the first arm. It is **the
lead's decision; the owner was not asked**. **After the first arm nothing
in it changes.**

The scenario handed this supplement to the scribe with the task of writing
it down, as it handed the rule. That is the scenario's word for all that
follows — the reading of the tail in frames, the three counts, the
thresholds, and that the owner was not asked. The nine points stand as the
lead gave them, their numbers included. Where the scribe's own count gives
another number, both are written: under *Readings of the rule's words* and
under *What the scribe checked itself*.

**The rule, as the lead gave it** — in English here, with its numbers as it
gave them:

1. **Why.** A frame of K lasts **16.4–16.8 ms**, and the tail of a step is
   the number of busy frames after the last frame of motion. The tails of
   the base over the steps 1…12 are **4/2/4/6/4/5/5/5/5/5 frames in all
   three runs**; 50 ms is three frames (**49.4–51.1 ms** in the traces) —
   that is, the threshold of the rule falls inside the spread of a
   three-frame tail, and by the letter of the rule the base does not hold
   already at step 1: its capacity is **n/a**.
2. **The tail is read in frames**: `round(calm_ms ÷ 16.7)`. A step holds
   when its flight has no frame longer than **25 ms** and its tail is no
   longer than **three frames**.
3. **Three counts of a run**: (a) *the capacity* — the largest step up to
   which every step holds, that one included, counting from 1; "**holds
   nowhere**", when already step 1 does not hold; (b) *the summit* — the
   largest step that holds, whatever the lower ones are; (c) *the sum of
   the tails* in frames over the steps 1, 2, 2.5, 3, 4, 5 — those at which
   the base has no frame longer than 25 ms. The samples a frame at a step
   are **4096 × the loaded blocks ÷ 300**, as in the rule.
4. **One session.** All the arms of one comparison fly in one session on K,
   three runs each; the base flies before the arms (**A**) and after them
   (**A′**). The session holds when the medians of A and of A′ are apart by
   no more than **a frame in each of the four standing phases** and by no
   more than **two frames in the count (c)**; otherwise *the session does
   not hold* is written, and nothing is accepted by its numbers.
5. **A candidate of the paging or of the publication wins** when the
   session holds, the *not worse* of the sixth point is met, and at least
   one of two: (i) *the standing phases* — the medians of the arrival and
   of the teleport shorter than the base of the session (the medians of the
   six runs of A and A′) by at least **a frame, in both phases**; (ii) *the
   ladder* — (a) or (b) above the base of the session, or the median of
   (c) below the base of the session by at least **two frames**, and every
   run of the candidate below every run of A and A′.
6. **Not worse:** none of the four standing phases longer than the base of
   the session by more than **a frame**; the median of the edits not worse
   by more than **two frames**; at the steps 1–5 not one frame longer than
   25 ms beyond what the base of the session has.
7. **The frames longer than 25 ms at the steps 6–12 are read beside the
   counters of the quota of the stand** — a `PROBE quota` line gives the
   growth of `nr_periods`, `nr_throttled` and `throttled_usec` of the
   cgroup of the process over a step: the frames are put down to the stand
   when at that step `nr_throttled` grew. **This is a reading, not a
   decision.** K with a quota period of 10 ms, and with one of 1 ms, flies
   beside K as a reading of the stand: the capacity by the rule is read on
   the one K. Whether to change the period of K is the owner's decision;
   the round writes the numbers and its advice for the owner.
8. **The arm of the publication budget** (`--budget-msec=12`) **and the arm
   of the physics thread** (`override.cfg` of the demo:
   `physics/3d/run_on_separate_thread=true`) **are levers, measured as they
   are**: by the numbers of this round neither changes a default — the
   price of the budget with rendering is not measured here, and the
   separate physics thread made the collapse slower in master's experiment
   on the A16 (`rust/docs/DESTRUCTION_PLAN.md`). Both are written down with
   their numbers for the owner.
9. **A prototype in the core is judged by the same points**, in one session
   of two libraries that differ in this change alone: base ×3, candidate
   ×3, base ×3. The rule of the round holds here too: an accepted change
   passes the smoke run before the push; the whole check at the end of the
   round.

**Readings of the rule's words, the scribe's.** *The steps 1…12* are the
ten of the ladder, from the step 1 to the step 12, as the rule's second
point lists them. *The stand* is K as the scope makes it — one CPU on two
cores under a quota ([`facts/round-4.md`](facts/round-4.md), `:161-162`,
`:186-187`). *"Below every run of A and A′"*, the last clause of the fifth
point, the scribe reads of the count (c) alone: below is the way (c) is
better in, and (a) and (b) the other way. It is a reading; the task does
not say so. *"Measured as they are"*, in the eighth point, is the rule's
word for two arms to come: neither had flown when this was written — the
scenario's word, and what the scribe read under *The tree and the runs*.
*"The lead"* is the word of the task, as under the rule's fourth point
([above](#the-rule-of-round-4-written-before-measuring)).

**One cell of thirty.** By the second point's reading the tails of the
base are these — a `python3 -I` count over the thirty `PROBE sweep` lines
of [`facts/round-4.md`](facts/round-4.md) (`:259-268`, `:285-294`,
`:311-320`):

| Step | 1 | 2 | 2.5 | 3 | 4 | 5 | 6 | 8 | 10 | 12 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `calm_ms`, runs 1/2/3 | 66.3/66.7/66.4 | 33.3/33.2/33.3 | 66.8/66.7/66.6 | 100.2/100.2/100.0 | 66.9/66.9/66.9 | 83.5/83.4/83.5 | 82.3/83.4/82.9 | 82.5/83.2/82.4 | 83.1/83.9/67.1 | 83.9/83.1/83.4 |
| the tail, frames, runs 1/2/3 | 4/4/4 | 2/2/2 | 4/4/4 | 6/6/6 | 4/4/4 | 5/5/5 | 5/5/5 | 5/5/5 | **5/5/4** | 5/5/5 |
| frames over 25 ms, runs 1/2/3 | 0/0/0 | 0/0/0 | 0/0/0 | 0/0/0 | 0/0/0 | 0/0/0 | 1/0/0 | 3/3/2 | 4/2/4 | 10/10/5 |

The row of the first point, 4/2/4/6/4/5/5/5/5/5, is what the three runs
give at every step but the step 10, where the third run's `calm_ms` is
67.1 (`:319`) — **four frames, not five**. So "in all three runs" holds in
twenty-nine cells of thirty, and the row is the medians of the three runs.
The base's three counts are the same by either number: (c) reads the six
steps to 5 alone, and at the step 10 the base does not hold in any run, its
frames over 25 ms being 4/2/4.

**What the scribe checked itself, reading only**, at 05:10 of 2026-12-26.
It ran no `cargo`, no Godot and no script of the repository, and none of
the quick checks.

- **The tree and the runs.** The tree was `94546db` and clean when the
  scribe began. The file of facts holds six runs and no other — `base`
  three (`:229-231`) and `instruments` three (`:243-320`) — and two
  libraries, both built from `2962a644…` (`:223`, `:237`). The base of the
  ladder is the three with the instruments; the three tagged `base` were
  flown without the two flags and carry no `PROBE sweep` line. The three
  traces under `facts/round-4/` are those of the runs with the instruments,
  of 01:38:24, 01:39:44 and 01:41:05. The demo's library is of 01:37:04, the
  time of the instruments' entry (`:235`), and under `rust/target/criterion`
  no file is newer than 20:34:11 of 2026-12-25. **That no arm has flown is
  the scenario's word**; the scribe found no run of one in these places.
- **The base of the ladder by the third point.** By the same count: the
  steps with no frame over 25 ms in all three runs are exactly 1, 2, 2.5,
  3, 4 and 5 — at 6 the first run has one (`:265`) — and the base's three
  counts are **(a) holds nowhere, 3 of 3**, the tail at the step 1 being
  four frames in each run; **(b) the summit 2, 3 of 3**; **(c) 25, 25 and
  25 frames** — 4 + 2 + 4 + 6 + 4 + 5 — the median 25. By the rule's letter
  the file says the same of the capacity: `n/a, n/a, n/a; the median n/a`,
  each run not holding at the step 1 (`:337-340`).
- **A frame of K, and three.** By a `python3 -I` count over the three
  traces: in `arrival`, `teleport` and `back` — the phases of which the
  trace keeps every frame (`rust/demo/tools/stream_probe.gd:405`) — the
  317 frames with `dt_us` over 2000 last **15.63–17.43 ms**, the median
  16.66; the **299 sums of three consecutive such frames lie within
  48.62–51.18 ms**, the median 50.00. **The first point's 16.4–16.8 and
  49.4–51.1 the scribe did not reproduce**, and which count gave them the
  task does not say. Either way 50 ms is three frames, and inside their
  spread. In a step of the ladder the trace keeps one frame in ten, so a
  step's busy frames cannot be counted in it, and the code counts none:
  `calm` is `maxi(0, p.busy - maxi(p.start, p.moved)) * .001` — in
  milliseconds, from the later of the phase's start and the last frame of
  motion to the last frame with a task standing or a mesh moved (`:497`,
  `:378-379`, `:360-362`); `over25` counts the intervals over 25000 µs
  (`:357`); a step is 300 frames (`:124`). The second point's reading is a
  division of that time.
- **The `PROBE quota` line is not in the probe.** At `94546db`
  `rust/demo/tools/stream_probe.gd` (542 lines) has none of the words
  `quota`, `cpu.stat`, `nr_periods` and `nr_throttled`: the seventh point
  reads a line the round has yet to build, and how it is to read the
  cgroup of the process is written nowhere yet. The base command sets
  `CPUQuota=100%` and names no `CPUQuotaPeriodSec` (`facts/round-4.md:168`),
  nor does the file anywhere; what period K has by that, the scribe did not
  look up.
- **The two levers.** `--budget-msec=N` is the probe's own flag
  (`rust/demo/tools/stream_probe.gd:196-197`, `:262`), 8 without it
  (`:156`; every PROBE line of the file of facts says `budget_msec=8`); the
  arm at 12 is the experiment of
  [binding-publish-budget-tail](hypotheses/binding-publish-budget-tail.md)
  (`:158-173`). `rust/demo/override.cfg` is not in the tree: the arm makes
  it, as [binding-collider-physics-pump-thread](hypotheses/binding-collider-physics-pump-thread.md)
  has it (`:147-151`). The experiment of the physics thread is in the
  record as the eighth point cites it — "A separate physics thread failed
  picking outside physics ticks and made the measured collapse slower.
  Keep it off" (`rust/docs/DESTRUCTION_PLAN.md:494-496`, under *Deferred
  mobile investigations*, `:482`) — and with its numbers in
  `rust/docs/SURFACE.md:107-117`: the route "completed on the phone at
  29.81 FPS", and "the complete frames took longer". Both passages were
  brought by `c4cb911`, a commit of master. K's Godot renders nothing
  (`facts/round-4.md:186-187`): with rendering is not what K measures.
- **Not read.** The scenario's draft was not opened for this supplement:
  whether its code holds the fourth to the ninth point as written here,
  the scribe does not say.

**The prototype's second attempt, written before it is measured.** The first
attempt of the prototype of
[paging-plan-same-tick](hypotheses/paging-plan-same-tick.md) flew with the
wait switched off. The reviewer's third item asked for the default **0 = as
today** before the measurement — rightly, by the scenario's word — and the
engineer set it so; but the task of that attempt allowed no file of the
binding and none of the probe, so it had neither a setter to switch the wait
on with nor a flag to ask for it, and the session set the base against the
base ([5.7, The prototype](5.7-arms-of-round-4.md#the-prototype), its items
2 and 4). **So the hypothesis is not refuted: it was not measured.** The
second attempt is written down here, before its measurement. **It is the
lead's decision; the owner was not asked.** *"The lead"* is the word of the
task, as under the rule's fourth point. What follows is the scenario's word
as it handed it to the scribe — the four points with their names and their
numbers; what the scribe checked itself is the last block.

**The rule of the attempt, as the scenario gave it:**

1. **The wait** — a mechanism in the core with the default **0**, switched
   on by the binding's setter `set_idle_pool_plan_wait_usec`. The probe
   gets the flag `--plan-wait=<µs>` and the line `PROBE planwaits <phase>
   waits=<n> hits=<n> usec_sum=<n> usec_max=<n>`: how many times an update
   waited for a plan with the pool empty, how many times it waited and got
   the plan, and how long it waited.
2. **One library.** The base — the same library with the lever off (the
   default; its "as today" is held by the test
   `without_a_wait_the_plan_comes_in_the_next_update`); the candidate — the
   lever on, **W = 4000 µs**; the session — base ×3, candidate ×3, base ×3.
   **This departs from the ninth point of the supplement**, which has a
   prototype judged in one session of two libraries; the departure is
   written down here, before the measurement.
3. **The judge** — the fifth and the sixth point of the supplement, the
   same.
4. **If the candidate wins and the confirmer gives *keep***, what is
   accepted into the tree is the mechanism with the default **0**. Whether
   the wait is switched on by default, or in the demo on the weak profile,
   is the owner's decision; the round brings him the numbers.

**Where the values are, and what the draft holds beside the rule.** In the
scenario's draft, `.zcode/workflow-drafts/poc-new-math-seed.dwf.ts` —
ignored by git and on this machine alone, as for the rule — as it stood at
09:51:47 of 2026-12-26, its second attempt at `:5134-5389`. Written down
now, before anything of it is measured:

- **Nothing of the attempt is built until this paragraph is in the tree.**
  If the README does not change after two asks of the scribe, the attempt is
  "not started" (`:5158`, `:5184-5203`); else the paragraph is committed and
  pushed first (`:5204-5206`), and only then is the engineer asked
  (`:5208-5223`) — to build the wait again, since the code of the first
  attempt is in no tree, and to add what it lacked.
- **The values.** `R4C_WAIT_USEC = 4000` (`:5136`). The base's arm has no
  flag of its own and the candidate's has one, `--plan-wait=4000`, both on
  K's own period (`:5137-5138`, `:4119`). The library is built once, before
  the series (`:5256`, `:4098-4106`); then the base ×3 (`:5258`), the
  candidate ×3 (`:5260`) and the base ×3 (`:5272`), each run with the
  standing flags of the arms and a trace beside (`:3918`, `:4124-4155`).
- **The judge is the arms'.** `judgeArmR4` on the candidate against the six
  runs of the base (`:5285`; the function at `:3982-4027`) and
  `sessionHoldsR4` on the base before and after (`:5275`; `:4030-4042`); a
  win is the verdict's and the session's together (`:5286`). A run passes
  on its exit status, its four phase lines, ten edit lines, a `PROBE sweep`
  line a step and neither `SCRIPT ERROR` nor `ERROR` (`:4166`).
- **Kept only on *keep* and a green smoke run** (`:5348-5359`): then what
  is committed is what changed under `rust/` and in the facts, and it is
  pushed. On *rework* the engineer repairs, the library is built again and
  the candidate's three fly again against the base's six (`:5331-5347`). On
  *drop*, on no win and on a smoke run that is not green the attempt is
  reverted, and the demo's library is built from the tree again
  (`:5361-5373`).
- **A series that did not pass is not judged, and the attempt is reverted**
  (`:5273-5276`, `:5309`, `:5365-5373`): the candidate passes with three of
  three runs, each base with two of three at least. A run of the candidate
  that did not pass is repaired once, the library is built again and the
  candidate's three fly again (`:5261-5271`).
- **More than the four points say** — the scenario's words to the engineer;
  whether they are made is the engineer's and the reviewer's: a field
  `plan_wait=<n>` in the `PROBE build=…` line; the `planwaits` line before
  each `PROBE` line of the four phases and each `PROBE sweep`, its values
  the growth since the start of the phase or of the step's flight and
  `usec_max` the longest since the phase's start, as the `PROBE quota` line
  (`:5220`); four counters in the terrain's statistics — `plan_wait_count`,
  `plan_wait_hits`, `plan_wait_usec_sum` and `plan_wait_usec_max` (`:5218`);
  a getter (`:5219`); the constant
  `VoxelTerrainCore::IDLE_POOL_PLAN_WAIT_USEC = 4000` (`:5216`); four tests
  more than the one named (`:5217`).
- **Less than the ninth point says.** The draft calls no bench for the
  attempt, and no whole check in round 4: `verify.sh` is called at four
  places, all before `:3034` (`:633`, `:1412`, `:2011`, `:2929`). The smoke
  run is `rust/voxel-gdext/smoke_test/run_smoke_test.sh
  --script-callbacks` (`:2145-2152`); the quick checks after the engineer
  are the four of `GATES` (`:991-996`, `:1019-1027`).
- **Where its numbers will be.** In `facts/round-4.md`, under "The
  prototype, second attempt" — the raw lines of the nine runs, the verdict
  by the rule, and the outcome (`:5298-5312`, `:5377`); the traces as
  `trace-K-wait-off-a-<n>.txt`, `trace-K-wait-on-<n>.txt` and
  `trace-K-wait-off-b-<n>.txt` (`:4190`, `:5258`, `:5260`, `:5272`).

**Readings of the attempt's words, the scribe's.** *The fifth and the sixth
point*: the fifth opens with "the session holds", which is the fourth
point's test, so the fourth is in by the fifth's words, and "the base of the
session" is the six runs with the lever off. *After a repair, two
libraries*: three of the base fly before the candidate (`:5258`) and three
after it (`:5272`), and none of the six flies again. The library is built
again after every repair of the engineer — of a run that did not pass
(`:5270`) and of the confirmer's *rework* (`:5338`) — and only the
candidate's three fly again, on the library after the repair. After the
first kind the base's first three flew on the library before the repair and
its last three on the one after; after the second kind all six flew on the
one before. Whether the two then "differ in this change alone", as the ninth
point asks, is not written. *That the wait flew*: the fifth and the sixth
point do not look at the `planwaits` line. A *no win* of the candidate is a
measurement of the wait only when its `planwaits` lines show a wait that got
its plan; without that it is the first attempt again. The board of the
hypothesis reads it so — *Выигрыша нет* only when the wait stood and hit,
else *Переработать* (`:5381-5388`); the judge does not (`:3982-4027`). *The
name*: the note of the hypothesis designs its field as `inline_plan_wait_usec`,
"0 = today" ([the note](hypotheses/paging-plan-same-tick.md), its
Experiment); the attempt names it `idle_pool_plan_wait_usec` (`:5216`). The
note is not rewritten by this paragraph. *W*: the first attempt's, and its
reason is there ([5.7](5.7-arms-of-round-4.md#the-prototype), its item 2).

**What the scribe checked itself, reading only**, at 09:59 of 2026-12-26. It
ran no `cargo`, no Godot and no script of the repository, and none of the
quick checks.

- **The tree.** `902f270` and clean when the scribe began. **None of the
  attempt is in it.** At HEAD, under `rust/`, `git grep -F` finds no line
  with `set_idle_pool_plan_wait_usec`, `idle_pool_plan_wait_usec`,
  `IDLE_POOL_PLAN_WAIT`, `plan-wait`, `planwaits`,
  `without_a_wait_the_plan_comes_in_the_next_update` or
  `inline_plan_wait_usec` — 0 each. `rust/demo/tools/stream_probe.gd` (650
  lines) has none of `idle_pool`, `plan_wait` and `wait_usec`
  (`grep -c`, 0).
- **Where the wait will stand, today.** `next_variable_plan` sends the
  request to the planner thread and returns `Ok(None)`
  (`rust/voxel-core/src/terrain/voxel_terrain_core/planner.rs:393-403`);
  the answer is taken by a later call through a `try_recv` (`:146-158`);
  `Worker::wait` blocks without a bound (`:140-144`). The owner commits only
  a returned plan
  (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:12962-12966`) and
  dispatches after it (`:12970`); the paused path returns before a plan is
  asked for (`:12931-12938`). The binding's setter of the planner thread is
  `rust/voxel-gdext/src/lod_terrain.rs:2203-2212`, its default off (`:543`).
  The probe parses `--plan=inline`
  (`rust/demo/tools/stream_probe.gd:238-239`) and prints its build line
  (`:258`), which names the plan and the budget and no wait.
- **Nothing of it measured.** `facts/round-4.md` has 1548 lines — the nine
  runs of the first attempt at `:1527-1537`, the last heading at `:1542` —
  and none of `plan-wait`, `planwaits` and the setter's name; nor do the 36
  traces under `facts/round-4/`, the newest of 08:38:21. The demo's library
  is of 08:44:03; under `rust/target/criterion` no file is newer than
  20:34:11 of 2026-12-25.
- **The code this run executes — not compared.** This scribe's task is the
  draft's `:5175-5180`, read side by side. The lowered code under
  `.zcode/workflow-runs/`, `dwfrun-191fb2bb….mjs`, is of 06:38:15: it holds
  the first attempt (`R4_PROTO_ARM`) and none of the second — `R4C_`,
  `r4cWait` and the four names give 0 each. **Whether the code the run will
  execute holds the four points as written here, the scribe cannot say.**
  The functions `judgeArmR4` and `sessionHoldsR4` were read in the draft
  alone.

### The rule of the physics strand, written before its first measurement

**Written before the first measurement of the strand, and not after
it.** The strand was opened by **the owner's word of 2026-12-26**: «обрати
внимания пожалуйста еще на физику, она как часть разрушения,
взаимодействия и этого всего прочего, тоже должна быть быстрой,
многопоточной» — in the file of facts as the scenario quotes it
([`facts/round-4.md`](facts/round-4.md), `:213-217`). The scenario
handed this rule to the scribe with the task of writing it down, before
it ran one probe of the strand on any stand — that is the scenario's
word. **The rule is written before the strand's first measurement. Its
thresholds — 10 % and 20 % — are the lead's decision, taken before the
measurement; the owner was not asked.** *"The lead"* is the word of the
task, as under the fourth point of [the rule of round
4](#the-rule-of-round-4-written-before-measuring). What the scribe
checked itself, reading only, between 13:02 and 13:16 of 2026-12-26: the
tree was `1bce4e0` (committed at 13:01:04), with one file modified
before the scribe began, `doc/source/api/class_reference.md`, which the
scribe did not touch; no file `facts/physics-4.md` and no folder
`facts/physics-4/` existed; `rust/demo/tools/physics_probe.gd` — the
probe the draft asks its engineer to build for the stands — was not in
the tree; under `research/` the one file with *physics* in its name is
the hypothesis note `hypotheses/binding-collider-physics-pump-thread.md`.
The scenario's code stops the strand before any measurement if this
section is not in the tree — it asks the scribe a second time, and then
the strand is "not started" — and commits and pushes the section before
the engineer is asked (the draft, `:5459-5483`). It does not tell the
scribe it calls after the base to leave this section as written
(`:5659-5675`). The scribe ran no `cargo`, no Godot and no script of the
repository, and none of the quick checks.

**The rule**, as the lead gave it — in English here, with its numbers as
it gave them:

1. **What is measured** — the path of destruction from the cut to rest,
   by one scenario: the supports of the real district are cut, and the
   bodies fall (the fixture of the scene
   `rust/demo/tools/castle_motion_check.gd`).
   (i) *The cut*: the time from the stroke to the first motion of a
   cut-off body — `first_motion_ms`; the frames longer than 18, 25 and
   50 ms.
   (ii) *The collapse*: the time from the first motion to rest —
   `to_idle_ms`, all the bodies asleep; the frames longer than 18, 25
   and 50 ms over the collapse; the worst frame.
   (iii) *The CPU by threads, over the cut and over the collapse*: the
   main thread; the pool of objects (the workers of the port); the tasks
   of Godot (`WorkerThreadPool` — Jolt's step among them); the physics
   thread; the rest.
   (iv) *The step of the solver on its own* —
   `rust/scripts/bench-debris-physics.gd`: 64 bodies, 480 steps; p50 and
   p95 of a step in µs, and the steps longer than 16.7 ms.
2. **The stands.** *K1*: `CPUQuota=100 %`, a period of 1 ms, `taskset`
   0-1, the demo's `WorkerThreadPool` — 1 thread: one real CPU, without
   the bursts of two cores and without freezes. *K4*: `CPUQuota=400 %`,
   a period of 1 ms, `taskset` 0-3, the `WorkerThreadPool` — 3 threads:
   four CPUs, each no slower than the machine's — a reading of whether
   the code uses the cores, not of weak hardware. K with a period of
   100 ms is not taken for the physics: its freezes are longer than a
   step of the physics. Real weak devices, ARM, rendering and the GPU are
   not measured — that is written beside the numbers.
3. **The base** is a matrix: {K1 with the pool 1; K4 with the pool 1, 2,
   4} × {the physics thread off, on} — eight cells, three runs each,
   medians; the cell K1, pool 1, thread off flies first and last — by
   those two the session holds: `first_motion_ms` and `to_idle_ms` agree
   within **10 %**, the frames longer than 25 ms within **two**. The
   laboratory of the step — on K1 and on K4, three runs each.
4. **A candidate of the strand** — a change to the path of the cut, the
   support, the rebuild, the derivatives, the installation, the debris
   or the step — **wins** when the session holds, the outcome is the
   same (the instrument says *pass*: the same bodies, the same fall and
   rest) and at least one of three holds: (i) on K1 `to_idle_ms` is
   below the base by at least **10 %**, and `first_motion_ms` is not
   worse than the base by more than 10 %; (ii) on K1 `first_motion_ms` is
   below the base by at least **10 %**, and `to_idle_ms` is not worse
   than the base by more than 10 %; (iii) on K4, in the same cell,
   `to_idle_ms` is below the base of K4 by at least **20 %** —
   parallelism must show itself in the cores. And **"not worse"**: the
   frames longer than 25 and 50 ms not more than the base's by more than
   **two**; the worst frame not longer than the base's by more than
   **10 %**.
5. **The thresholds — 10 and 20 % — are the lead's decision, taken
   before the measurement.** When the spread of a cell's runs is above
   the threshold, it is written down, and nothing is accepted by its
   numbers.
6. **"Just add a thread", without numbers, is no candidate**: on the A16
   a separate physics thread made the collapse slower
   (`rust/docs/DESTRUCTION_PLAN.md`), and the native Jolt with four
   threads is slower than with one (`rust/docs/NATIVE_PHYSICS.md`). What
   limits the path, by a reading of the code — the main thread: the
   edit, the capture of the ground, the wait, the installation (the
   arrays, the `ArrayMesh`, the cooking of the shape), the installation
   of the debris and the issuing of the step; all of it single-threaded
   but the step; the pool of objects — 1–4 threads to a process, and one
   job goes sequentially.
7. **Every number lies verbatim in `facts/physics-4.md`; the traces as
   files in `facts/physics-4/`.**

**Readings of the rule's words, the scribe's.** *The owner's word* is
in the file of facts as the scenario quotes it, recorded at 01:00:39 of
2026-12-26 ([`facts/round-4.md`](facts/round-4.md), `:215-217`); that
the owner wrote it is the scenario's word — every entry of that file
after its introduction is the scenario's (`:10`). *The stroke* is the
cut of the supports: the fixture calls `district.break_support(id)` for
each (`rust/demo/tools/castle_motion_check.gd:517-520`), and that is a
stroke of the actor across the lower 23 % of the support
(`rust/demo/fortress/district.gd:439-448`). *The pool* is the pool of
objects of the port, not Godot's `WorkerThreadPool`: its threads are
named `RivenBake-<i>`
(`rust/voxel-core/src/destruction/service/workers.rs:119-121`); the
draft's probe sets its count by `--pool=N` (the draft, `:5491`), and the
stand sets Godot's pool through the demo's `override.cfg` (`:4955`).
*The session holds* — by the medians of the first and the last series of
the cell K1, pool 1, thread off, not run by run: the draft's
`physSessionR4` fails it on `|b − a| > 0.1 × max(a, b)` for each of the
two times (`:5404-5409`) and on `|b − a| > 2` for the frames over 25 ms
(`:5410-5412`), and on a median that is not a positive number
(`:5407`). *"In the same cell"*, the third of the fourth point, the
scribe reads as the cell of K4 whose base the candidate is set against;
which pool that is the rule does not say — the draft's arithmetic sets
the base of K4 at the cell with the pool 1 and the thread off
(`:5599-5604`). It is a reading. *"The outcome is the same"*: the
instrument's *pass* is the scene's own checks against their limits — the
first step, the rise, the depth, the escape of a body, the balance of
the cut, the counts of the bodies
(`rust/demo/tools/castle_motion_check.gd:568-651`) — and by the draft
`pass=1` only when that list is empty (the draft, `:5498`). **No code
compares the bodies, the fall or the rest of a candidate with those of
the base**; whether their number is to be the base's the rule does not
say. *The spread of a cell's runs* — of its three runs, by
`first_motion_ms` and `to_idle_ms`; how it is read against the threshold
the rule does not say, and no code reads it. *The reading of the code*,
in the sixth point, is the two scouts' (the draft, `:4885`), handed to
the scribe by the lead; what the scribe found in the code itself is under
*The reading of the code* below.

**Where the values are, and what the draft holds beside the rule.** In
the scenario's draft, `.zcode/workflow-drafts/poc-new-math-seed.dwf.ts`
— ignored by git and on this machine alone, as for the rounds before —
as it stood at 09:51:47 of 2026-12-26, its strand at `:5399-5710`.
Written down now, before anything of it is measured:

- **The probe and its lines.** `rust/demo/tools/physics_probe.gd` is to
  be built by the engineer; the production code is not to change, but
  the fixture of the scene may be moved into a common file, the scene's
  behaviour and output staying the same (`:5489`). The probe gathers the
  scene's fixture — a fresh terrain, the real district, the viewer at
  its `EYE`, the medium profile — waits for the terrain to be calm
  ("without a report", the draft's word), and cuts the supports as the
  scene does by default, the mode `six`; **if six supports do not come
  to rest on the stand in 20 s, or the scene fails by an error, it takes
  the scene's mode `--single` and says so** (`:5490`) — so the rule's
  "the supports" may be one, and the scenario's name is in the line
  `PROBE phys … scenario=<name>` (`:5493`). Its flags are `--pool=N` —
  1…4, through `VoxelEngine.set_thread_count` before anything makes a
  pool — and `--trace=<file>`; without `--max-fps 60` it refuses
  (`:5491`). Its lines (`:5493-5497`): `PROBE cut first_motion_ms=<n.n>
  to_idle_ms=<n.n> frames=<n> over18=<n> over25=<n> over50=<n>
  worst_ms=<n.n> bodies=<n> pass=<0|1>`; `PROBE cpu cut …` and `PROBE
  cpu collapse …`, each with `main=<ms> pool=<ms> jobs=<ms> pump=<ms>
  other=<ms>`; a `PROBE thread tid=<n> comm=<name> cpu_ms=<n.n>` for
  each thread of the run; with the trace, `TRACE cut f=<n> dt_us=<n>
  window_us=<n> awake=<n> moving=<n>` — every frame from the stroke to
  the first motion, and one in five after, to rest. The groups of
  threads: `main` — the main thread; `pool` — the workers of the pools
  of the port, the threads `voxel-gdext` and `voxel-core` make; `jobs` —
  the threads of Godot's `WorkerThreadPool`; `pump` — "Physics server 3D
  pump task"; `other` — the rest. A thread's CPU is the growth of `utime
  + stime` from `/proc/self/task/<tid>/stat` between the bounds of the
  phase, in milliseconds (`:5495`). `first_motion_ms` is from the stroke
  to the first motion of any body, by the scene's thresholds
  `FIRST_LIMIT` and `MIN_FALL`; `to_idle_ms` — from the first motion to
  rest, when all the bodies sleep or are under the threshold, as the
  scene decides; **the timeout of rest is 20 s after the first motion,
  and then `pass=0`** (`:5494`). Time is `Time.get_ticks_usec()`, and a
  frame is from `process` to `process` (`:5499`).
- **The stand's command** (`:4958-4989`), from the root of the
  repository: `systemd-run --user --scope --quiet -p CPUQuota=<the
  cell's> -p CPUQuotaPeriodSec=1ms -p MemoryMax=2G taskset -c <the
  cell's cores>` over `godot --headless --max-fps 60 --path rust/demo
  --script tools/physics_probe.gd -- --pool=<n> --trace=<file>`, under a
  private `XDG_DATA_HOME` and `timeout 420`. The demo's `override.cfg`
  is written for the run — `[threading] worker_pool/max_threads=<1 |
  3>`, and for the cells with the thread on `[physics]
  3d/run_on_separate_thread=true` — and deleted after it, whatever its
  end (`:4955`, `:5008-5011`); the project itself sets Godot's pool for
  Android only (`rust/demo/project.godot:22-25`). **The rule's K1 and K4
  name no `MemoryMax`; the draft gives both 2G.** K1 is the arm K1 of
  round 4 by quota, period and cores
  ([`facts/round-4.md`](facts/round-4.md), `:1241`); K4 — 400 % on four
  cores — has not flown in round 4: `CPUQuota=400` is in no line of that
  file (`grep -c`: 0).
- **The series** (`:5546-5575`). The cells, by name: `K1-p1-t0`,
  `K1-p1-t1`, `K4-p1-t0`, `K4-p1-t1`, `K4-p2-t0`, `K4-p2-t1`, `K4-p4-t0`,
  `K4-p4-t1`, and `K1-p1-t0-end` — the first cell again, the last to fly
  (`:5548-5558`). They fly one after another: the stand is one
  (`:5559`). Three runs to a cell, its traces as
  `facts/physics-4/trace-<cell>-<n>.txt` (`:5014-5024`). **A run passes
  on its exit status 0, no `SCRIPT ERROR` and no `ERROR` line, a `PROBE
  cut` line and `pass=1` on it** (`:4993-4997`) — beside the rule's
  word, as in round 4. **The medians of a cell are over the runs that
  passed** (`physMedianR4`, `:5026-5029`): a cell with one run not
  passed is read by the median of two. **Only the first cell is
  repaired**: when its series does not pass, the engineer repairs the
  probe once and its three fly again (`:5563-5571`); the other cells have
  `repair: false` (`:5550-5557`).
- **Less than the first point says — one count of long frames.** The
  rule asks for the frames longer than 18, 25 and 50 ms for the cut and
  again for the collapse. The `PROBE cut` line carries one `frames`, one
  `over18`, `over25`, `over50` and one `worst_ms`, **counted from the
  stroke to rest** (`:5494`), and the code reads no other (`:5050-5054`,
  `:5410-5412`, `:5427`).
- **The fourth and the fifth point have no code.** The draft's strand
  judges nothing: `physSessionR4` holds the session's 10 % and two
  frames (`:5402-5414`), and `physCompareR4` puts two cells' medians
  side by side with their ratio (`:5417-5428`). Of a candidate's win —
  the 10 % and the 20 %, the two frames of 25 and 50 ms, the 10 % of the
  worst frame — and of the spread of a cell's runs there is nothing; the
  strand ends with the base, and the part after it is a hole
  (`:5691-5709`). Over the gate the draft says the physics is judged by
  the rule written before the measurement alone (`:5458`).
- **A reviewer reads the probe before the first run** (`:5509-5521`);
  his objections send the engineer back once (`:5523-5532`); if the probe
  is not green it is reverted and the strand is "not built"
  (`:5631-5634`). **No smoke run and no whole check stand in the strand
  as the draft has it**: `verify.sh` is named once after `:4891`, in the
  hole, among the steps of the next part (`:5705`).
- **The laboratory of the step** (`:5060-5125`): `bench-debris-physics.gd`
  on the stand — the quota, the period, the `MemoryMax` and the `taskset`
  of the cell, and Godot's pool from the same `override.cfg`, with no
  setting of the physics thread (`:5064-5092`) — under `godot --path
  rust/demo --headless --disable-vsync --fixed-fps 60`, the model
  `rust/voxel-gdext/tests/fixtures/panel.glb` (`:5093-5100`), `timeout
  300`. It sets no `--pool`: there the pools of the port take the
  automatic count. From `physics.json` (`:5108-5115`): p50 is the element
  `n / 2` of the steps sorted, p95 the element `n × 0.95` — both rounded
  down, the second not past the last — and a step is long at `wall_us >
  16 667`: the rule's 16.7 ms. Three runs on K1 and three on K4
  (`:5576-5589`).
- **Where its numbers will be.** In `facts/physics-4.md`, under "Physics
  on the stand — the baseline matrix, raw lines" and under "… the
  baseline by cell, medians of three runs, and the arithmetic" (`:5611`,
  `:5623`); the traces as files in `facts/physics-4/` (`:5019`); the
  note `5.8-plan-wait-and-physics-baseline.md`, its second part (`:5661`,
  `:5668`).
- **What the seventh point does not say of the file.** The introduction
  of `facts/physics-4.md` is the engineer's, written with the probe
  (`:5501`); the entries after it are the scenario's (`appendLongToR4`,
  `:4895-4928`, `:5609-5623`). A run's entry is its heading `#### <cell>,
  прогон <n> — exit <code>` and **its lines that begin with `PROBE`**
  (`:4992`, `:5619`): **the end of a run that did not pass is not
  written** — its last 4000 characters go only to the engineer when the
  first cell is repaired (`:5003`, `:5567`). The `override.cfg` of a run
  is not written; the heading of its cell names the quota, the cores,
  Godot's pool, the port's pool and the physics thread (`:5616-5618`).
  The library is one line, "built from `<HEAD>`" (`:5605`): what the
  working tree was at the build is not written. **The samples of the
  laboratory are not kept**: its `physics.json` is read once and its
  folder removed (`:5105`, `:5586`), and what goes into the file is the
  line of p50, p95, the count and the total — the scenario's arithmetic,
  not text a command printed. A run of the laboratory that did not pass
  leaves a line with 400 characters of its end (`:5585`). The traces of
  the first cell's series that was repeated after a repair are
  overwritten: the names carry the cell and the number of the run only
  (`:5019`, `:5571`).

**What the scribe checked itself, reading only**, between 13:02 and 13:16
of 2026-12-26. It ran no `cargo`, no Godot and no script of the
repository, and none of the quick checks.

- **The tree and the runs.** `1bce4e0` when the scribe began; one file
  modified before it, `doc/source/api/class_reference.md`. No file
  `facts/physics-4.md` and no folder `facts/physics-4/`;
  `rust/demo/tools/physics_probe.gd` is neither tracked (`git ls-files`:
  no line) nor on disk; the note `5.8-…` is not in
  `research/rd05-new-math/`. `facts/round-4.md` has 1586 lines (`wc -l`)
  and names no stand of 400 %. The demo's library is of 12:40:57 and the
  smoke project's of 12:59:06 — both before the scribe began; under
  `rust/target/criterion` no file is newer than 20:34:11 of 2026-12-25.
  **That nothing of the strand was measured is the scenario's word**; the
  scribe found no run of it in these places.
- **The fixture, today** (`rust/demo/tools/castle_motion_check.gd`, 674
  lines). It loads a fresh terrain and the real district, without a
  player save or audio (`:8`): the generator with its seed 731, a
  `VoxelLodTerrain` over a stream in memory, the profile `medium`, the
  viewer at `EYE`, and the district (`:213-231`); it waits for the meshes
  to stand still and the district to be ready (`:234-251`); after 30
  physics frames it cuts the six supports — `RavenBase`, `BeaconBase`,
  `NorthFoot0`, `NorthFoot1`, `Pier1`, `Pier2` (`:12`) — by
  `district.break_support(id)` (`:514-520`). The mode `six` is the
  default, and `--single`, `--bridge`, `--footing` and `--ten` are the
  others (`:455-467`). It samples every physics frame at 60 Hz (`:16`,
  `:448`, `:513`), and records for each body its `first_motion` — the
  first sample whose step is over 1e-5 m (`:362-363`) — and its
  `sleep_tick`, in ticks since the release (`:412-413`). **It measures
  in ticks, not in time**: by a `grep -c`, `first_motion_ms`,
  `to_idle_ms`, `over18`, `over25`, `over50`, `PROBE`,
  `WorkerThreadPool`, `cpu` and `get_ticks_usec` give 0 each. It prints
  the lines `MOTION …`, then `CASTLE MOTION PASS (0 failures)` or `FAIL
  (n failures)` (`:657`) and `MOTION_JSON …` (`:664`), and ends with 0
  or 1 (`:674`); with `--trace=<file>` its trace holds the events
  `fixture`, `controls`, `release`, `tick`, `retired`, `secondary`,
  `viewer` and `summary` (`:79-81`, `:479`, `:665`). Its head runs it
  with `--fixed-fps 60` (`:3`); the draft's probe runs the stand's Godot
  with `--max-fps 60` and refuses without it (the draft, `:4978-4980`,
  `:5491`). **The two times and the counts of the first point are the
  probe's to compute, and the probe is not in the tree.**
- **The bench** (`rust/scripts/bench-debris-physics.gd`, 146 lines).
  `COUNT := 64` (`:5`) and `STEPS := 480` (`:6`); it requires headless
  and 60 ticks a second (`:129`), measures the µs from one physics frame
  to the next (`:104-108`) in the column `wall_us` (`:118`, `:124`),
  writes `user://physics.json` (`:138-143`) and prints `PHYSICS PASS …`
  (`:144-145`). **It computes no p50 and no p95, and counts no step over
  16.7 ms**: `p50`, `p95` and `16.7` give 0 each — the draft computes
  them from the file (the draft, `:5108-5115`). The model it loads is its
  argument; the draft gives `panel.glb` (`:5099`), which is in the tree.
- **The two documents of the sixth point.**
  `rust/docs/DESTRUCTION_PLAN.md:494-496`, under *Deferred mobile
  investigations* (`:482`): "A separate physics thread failed picking
  outside physics ticks and made the measured collapse slower. Keep it
  off." The experiment's record is `rust/docs/SURFACE.md:107-117`: the
  two-wave route completed on the phone at 29.81 FPS, 80.53 ms p99 and
  666 ms to first movement, "but the complete frames took longer"; the
  phone used Jolt (`:72`). `rust/docs/NATIVE_PHYSICS.md:27` and `:29`: on
  the A16, Jolt with four threads took 1,281 / 1,735 ms for 360 steps,
  with one thread 384 / 384 ms. **Of the Mac it is the other way**: on
  the M5 Pro four threads gave 65 / 66 ms and one 124 / 123 (`:23`,
  `:25`), and the note opens with four threads there and one on the A16
  as the fastest tested (`:6-8`). The rule's sentence holds of the device
  it names.
- **The reading of the code** — what the scribe found at `1bce4e0`.
  - *The pool of objects.* One `Workers` in a static of the process
    (`rust/voxel-gdext/src/destruction.rs:37`), made at the first
    `submit` with `voxel_core::engine::thread_count().clamp(1, 4)`
    threads (`:156-165`) — **1–4 to a process**; `Workers::new` itself
    clamps to 1…8
    (`rust/voxel-core/src/destruction/service/workers.rs:106`). A worker
    takes one job off the queue and runs it to the end (`workers.rs:61`,
    `:73-74`): **one job goes sequentially** — of the queue.
  - *The main thread.* The module's head: "Poll and publish results on
    Godot's main thread, including all ArrayMesh construction"
    (`destruction.rs:1-2`). The edit runs `volume.edit` in the call
    (`:1168-1211`); the capture of the ground — `GroundContact::capture`
    — in the call (`:1248-1268`); `dispatch` either runs the job on the
    caller or gives it to the pool (`:331-367`); `poll_wait` waits up to
    a tenth of a second for it (`:764-771`), and the demo's actor waits
    so for the stroke
    (`rust/demo/addons/rivenfjord/fracture.gd:1179-1188`), takes the
    tiles one by one (`:1211-1212`) and installs each
    (`rust/demo/addons/rivenfjord/fracture_tiles.gd:184-225`): the
    `ArrayMesh` from arrays (`:174-175`) and the concave shape — "The
    tree of a concave shape is built on the calling thread"
    (`:179-183`, `:222-225`).
  - *The step.* The demo's engine is Jolt, and the project has no setting
    of a separate thread (`rust/demo/project.godot:27-36`). That Jolt's
    step runs as tasks of the `WorkerThreadPool` is the reading of
    [binding-collider-physics-pump-thread](hypotheses/binding-collider-physics-pump-thread.md)
    of Godot's source at `4.8-stable` (`:203-208`); **Godot's source the
    scribe did not open.**
  - **One job does not always go sequentially.** Two jobs of the core
    take helper threads: the rebuild of a volume reserves them when
    twelve tiles or more are dirty
    (`rust/voxel-core/src/destruction/mesh.rs:187-198`), and the bake of
    a source shares its grid when the work is over about two
    milliseconds a thread
    (`rust/voxel-core/src/destruction/source.rs:449-460`) — both through
    `Helpers::reserve`, under one limit for the whole process
    (`rust/voxel-core/src/destruction/parallel.rs:6-26`), the calling
    thread working too (`:1-2`, `:50`). How many tiles the scene's cut
    makes dirty the scribe did not run to see. **"Single-threaded all
    but the step" holds by the code of the main thread and of a job's
    turn in the queue, not of every job.** The count of the threads of
    the port's pools, when none is set, is half the hardware threads,
    rounded, one left to the rest
    (`rust/voxel-core/src/engine/thread_count.rs:15`, `:29-35`), sampled
    once at start (`:24-25`); on K the facts show `hardware_threads=1`
    ([`facts/round-4.md`](facts/round-4.md), `:229`). The scribe's
    derivation, not measured: on K1 a job gets no helper; on K4 a wide
    rebuild has one helper beside the caller.
- **The stand and its period.** The K of round 4 is `CPUQuota=100%`,
  `MemoryMax=2G`, `taskset -c 0-1`, with no period named in the command
  ([`facts/round-4.md`](facts/round-4.md), `:161-173`), and the headings
  of its arms name the period 100 ms (`:366`); the arms K10 and K1 flew
  with 10 ms and 1 ms (`:1116`, `:1241`). By the file (`:1478-1519`):
  with 100 ms, **45 frames over 25 ms in three runs, all on rungs where
  the quota froze the process** (`:1519`), the worst frame 17.4–57.3 ms
  (`:1484-1493`); at the rung 12 the frozen time was 686.9 / 594.4 /
  618.6 ms in 32 / 32 / 31 periods (`:1493`) — by a `python3 -I`
  division, **21.5, 18.6 and 20.0 ms a frozen period**, and the worst
  freeze of a run is at least its mean: longer than the 16.7 ms of a
  step at 60 Hz. K1 had no frame over 25 ms (`:1519`), and its worst
  frame was 17.3–19.9 ms over the ten rungs (`:1508-1517`). So the
  rule's K1 is round 4's arm K1 by quota, period and cores; **K4 is
  new.**
- **The code this run executes — not compared.** The lowered code of
  this run under `.zcode/workflow-runs/`, `dwfrun-191fb2bb….mjs`, is of
  06:38:15 on disk — older than the draft — and holds neither the second
  attempt of the prototype nor the strand: `R4C_`, `physics-4`,
  `first_motion_ms`, `to_idle_ms` and `CPUQuota=400` give 0 each. The
  seven points of the draft (`:5447-5455`) were read against the task
  the scribe was given, and are the same in their wording. **Whether the
  code the run will execute holds the probe, the matrix and the session
  as the draft has them, the scribe cannot say.**

**The second arrival of the scenario at this phase, 2026-12-26.** The
scenario came into this phase a second time at 15:23 of 2026-12-26 —
the lead's word, and the tree agrees with it: the rule already stood
from `5ca02fa1` (13:17:27 of the same day, the commit of this section),
and **it is not written a second time.** Between that commit and the
strand's first measurement — of which the tree at `f925aa40` holds
nothing: `git ls-files` gives no `facts/physics-4.md`, no
`facts/physics-4/` and no `rust/demo/tools/physics_probe.gd` — two
batches of master were merged into the branch: `92be0d92` (14:17:31;
seven commits, to `4fd8388f`, *Address review 01 across terrain, Godot
bindings and native hosts*) and `1c926044` (14:36:47; one commit, to
`328a4ed7`, *Address review 02 across terrain persistence, paging and
Godot demos*) — by `git log --first-parent` and `git rev-list --count`.
On the merged tree the rule was read again against the ask that came
the second time, and **left as written**: the scenario, the endpoints,
the stands, the matrix, the thresholds of 10 % and 20 % and the check
of the session — nothing moved.

**What the merges changed in what the rule names**, by
`git diff --stat 90e0b68..HEAD` — from the commit before the first
merge to the tree of this reading. Not touched:
`rust/demo/tools/castle_motion_check.gd`,
`rust/scripts/bench-debris-physics.gd` and
`rust/docs/NATIVE_PHYSICS.md`. Touched: `rust/docs/DESTRUCTION_PLAN.md`
(16 lines in, 3 out — the passage the sixth point cites has moved from
`:494-496` to `:507-509`, its text the same); the terrain core under
`rust/voxel-core/src/terrain/` (six files, +1143 −357, mostly
`voxel_terrain_core.rs`); the destruction path's
`rust/voxel-core/src/destruction/service/workers.rs` and
`rust/voxel-gdext/src/destruction.rs` (+122 −32 together);
`rust/voxel-gdext/src/terrain.rs`, `rust/voxel-gdext/src/lod_terrain.rs`
and `rust/demo/fortress/district.gd`; and seventeen files under
`rust/scripts/` (+815 −101: `scripts/physics/`, `scripts/tests/`,
`verify.sh`, `unwrap_ratchet.py` and its two baselines,
`android-build.sh`, `package-desktop.py` — not the bench). **None of it
is a reason to move a threshold: the rule stands as written above.**
The line references of this section into the tree's files are those of
`1bce4e0`, the tree they were read on; they are not renumbered here,
but for the one passage named.

### A supplement to the rule of the physics strand, written after the first base and before any candidate

**Written after the first base of the strand was taken, and before the first
candidate flew.** The rule of the strand — [the section above](#the-rule-of-the-physics-strand-written-before-its-first-measurement)
— was written down before the strand's first measurement, and **it does not
change: it is neither rewritten nor moved here.** The first base has been
taken: nine cells by three runs on the stands K1 and K4 — the rule's eight
and the first cell again, the last to fly — and the laboratory of the step,
three runs to a stand. The lines are in [`facts/physics-4.md`](facts/physics-4.md)
(`:482-561`), the traces in [`facts/physics-4/`](facts/physics-4/). This
supplement is written after that base and before any candidate.

The scenario handed this supplement to the scribe with the task of writing it
down, as it handed the rule. That is the scenario's word for all that
follows: what the base showed, the six points with their thresholds, and
that the threshold of the new endpoint is the lead's decision. Below, a
number of the base is quoted where the file of facts prints it; where the
file prints only its factors, the number is the scenario's arithmetic on the
raw lines, and the scribe reproduced each by its own count, under *What the
scribe checked itself*. *The lead* is the word of the task, as under the
rule above.

**What the first base showed**, as the scenario gave it, from the file of
facts ([`facts/physics-4.md`](facts/physics-4.md)):

- **The session of the first base does not hold** — the file's line, `:537`:
  `the session does not hold: to_idle_ms: 8907.1 против 7702.2 мс (the first
  and the last series are the cell K1-p1-t0)`.
- **The first motion, ms** — the medians of the first and the last series of
  the cell K1-p1-t0: **369.0 → 367.2**, apart by **0.5 %** (`:538`, `:546`).
- **The time to rest, ms** — the same series: **8907 → 7702**, apart by
  **13.5 %**; by runs, the first series 9020 / 7619 / 8907 (`:489-491`),
  the last 7702 / 7620 / 8098 (`:529-531`).
- **The CPU of the main thread over a frame of the collapse, ms** — the line
  `PROBE cpu collapse main=` over the frames of the `PROBE cut frames=` —
  the medians of the same series: **6.58 → 6.42**, apart by **2.5 %**.
- **The frames longer than 25 ms** — the medians of the first and the last
  series: **2 → 2** (`:538`, `:546`).
- **The cells with the physics thread on**: **12 runs, 12 not passed**
  (`:539`, `:541`, `:543`, `:545`); the line of the first that did not pass,
  as the file prints it (`:494`): `PROBE cut first_motion_ms=30015.9
  to_idle_ms=0.0 frames=1802 over18=11 over25=1 over50=0 worst_ms=29.3
  bodies=0 pass=0`.

**By cell** — the CPU of the main thread over a frame of the collapse, a
median; the first motion; the time to rest. The two times are the file's
(`:538`, `:540`, `:542`, `:544`, `:546`); the CPU over a frame is the
scenario's quotient, which the file does not print.

| Cell | The main thread's CPU over a frame of the collapse, ms | `first_motion_ms` | `to_idle_ms` |
| --- | --- | --- | --- |
| `K1-p1-t0` | 6.6 | 369.0 | 8907 |
| `K1-p1-t0-end` | 6.4 | 367.2 | 7702 |
| `K4-p1-t0` | 6.9 | 300.9 | 7538 |
| `K4-p2-t0` | 6.8 | 186.9 | 8035 |
| `K4-p4-t0` | 6.7 | 153.5 | 8688 |

**The step of the solver on its own** — the laboratory
`rust/scripts/bench-debris-physics.gd`, three runs to a stand, its six lines
by their numbers ([`facts/physics-4.md`](facts/physics-4.md), `:555-561`).
Every line names `JoltPhysicsDirectSpaceState3D`; *тел* is bodies, *форм*
shapes, *шагов* steps, and the last column is the line's *всего*.

| Line | Stand — `CPUQuota`, `taskset -c`, Godot's pool | Bodies | Shapes | Steps | Step p50 | Step p95 | Steps over 16.7 ms | In all |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `:556` | K1 — `100%`, `0-1`, 1 | 64 | 1536 | 480 | 386 µs | 785 µs | 0 | 168 ms |
| `:557` | K1 — the same | 64 | 1536 | 480 | 388 µs | 820 µs | 0 | 172 ms |
| `:558` | K1 — the same | 64 | 1536 | 480 | 389 µs | 812 µs | 0 | 174 ms |
| `:559` | K4 — `400%`, `0-3`, 3 | 64 | 1536 | 480 | 310 µs | 435 µs | 0 | 126 ms |
| `:560` | K4 — the same | 64 | 1536 | 480 | 307 µs | 420 µs | 0 | 122 ms |
| `:561` | K4 — the same | 64 | 1536 | 480 | 310 µs | 433 µs | 0 | 126 ms |

**The supplement, as a rule** — in English here, with its numbers as the task
gave them:

1. **What holds the session.** The session holds by `first_motion_ms`,
   within **10 %**; by the CPU of the main thread over a frame of the
   collapse, within **10 %**; and by the frames longer than 25 ms, within
   **two**. A gap in `to_idle_ms` is written down, and it does not stop the
   session.
2. **`to_idle_ms` accepts nothing while the session does not come together
   by it.** By the fifth point of the rule a spread above the threshold is
   written down, and nothing is accepted by its numbers. So long as the
   session does not converge by `to_idle_ms`, its numbers accept nothing:
   the clauses (i) and (iii) of the rule are suspended, and `to_idle_ms` is
   written down as the outcome of the collapse.
3. **A candidate wins** when the session holds, the outcome is the same
   (`pass`), and at least one of two holds: on K1 `first_motion_ms` is
   below the base by **10 % or more**; on K1 the CPU of the main thread
   over a frame of the collapse is below the base by **10 % or more**.
   **"Not worse"**: the other of these two is not worse than the base by
   more than **10 %**; the frames longer than 25 and 50 ms are not above
   the base's by more than **two**; the worst frame is not longer than the
   base's by more than **10 %**. And a coarse bound: a `to_idle_ms` longer
   than the base's by more than **twice** is not accepted, whatever the
   other points say.
4. **The cells with the physics thread on did not pass in the first base —
   12 of 12.** The physics thread is not a candidate, and its column is not
   measured, until the cause is found. A repair of the instrument or of the
   scenario is made by the tool and written down; a cause in the path of
   destruction itself is written down as a property of the path and goes as
   a candidate into round 5.
5. **The threshold of 10 % for the new endpoint is the lead's decision,
   taken before the first candidate.** The base of the new endpoint is the
   numbers of the first base.
6. **The numbers are in [`facts/physics-4.md`](facts/physics-4.md); the
   traces in [`facts/physics-4/`](facts/physics-4/).**

**Readings of the supplement's words, the scribe's.** *The new endpoint* is
the CPU of the main thread over a frame of the collapse — `main_per_frame` in
the scenario's names (the draft, `:5961`): per run the `main` of the
`PROBE cpu collapse` line over the `frames` of the `PROBE cut` line, the
median over the runs that passed — the draft's `physMainPerFrameR4`
(`:6023-6035`). **The file prints the factors and not the quotient**: for
`K1-p1-t0` `за обвал: main 3660` and `кадров 557`, at the end `main 3090`
and `485` ([`facts/physics-4.md`](facts/physics-4.md), `:538`, `:546`). So
the 6.58 and the 6.42 are the medians of the quotients run by run — 6.591,
6.583 and 6.571; 6.289, 6.438 and 6.417 — **and the quotient of the two
medians is another number, 6.57 and 6.37**; by the fifth point the base of
the endpoint on K1 is the 6.6 of the first series. *The session* is the
first and the last series of the cell K1, pool 1, thread off, as in the
rule's third point, and a gap is counted from the larger of the two — the
draft's `physApartR4` (`:6040-6043`): 0.49 %, 13.53 % and 2.52 % by the
scribe's division, the task's 0.5, 13.5 and 2.5. **By the three measures of
the first point the two series of the first base are within their limits,
and their `to_idle_ms` is the gap that is written down**: that the first
base's session "holds" by the supplement is the scribe's reading of its
first point on these numbers, not a word the scenario said — the file's
line stands as the rule's letter, and no code reads the supplement (below).
*The clauses (i) and (iii)* are the rule's wins by `to_idle_ms`, on K1 and
on K4; the clause (ii), the win by `first_motion_ms`, stays. *"The other of
these two"*: whichever of `first_motion_ms` and the endpoint on K1 did not
give the win. *The frames longer than 25 and 50 ms, and the worst frame*:
`over25`, `over50` and `worst_ms` of the `PROBE cut` line — one count from
the stroke to rest, as the rule's section says of the probe. *The base*: by
the fifth point the numbers of the first base; whether a candidate is set
against them or against a base flown again in its own session, the
supplement does not say — the draft's step 8 names the series «база,
кандидат, база» (`:6465`). *The column of the physics thread*: the four
cells with the thread on, `K1-p1-t1`, `K4-p1-t1`, `K4-p2-t1` and `K4-p4-t1`.
*The instrument, the scenario and the tool* are the task's words: in the
draft the reader of the failure is asked to say whose the cause is —
*instrument*, the probe or the stand; *fixture*, the castle's scenario;
*path*, the port's path of destruction; *engine*, Godot or Jolt (`:6010`) —
and the repair is asked of the engineer (`:6140-6149`); a cause in the path
is not touched in this round (`:6134`).

**What the draft holds beside the supplement.** In the scenario's draft,
`.zcode/workflow-drafts/poc-new-math-seed.dwf.ts` — ignored by git and on
this machine alone, as before — as it stood at 18:03:49 of 2026-12-26: its
phase of this supplement at `:6069-6109`, the phase after it at
`:6111-6204`, and the hypotheses at `:6206`.

- **The scenario commits and pushes this section itself**, as "R&D 5: write
  the supplement to the rule of the physics strand — after the first base,
  before any candidate", before its next phase, when the README changes
  under the scribe's hand (`:6095-6099`). If it does not change, the
  scenario reports the supplement "not written" and goes on: the scribe is
  asked no second time, and nothing stops (`:6100-6109`).
- **No code holds the session or a candidate by this supplement.**
  `physSessionR4` (`:5639-5651`) holds the session on `first_motion_ms` and
  `to_idle_ms` within 10 % of the larger and on the frames over 25 ms
  within two — the rule's third point as written before the measurement. It
  does not read the main thread's CPU, it is called once, on the base
  (`:5832`), and its word is the facts' line. `physMainPerFrameR4` serves
  the lines of the base given to the scribe and to the theorists
  (`:6061-6064`, `:6214`). **The scribe found no code that judges a
  candidate of the physics by the six points**: the prototypes are the
  draft's step 8 — round 5, a hole (`:6453-6467`) — and whether the code of
  round 5 will hold the points as written here, the scribe cannot say.
- **After this section the draft takes up the thread's column**
  (`:6111-6204`). The last lines of the twelve runs go to
  `facts/physics-4/thread-on-tails.md`, and a reader says whose the cause
  is. When it is the instrument's or the fixture's and a fix is given, the
  engineer builds it — not changing the meaning of the scenario for the runs
  without the thread, nor the `PROBE` and `TRACE` lines (`:6147`) — and the
  four cells fly again, beside the first cell without the thread as
  `K1-p1-t0-fix`, which is read against the first series by
  `first_motion_ms`: the same within 10 %, or "ИЗМЕНИЛСЯ" (`:6167-6176`) —
  the rule's number, applied here by the draft. The traces of the failed
  runs are copied under `-t1-failed-` names (`:6153-6158`), and the lines
  go into the facts under "The physics thread after the instrument's fix"
  (`:6178-6183`). When no repair stands, the reader's words go into the
  facts as "the reader's words, not a measurement" (`:6191-6196`).
- **Then the hypotheses** (`:6206`): two theorists and a skeptic are given
  the rule and this supplement by name (`:6211`), and three notes are
  named — `5.9a-…`, `5.9b-…` and `5.9c-…` (`:6236`, `:6252`, `:6463`). The
  skeptic is asked what in this supplement is unsteady — the endpoints, the
  thresholds, the session — and the draft writes that answer into its lines
  and changes nothing by it (`:6001-6002`, `:6301`).

**What the scribe checked itself, reading only**, between 18:04 and 18:14 of
2026-12-26. It ran no `cargo`, no Godot and no script of the repository, and
none of the quick checks.

- **The tree and the runs.** `bf018185` (committed at 17:41:34) and clean
  when the scribe began. The file of facts has 561 lines (`wc -l`): the
  matrix of nine cells by three runs at `:489-531`, its medians and the
  arithmetic at `:537-561`, and nothing after. The 27 traces under
  `facts/physics-4/` are tracked (`git ls-files`: 27) and the newest is of
  17:02:50; the demo's library is of 14:39:04, and no `override.cfg` is in
  the demo. Under `research/rd05-new-math/` there is no note `5.9…` and, in
  `facts/physics-4/`, no file but the traces. **That no candidate has flown
  is the scenario's word**; the scribe found no run of one in these places.
- **Every number of the base reproduced from the raw lines.** By a
  `python3 -I` count over `:489-531` and by this line, from the root — the
  cell, the run, the frames, the main thread's CPU over the collapse and
  their quotient, a line to a run of the matrix:

  ```sh
  awk '/^#### /{c=$2;r=$4; if (match($0,/ frames=[0-9]+/)) f=substr($0,RSTART+8,RLENGTH-8); if (match($0,/collapse main=[0-9.]+/)) {m=substr($0,RSTART+14,RLENGTH-14); print c,r,f,m,m/f}}' research/rd05-new-math/facts/physics-4.md   # 27 lines
  ```

  The medians of `K1-p1-t0` and `K1-p1-t0-end`: `first_motion_ms` 369.0 and
  367.2, `to_idle_ms` 8907.1 and 7702.2, the frames over 25 ms 2 and 2; the
  quotient 6.583 and 6.417, and by cell 6.943, 6.836 and 6.749 for
  `K4-p1-t0`, `K4-p2-t0` and `K4-p4-t0` — the task's 6.6, 6.4, 6.9, 6.8 and
  6.7. The twelve runs of the four cells with the thread on end in exit 1
  and `pass=0`; all twelve say `bodies=0` and `first_motion_ms`
  30013.6–30023.8 (`:494-496`, `:504-506`, `:514-516`, `:524-526`).
  **Why no body moved is in no record the scribe opened**: the end of a run
  that did not pass is not written, as the rule's section says of the file.
- **The laboratory.** Its six lines are in the facts as the table has them
  (`:555-561`); the samples behind them are not kept, as the rule's section
  says, so they are the scenario's arithmetic and the scribe recounted
  nothing of them.
- **The code this run executes — not compared.** Under `.zcode/workflow-runs/`
  the newest lowered code, `dwfrun-702c5fc4-….mjs`, is of 14:15:14 — older
  than the draft — and holds none of `physMainPerFrameR4`, of the phase's
  name or of this section's title (`grep -c -F`: 0 each). The numbers the
  task gave were computed by code the scribe did not see; from the raw lines
  they are reproduced above.
- **Not opened.** The probe (`rust/demo/tools/physics_probe.gd`), the scene
  and Godot's source: what the `PROBE` lines mean is taken from the
  introduction of the file of facts (`:107-215`), the engineer's.

### Round 2: the parsing corrected, and the rule as it was applied

**The parsing.** What Criterion prints and what round 1 lost of it is under
[The rows the opening's table had not](#the-rows-the-openings-table-had-not-round-2)
and in [5.2](5.2-fjord-column.md#round-2-why-round-1-had-no-row-of-a). With
the parsing corrected, the base of round 2 was run once over three bench
binaries, and the A/B of the column holds the row of arm A that round 1's
facts lacked. That settles round 1's discrepancy in favour of the files:
arm A was timed then, and its row was lost in the parsing.

**Two rules, and which of them was applied.** The endpoint frozen in round
1 — E1, E2 and the win on each — was applied to nothing in this round. What
the scenario applied is its own rule of three conditions, which the facts
give; its threshold has no value in the facts and none in the repository,
and has one in the scenario's code
([next section](#round-2-the-scenario-in-its-code-and-in-the-journal-of-its-run)).
From the facts, with what the second reading added:

- **The column — by the scenario's rule.** An arm becomes the path by
  default when (1) its median of three runs in one binary is below arm A
  by more than the threshold, (2) the oracle is green and (3) the checks
  are green. (1): C 16.790 against A 30.386 µs a block, −44.7 %; that this
  is more than the threshold is the facts' word — by the code the lanes
  are taken a fifth under arm A. (2): six tests passed, none failed; the
  facts do not say which, and the journal of the run names them. (3): the
  checks green by the facts — four quick checks, by the code — and the
  whole check at the end of the round `verify: OK, 12 steps run, 3
  skipped`. **So the lanes are the default.** The probe of K was
  run three times after and read against round 1's base: a frame off the
  teleport, none elsewhere,
  `mesh_usec` higher in eleven of the twelve pairs — and by the facts it
  took no part in the decision; no win on E2 is declared, and no loss
  ([5.2](5.2-fjord-column.md#round-2-the-probe-of-k-before-and-after)). E1
  was not computed by the rule: it is assembled — 29.598 + 30.386 = 59.984
  µs against 29.598 + 16.790 = 46.388 µs — and its first term is a pass of
  the tree before the patch
  ([5.2](5.2-fjord-column.md#round-2-the-ab-in-one-binary)).
- **The passes — accepted by a rule the facts do not name.** The facts say
  the two changes were accepted and give neither a threshold nor a pair
  they were judged on. In the scenario's code there is a rule of three
  conditions, and by the numbers of [5.3](5.3-transitions.md#round-2-the-decision)
  with the journal's control rows it was met
  ([next section](#round-2-the-scenario-in-its-code-and-in-the-journal-of-its-run)).
  The notes' own conditions are met in part: the `#[inline]`'s "both
  differences fall by ≥ 70 %" on the block of uniform faces and not on the
  crossed one, and the meshing note's "≤ 1.0 µs after" on no pair.
  **So the return and the `#[inline]` are in the tree.**
- **What the endpoint has not judged.** E1 for any candidate — no value of
  the threshold by its rule, and no run of E1's first term on the tree of
  a candidate; E2 — read, not judged; a block that a passage crosses; ARM,
  Apple Silicon and WASM.

### Round 2: the scenario in its code and in the journal of its run

*Added on a second reading of the round, 2026-12-25, after the history was
rewritten.* An independent reader found that the records could not say by
which rule the column was taken, what "before" was for the passes, which
command the probe of K ran, or where the raw outputs of the round were.
The scribe went to the scenario itself. **Neither source is in the
repository, and both are on this machine alone.** One is the scenario's
code, kept ignored by git under `.zcode/`: the draft
`.zcode/workflow-drafts/poc-new-math-seed.dwf.ts`, whose constants and
order are those of the lowered code of the run
(`.zcode/workflow-runs/dwfrun-a178b7be….mjs`), compared by `grep`. The
other is the journal of the run — every call with its command, its times
and its output — which the synchronisation after the rewrite kept beside
the repository, under `Rivenfjord-backup-2026-12-25/evidence/workflow-journal/`:
`dwfrun-a178b7be….journal.json` holds the round from 11:15:15,
`dwfrun-b6c1fc0d….journal.json` what went before it, the base run and the
A/B among that. The scribe read and ran nothing; its commands are under
[Checks of the second reading](#checks-of-the-second-reading-round-2).
The line numbers below are the draft's.

**Two rules, and only the scenario's was applied.** The endpoint E1 + E2,
frozen in round 1
([above](#the-endpoint-and-the-rule-of-a-win-frozen-for-round-1)), judged
nothing: E1 was never computed by its rule, and E2 was read and set aside.
The scenario's code has a rule of its own for each prototype, and by these
the two defaults changed.

- **The column** (`:984-987`, `:1764-1765`). The lanes are taken when the
  median of their three runs is at or under **0.8** times arm A's — a fifth
  under the engine's path — and the scalar slice when at or under **0.85**
  times it; the comment above the constants says that a prototype's arm
  becomes the default only on a gain against today's path in the same
  binary above the threshold, and with the checks green. C at 16.790 µs
  against A at 30.386 is under the lanes' mark. **Who sets the value: the
  code.** It is the scenario's constant; neither the facts nor the owner
  are asked for it.
- **What went with it.** The oracle is `cargo test --locked -p voxel-core
  --lib -- column_lanes not_finite typed_slice` (`:1736`) — three filters;
  its six tests are named in [5.2](5.2-fjord-column.md#round-2-the-oracle).
  "The checks are green" meant **four quick checks that the scenario runs
  after a change** (`:991-996`): `cargo fmt --all -- --check`, `cargo
  clippy --locked --workspace --all-targets -- -D warnings`, `cargo test
  --locked --workspace` and `python3 scripts/unwrap_ratchet.py` — not the
  whole check, which came at the end of the round (`:2011`). The commit
  followed the confirmer's verdict whatever it was, and the push followed
  at once: "Документация и push — сразу по итогу прототипа, а не в конце
  круга" (`:1834-1835`).
- **The passes** (`:1566-1571`, `:1921-1931`). They are taken when, between
  the session "before" and the session "after", the **control rows** — two
  ids of `streams_bench`, which the change does not touch — move by at most
  **1.5 %** (`MACHINE_DRIFT = 0.015`); no row **without** the hint is
  dearer by more than **2 %** (`NO_HINT_REGRESSION = 0.02`); and the block
  **with** the hint is cheaper by at least **10 %** on `sphere_16`
  (`ADOPT_TRANSITION_HINT_BELOW = 0.9`) or **8 %** on the Fjord's
  (`ADOPT_TRANSITION_FJORD_BELOW = 0.92`). By the numbers of
  [5.3](5.3-transitions.md#round-2-the-decision) the last two hold; the
  first holds by the journal's rows, which a command under *Checks* reads.
  The commit and the push followed as for the column (`:1973`,
  `:1982-1983`).

**The round in the order of the journal.** Each row is one or more calls of
it; the commands under *Checks* print them with their node numbers.

| Time | What |
| --- | --- |
| 10:16:35–10:21:12 | master merged: the four quick checks, the merge committed and pushed |
| 10:41:33–10:45:22 | the base run: `generators/`, `graph/` and `block_task/`, one pass each — the facts' rows |
| 10:45:22 | the patch of the column applied |
| 10:55:21–10:56:40 | the four quick checks, then the oracle: 6 passed |
| 10:58:00–10:59:14 | the A/B: `generators/`, three passes — the facts' medians and last pass |
| after that, by 11:06:01 | `fjord.rs` last written: the lanes made the arm of a plain build, **after** the A/B (5.2, by `stat`) |
| 11:21:11–11:22:24 | the four quick checks, then the oracle again: 6 passed, the six named |
| 11:24:05–11:24:30 | one pass after the decision — the rows Criterion had on disk |
| 11:24:30–11:26:45 | the release library built and installed into the demo |
| 11:26:45–11:27:40 | K, three runs after the column |
| 11:56:04–11:56:06 | the column committed and pushed |
| 12:56:30–12:56:32 | [5.2](5.2-fjord-column.md) committed and pushed |
| 12:56:32–12:58:28 | the passes, "before": `halo`, three passes, **on the tree with the lanes** — the facts' medians |
| 12:58:28–12:59:00 | the control rows before: `block_codec`, two passes |
| 13:37:03–13:38:09 and 14:12:51–14:13:55 | the four quick checks, twice, around the reviewer's asks |
| 14:15:36–14:17:27 | the passes, "after": `halo`, three passes — the rows Criterion had on disk |
| 14:17:27–14:17:58 | the control rows after: `block_codec`, two passes — the rows on disk |
| 14:17:58–14:21:02 | the release library built and installed; K, three runs after the passes |
| 14:44:30–14:44:32 | the passes committed and pushed |
| 15:20:56–15:20:58 | [5.3](5.3-transitions.md) committed and pushed |
| 15:20:58–15:28:49 | the whole check, `rust/scripts/verify.sh --with-godot`: exit 0, and the tail of its output ends with the three skipped steps by name and `verify: OK, 12 steps run, 3 skipped` |

**So "before" of the passes is its own session**, run after the column was
committed; the base run of the round is another, made before the column's
patch, and no pass of it is among the three
([5.3](5.3-transitions.md#round-2-before-and-after)).

**The commands, from the code.** A pass of a bench is `cargo bench --locked
-p voxel-core --bench <bench> -- <filter> --warm-up-time 1 --measurement-time
3` (`:1591-1605`); what the scenario takes from a row is the estimate of
Criterion's `time:` line (`:1574-1588`), which its code names `medianNs`.
A run of K is `timeout 240 systemd-run --user --scope --quiet -p
CPUQuota=100% -p MemoryMax=2G taskset -c 0-1 godot --headless --max-fps 60
--path rust/demo --script tools/stream_probe.gd -- --budget=0 --threads=1
--edit` (`:1096-1128`), three times over, after `cargo build --locked
--release -p voxel-gdext` was installed into the demo (`:1143-1160`). The
flags are the coast guide's (`rust/docs/COAST_BENCH.md:459-466`), not the
release gate's (`rust/docs/RELEASE_GATE.md:230-236`).

**The confirmer.** A step of the scenario: an agent with the skeptic's
persona (`:356`) — told to look for where a hypothesis breaks and to do its
own arithmetic — asked whether a claimed gain holds, and given the rows of
the A/B, the oracle's line and the lines of K. Its answer has a field
*confidence*, "from 0 to 1 after the reading, that the experiment will show
a real gain" (`:101-116`). **No formula for it is in the code**: 0.85 and
0.8 are the confirmer's own numbers. **And its verdict gates nothing**: the
commit and the push follow whatever it says; a verdict of *rework* with
objections alone sends the engineer back.

**The raw outputs of the round** — what the facts put in no file — are in
the journal: every pass of every bench with Criterion's lines, every run of
K with the probe's whole output, the oracle's six names, and the tail of
the whole check. In no file is a full log of that check.

**What this does not make true.** Nothing was measured again: the rows are
the facts' rows and the verdicts the scenario's. The oracle ran on a tree,
not on the commit; the whole check ran after both pushes; and the endpoint
has still judged nothing.

### The endpoint and the rule of a win, frozen for round 1

The scenario froze them before the metric was built; the scribe quotes the
facts of the round.

- **E1, a block on one thread.** The µs of a block of the Fjord with
  transition faces, as the terrain gives it
  (`block_task/single/fjord_16_halo_lod_hint`), plus the generation of a
  block (`generators/fjord_16`). Samples a frame = 4 096 × 16 667 ÷ (the sum
  of the µs).
- **E2, the system.** The probe of K, three runs: the time to calm, the
  worst frame, the frames longer than 25 ms, `blocks_loaded`, `meshes_built`,
  `load_usec` and `mesh_usec` of each phase.
- **A win on E1** counts when the median of three runs of the candidate in
  one binary is below the base by more than the acceptance threshold and the
  checks are green. **A win on E2** counts when all three runs on K show the
  same direction, and the numbers stand beside the base of the same day.
- The two figures of *samples a frame* count different things: E1 a rate —
  one thread pushing one block through generation and meshing — and E2 what
  the terrain moved in a phase, a loaded block and a built mesh each
  counted. They are not to be set side by side, and no target is named for
  either ([5.1](5.1-measure.md#question)).
- **Open after round 1.** The value of the acceptance threshold is in no
  record and in no file of the repository, so the rule of E1 has judged
  nothing. E1 has no value measured by the rule for the base: its second
  term, `generators/fjord_16`, has no row in the facts of the round; two
  assemblies from rows of other runs give about 1.14 million samples a
  frame, and nobody has chosen one to stand
  ([5.1](5.1-measure.md#what-the-numbers-say)). The bench block of the first
  term carries no collider, which the terrain asks of its blocks of the last
  level. And the rule of E2 does not say which of its fields must move, nor
  what one direction is for a count that is the same in every run
  ([The owner's questions after round 1](#the-owners-questions-after-round-1)).
  *Round 2:* the row of the generator exists — arm A, in one binary,
  30.386 µs — and E1 is assembled for the column, 46.388 against 59.984 µs;
  the threshold of E1 is still without a value (the scenario set one for a
  rule of its own, in its code, which is not E1's), the collider still not
  on the bench block, and the rule of E2 still silent on its fields.

### How correctness is checked

- **Of the base.** The check passed — its twelve steps that ran; three were
  skipped ([The full check](#the-full-check)). It is the only correctness
  result of this stage that was executed.
- **Of a prototype — not yet run.** Every hypothesis holds one invariant:
  the output is the same bits as today's — every raw voxel for the
  generators, every array for the meshers, every vertex for the projection —
  and names the tests that hold it today (each note's *Correctness*
  section). The skeptics found several of those lists short and named what
  to add: an
  identity test through `TransvoxelMesher::build` on one buffer, because the
  goldens call the free kernel and never reach the path the new words would
  be built in
  ([silicon-sign-words-skip](hypotheses/silicon-sign-words-skip.md)); a
  block oracle for the Fjord at Bit16 — the default depth of the SDF channel
  (`rust/voxel-core/src/storage/voxel_buffer.rs:176`), assigned at
  `rust/voxel-core/src/storage/voxel_format.rs:86`, and the depth the bench
  measures (`rust/voxel-core/benches/generator_bench.rs:35`) — where the
  named end-to-end test is blind to the change
  ([silicon-fjord-column-lanes](hypotheses/silicon-fjord-column-lanes.md),
  [field-column-run-fill](hypotheses/field-column-run-fill.md)); the three
  margins of the mesher and a non-cubic tile
  ([meshing-regular-rawsign-gradmemo](hypotheses/meshing-regular-rawsign-gradmemo.md)).
- **The repository's rules** a prototype must keep: no `unsafe` in
  `voxel-core` production code, clippy and `cargo fmt` clean, the ratchet of
  `unwrap` and `expect` (`AGENTS.md:357-368`); the logic in `voxel-core`
  with a thin `#[func]` in `voxel-gdext` (`AGENTS.md:369-370`); checkpoint
  recovery, viewer reentry and the quality check when publication or
  streaming changes (`AGENTS.md:385-388`); a TSan test for each new table
  shared between threads, which the notes ask for and `AGENTS.md:146` names
  the place of.
- **Of the metric (round 1).** The scenario reports its checks green, and
  the whole check at the end of the round as `verify: OK, 12 steps run, 3
  skipped`, on the tree after the prototype of 5.2 was taken out — its
  word: the scribe saw no log of it, ran nothing, and read in the tree the
  two tests that hold the task timers
  ([5.1](5.1-measure.md#correctness)). ThreadSanitizer was not covered, and
  the metric does add state shared between threads: the task timers are
  one structure a terrain's workers add to and its owner reads. No TSan
  test covers it.
- **Of the prototype of round 1.** An oracle was written with it — each arm
  against the closure and against a voxel sampled on its own, at Bit16 and
  Bit32, over passages and odd shapes — in its patch and not in the tree.
  Whether its tests ran and passed is not established: the lib tests failed
  to compile at 07:06, were built again at 07:58 and 08:05, and no output
  of a run is kept ([5.2](5.2-fjord-column.md#the-oracle)).
- **Of the column (round 2).** By the facts: the tests of the arms in the
  lib of `voxel-core`, `6 passed; 0 failed`. *Second reading:* the six are
  named by the journal of the run, and their command has three filters
  ([Method](#round-2-the-scenario-in-its-code-and-in-the-journal-of-its-run));
  the scribe ran none. What the
  oracle holds and what it does not — LOD 4 and 5, Bit8 and Bit64, the home
  pad — and a flaky test among the lib tests, not the arms', that can
  redden a run by itself, are in
  [5.2](5.2-fjord-column.md#round-2-the-oracle). That the whole check
  passed at the end of the round is the scenario's word; the tail of its
  output is in the journal of the run, and after the rewrite the check ran
  again with its log kept ([The full check](#the-full-check)).
- **Of the passes (round 2).** By the facts: the engineer's runs of the
  tests of the mesher — 57 passed under six filters, 24 under another; the
  parity, sphere and table tests 2 + 2 + 1; the pipeline 9 — and a
  differential test of 88 blocks through one cache, against a fresh cache
  and against the old path. What it does not hold — the old against the new
  on the 60 blocks where the passes emit, whose comparison was a temporary
  test now gone — is in
  [5.3](5.3-transitions.md#round-2-the-differential-test). That the whole
  check passed at the end of the round is the scenario's word, with the
  same tail in the journal
  ([The full check](#the-full-check)).
- **Of the counters and the rows (round 3).** The quick checks and the
  reviewer are conditions in the code of the run, not records: by the code
  the outcome the facts give is written only after the smoke run was green
  ([5.4](5.4-counters.md#after-this-note-was-written)). The whole check at
  the end of the round is the scenario's entry in the file of facts —
  `verify: OK, 12 steps run, 3 skipped` — with the command and no tree: on
  which tree it ran is an inference, `092f4ca…` with the file of facts
  uncommitted; the scribe ran nothing
  ([The full check](#the-full-check)). The commit of the counters
  adds five tests, and among the three parts of the publication they assert
  only that the meshes were summed; it adds to a worker's loop state shared
  between threads — atomics and a list under a mutex — that no
  ThreadSanitizer test covers
  ([5.4](5.4-counters.md#what-is-not-verified)). The three rows at Bit32
  are guarded by a check in the bench, the bytes of the three arms against
  the closure's at each depth before any id is timed; it ran in the session
  by the code and was not run by the scribe
  ([5.2](5.2-fjord-column.md#round-3-the-change-in-the-tree)). **The gate's
  Python suite was red for an hour after the first merge of master**, and
  green again once the register had its row — the scenario's entry, not
  run by the scribe ([The full check](#the-full-check)).

### What failed, or could not be done

- At the opening nothing was prototyped, and no hypothesis had a candidate,
  a measurement of its own or a verdict from a run. *Round 1:* one has — a
  candidate built and taken out again, one A/B measured, and a verdict of
  *drop* on the candidate, not on the hypothesis
  ([5.2](5.2-fjord-column.md#the-decision)).
- The survey and the screening measured nothing, by their rules. Their
  figures are quotes from older builds or arithmetic; the numbers measured
  today are the two tables of [Baseline](#baseline).
- `transvoxel_bench`, `block_task_bench` and `graph_bench` were noisy while
  the run measured them, to an extent the record does not say. Eleven rows
  of the Criterion table are theirs, and the "before" of at least six notes
  is taken from those rows
  ([Where the numbers come from](#where-the-numbers-come-from)).
- The Criterion table could not be tied to the saved files, and the lines of
  the probe were not kept
  ([Where the numbers come from](#where-the-numbers-come-from)). *Round 1:*
  the same, and closer shown — for none of the nine bench ids the facts of
  the round hold is the last run the last pass on disk, and for four ids
  the facts' median of three cannot be the median of the passes on disk;
  the PROBE lines of the round were not kept either
  ([5.1](5.1-measure.md#the-facts-against-the-files-on-disk),
  [5.2](5.2-fjord-column.md#the-ab)).
- The profile of the whole-machine run is not recorded; by the code and by
  the guide's older table it was most likely `high`, so that row is another
  load and says nothing of K
  ([The stream probe](#the-stream-probe)).
- What limits the base on K at `low` — the owner thread or the pool's
  thread — is not known on the base: the survey's answers are of older
  builds and disagree in what they measure
  ([Survey](#survey)). *Round 1:* one number, and it settles less than the
  first version of this note said — the pool's one thread is inside a task
  for 43.1–59.8 % of the arrival's calm. What it does in the rest the four
  counters do not time, and whether that rest is room is not shown: the
  scope gives the whole process one CPU
  ([5.1](5.1-measure.md#what-the-numbers-say)).
- No bench set `lod_hint` at the base: none of the benchmarks timed a block
  with transition faces, the block a variable-LOD terrain gives a task. The
  three benches left it false or called the kernel directly
  (`rust/voxel-core/benches/meshers_bench.rs:216-219`,
  `rust/voxel-core/benches/transvoxel_bench.rs:101`, and the bench of the
  block task for the two ids it had,
  `rust/voxel-core/benches/block_task_bench.rs:359`); a terrain sets it
  from its kind
  (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:16932`), the two
  counting methods of the binding take it from a script
  (`rust/voxel-gdext/src/meshers.rs:565`, `:583`); the survey says the same
  (`survey/meshing.md:67`). *Round 1:* the bench of the block task has ids
  with the hint and their twins without
  (`rust/voxel-core/benches/block_task_bench.rs:417-492`). The hint costs a
  block 8.65–21.50 µs more, and on the one block where it adds no vertex
  the six passes alone cost 13.94 µs
  ([5.1](5.1-measure.md#the-price-of-the-hint)).
- Nothing ran on a real weak device: K is an emulation
  (`rust/docs/RELEASE_GATE.md:10-17`).
- What no measure covers, by the survey: a count of samples a frame, a time
  per kind of task in a running terrain, numbers on a slow core, the main
  thread outside publication, the stream's miss path, slow memory
  ([measures](survey/measures.md), *What is missing*). *Round 1:* the first
  two have a measure now — samples a frame from the counters of the probe,
  and the time of the load and the mesh tasks on the worker
  ([5.1](5.1-measure.md#what-was-built)).
- The guide does not name the registration of the extension that the probe
  needs from a fresh checkout, and the run started cargo from the root of
  the repository rather than from `rust/`. Both are written out under
  [What the run did beyond the guide's lines](#what-the-run-did-beyond-the-guides-lines).
- The skeptics' models and scripts are outside the repository
  (`/tmp/rd05_field`, `/tmp/skeptic_*`, `/tmp/silicon_checks` at the time of
  writing): their results are quoted in the notes, their code is not kept
  with them, and none of their models was re-run by the scribe.
- What a verdict's confidence means is written in seven notes, is defined
  in the run's record alone for one, and is defined nowhere for the other
  seven; the numbers are not one scale
  ([Hypotheses](#hypotheses)).
- *Round 1:* the acceptance threshold of the rule has no value in any
  record; the scenario's raw outputs — what the bench passes printed, the
  PROBE lines with their flags — were not handed over, so none of the facts'
  numbers can be checked against a file; the prototype's patch is one local
  file under `/tmp`; and when the confirmer's verdict was given, relative to
  the removal of the prototype, is not in the record
  ([5.2](5.2-fjord-column.md#the-order-of-events-as-far-as-the-files-show-it)).
- *Round 2:* **the acceptance threshold of the endpoint has no value** —
  for the column "passed" is the scenario's word — and **E1's first term
  was not run on the tree of a candidate**: E1 is assembled for the column
  and judged by its rule for nothing; E2 was not judged. **The rules that
  took the two defaults were the scenario's own, in its code — not the
  endpoint's**
  ([Method](#round-2-the-scenario-in-its-code-and-in-the-journal-of-its-run)).
- *Round 2:* **measured only where there are no passages, and only at
  Bit16.** The bench's Fjord is made without passages, and a block that a
  passage crosses — the mine's — was timed neither in E1 nor on K, though
  the lanes are now the default everywhere
  ([5.2](5.2-fjord-column.md#round-2-the-confirmers-verdict)). And the
  44.7 % is a bench at Bit16, while the demo and K run at Bit32, where no
  bench times the lanes
  ([5.2](5.2-fjord-column.md#round-2-the-ab-in-one-binary)).
- *Round 2:* **the return has no measurement of its own.** The pair
  `padding_only[_lod_hint]` was never timed, and
  `fjord_16_dense_halo_lod_hint` has no "before"; the gain attributed to
  the return is an estimate by analogy
  ([5.3](5.3-transitions.md#round-2-before-and-after)).
- *Round 2:* **the passes' before and after are two sessions.** The
  controls without the hint moved by −10.3 % to +1.2 % between them, beyond
  the tolerance of both notes; the machine code of the regular kernel
  changed, and its guards did not run after
  ([5.3](5.3-transitions.md#round-2-before-and-after)). The "before" is a
  session of its own, run after the column was committed; the base run of
  the round is another, made before the column's patch, and none of its
  passes is among the three.
- *Round 2:* **the base of K was measured before the merge and the two
  candidates after it.** The merge touched no file of the generators, the
  storage, the terrain or the meshers, so the comparison is almost surely
  clean, but not of one variable; and the raw PROBE lines of the six runs
  are in the journal of the run, outside the repository
  ([5.2](5.2-fjord-column.md#round-2-the-probe-of-k-before-and-after),
  [5.3](5.3-transitions.md#round-2-the-probe-of-k)).
- *Round 2:* **`mesh_usec` rose in eleven of twelve pairs** on K after the
  column, though the mesher was untouched and the block is the same in
  every bit; nobody measured why
  ([5.2](5.2-fjord-column.md#round-2-the-confirmers-verdict)).
- *Round 2:* **ARM, Apple Silicon and WASM are not measured**, and the two
  defaults changed for every target at once
  ([5.2](5.2-fjord-column.md#round-2-the-confirmers-verdict)). On Apple
  Silicon the noise lanes are off in a release build, and the column's
  noise follows that switch, so the gain there is not known to be 44.7 % —
  how much it is, nobody measured
  ([5.2](5.2-fjord-column.md#round-2-what-is-not-verified)).
- *Round 2:* **no log of the whole check** of the round was written — the
  tail of its output is in the journal of the run — and **the six tests of
  the oracle** are named there
  ([The full check](#the-full-check),
  [Method](#round-2-the-scenario-in-its-code-and-in-the-journal-of-its-run)).
- *Round 3:* **the share of uniform blocks was not counted**, so the one
  prototype the round had planned — a mesh block that ends without the
  gather — was not made, and its note, `5.5`, does not exist. The "drop"
  among the facts of the round is a value the scenario's code holds for the
  case *not made*: no confirmer was asked, and the claim is neither built
  nor refuted ([Hypotheses](#hypotheses), its last block).
- *Round 3:* **the counters moved the price of a loaded block by 1.8 %**,
  over the rule's 1.5 % — written down, as the rule's first point asks —
  and whether the counters cause it is not established: the base's own
  three runs give 20.875, 28.059 and 28.332 µs a block, a wider spread than
  the move, so three runs cannot tell one from the other
  ([5.4](5.4-counters.md#decision)).
- *Round 3:* **the rule's second point judged nothing, and the endpoint
  nothing either.** No speed-up was tried in the round; the acceptance
  threshold of E1 has no value still.
- *Round 3:* **still measured only where there are no passages.** The rows
  at Bit32 close half of the owner's question of round 2; a block a passage
  crosses is untimed at both depths
  ([5.2](5.2-fjord-column.md#round-3-what-is-not-measured)).
- *Round 3:* **the worker of K waits, and nobody knows for what.** The
  counters say how long — it is parked for 92.0–99.2 % of its thread's time
  in each of the twelve phase lines — and not whether the main thread hands
  it too little or the tasks wait on one another; how the scope's one CPU is
  split among the threads was read by nobody in any round
  ([5.4](5.4-counters.md#1-the-worker-outside-its-tasks)). And the worst
  update of the publication is not split: the probe keeps the greatest of
  each part apart, and the three maxima are not one update's
  ([5.4](5.4-counters.md#2-the-publication-of-the-worst-update)).
- *Round 3:* **the gate's Python tests were red on the branch for an hour**
  after the first merge of master, and no check after a merge saw it —
  the scenario's own finding, in the file of facts
  ([The full check](#the-full-check)).
- *Round 3:* **no log of the whole check in the repository**: its command
  and its last line are in the file of facts, and nothing more; the file
  itself was uncommitted from the entry of 19:16 on when this was written.

## Survey

Read-only. Each note says of itself that every number in it is quoted from
a committed record with its build and its machine, or recomputed by a
command the note lists; the scribe read the notes and did not check that.
What each covers and what it found; the numbers are in the notes.

| Note | Covers | What it found |
| --- | --- | --- |
| [generation](survey/generation.md) | The generators of `voxel-core`: the Fjord of the demo, the compiled graph, the simple `Noise`; the lane kernels of the noise | Three generators share the field. What bounds the voxels a frame is the CPU of one pool thread, not memory and not the main thread. Only the noise kernel has a number on a weak core, and no measurement says how long generation takes inside a running terrain. |
| [meshing](survey/meshing.md) | The block task: the gather, the regular kernel, the transition passes, the publication on the main thread, the cubes and blocky meshers | Per mesh block the dearest article is the publication on the main thread, which is not in `meshers/`; on the worker the kernel is the block, surrounded by calls no bench times. A stroke rebuilds whole blocks at every level and shows in two frames. |
| [storage](survey/storage.md) | The save path, the allocator, the edit path on the owner thread, the codec chain, the maps and their locks, the gather buffer, the resident meshes, the pages of the destruction fields | In a steady frame storage is a small share of the owner thread. It binds in the I/O of the save path, in the owner thread on an edit and in memory, and none of the three is measured on slow hardware. |
| [paging](survey/paging.md) | Publication on the owner thread, the worker's block work, the owner's tick, the task runner, the stream's miss, task priority | On K the owner thread limits a burst. The worker's work at an arrival is mostly data generation — counted, not measured. Nothing measured says what slow memory, a slow drive or a weak GPU cost. |
| [destruction](survey/destruction.md) | The tile rebuild, the support flood, the brush on the main thread, the memory traffic of a stroke | The limiter is CPU on one thread, memory traffic is second and the main thread third. The area is priced on the desktop and on one weak phone. |
| [binding](survey/binding.md) | The Godot boundary: the copies of a block's arrays, the collider, the budgets, the node a block, the renderer on an integrated GPU | Every voxel reaches Godot through one main-thread path and the collider is its dear part. The binding does not limit the arrival on K at `low`; on the Galaxy A16 the limit is the renderer. The binding is measured only headless and only as a total. |
| [measures](survey/measures.md) | What the repository measures today, the arithmetic of K's frame, what is missing and the cheapest way to get it, the open leads and the decisions on record | The area is measured in time, not in voxels. On K the terrain fits its frame at the demo's loads; what has a price there is the main thread and the structure of the update, and the worker's single thread becomes the limit at `high` or on a little core. Every number of the older records is of an older build. |
| [prior-art](survey/prior-art.md) | What is published on storing an SDF, finding the surface, generating the field, streaming and updates, and the cost of voxel engines | Twenty-one techniques with the source's numbers and conditions, a cross-check against the repository's own engine reviews, and the gaps: no CPU figure for an editable sparse SDF, no bound on the slope of 3D OpenSimplex2, no published SIMD noise on ARM, no Android budget for streaming. |
| [master-changes](survey/master-changes.md) — on disk, not in the run's list | The commit the sync brought | One production file, `edition/grouping.rs`; nothing under the paths the benchmarks time. |
| [master-changes-round-3](survey/master-changes-round-3.md) — round 3 | The first merge of master in round 3, `fb47de3d..dd516cb2` | No file of the pipeline the round times, beside one function of `terrain.rs` that no terrain's publication calls. For the price of a frame: on the Galaxy A16 the mine scene is the GPU's, and 57 % less CPU work on a crossing bought 0–4 %. |
| [master-changes-round-3b](survey/master-changes-round-3b.md) — round 3 | The second merge of master in round 3, `af2bd535..8fc8e7bb` | No file of the pipeline the round times. In the destruction scenes the units of work fell and the frame did not. Two methods to carry to the places R&D 5 measures, named and not built. |

**What limits K at `low`: the notes answer differently, and this note does
not settle it.** [paging](survey/paging.md) says the owner thread is what
limits a burst — its worst update is spent publishing — while in a steady
flight the single pool thread keeps up.
[generation](survey/generation.md) says that what bounds the voxels a frame
is the CPU of one pool thread, not memory and not the main thread.
[measures](survey/measures.md) says that at `low` the terrain fits its frame
and what has a price there is the main thread and the structure of the
update, the worker's single thread having room at `low` and becoming the
limit at `high` or on a little core. Read together, the three speak of three
different things — the worst frame of a burst, the sustained generation of
blocks, and the time to calm — but that reading is the scribe's, not a
finding. All three rest on records of the older builds `75eb5f78` and
`fe8dc618` ([measures](survey/measures.md), Summary), and the lines of the
base's own probe, which print the publication times and the profile
(`rust/demo/tools/stream_probe.gd:359`), were not kept. **On the base the
answer is: not known.** Until it is, a hypothesis that buys time on the
worker — the generation notes, the meshing notes, the note on the stream's
miss — can be shown to help only where the pool's thread is the limit, and
one that buys time on the owner or a frame of structure — the two other
paging notes — only where the owner or the structure is.

*Round 1.* The base was run three times on K with counters of what its
worker did ([Baseline](#the-probe-of-the-base-with-the-counters-round-1)).
By them the pool's one thread is inside a task for 43.1–59.8 % of the
arrival's calm and for about a tenth of the step back's. That fits the
reading of [measures](survey/measures.md) above — the worker's single thread
is not busy the whole calm at `low` — but does not establish it: whether
the time outside tasks is room depends on how the scope's one CPU was split
among the threads, which nobody measured. The other half stays open: the
main thread and the structure of the update are not timed by the four
counters ([5.1](5.1-measure.md#what-the-numbers-say)).

*Round 3.* Two inventories more, of what master's first and second merges of
the round brought — each by the scout, read-only: nothing built or run, and
every number quoted from a committed table or recomputed by a command the
note lists. **The scribe read neither note in full and recomputed none of
their numbers**; what follows is the facts' summary of them, and the two
things the scribe checked itself are marked so.

- **[master-changes-round-3](survey/master-changes-round-3.md)** — the
  first merge. **No engine code on the path the round measures**: the
  scribe's `git diff` confirms it — `threaded_task_runner.rs`,
  `lod_terrain.rs`, `mesh_block_task.rs` and `voxel_terrain_core.rs` are the
  same blobs through the merge, and the one function `terrain.rs` gained,
  `cube_faces`, is called from `build_mesh_with_collision` and from the
  add-on's `poll_page`, not from a terrain's publication
  ([The tree](#the-tree)). The inventory counts 86 citations of lines of
  `terrain.rs` in the notes of R&D 5, 81 of them above the merge's line 227,
  and each of those pointed seven lines too high after the merge. **For the price of a frame the weightiest thing master
  brought is the measurement `b34c1a7`**, which closes a request of round 2:
  on the Galaxy A16 the mine scene is bound by its GPU — a GPU median of
  21.36 ms against 5.6 ms of CPU at 43.00 fps on 90 Hz; a quarter of the
  pixels gives 13.72 ms and 59.70 fps; the controller of streaming and of
  the simulation is at p95 2.85 ms; one lamp with shadows adds a refresh,
  the p95 going from 23.2 to 33.5 ms — while VSync off, a build without
  Swappy and 57 % less CPU work on a crossing give 0–4 %. The rest is the
  price of an edit and the boundary of Godot: Stage A took 82 % off a tile
  update on the A16 (539 → 91 ms over twelve states) by not reading the
  mesh back from the render server, which a terrain does for neither its
  mesh nor its collider; C1 showed that an edit costs its pages and not the
  resident set (176 → 21 pages, the longest frame of the A16 66 → 35 ms,
  the p95 33.4–34.2 ms under any policy); C4, that a trained selector lost
  to the fixed local path on all three devices (a calibration of 417 ms on
  the A16; the full path never won); Rift, that streaming saves memory (RSS
  −175 MiB on the Mac) while a synchronous activation of a page doubles the
  crossing's p95 on the S26 (9.32 → 19.80 ms).
- **[master-changes-round-3b](survey/master-changes-round-3b.md)** — the
  second merge. No file of the pipeline the round measures changed — the
  scribe's `git diff` again. In the destruction scenes the units of work
  fell and the frame did not: the mine tick by 86, 74 and 85 % (57.851 →
  7.888, 119.304 → 30.709 and 58.336 → 8.877 ms over 480 ticks, medians of
  twelve samples; the tick of the A16 from 0.75 % to 0.19 % of its slot at
  30 Hz), the support of a tower by 55, 38 and 57 % where the whole edit
  with its rebuild moved only by 7.3, 1.4 and 10.5 %, and the solver of C5
  7.7 to 10.6 times cheaper with the step within 0.7 %
  (`research/c5-combined/runs.csv`). The scout's decomposition of the
  tick's gain — 128 KiB of 288 not allocated, and a hash of 96 KiB done
  serially (`rust/voxel-core/src/destruction/mine.rs:125-129`) — is its own
  arithmetic, as the facts say. **For the price of a frame: a gain in a unit
  of work buys no frame while the work is off the frame's chain.**
- **Two methods to carry to the places R&D 5 measures — named by the
  inventory, built by nobody.** *The reader names what it reads*: the six
  transition passes behind one bit, `lod_hint`
  (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:12137`, `:16932` →
  `rust/voxel-core/src/meshers/builtin.rs:487-498`), starting from the
  last level, whose mask is always empty
  (`rust/voxel-core/src/terrain/variable_lod_coverage/transitions.rs:66-68`);
  by the first base of round 3 the hint costs +4.10, +6.54 and +11.33 µs a
  block on `sphere_16_halo`, `fjord_16_halo` and `sphere_r12_halo`. *Repair,
  do not recompute*: the edit on K — seven copies of a 16³ block and three
  downscales (`survey/measures.md:64`). The two lines of
  `voxel_terrain_core.rs` are those of the tree at `8fc8e7b…`, the
  inventory's; the counters of the round moved them, and in the tree at
  `092f4ca…` they are `:12155` and `:16954`. The scribe checked that
  `builtin.rs:487-498` is the loop over the six directions behind
  `input.lod_hint`, and `transitions.rs:66-68` the return of `NONE` on the
  last level.

**What the counters add to the question above.** Over a whole phase the
one worker of K waits for work for 92.0–99.2 % of its thread's time, in
each of the twelve phase lines; before the calm — bounded in
[5.4](5.4-counters.md#1-the-worker-outside-its-tasks), not measured — it is
inside its tasks for at least 40–45 % of its time at the arrival (at most
62–64 %, if every millisecond that is in no sum was a task), 31–39 % at the
teleport and 6–7 % at the step back. *Second reading:* the first version of
this sentence said 51–71 % at the arrival and "a third to a half" at the
teleport, from a divisor that left out the time the worker stood parked
before the calm; the reader's figures stand, recomputed by the scribe's
command. That fits the reading of
[measures](survey/measures.md) — the worker's single thread is not busy the
whole calm at `low` — and **does not settle what does limit the calm**: the
owner's updates and the structure of the update are timed by no counter
still.

## Hypotheses

Fifteen notes after the skeptics, in the order of the run's record.
*Expected gain* is the note's own claim and *skeptic's estimate* the number
the screening reached by its own count; **neither was measured**. Both are
for this machine unless a device is named. *Round 1:* one row has a
measurement of a prototype now — silicon-fjord-column-lanes, in its block
below. The table itself does not change: its verdicts and confidences are
the screening's, and the round re-judged none of them. *Round 2:* four rows
have results of the round now — silicon-fjord-column-lanes,
field-column-run-fill, silicon-transition-typed-stamped-cache and
meshing-transition-raw-sign-typed — each in a block marked *Round 2* beside
its screening's block below. The table still does not change: a row's
verdict and confidence are the screening's, and the confirmers' verdicts of
the round, *keep* at 0.85 and *keep* at 0.8, stand in those blocks.
Whether the table is rewritten with those, or is left as the screening's
word, is the owner's to decide; the record keeps it as it was written.
*Round 3:* the table still does not change. One row has a measurement at a
second depth now — silicon-fjord-column-lanes, in its block *Round 3* —
and the round added four claims that are in no table of this note; they
stand in the last block of this section.

**The "before" of a row is the number its note or its screening used, and
the notes used two series.** The survey and the notes were written while
the saved series of 01:33–01:40 was on disk and the run's table was in the
record, and each author took what was at hand: `graph/single/ground_16_no_noise3d`
is 9.4253 in its row and 9.5808 in
[Baseline](#cost-of-one-block-this-machine-today), `ground_16_fbm` 112.85
against 112.91, `meshers/blocky/lodge_library` 59.807 in both against
59.457 saved, and `generators/fjord_16` is in the saved series alone. Which
of the two series is the base is not decided ([Next](#next)); a gain in a
row is a ratio to the "before" of that row.

The verdict is the run's: *keep* — to prototype; *rework* — worth a changed
version; *drop* — not worth it. It is not a rank by the size of the gain:
in some rows the skeptic's estimate is larger than the note's own claim
(field-separable-column-memo on one thread, silicon-transition-typed-stamped-cache),
and what the verdict says is whether the note as written is worth building.
Even the one *keep* keeps its claim and changes its experiment. The column
*Skeptic's change* says in short what each screening would change; the full
sentence opens the note's block below.

*Confidence* is the skeptic's number as the run recorded it. **It is not
one scale.** Most of the notes that state it say "confidence that an
experiment shows a real gain", two say something else, one is defined in
the run's record alone, and seven are defined nowhere. The list under the
table says which; a number can be read only with its line there, and
cannot be set against another note's.

| Id | Claim | Area | Expected gain (the note) | Skeptic's estimate | Skeptic's change | Verdict | Confidence | Note |
| --- | --- | --- | --- | --- | --- | --- | ---: | --- |
| field-separable-column-memo | The Fjord's column does not read y: memoize groups of four columns in a table the pool's workers share, and fill a block wholly outside the band with ±24 without the voxel loop | generation | Arrival generation at `low`: 31.73 → 18.0–24.0 ms (1.32–1.76×); a new `generators/fjord_16_stack6` 180.3 → 113–151 µs (1.19–1.59×); a pool bench of 216 blocks 406 → 255–360 µs | 31.8 → 15.0–19.9 ms (1.59–2.12×) on one thread or four workers; 16.0–20.7 ms (1.53–1.98×) on eight; 18.8–22.8 ms (1.40–1.69×) on sixteen; the constant fill alone 25.1–26.8 ms (1.19–1.26×) at any count; K's frame most likely unchanged | The constant fill first and on its own, compared in f64; the memo judged in the pool in the terrain's order at 1, 8 and 16 workers | rework | 0.75 | [note](hypotheses/field-separable-column-memo.md) |
| field-column-run-fill | Fjord, `Noise` and the heightmap loop write one SDF value a voxel through the generic call; fill a Y-column as one typed run, the function and the quantizer on four lanes | generation | `generators/simple_noise_16` 52.72 → 32.1–34.1 µs (1.54–1.64×); `generators/fjord_16` 30.05 → 13.4–18.4 µs (1.63–2.24×) | `simple_noise_16` 34.8–37.2 µs (1.42–1.51×), or 43.2 µs (1.22×) if the kernel costs more in place; `fjord_16` 13.6–18.8 µs (1.60–2.21×) | One A/B in one binary and one run, with a state that computes and does not write; `wide`'s min and max; the switch for the benches only | rework | 0.75 | [note](hypotheses/field-column-run-fill.md) |
| field-lane-graph-rows | Outside its noise a graph block is a scalar pass per node per row, a `to_vec` per output and a `set_voxel_f` per voxel; four lanes, the scratch handed over, a typed writer | generation | `graph/single/ground_16_no_noise3d` 9.4253 → 5.7–7.5 µs after the writer alone (1.26–1.66×) and 2.8–4.6 µs after all three (2.0–3.4×); `ground_16` 43.60 → 37.0–38.8 µs; `ground_16_fbm` 112.85 → 106.2–108.1 µs | After step A 4.2–6.4 µs (1.5–2.2×); with the quantizer on lanes 3.4–5.9 µs (1.6–2.7×); all together 2.6–4.8 µs (2.0–3.6×); `ground_16` 38.4–40.6 µs, `ground_16_fbm` 107.7–109.9 µs | Step A, the typed writer, as it is; step B reduced to the end of `to_vec`, the lanes on the branching kinds and the ports resolved at compile time | rework | 0.7 | [note](hypotheses/field-lane-graph-rows.md) |
| meshing-transition-raw-sign-typed | Six transition passes of a non-uniform block: return on an empty regular mesh (the order of the C++), raw signs on a typed input, reset only the visited cells; the output bit for bit | meshing | A new `block_task/single/sphere_16_halo_lod_hint`: 3.7–7.7 µs of passes → at most 1 µs a block; a block with passes 32.8–36.8 → about 30.1 µs; on K 0.56–1.17 ms of the 100.2 ms arrival | 4.5–6.2 µs before and 0.5–0.95 µs after: 3.6–5.7 µs a block, −10…−16 % of the block with `lod_hint`; on K 0.55–0.87 ms of 100.2 ms (0.5–0.9 %) | Keep the return and the typed input; replace the 64-cell reset by the reference's layout, a 289-cell reset or per-cell tags; add a block with active transition cells and one whose surface is in the padding only | rework | 0.75 | [note](hypotheses/meshing-transition-raw-sign-typed.md) |
| meshing-regular-rawsign-gradmemo | The regular kernel decodes each sample it looks at: raw signs for the skip with lazy decodes (A), one gradient a corner (B), corner signs as 17-bit words (C) | meshing | Decodes on the bench sphere 27 040 → 8 384 (−69 %) at 16³ and 175 424 → 38 080 (−78 %) at 32³; `block_task/single/sphere_16_halo` 29.109 → 26.8–20.0 µs (−8…−31 %); on K 0.35–1.38 ms of 100.2 ms | `sphere_16_halo` 27.6–26.2 µs, which the screening labels −5…−12 % (its endpoints and its label do not close: 29.109 − 3.5 is 25.6), for A + B; C −10…−30 % of the kernel if its loop costs what its 61 instructions say; on K 0.23–0.53 ms (0.2–0.5 %) | C first, on both depths; B after it with a key of the layer; the old-against-new test at three margins and on a non-cubic block; a dense block without a surface added to the bench | rework | 0.4 | [note](hypotheses/meshing-regular-rawsign-gradmemo.md) |
| meshing-blocky-exposed-words | The blocky mesher visits every interior voxel with six neighbour reads; Y-column words of the culling models, eroded by six neighbours, leave only the voxels with a face to visit | meshing | `meshers/blocky/lodge_library` 59.807 µs = 5 832 voxels × 10.25 ns; with 1 792 buried voxels −29…−65 %, with 1 000 −13…−35 %, with 300 −1…−5 %; the note's pass line is −15 % (50.8 µs) | −20 % ± 5 on the bench's block (45–51 µs of 59.807), 9–15 µs a block, from a C model of the loop | A class of one model instead of a flag of the library; the words only when the column fits one `u32`; the gain read as −20 % ± 5 beside the reserving of the output arrays | rework | 0.72 | [note](hypotheses/meshing-blocky-exposed-words.md) |
| paging-inline-remesh-slice | A mesh task the pool cannot run before the next frame runs on the owner thread inside the frame's slice and is applied in the same update through the direct-upload path | paging | K's arrival 100.2 / 117.3 / 100.3 → 83.5 / 100.6 / 83.6 ms (one frame less); the teleport 82.9 / 99.6 / 99.5 → 66.2 / 82.9 / 82.8 ms; a stroke 2 → 1 frame | As written no change: in the last update of an arrival the queue is empty and the rule sends to the pool. Without the condition −16.7 ms with probability ≈0.55–0.65 and +16.7 ms with ≈0.2–0.35 on K; a stroke 33.0–33.3 → 16.7 ms (−49 %) if every mesh task an edit asked for runs inline | Inline without a condition on the queue, only for the mesh tasks an edit asked for, inside `mesh_upload_budget` and under `catch_unwind`; the arrival only before the plan request, and only after a trace | rework | 0.35 | [note](hypotheses/paging-inline-remesh-slice.md) |
| paging-plan-same-tick | When the pool is empty, the owner waits for the plan it just asked the planner (at most W = min(4000 µs, F − e − R)) and commits and dispatches it in the same update | paging | The first loads dispatched about 2.68 ms into the arrival's update instead of 16.67 ms — 14.0 ms earlier, a frame less with probability 84 %; the same "minus one frame" as the row above | The first dispatch moves from update 2 to update 1 for certain, 13.3–15.9 ms earlier; a frame less on K is 0…−16 ms of 100.2 ms, which by nine recorded arrivals 80–95 % of runs see if their ends are spread evenly and 0–75 % if they gather at the border; the whole machine not estimated | The mechanism as proposed, with a test that holds in a debug build, a setter so the probe can switch it on, and the update of the first dispatch as the measure instead of `calm_ms` (the note); to wait only when the last plan of its kind cost less than half the maximum (the run's record alone) | rework | 0.45 | [note](hypotheses/paging-plan-same-tick.md) |
| paging-stream-miss-negative-cache | A region-files stream remembers the absences it already paid for — no meta yet, no such region file — and answers a miss without I/O | paging | On K's arrival 216 × 4.02 + 888 × 2.26 = 2.87 ms of system calls, 2.9 % of 100.2 ms (at most about 5.7 ms, 5.7 %); in flight 57–100 µs a frame; after it under 0.1 µs a miss | A miss on K's path is 22 system calls at LOD > 0 and 36 at LOD 0 — 3.7–4.3 and 5.9–6.8 µs on tmpfs; 4.5–5.3 ms of calls on an arrival; in `calm_ms` and `worst_ms` on K the expected gain is zero | An absent region as a tombstone in the existing region cache, shared by the streams of the process and forgotten where an open file is read again; one `stat` of the directory instead of a timer | rework | 0.3 | [note](hypotheses/paging-stream-miss-negative-cache.md) |
| destruction-projection-memo | `SourceMesh::project_with` is pure in its inputs but its projector is made per tile; memoize it per source across tiles and rebuilds, for covered sources | destruction | From the record of R&D 1.3, at h = 0.72: the A16 house 112.1 → 38.3 ms an edit (2.92×), the bridge 20.3 → 9.4 ms (2.15×); the Mac house 27.1 → 9.4 ms (2.89×); the S26 Ultra house 32.7 → 13.5 ms (2.43×) | With a hit at 250 ns: the A16 house 112.1 → 64.0 ms (1.75×) at h = 0.5, 40.5 ms (2.77×) at 0.72, 29.8 ms (3.76×) at 0.82; the bridge 20.3 → 14.5 / 10.6 / 8.9 ms (1.40× / 1.91× / 2.29×); 1.5× needs h ≥ 0.40 on the house and ≥ 0.55 on the bridge | One table per process, sharded, under one byte budget with partial eviction; the key holds the source, the pitch and `outward`; the value only the fields `emit` reads | rework | 0.6 | [note](hypotheses/destruction-projection-memo.md) |
| destruction-cubic-box-collider | A cubic volume collides by one concave shape cooked from triangles; install the exact greedy box partition of its solid cells as a compound of boxes, falling back to the triangles above 1 024 boxes | destruction | The ore probe's `mesh_shape_ms`: Galaxy A16 17.236 ms, Mac 5.106 ms, S26 Ultra 11.809 ms. The model at 1 µs a box gives 0.49 ms (35× on the A16, 10.4× on the Mac), at 5 µs 1.25 ms (13.8× / 4.1×), at 16 µs 3.34 ms (5.2× / 1.5×) | As proposed, a commit per box: the A16 about 3–8 ms (2–5×), the Mac 1–3.5 ms (1.5–5×); with one commit about 0.5–2.5 ms on the A16 (7–30×). The rival that keeps one shape and merges the collision mesh without colour gives about 6.4 ms on the A16 (2.6×), 1.8 ms on the Mac, 4.35 ms on the S26 Ultra | Install in one commit, the body out of the space and the scale in the box; time the install apart from the mesh; count with the greedy mesher; the merged collision mesh as the bar to beat | rework | 0.6 | [note](hypotheses/destruction-cubic-box-collider.md) |
| destruction-subshape-tile-collider | Split a tile's collision triangles into sub-shapes over regions of cells and re-cook after an edit only those the edit reached | destruction | A16 edit workload, Collider p50 10.9 → 8.9 / 7.7 / 6.9 ms with k = 8 and 6.9 / 4.5 / 2.9 ms with k = 64 | 10.9 → 10.2–10.7 ms in the likely case (the screening writes −2…6 %; by the times it is a fall of about two to six per cent), 7.5–8.0 ms at best; at k = 64 a net loss of 29–366 ms a stroke; K unchanged; the desktop 2.1–2.2 → about 2.0–2.2 ms; `edit_to_collider` unchanged in frames | None: dropped | drop | 0.1 | [note](hypotheses/destruction-subshape-tile-collider.md) |
| silicon-sign-words-skip | Sign words of the gathered SDF skip the inactive cells, a block with no crossing (before the scan and the six passes) and a face of one sign | meshing | `transvoxel/regular/sphere_16` 25.94 → 17.5–22.4 µs (−14…−33 %); `block_task/single/sphere_16_halo` 29.10 → 20.6–25.6 µs; `fjord_lod1/2/3` → 36.8–41.8 / 32.9–37.9 / 32.4–37.4 µs; 642 → 743–955 kernel blocks a frame on one thread | `sphere_16` 25.94 → 17.8–21.4 µs (−17…−31 %, the middle about −24 %); `sphere_16_halo` 29.11 → 21.0–24.6 µs (−15…−28 %); `fjord_lod1/2/3` → 37.6–41.2 / 33.6–37.2 / 32.9–36.5 µs if their scan is the sphere's (the screening writes −10…−18 %, which fits `fjord_lod1`; the lower ends of `fjord_lod2` and `fjord_lod3` are about a fifth below their before), −6…−21 % at 20–40 % active cells | Keep the row skip and the block return for mesh blocks of side 32 or less, the words sized from the buffer; the face skip out of the first pass; the block return timed with `lod_hint`; an identity test through `TransvoxelMesher::build` first | rework | 0.7 | [note](hypotheses/silicon-sign-words-skip.md) |
| silicon-transition-typed-stamped-cache | The transition pass takes its input by type; the reuse caches hold 64 cells and are stamped, not filled | meshing | 5–10 µs a block today (0.77–1.53 µs of fills, 4.0–8.0 µs of calls) = +17…+34 % of `sphere_16_halo` (29.10 µs); about 0.8 µs after; 437–504 → 557 such blocks a frame on one thread | About 13.9 µs a block with uniform faces today (calls ≈ 10.6, 2D fills ≈ 1.05, decks 0.14) and 2.1–2.4 µs after: a gain of ≈ 11.5–11.8 µs a block, 27 % of the block with faces; in all 3–12 µs, best 11.5 | The typed pass — or one line of `#[inline]` first — and a stamp on the 2D table alone with the whole-cell reset; the 64-cell index out, the regular decks out; judged by µs saved in one session | rework | 0.8 | [note](hypotheses/silicon-transition-typed-stamped-cache.md) |
| silicon-fjord-column-lanes | `Fjord::generate_block` fills a block a column at a time on four lanes — sixteen columns as four arrays from four `column_4` calls, the SDF and the quantizer on lanes, one eight-byte store — instead of a voxel at a time through a closure | generation | `generators/fjord_16` 30.05 → 13.7–17.2 µs (−43…−55 %); one thread a frame 555 → 969–1216 blocks; the arrival on K (1 272 data blocks) 38.2 → 17.4–21.9 ms of worker time | 30.05 → 13.5–18.0 µs (−40…−55 %), the centre about 15.5 µs (−48 %); a scalar control on a typed slice about 22.5–24.2 µs; K 17.2–22.9 ms of worker time, the time to calm not derived | The claim as it is; the experiment with Step 0 out, a scalar control in and an oracle of the block at Bit16 in | keep | 0.8 | [note](hypotheses/silicon-fjord-column-lanes.md) |

**What the confidence is, note by note.**

- *The note says "confidence that an experiment shows a real gain":*
  destruction-subshape-tile-collider (0.1),
  meshing-regular-rawsign-gradmemo (0.4, "as written"),
  paging-stream-miss-negative-cache (0.3) and
  silicon-transition-typed-stamped-cache (0.8, "that a real gain shows").
- *The note says it of something else:* field-lane-graph-rows — 0.7 "that
  a measurement shows a real gain", high for its step A and low for its
  step B as written; silicon-fjord-column-lanes — 0.8 "that the bench
  shows a gain past the confirmation line"; silicon-sign-words-skip — 0.7
  "that `sphere_16` falls by 10 per cent or more", and about 0.15 "that the
  K probe can see the change at all".
- *The run's record alone says it:* destruction-cubic-box-collider — 0.6
  for the changed version, about 0.4 for the experiment as written.
- *Nobody says it:* field-separable-column-memo (0.75),
  field-column-run-fill (0.75), meshing-transition-raw-sign-typed (0.75),
  meshing-blocky-exposed-words (0.72), paging-inline-remesh-slice (0.35),
  paging-plan-same-tick (0.45), destruction-projection-memo (0.6).

**The prefix `silicon-`.** Three ids carry it: silicon-sign-words-skip,
silicon-transition-typed-stamped-cache and silicon-fjord-column-lanes.
Neither the notes nor the run's record say what it names. What the three
share is one lens — memory layout, cache lines and vector lanes, the third
line of each note — and one directory of checks, `/tmp/silicon_checks`. It
does not mean Apple Silicon: all three list "anything on a phone, on K, or
on Apple Silicon" as not verified
(`hypotheses/silicon-fjord-column-lanes.md:254`), and on Apple Silicon the
lanes are off by default (`rust/voxel-core/src/generators/noise.rs:30-38`).

**The blocks an arrival loads on K, and what their generation costs
today.** Three counts stand in the rows, and none was measured on the base:

- 1 104 loads — the count of the Galaxy A16's record, which the survey does
  not establish for K (`survey/measures.md:545-547`). The row of
  paging-stream-miss-negative-cache splits it into 216 loads at LOD 0 and
  888 at the other levels.
- 1 056 — the blocks of that count that lie in the band and are sampled
  today (`hypotheses/field-separable-column-memo.md:237`); the note prices
  the arrival's generation at that count times the saved median of
  `generators/fjord_16`, which gives its 31.73 ms. Its screening, with the
  right stride, makes them 729 sampled and 327 filled by the constant fill
  (`hypotheses/field-separable-column-memo.md:835-838`); its 31.8 ms is
  that same sum with the 48 blocks outside the band added, as the scribe
  recomputed it from the screening's formula (`:841`) — the screening does
  not say so itself.
- 1 272 — counted from the documented boxes of the five-level terrain, an
  upper estimate for `low`, "a count, not a measurement"
  (`survey/paging.md:108-115`); silicon-fjord-column-lanes prices the same
  generation at that count times the same median, which gives its 38.2 ms
  (`hypotheses/silicon-fjord-column-lanes.md:132`).

*Round 1.* The probe of the base counts its blocks now: 1 104 loaded and
432 meshed at the arrival, in each of three runs
([Baseline](#the-probe-of-the-base-with-the-counters-round-1)). So the
first count is a number of the base; the other two stay what they were, a
model's split and an upper estimate.

**Words the objections use.** Each note has its own vocabulary; these are
the words the lists below borrow from it.

*The paging of a terrain*

- *The owner thread* runs a terrain's update once a frame — in the demo the
  main thread. *The pool* is the terrain's task runner with its worker
  threads; on K it has one. *A plan* is the LOD planner's decision of what
  to load and unload, made on *the planner*, a thread of its own.
- `lod_hint` — the flag that says a block belongs to a variable-LOD terrain
  and so needs *the transition passes*, the six passes that close its seams
  to coarser neighbours. *The kernel* is the regular part of the
  transvoxel mesher, *the regular mesh* the triangles of the block's own
  cells, *the gather* the building of the padded block a mesh task is
  given.
- *The return* (meshing-transition-raw-sign-typed) — its first change: to
  return before the transition passes when the regular mesh is empty.
- *A deck* — one of the two arrays of the kernel's reuse cache, chosen by
  the parity of z
  (`rust/voxel-core/src/meshers/transvoxel/structures.rs:151-156`); *the
  2D table* is the transition pass's reuse cache, one array sized by the
  face (`rust/voxel-core/src/meshers/transvoxel/structures.rs:202-209`).
  *Stamped* (silicon-transition-typed-stamped-cache) — marked with the
  number of the current build or face instead of being filled with
  defaults. *T_tr* — the time of the six transition passes of a block;
  never measured at the opening. *Round 1:* 13.94 µs on the one bench block
  where the hint adds no vertex
  ([5.1](5.1-measure.md#the-price-of-the-hint)).
- *The sign words* — the gathered SDF as bits, one bit a sample, a word a
  row. *A buried voxel* (meshing-blocky-exposed-words) — a modelled voxel
  whose six neighbours cull it, so that it emits nothing.

*The field*

- *The band* — the heights between the Fjord's floor and ceiling, where its
  field is not constant; a block wholly above or below it is one value.
  *The constant fill* (field-separable-column-memo; the note calls it "the
  verdict") — its second change: filling such a block with ±24 without the
  voxel loop. *A footprint* — the (x, z) square that a vertical stack of
  data blocks shares. *A hit, a miss* — a block that finds its footprint's
  columns in the shared table, and one that computes them.
- *A* — the price of a block's column arithmetic, which a hit skips; not
  measured, the model takes a range of it. *L_h* — the price of a hit: a
  read lock and the probes of the shared table. *L_m* — the extra price of
  the first block of a footprint: the write lock and the inserts.
- *The writer* (field-lane-graph-rows) — the loop that stores a computed
  SDF into the buffer, one `set_voxel_f` a voxel. *Step A* there — the
  writer through a typed slice of the channel; *step B* — the rows on
  lanes and the end of `to_vec`, the copy of a row the graph runtime makes
  per output. These are not the A, B and C of
  meshing-regular-rawsign-gradmemo: *A* there — raw signs for the skip with
  lazy decodes; *B* — one gradient a corner; *C* — corner signs as 17-bit
  words. *Step 1, step 4* of that note — its first step, the f32 block
  against the Bit16 block, and its fourth, the re-timing of the
  `fjord_lod` benches.
- *Step 0* (silicon-fjord-column-lanes) — the first step of its experiment,
  the timing of the closure on constant columns.
- *The rule* (paging-inline-remesh-slice) — its condition: a mesh task runs
  on the owner when the pool cannot finish it before the next frame.
- *W* (paging-plan-same-tick) — the longest the owner waits for a plan: the
  least of a fixed maximum and what remains of the frame.
- *T_probe* (paging-stream-miss-negative-cache) — the time during which an
  absence is answered from memory before the disk is probed again.

*Destruction*

- *A tile* — a cube of cells of a destructible volume that is rebuilt whole
  after an edit. *The halo* — the cells around a cut whose triangle can
  change: a cell's triangle reads the samples from one cell before it to
  two after it on each axis, and a cut changes samples up to two cells
  beyond the brush.
- *The lab* (destruction-projection-memo) — the experiment the note
  proposes: the support lab (`rust/demo/tools/support_lab.gd`) run by its
  script (`rust/scripts/physics/projection_lab.py`). *The house, the
  bridge* — the two models of R&D 1.3's record
  (`research/rd01-3-surface/measurements.csv`) whose edit times it quotes.
  *Play-like conditions* — an edit sequence like the game's, not the same
  sequence repeated warm. *h* — the share of a dirty tile's triangles that
  lie outside the edit's halo. *Covered* — a source mesh whose faces cover
  the volume.
- *The ore probe* (destruction-cubic-box-collider) — the ore lab
  (`rust/demo/tools/ore_lab.gd`), whose `mesh_shape_ms` the note quotes
  from `research/ore-updates/results.csv`. *The vein* — the ore vein of the
  mine (`rust/demo/mine/vein.gd`), a cubic volume.
- *An actor* (destruction-subshape-tile-collider) — a destructible object
  of the add-on; the colliders of all its tiles hang on one body
  (`rust/demo/addons/rivenfjord/fracture_tiles.gd:119-124`). *The district,
  the walls* — the fortress walls of the demo's district
  (`rust/demo/fortress/citadel.gd`). *k, s, φ* — the number of sub-shapes a
  tile is split into, the side of a region in cells, and the share of the
  collider's cooking that grows with the levels of the tree Jolt builds
  over the triangles. *Stage 0, stage 1* — its first step, the timing of
  one shape's cooking and adding, and the change itself.

Every figure in the lists that follow which comes from a disassembly of a
bench binary, a replica, a C model or a count of system calls is the
skeptic's, made with code outside the repository (under `/tmp` at the time
of writing): the note names the file, the repository keeps none. The main
objections of each screening follow, in the order of the table; each block
opens with the screening's changed version, and the full list is in the
note's *Objections* section.

**field-separable-column-memo — rework.** *Changed version:* keep the
mechanics — the memo and the constant fill, the same bits — but judge the
constant fill first and on its own, its comparison in f64; judge the memo in
the pool in the terrain's posting order at 1, 8 and 16 workers, with the
hits the screening's model expects and not the note's; and split the claim
of gain by the number of workers
(`hypotheses/field-separable-column-memo.md:899-926`).

- The note's model read the wrong columns: it stepped 16 << lod where the
  generator steps 1 << lod
  (`rust/voxel-core/src/generators/fjord.rs:484`, `:513`, `:524`). With the
  right stride the constant fill clears 327 of the 1 056 blocks in the band
  and 729 are sampled, not 120; the error was in the hypothesis's favour.
- The 83.5 % hit rate is one thread's. The terrain posts its loads in
  (lod, x, y, z) order and the runner takes the oldest first, so with
  several workers the blocks of a stack are in flight together and a memo
  entry exists only once its block has finished: 555 memo hits among the 729
  sampled blocks at one or four workers, 487 at eight, 254–308 at sixteen,
  the machine's default pool. A thread-local table would give 15.3 %.
- The pool bench's 180 hits cannot be reached in the terrain's order (25–26
  there); its row would be decided by the order the author of the bench
  happens to pick.
- The constant fill's f32 comparison is not what is proven: for a height
  that is the first f32 above 104 and a bottom of 128 the condition holds
  while `Column::sdf` gives y − height = 23.9999924, two ulp short at Bit32.
  Compare in f64.
- The prices A, L_h and L_m are measured by no bench; a cleared block costs
  64 probes for max(height), not 0.4 µs. The gain is generator CPU; on K the
  arrival stays at 100.2 ms unless A is at least 5.2–9.1 µs, and only then
  falls by one frame, to 83.3 ms.
- Smaller: `generators/fjord_16` fills one and the same block each iteration
  (`rust/voxel-core/benches/generator_bench.rs:86-88`), so after the change
  it would time the warm path alone; a poisoned lock must be taken back with
  `unwrap_or_else(PoisonError::into_inner)`, or every later block panics.

**field-column-run-fill — rework.** *Changed version:* fill the column as
one typed run in the three generators as proposed, but decide by an A/B
inside one binary and one run, with a third state that computes and does
not write, the Fjord and `Noise` together, against thresholds relative to
the measured path; take `wide`'s `min` and `max`; the switch serves the
benches, and the existing Bit32 tests hold correctness
(`hypotheses/field-column-run-fill.md:484-514`).

- The split "22.58 µs = the loop and `set_voxel_f`" is a subtraction, and
  the one check available is against it: at the FBM node of a graph the
  kernel costs 19.7 % more in place than in its own bench.
- What remains after the change is not priced by the note — about 75
  instructions per group of four rows outside the kernels — so
  32.1–34.1 µs for `simple_noise_16` is out of reach; 34.8–37.2 is the
  estimate.
- The lanes' min and max are not the scalar's: `f32::min` ignores a NaN in
  either operand, `cmp_lt().blend()` does not. `wide::f32x4::min` and
  `max` match and cost three operations on SSE.
- The scope is narrower than "generation": the graph generator writes by the
  same path (`rust/voxel-core/src/generators/graph/generator_graph.rs:865-880`)
  and is the subject of field-lane-graph-rows.
- The end-to-end 31.73 → 4.7–9.3 ms is a product of two unverified
  projections, and K's worst frames sit on the vsync budget, so no change of
  a frame is to be expected there.
- One machine, one ISA (Zen 5, SSE); on Apple Silicon the lanes are off by
  default (`rust/voxel-core/src/generators/noise.rs:30-38`) and nothing is
  estimated for ARM. The switch is not needed for correctness: the
  generators are already held to the scalar definitions bit for bit on
  Bit32.

**Round 2 · field-column-run-fill — not prototyped; its method carried the
round.** The A/B of the column was run as this note's changed version asks:
the arms in one binary, a switch for the benches, the `min` and `max` of
`wide`, the bit tests ([5.2](5.2-fjord-column.md#baseline)). The note's own
generator — the simple `Noise`, `generators/simple_noise_16` — was in that
binary unchanged and was timed beside the arms: 52.737 µs a block, the
median of three runs, and 52.729 µs in the one run after the decision. The
note has no measurement of its own in the round: no run of it was written,
and its claim — 34.8–37.2 µs by the screening's estimate — is neither
confirmed nor refuted.

**field-lane-graph-rows — rework.** *Changed version:* step A as it stands
— the writer through a typed slice, then the quantizer on lanes; step B
narrowed to what stands of it — the end of `to_vec` and the lanes on the
branching kinds only, the lanes on the arithmetic rows having fallen —
and, outside the note, the ports resolved into slots at compile time
(`hypotheses/field-lane-graph-rows.md:673-680`).

- The rows are already vectorized: in the saved bench binary — read by
  objdump, not executed — Add, Subtract, Multiply, SdfPlane, Min, Max, Sqrt
  and Output* run eight values at a time, and lanes on them give nothing.
  Only the branching kinds — Divide, Select, SdfTorus, Smoothstep — are
  scalar.
- The writer is the larger part: 46 instructions and two indirect jumps a
  voxel, 53–68 % of the block against the note's 3.96–4.45 µs, which would
  need more instructions retired a cycle than an x86 can.
- `CompiledGraph::column` is missed: a call that is not inlined, with a
  HashMap search per input port per row — 52 calls a block, 0.8–1.3 µs, an
  estimate. `to_vec` is real but small, 0.5–1.4 µs.
- The experiment of step B cannot confirm its own claim: its thresholds are
  reachable by step A alone or lie within the noise of `row_16`.
- Where the gain is eaten: only the sections that cross the isosurface reach
  the writer, and with one 3D noise the block gains about 1.1×. The demo
  does not use the graph (`rust/demo/world.gd:48`).

**meshing-transition-raw-sign-typed — rework.** *Changed version:* keep the
return before the passes — written before `simplify_regular_mesh` — and the
typed input whose signs are read from the raw samples; replace the reset of
64 cells by the reference's layout of 38 cells, a reset of 289 cells or
per-cell tags compared at every read; add to the bench a block with active
transition cells and one whose surface is in the padding only
(`hypotheses/meshing-transition-raw-sign-typed.md:488-492`).

- "Reset the 64 cells a face visits" counts the writes and forgets the
  reads, which are at even coordinates
  (`rust/voxel-core/src/meshers/transvoxel/transition.rs:527-530`): the
  exact set is 289 cells, four fifths of today's reset, so the bit-exact
  change saves a fifth of it. Found beside it: the reuse between transition
  cells never hits, in the port or in the reference, so each shared edge
  carries two vertices in one point.
- The block of the experiment has a non-empty regular mesh, so the return
  never fires, and all its cells are uniform, so the typed input is never
  measured on an active cell. The block that is not uniform and carries no
  surface — where the return saves everything — is in no bench.
- The reference's cache is two decks of 19 cells a face, 38 in all; the port
  holds 361. The inflated reset is a regression of the port, and "reset only
  what was touched" is the reference's design, not a novelty.
- K will not show it: 0.55–0.87 ms of an arrival that three runs spread over
  100.2–117.3 ms.
- The return must go before `simplify_regular_mesh`, which can empty a
  non-empty mesh; the correctness list lacks the Bit32 and Bit64 predicates,
  two sizes on one thread and mixed sample depths.

**Round 2 · meshing-transition-raw-sign-typed — its first change is in the
tree; its line is not reached.** Change (1) — the return before the six
passes when the regular mesh is empty, where the C++ reference returns — is
in the tree as `f7d7d55d…`, with the `#[inline]` both notes share. The
screening's line for its three changes together, the price of the hint at
1.0 µs or less after them, is reached on no pair: 3.602, 11.217 and
6.501 µs on the three that have a "before". Its controls without the hint
moved between the two sessions, and its check that the regular path was not
disturbed — `fjord_lod{1,2,3}` within 2 % — was not re-run. Its other two
changes, the raw signs on a typed input and the reset of the visited cells
alone, were not made ([5.3](5.3-transitions.md)).

**meshing-regular-rawsign-gradmemo — rework.** *Changed version:* C first —
the sign words with the lazy column decode — on both sample depths; B after
it, its tag carrying the layer; the old-against-new test at the three
margins and on a non-cubic block; in the same bench a pair of dense blocks
without a surface and an input whose decode is a doubled multiplication,
which price the ceiling of A and C and the way around the division
(`hypotheses/meshing-regular-rawsign-gradmemo.md:401-403`).

- The upper half of the model is excluded by the base:
  `block_task/single/sphere_16_halo` (29.109 µs) minus
  `transvoxel/regular/sphere_16` (25.946 µs) is 3.163 µs, of which 2.590 is
  the gather itself (`block_task/parts/gather_16` 15.692 µs minus
  `block_task/parts/generate_16` 13.102 µs); so all the decodes together
  cost 1–4.5 µs at most.
- The decodes are packed — read by the skeptic in a disassembly of the saved
  bench binary, which was not executed: the Bit16 loop converts a column
  with one gather, one `cvtdq2ps` and one `divps`. A division can hide under
  the 54 (Bit16) or 61 (f32) instructions of an inactive cell. If it does,
  the note's first step says "refuted" without A having been tried: that
  step compares the f32 block with the Bit16 block, not A with today's code.
- C is the larger and more certain item, does not depend on the price of the
  division, works on both depths, and the note leaves it for last, to be
  tried "only if A and B confirmed"
  (`hypotheses/meshing-regular-rawsign-gradmemo.md:208`) — though the step
  that confirms or refutes A and B turns on that price alone (`:190-194`),
  which C does not share.
- The memo as described returns a gradient of z + 2 for the same (x, y): it
  needs a key of the layer.
- Correctness at three margins (0.0 in the goldens and the benches, 0.02 the
  default of Godot, 0.01 in destruction —
  `rust/voxel-core/src/destruction/mesh.rs:113`), the fourth caller of the
  kernel (the same file, on tiles that are not cubes) and other sizes of a
  mesh block are not covered. No bench times a dense block without a
  surface, though 288 of 448 mesh tasks end so.
- The decision would be read on Zen 5, where a division is 2.5 cycles
  (uops.info, quoted in the note); on a Cortex-A55 its hazard is 10 (Arm's
  guide, quoted in the note). A daily drift of 1–3 % is the size of the
  threshold of step 4 unless base and candidate run in alternating rounds.

**meshing-blocky-exposed-words — rework.** *Changed version:* keep the words
and the erosion; the condition of the switch becomes a class of one model,
fixed at the bake, instead of a flag of the library; the words are taken only
when the column fits one `u32` and the block is small enough for the stack;
the gain is read as −20 % ± 5 beside the pooling or reserving of the six
output arrays, which the survey asks for first; the experiment opens with an
all-solid and an all-air block, which give the price of a buried voxel with
today's code (`hypotheses/meshing-blocky-exposed-words.md:458-476`).

- A buried voxel costs 6.0–6.6 ns in a C model of the loop written outside
  the repository (`/tmp/skeptic_blocky/model.c`), not 12–24; the
  walk of visibility is a sixth of the bench, and the other 85 % — emitting
  the faces into six arrays that start empty — is untouched. The gain is
  −20 % ± 5, not −33…−68 %.
- The counts the note calls unknown are known for the block of the bench
  (2 496 modelled, 1 872 buried, 968 faces), and a relief always has about
  three quarters of its substance buried, so the count is not what decides.
- A flag of pairwise culling for the whole library is the wrong key — one
  slab beside the cubes switches it off for all — and its check is
  quadratic at the bake. A class of one model, fixed at the bake from what
  the bake already has, is mutually culling by construction.
- There is no condition on the size of the block: a shift of 32 or more
  panics in a debug build. Where it loses: a block without buried voxels
  pays the pass for nothing, and the bench runs without collision.
- A lever of the same size sits beside it: reserving the six output arrays
  before the walk also gives −20 %, and both together −42…−43 %.

**paging-inline-remesh-slice — rework.** *Changed version:* the stroke alone
— inline without any condition on the queue, only the meshes an edit asked
for, inside the count budget and under `catch_unwind`; the arrival only if a
trace confirms its premise, and only with the inline before the plan
request, so that its acceptances join the request of their update
(`hypotheses/paging-inline-remesh-slice.md:526-536`).

- The rule refuses in the update where the gain lies: when the last loads
  are applied the queue is empty, `remaining_task_count()` is 0
  (`rust/voxel-core/src/tasks/threaded_task_runner.rs:448-451`), and the
  rule sends the mesh to the pool as today. The same condition — the state
  of the queue — cuts the stroke at rest and the proposed unit test.
- The gain is in `meshes_built`, not on screen: an accepted inline mesh is
  asked for by the plan of the next update, so in both schemes the ground is
  requested in k + 1 and shown in k + 2. `calm_ms` would drop a frame the
  player does not see.
- The cost model prices a sphere; the demo meshes the Fjord, whose kernel is
  dearer: 7.9–8.2 ms on the owner over an arrival, the largest wave about
  the whole slice.
- The premise — the last update of an arrival carries meshes only, over an
  empty pool — has no trace behind it. The whole machine with eight threads
  took longer than K to calm at the arrival, the opposite of the model, and
  the note lists that row as unexplained. The profile of that run is not
  recorded, and by the code it was most likely `high`, a larger load
  ([The stream probe](#the-stream-probe)), so it is not yet a comparison of
  like with like.
- The direct path applies without a tag and outside `mesh_upload_budget`;
  inline, a panicking mesher would unwind through `try_process` into the
  binding, and `rust/voxel-core/src/terrain/voxel_terrain_core.rs` holds no
  `catch_unwind` (`grep -c catch_unwind` on it gives 0). The mean time of a
  task and the time left of a frame exist as inputs nowhere, and the checks
  `AGENTS.md` asks for a change of streaming are not named.

**paging-plan-same-tick — rework.** *Changed version:* the mechanism as the
note proposes it, with three changes of method — a unit test that holds in
a debug build and on a loaded host; a setter in the binding, so that the
probe can switch the wait on; and the measure read from what a frame does
not cut: the blocks loaded, the meshes built and the tasks pending, a tick
at a time, over the first ticks of the arrival and the teleport. A working
change shows there as the pool's first rise and the first staged loads at
tick 2 instead of 3, in every run; `calm_ms` is a report, not the test
(`hypotheses/paging-plan-same-tick.md:433-457`). The run's record adds a
condition — to wait only when the last plan of its kind cost less than half
the maximum — which the note does not carry.

- The measure is cut to frames and the shift is smaller than a frame:
  `calm_ms` drops one frame only if the last mesh completes before a boundary
  one frame earlier than today, and the change moves that completion by less
  than a frame. The percentages of the row answer four questions. The note's
  84 % is its own prediction, on the assumption that the end of the arrival
  is spread evenly over its frame. The screening's 80–95 % and 0–75 % are
  the shares of runs in which the calm would drop a frame if the last mesh
  completes evenly in the window it ends in today, or if the completions
  gather just under the frame boundary — by the nine recorded arrivals of
  the row, this base's three runs of the probe and the rest on the older
  build `75eb5f78` (`rust/docs/RELEASE_GATE.md:244-247`). Its 0–87 % is the
  share of three-run series in which the note's own rule of confirmation —
  "at most 83.5 ms in every run" — would pass a change that works. And its
  rule of refutation — "unchanged in all three" — is an outcome a working
  change produces in nearly every series on the clustered reading
  (`hypotheses/paging-plan-same-tick.md:71-75`, `:289-303`).
- The gain exists only where a plan costs less than W: 0.8–3.4 ms on this
  core. K is a fast core under a quota, so the experiment tries the
  favourable case alone.
- The unit test fails where the repository's verify gate runs it, in a debug
  build (`rust/scripts/verify.sh:115` is `cargo test --locked --workspace`);
  the note's command adds `--release`. The list of tests "green by name"
  never runs the new path while the field is 0, and one of them changes
  meaning above 0.
- The probe cannot switch it on: the default is 0 and there is no setter, so
  a `#[func]` in the binding and a redrawn
  `doc/source/api/class_reference.md` are needed.
- W is not as claimed: the core knows no start of a frame, and the wait
  would be taken on many updates with an empty pool, where today the plan
  runs beside the frame. What is certain is that today a request is sent and
  `Ok(None)` returned (`rust/voxel-core/src/terrain/voxel_terrain_core/planner.rs:393-403`).

**paging-stream-miss-negative-cache — rework.** *Changed version:* remember
an absence exactly, not for a time. An absent region becomes a tombstone in
the existing region cache under its own mutex, which a save overwrites and
a probe re-checks before it inserts; it is shared by the streams of the
process as their handles are; it is forgotten where an open file is read
again (`WorldWriter::acquire`) and on flush; and where another process may
have ended an absence, one `stat` of the directory validates the memory
instead of a timer (`hypotheses/paging-stream-miss-negative-cache.md:475-483`).

- The model counts the wrong calls and misses one: when the parent does not
  resolve there is no `metadata` and no open, but `pin_physical_forest`,
  called before the early return for a saved meta
  (`rust/voxel-core/src/streams/region/region_files_stream.rs:1140-1142`),
  pays one more failed canonicalize on every call. On K's path a miss is 22
  system calls at LOD > 0 and 36 at LOD 0 — the skeptic's count under
  `ptrace`, by a C program outside the repository that was removed after —
  and 3.7–4.3 and 5.9–6.8 µs on tmpfs, where the probe's world also lies.
- "One process writes" holds per instance of the stream, not per process:
  the handles are shared, the new set would not be. A block that another
  stream of the process saved is answered NotFound until T_probe, and its
  check of format is bypassed.
- A probe that overlapped the first save inserts a stale absence over it —
  by a reading of the code the existing test
  `loads_racing_the_first_save_into_a_missing_directory_all_finish` would
  fail. In a saved world the memory lives until a flush, not "at most
  T_probe", and taking the world (`WorldWriter::acquire`) does not clear it.
- A second consumer on the main thread — `StreamProbe::is_stored`, which
  decides what a modifier may regenerate — is not counted. The miss is paid
  for every block that was never edited, not only in a fresh world.
- The experiment measures another state of the directory and a shallower
  path than K's, with thresholds that may not fire, and K cannot tell the
  difference. The gain is CPU time on the pool thread — 4.5–5.3 ms of
  system calls on an arrival — and it shows in a frame only where the pool
  is the limit.

**destruction-projection-memo — rework.** *Changed version:* keep the memo,
but the table is one per process, keyed by the source mesh and the pitch and
sharded by hash under one byte budget; the strokes of the lab do not repeat,
so that no run profits from the triangles of another; the run is where its
tooling works, or a core test without Godot; and a test under
ThreadSanitizer covers the shared table
(`hypotheses/destruction-projection-memo.md:629-653`).

- The lab repeats one sequence on warm forks that share one
  `Arc<Blueprint>`: every triangle hits, the changed ones too, so the lab
  would show about 10.6× on the A16 house where play-like conditions give
  2.8×, and the rule "a hit share under 0.3" can never fire.
- `thread_local!` is the wrong place: the helpers are spawned per call and
  the jobs of the game go to a pool of up to four threads, so the tables
  warm separately. The table must be one per process, with a TSan test.
- The key by `Blueprint::identity` ignores pitch and UV2: one mesh at two
  pitches would get the attributes of the other.
- The commands do not run as written on Linux (the library is installed
  under the name of macOS; the gallery refuses a trace of another platform).
  The limit of memory is compared with models that have the memo off — one
  covered house fills it on its first rebuild — and the price of a hit is
  too low: the skeptic's C probe of a table lookup outside the repository
  (`memo_bench.c`, printed in the note) gives 25–88 ns at 0.3–66 MiB of
  table on this desktop, and a phone has no cache of that size.
- The gain is time of the worker: the main thread still copies, builds and
  cooks per tile. The walls of the district are probably not covered and
  gain nothing.

**destruction-cubic-box-collider — rework.** *Changed version:* keep the
exact box partition, but price the install first in a probe of its own —
the body taken out of the space while the boxes are added and put back
after, the scale in the size of the box rather than in its transform; split
the base into mesh and shapes; count the triangles with the greedy mesher
the vein uses; and install the boxes in one commit, against the merged
collision mesh without colour as the bar they must beat
(`hypotheses/destruction-cubic-box-collider.md:576-601`). The confidence of
the row, 0.6, is for this version; for the experiment as written the run's
record says about 0.4, and the note says nothing of it.

- Installing a box at a time is quadratic: each `body_add_shape` on a body
  that is in the space makes Jolt rebuild the compound — the repository
  says so at `rust/demo/addons/rivenfjord/fracture_tiles.gd:207-208` — with
  18 721 visits of a sub-shape at n = 193. Its constant is measured by
  nothing and is the size of the gain.
- The count of triangles is 17 % high: the vein runs the greedy cubes
  mesher, which merges the faces of one colour — about 4 276 triangles and
  193 boxes, not 5 140 and 190.
- The base is neither split nor stable: `rebuild_us` times the whole
  rebuild, and the same code gives 13.4–17.2 ms between the trials on the
  A16. The "nearest figure" for the price of a box, the `collision_us` of
  R&D 1.4, times queries of boxes, not installs.
- Test 1 checks the simple mesher, not the greedy one the vein uses, so "the
  same quads bit for bit" is not what it proves, and the guards it names do
  not guard the change.
- The cheapest rival is not weighed: keep one concave shape and merge the
  collision mesh without colour — about 1 616 triangles, ≈ 2.6× on the A16
  with the form of the collider unchanged. The boxes must beat that to
  justify a new form.

**destruction-subshape-tile-collider — drop.** *Changed version:* none —
dropped. What would overturn the screening is one probe on the phone, its
three parts together or none
(`hypotheses/destruction-subshape-tile-collider.md:527-542`).

- The tiles of an actor hang on one body, and every operation on a shape
  rebuilds the whole compound: re-cooking one tile costs 2k commits of
  O(N·k) — 0.35–3.5 ms a tile at k = 8 and 22–220 ms at k = 64, against
  5–54 µs today.
- The anchor on K is wrong three times — it is the row of another budget,
  its worst update is the stream's, and the colliders are at most a fifth of
  it — and stage 1 does not touch the path that the strokes of K take.
- No stroke of the demo has locality once the halo is counted: the smallest
  brush dirties 89–100 % of the regions at s = 8. The share that the levels
  of the tree buy is about 0.30–0.32 by a static count of Jolt, under the
  note's own threshold of 0.4.
- The criteria of stage 0 contradict the note's own model (0.60 cannot be
  reached at φ = 1), and the core of the desktop is neither an A78 nor an
  A55.
- The figure of the A16 is not what the player waits for: the colliders are
  deferred by tiles across frames and the frame is bound by the GPU, so
  `edit_to_collider` would not change. The checks miss where the scheme
  breaks: an error of one cell leaves a stale shape, and the reload and the
  first publication of a tile are absent.

**silicon-sign-words-skip — rework.** *Changed version:* keep the row skip
and the block return, for mesh blocks of side 32 or less with the words
sized from the buffer; leave the face skip out of the first pass; time the
block return with `lod_hint` set; and add an identity test through
`TransvoxelMesher::build` before trusting the goldens
(`hypotheses/silicon-sign-words-skip.md:552-555`).

- No bench sets `lod_hint` (`rust/voxel-core/benches/meshers_bench.rs:216-219`,
  `rust/voxel-core/benches/block_task_bench.rs:198`,
  `rust/voxel-core/benches/transvoxel_bench.rs:101`); a terrain sets it only
  where it is a variable-LOD one
  (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:16905`), and two
  counting methods of the binding take it from a script
  (`rust/voxel-gdext/src/meshers.rs:565`, `:583`); the six transition
  passes run only under it
  (`rust/voxel-core/src/meshers/builtin.rs:437-448`). Two of the three
  uses — the return before the passes and the skip of a face — are never
  timed.
- The goldens and the tests of the kernel call the free function on their
  own input; the words would be built where only `TransvoxelMesher::build`
  goes. The goldens would pass at a wrong skip.
- The constants hold for a mesh block of 16 only: the literal mask marks
  1 588 of the 3 176 active cells of the 32³ sphere as inactive. The words
  must be sized from the buffer, or the kernel kept.
- The division is not a separate price on Bit16 — the skeptic read the
  loops in the disassembly of the saved bench binary, and a division fits
  under the instructions of a cell — so the gain is the same on both depths.
  The tables cost 0.35–1.5 µs and buy nothing where the signs alternate: a
  field with 99 % of its cells active loses 1–6 % (counted by the skeptic's
  scripts outside the repository, `/tmp/skeptic_checks/verify_words.py`,
  `gain.py` and `mix.py`).
- The share of a frame is small and measured by nothing: 0.7–1.2 ms of
  worker time over an arrival, plus 0.7–2.9 ms if the positions without a
  mesh are not uniform. "642 → 743–955 blocks a frame" is the throughput of
  the kernel, not of a frame.

**silicon-transition-typed-stamped-cache — rework.** *Changed version:* keep
the typed pass — or try first the one line of `#[inline]` on the adapter,
which the replica says may be enough — and a stamp on the 2D table alone,
with the whole cell reset at its first touch of a face and a read valid only
for the cells that face touched; the 64-cell index out, and the regular
decks out of the change; judge by µs saved inside one session, not by a
ratio to an unmeasured `T_tr`; and add the differential test through one
reused cache, with texturing
(`hypotheses/silicon-transition-typed-stamped-cache.md:529-535`).

- "64 cells" is a quarter of the cells the pass touches, and the compact
  index proposed changes the output: a read at an even coordinate can return
  the vertex of the neighbour instead of creating one.
- The calls are not virtual — the compiler devirtualized them; what costs is
  a call that is not inlined, feeding a short chain of compares and a
  branch. A replica built by the skeptic outside the repository with `rustc`
  (`/tmp/skeptic_rustc_probe/probe.rs`; not the repository's code and not
  its bench), run on this machine: 2.10–2.14 µs a uniform face in the form
  of the binary, 0.65–0.76 without the chain, 0.37 typed, 0.32 with
  `#[inline]` on the adapter, 0.25 on a raw sign. The one line of `#[inline]`
  is worth trying first.
- The stamp as written reads the vertices of other meshes: a write touches
  one slot of a cell and the other slots keep old indices; the cache is
  thread-local, and no named test runs two different blocks through one
  cache.
- Stamping the regular decks saves 0.14 µs of a 29.10 µs block and adds a
  branch to the kernel that the fixed-LOD `VoxelTerrain` runs too; no arm of
  the experiment runs the benches of the kernel again after it.
- The experiment takes its base from the record of another session and
  judges by a share of a `T_tr` that nobody measured; only uniform faces on
  one desktop are measured.

**Round 2 · silicon-transition-typed-stamped-cache — its arm 0 is in the
tree; the rest was not made.** Arm 0, the one line of `#[inline]` on the
sampler, is in the tree as `f7d7d55d…`, with the return the other note
asks for. Its condition "both differences fall by ≥ 70 %" is met on the
block of uniform faces (13.887 → 3.602 µs, −74 %) and not on the one a
sphere crosses (21.592 → 11.217 µs, −48 %); the uniform one is left at
3.602 µs, against the about 3.3 the note asks. Arm 1 was not needed — no
call of the sampler was left — and arm 2, the stamp on the 2D table, was
not made; by the facts its condition was "≥ 4 µs", which is in neither
note ([5.3](5.3-transitions.md#round-2-what-was-done--the-arms)).

**silicon-fjord-column-lanes — keep** — the screening's verdict; what the
round did with the hypothesis is in the next block. *Changed version:* the
claim as it is; the experiment with step 0 out — the disassembly already
settles its premise — a scalar control on a typed slice in, and an oracle
of a block at Bit16, the depth the demo runs and the bench measures, in
(`hypotheses/silicon-fjord-column-lanes.md:479-483`).

- The mechanism differs from the note's and is stronger: the closure is not
  inlined — `generate_block` calls it per voxel, 104 instructions and a
  408-byte frame a voxel, by the skeptic's disassembly of the saved
  `generator_bench` binary — with the fix-ups of NaN that LLVM emits for
  `f32::min` and `max`.
- Step 0 measures the wrong thing: with constant columns the closure may be
  inlined and the loop vectorized, so its rule "under 5 µs ⇒ empty" can bury
  a true premise.
- A scalar loop over a typed slice, with no lane, removes about 60 of the 104
  instructions: 22.5–24.2 µs. The experiment needs that control; the share of
  the lanes alone is 6–9 µs.
- The end-to-end test the note names is blind to the change, since both its
  fillings go through the one `generate_block`. Bit16 — the depth the demo
  runs and the bench measures — has no oracle of a block; one is required.
- Partial groups are not specified, and the tests use widths of 1 to 9 and a
  9 × 17 × 7 block. A block crossed by a passage keeps `excavate` per voxel.
  The figures of K are worker time; nothing was estimated for a phone or
  Apple Silicon.

**Round 1 · silicon-fjord-column-lanes — a prototype built, one A/B
measured, the prototype taken out and dropped by the confirmer; the
hypothesis not re-judged** ([5.2](5.2-fjord-column.md)). Three arms were
built in one binary behind a switch that only the benches and the tests
have: A, the closure of the engine; B, the scalar control on a typed slice;
C, B with the field of four voxels on four lanes.

- **Measured, by the facts:** B 28.031 and C 16.817 µs a block, the medians
  of three runs — the lanes 40.0 % under the control, by the scribe's
  division. The facts' A/B holds no row of A.
- **What the files on this machine show:** three passes of the same bench at
  08:07 over all three arms, A included — A 30.397, B 28.036, C 16.789 µs,
  the last pass; the lanes 44.8 % under A, the control 7.8 % under it
  ([5.2](5.2-fjord-column.md#the-ab)). Which of the two is the record of
  the round is not settled. *Round 2:* settled in favour of the files — the
  row of A was lost in the scenario's parsing
  ([5.2](5.2-fjord-column.md#round-2-why-round-1-had-no-row-of-a)).
- **Judged by the rule of the round:** nothing. E1 was not computed — no row
  of A in the facts' A/B and no value of the threshold; E2 never ran: the
  probe of K was not run after the prototype.
- **The decision:** no arm was made the default; the prototype was taken out
  of the tree, and its patch is one file outside the repository. The
  confirmer's verdict on the *prototype*: *drop*, confidence 0, the gain not
  measured — "The prototype did not reach measurement." Who the confirmer
  is, by what rule it judged, and whether its verdict led to the removal or
  followed it are not in the record
  ([5.2](5.2-fjord-column.md#the-confirmers-verdict)).
- **The status of the hypothesis: unchanged and undecided.** The screening's
  *keep* stands as the screening's; the *drop* is of the built prototype,
  not a verdict on the claim, and no measurement went against it. Whether
  the hypothesis is prototyped again, with A in the A/B and the threshold
  stated, is the owner's decision. What would overturn the verdict:
  [5.2](5.2-fjord-column.md#what-would-overturn-the-verdict). *Round 2:* it
  was prototyped again, with A in the A/B — the next block.

**Round 2 · silicon-fjord-column-lanes — kept: the lanes are how the engine
fills a block of the Fjord.** The patch of round 1 was applied again, with
the lanes the arm of a plain build, and the A/B of round 2 held A beside B
and C in one binary, three runs: A 30.386, B 28.030, C 16.790 µs a block —
the lanes 44.7 % under A, and 44.1 % under the stored engine's 30.05. The
scenario's rule was met — the lanes a fifth under arm A, a threshold set in
the scenario's code; the oracle `6 passed`; the four quick checks green —
and the endpoint E1 + E2 judged nothing. The commit `9316da6a…` keeps it
([5.2](5.2-fjord-column.md#round-2)).

- **The confirmer:** *keep*, confidence 0.85, eleven objections — measured
  only where there are no passages; the player gains at most a frame on K;
  `mesh_usec` higher in eleven of twelve pairs; ARM, Apple Silicon and WASM
  not measured; the oracle does not hold every LOD, and its switch is
  flipped beside its neighbours; arm A in the binary is not byte-for-byte
  the engine's former path; a heap allocation a block; E1 assembled and the
  threshold without a value; the base of K measured before the merge; which
  six tests — named later, by the journal of the run; the partial groups,
  the lanes' `min` and `max` and the atomic — no objection, with
  reservations
  ([5.2](5.2-fjord-column.md#round-2-the-confirmers-verdict)).
- **On K:** a load costs the worker less in all twelve pairs of run and
  phase — by the median of each phase 26.5–29.9 % a block; the teleport
  calms a frame sooner, a frame that is within what K gave a base at the
  opening; the arrival and the step back as before
  ([5.2](5.2-fjord-column.md#round-2-the-probe-of-k-before-and-after)).
- **Not measured:** a block that a passage crosses — the mine; ARM, Apple
  Silicon and WASM; Bit8 and Bit64; Bit32 — the depth of the demo and of K
  — on a bench. What would overturn the decision:
  [5.2](5.2-fjord-column.md#round-2-what-would-overturn-the-decision).
  *Round 3:* Bit32 is measured — the next block; the passages are not.

**Round 3 · silicon-fjord-column-lanes — measured at the depth of the demo:
the lanes 38.4 % under the closure at Bit32.** The 44.7 % of round 2 was a
bench at Bit16, and the demo and K run at Bit32 — by reading the code, not
off a running terrain
([5.2](5.2-fjord-column.md#round-3-the-depth-of-the-demo-read-from-the-code)).
Three rows of the generator at Bit32 were added to the bench and timed in
one session with the three at Bit16 (`e8e3a00…`;
[5.2](5.2-fjord-column.md#round-3-the-rows-at-two-depths)); **measured by
the scenario, three runs, the medians of the estimates; no default
changed.**

| Arm | At Bit16 | At Bit32 — the demo's |
| --- | ---: | ---: |
| A, the closure | 29.681 µs | 26.264 µs |
| B, the scalar column pass | 28.321 µs | 23.913 µs |
| C, the lanes | 16.853 µs | 16.169 µs |

- **At Bit32 the lanes are 38.4 % under the closure** and 32.4 % under the
  scalar control; at Bit16, in the same session, 43.2 % and 40.5 % —
  divisions of the facts' medians
  ([5.2](5.2-fjord-column.md#round-3-what-the-rows-say-and-what-they-do-not)).
- **Read against the first condition of the rule of round 2**, the lanes'
  median is 0.616 of the closure's, under its 0.8. **A division, and no
  decision**: the lanes have been the default since round 2, and nothing was
  put to the rule of round 3 for them.
- **Not measured:** a block that a passage crosses, at either depth — the
  second half of the owner's question is open; Bit8 and Bit64; LOD 1 and
  above; ARM and Apple Silicon
  ([5.2](5.2-fjord-column.md#round-3-what-is-not-measured)).
- **The status of the row: the screening's *keep* at 0.8, as before — not
  re-judged.**

**Round 1 · field-column-run-fill — not prototyped; its method was.** The
A/B of the prototype took what this note's changed version asks: the arms in
one binary, a switch that serves the benches, the `min` and `max` of `wide`,
the bit tests for correctness ([5.2](5.2-fjord-column.md#baseline)). The
note has no measurement of its own in the round. *Round 2:* the same, and
its generator timed unchanged — the block *Round 2 · field-column-run-fill*
above.

**Round 3 · four claims the round added — none in the table.** They are
rows of the scenario's own list, not notes under `hypotheses/`: the code of
the run reports each with an id, an area, a status and a confidence, and
**the confidence is set by the code — 0.9 or 0.5 by a condition — not by a
judge** (the lowered code of the run, `:2253-2269` and `:2412-2420`; the
draft, `:2711-2734` and `:2887-2898`). The table of fifteen stands as the
screening left it. *Second reading:* the 0.5 of the first row is the code's
mark of the moved price, not a reviewer's finding; the reviewer of the
counters is asked five questions about the timers and the fields, none about
a distortion, and before the probe that computes it — and its verdict is in
no record ([5.4](5.4-counters.md#decision)).

| Id | Area | What it is | Result of the round | Confidence, by the code | Note |
| --- | --- | --- | --- | --- | --- |
| `measure-runner-outside-tasks` | paging | three sums of the pool's threads on K: waiting for work, the loop of the runner outside a task, inside the tasks | **Measured.** At the arrival 44.7 ms inside the tasks, 534.9 ms waiting, 1.1 ms in the loop — 8 % inside the tasks; the teleport 5 %, the flight 5 %, the step back 1 % | 0.5 — the price of a block moved | [5.4](5.4-counters.md) |
| `measure-publication-split` | binding | the publication on the main thread in three parts: colliders, freeing, meshes | **Measured.** The arrival, the worst update of each part: colliders 6284 µs, freeing 21, meshes 5272; over the phase 6543, 30 and 6721 | 0.9 | [5.4](5.4-counters.md) |
| `measure-uniform-share` | meshing | the share of mesh blocks, and of loaded data blocks, whose field with its halo is of one sign | **Not counted** — neither `meshes_uniform` nor `loads_uniform` exists: the sign of a block is known only by reading its samples again, a second pass that would land in `load_usec` and `mesh_usec` | none | [5.4](5.4-counters.md#5-the-uniform-blocks-not-built) |
| `paging-uniform-mesh-skip` | meshing | a mesh task whose block's field with its halo is uniform ends with the same empty mesh without the gather and without the mesher | **Not made.** The code makes the prototype only when the share above is at least 25 % (`R3_UNIFORM_SHARE`); not counted, the gate stayed shut | 0 — a value the code holds for the case *not made*; no confirmer was asked | none: there is no `5.5` |

- **Why there is no note `5.5-uniform-mesh-block.md`.** The prototype was
  not made. The share it depended on was not counted — the engineer's
  reason is in the header of the probe
  (`rust/demo/tools/stream_probe.gd:45-53`): nothing before the gather has
  read a sample, and reading every block's samples again to learn their
  sign would be a second pass inside the tasks, which would land in the
  two prices the rule compares with the base. The scenario had allowed
  that: *if a field cannot be counted without changing the behaviour, do
  not make it and say why*. Its code then makes the prototype only when
  that share is a number of at least 0.25 (the draft, `:2779`); a number it
  is not, so the gate shut, no engineer was asked, no confirmer was asked,
  and the diary of the prototype was not asked for. **The "drop at 0" among
  the facts of the round is the object the code holds before its gate** (the
  draft, `:2769-2777`) — not a verdict on the claim. The claim is neither
  built nor refuted, and its novelty was not checked.
- **How the share could be counted is not decided.** Inside the timed
  tasks it would distort the two prices; outside them nothing was tried.
  *Second reading, to two questions of the reader.* Why not count it
  outside the timed tasks, or with the timers off: the scenario asked for
  the three measurements, forbade a second pass, and tied the gate of the
  prototype to the counter by a comment of its code (the lowered code,
  `:2309`) — nothing else was tried. Why not take the empty meshes as a
  bound: an empty mesh is not a uniform block (the header's word, above),
  and the 280 that the arrival built and did not upload are told apart by
  no line ([5.4](5.4-counters.md#3-the-uniform-blocks-not-counted)).
- **None of the four changes a verdict of the table**, and none of the
  fifteen notes was prototyped in round 3.

## Next

**Not decided:** which hypotheses get a prototype, in what order, and
against which endpoint. Nobody has chosen yet, and this note takes no side.
*Round 1:* the scenario began with silicon-fjord-column-lanes; which comes
next is as undecided as before. *Round 2:* the scenario went on with the
column again and then with the transition passes, and kept both; which
comes next is still not decided. *Round 3:* the round measured and did not
prototype — the column at the depth of the demo, the counters of the worker
and of the publication — and the one prototype it had planned was not made,
because the share it depended on was not counted; which comes next is not
decided.

### After round 3

The rule of the round was written before measuring and is kept as written;
two measuring changes are in the tree and on `origin`; no default changed;
the prototype of the uniform mesh block was not made. What the round closed
is named where it closed it; what remains:

1. **For the endpoint to judge anything — as after both rounds.** The value
   of the acceptance threshold; a run of E1's first term on the tree of a
   candidate. **The rule of round 3 judged no speed-up**, because none was
   tried: its second point — 0.90 of the base on each target row, the
   control rows within 1.5 %, no other row dearer by more than 2 %, K
   within a frame, a confirmer's *keep* — has been applied to nothing, and
   whether it stands for the next round is not decided. The rule's section
   says the code of the run was not compared with the draft when it was
   written; **at the end of the round the scribe compared them, read-only:
   the four constants are the same** — 0.9, 0.015, 0.02 and 0.25 — in the
   draft (`:2112-2115`) and in the lowered code of the run that executed
   (`:1717-1720`), and so is the gate of the uniform block
   ([Checks of round 3](#checks-of-round-3)).
2. **The share of uniform blocks.** Not counted, for meshes or for loaded
   data; so the gate of the prototype of a uniform mesh block stayed shut,
   and the claim is neither built nor refuted. To count it inside the timed
   tasks would distort the two prices the rule compares; how else is not
   decided ([Hypotheses](#hypotheses), its last block). *Second reading:*
   the 280 meshes that the arrival built and did not upload are of two
   kinds — meshes that came out empty and results dropped as stale — and no
   line tells them apart; the empty ones are a removal in the binding, not
   an upload
   ([5.4](5.4-counters.md#3-the-uniform-blocks-not-counted)).
3. **Whether the counters distort.** The price of a loaded block moved by
   1.8 %, over the rule's 1.5 %, and the base's own three runs spread more
   than that — 20.9, 28.1 and 28.3 µs against the counters' 21.6, 28.6 and
   28.7, the first run of each library the fast one; nothing isolates the
   counters. **The counters stayed by the conditions of the scenario's code,
   not by a judgement on that move**: the reviewer of the counters was asked
   about its timers and fields before the probe, its verdict is in no
   record, and the rule says only that the distortion is written down. More
   runs, or another way to read the move, are the owner's decision
   ([5.4](5.4-counters.md#decision)).
4. **Why the worker of K waits, and how the scope's one CPU is split** — as
   after round 1. The counters measured how long the thread waits, not for
   what; `cpu.stat` of the scope was read by nobody in any round. Before
   the calm the worker was inside its tasks for at least 40–45 % of its
   time at the arrival — a bound under two assumptions, not a measurement —
   and what it does in the rest the counters do not say. And the worst
   update of the publication is not split in one update: the probe keeps
   the greatest of each part apart and names no update
   (`rust/demo/tools/stream_probe.gd:292-295`;
   [5.4](5.4-counters.md#what-the-numbers-say)).
5. **For the column: a block a passage crosses**, at either depth — the
   second half of the owner's question of round 2, still open — and ARM and
   Apple Silicon
   ([5.2](5.2-fjord-column.md#round-3-what-is-not-measured)).
6. **What master's two merges left for R&D 5** — read, not built: the
   reader that names what it reads, on the six transition passes behind one
   bit; repair instead of recomputation, on the edit on K
   ([Survey](#survey)). And a limit on what a candidate can show: **on a
   real weak device the frame is the GPU's** — the A16's mine scene, by
   master's `b34c1a7` — so a candidate of this study shows on a device only
   where the CPU limits.
7. **The gate after a merge.** One test of the gate's Python suite was red
   for an hour in the round and no check saw it; whether the checks after a
   merge are to include that suite is the owner's decision
   ([The full check](#the-full-check)).
8. **The other notes.** None of the fifteen was prototyped in the round;
   their verdicts and changed versions stand as in
   [Hypotheses](#hypotheses); whether the table is rewritten with the
   confirmers' verdicts and the round's four claims is still the owner's
   decision.
9. **The checks of a candidate.** ThreadSanitizer — now for the counters'
   state too —, the render bench, real weak devices, ARM and Apple Silicon
   were not covered; the whole check builds for this machine alone.
10. **The raw outputs.** The file of facts holds the PROBE lines of the
    round's six runs verbatim, in the repository — and **was uncommitted
    from the entry of 19:16 on when this was written**; the Criterion lines
    are the median and the last run's row alone, and the whole check is its
    command and its last line. Whether a copy of the journal of the run is
    kept with the study is the owner's decision, as after round 2.
    *Second reading:* the file was still uncommitted at 00:01 of 2026-12-26,
    with the five files of this record modified beside it; by the code of
    the run the scenario commits them together after its revision (the
    lowered code, `:2501-2505`). Of the round's runs no journal was found:
    the text of every ask is in the client's model IO logs alone, outside
    the repository.
11. **The lines the records cite.** `rust/voxel-gdext/src/terrain.rs` moved
    twice in the round: by seven lines at `:227` in the first merge of
    master, and by the counters — `resolve_core_format`, the function the
    depth of the demo rests on, is at `:4622` in the tree of `e8e3a00…` and
    at `:4825` at `092f4ca…`. The notes name their trees; a reader
    following a line into that file from a note of an earlier round must
    add the moves.
12. **Closed in the round, for the record:** the gain at Bit32
    ([5.2](5.2-fjord-column.md#round-3-the-arms-at-the-depth-of-the-demo));
    what the worker does outside its tasks on K
    ([5.4](5.4-counters.md)); a rule for the order of a round — written
    for this round ([Method](#the-rule-of-round-3-written-before-measuring),
    point 5) and exercised by the counters alone, since no speed-up was
    tried; the raw PROBE lines, now in the repository; and the question
    whether a frame off the teleport is K's own spread — **it is**: the
    base of the round gave the teleport 83.2, 99.3 and 82.7 ms in three
    runs of one tree, and the arrival 84.2, 100.4 and 100.4.

### After round 2

Two changes are in the tree and each is the default, taken by the
scenario's own rules; the endpoint has judged neither, and the threshold of
E1 has no value. What remains:

1. **For the endpoint to judge anything.** The value of the acceptance
   threshold — the scenario's own thresholds are not E1's; a run of E1's
   first term on the tree of a candidate — for the column it is a pass of
   the tree before the patch; the collider on the bench block; the
   publication fields of the probe lines beside the four counters
   ([Method](#round-2-the-parsing-corrected-and-the-rule-as-it-was-applied)).
2. **For the column, what the confirmer's objections name.** A block that a
   passage crosses — the mine's own — timed in E1 and on K, since the lanes
   are the default there too; **a bench at Bit32, the depth of the demo and
   of K**; a build and the oracle on aarch64, Apple Silicon among them, and
   a timing there, where the noise lanes are off and the column's noise
   follows them; the oracle holding LOD 4 and 5, Bit8 and Bit64 and the
   home pad; the heap allocation of a block replaced
   ([5.2](5.2-fjord-column.md#round-2-what-would-overturn-the-decision)).
3. **For the passes, what their note leaves open.** The pair
   `padding_only[_lod_hint]` timed, to measure the return by itself; the
   before and after in one session, or in one binary with a switch, as the
   column's A/B was; the guards of the regular kernel re-run on the tree of
   the change, since its machine code changed; the old against the new on
   the blocks where the passes emit, as a test in the tree; arms 1 and 2,
   which the notes ask for and the round did not make
   ([5.3](5.3-transitions.md#round-2-what-is-not-verified)).
4. **What the worker's thread does outside a task on K, and how the scope's
   one CPU is split** — as after round 1 — and why `mesh_usec` rose after
   the column
   ([5.2](5.2-fjord-column.md#round-2-the-probe-of-k-before-and-after)).
5. **The other eleven notes.** None was prototyped; their verdicts and
   changed versions stand as in [Hypotheses](#hypotheses).
6. **The checks of a candidate.** ThreadSanitizer — for the task timers of
   the metric too — the render bench, real weak devices, ARM and Apple
   Silicon were not covered in either round; and the whole check builds for
   this machine alone. **A rule for the order of a round is written
   nowhere** — whether a default is pushed before or after the whole check,
   and whether a confirmer's verdict is to gate it: by the code of round 2
   the push came first and the verdict gated nothing
   ([the scenario in its code](#round-2-the-scenario-in-its-code-and-in-the-journal-of-its-run)).
7. **The raw outputs of the round are found**, in the journal of the run,
   outside the repository; what remains is to decide whether a copy is kept
   with the study
   ([the scenario in its code](#round-2-the-scenario-in-its-code-and-in-the-journal-of-its-run)).
   **The flaky test** among the lib tests of the streams is not the
   round's, and can redden a whole check by itself; whether it is fixed on
   its own is not decided
   ([5.2](5.2-fjord-column.md#round-2-the-oracle)).
8. **Is the frame at the teleport K's own spread?** The base gave five
   frames there once at the opening; three more runs of a base on the tree
   of the merge would tell
   ([5.2](5.2-fjord-column.md#round-2-the-probe-of-k-before-and-after)).

### After round 1

The endpoint and the rule of a win are frozen for the round, in their form
([Method](#the-endpoint-and-the-rule-of-a-win-frozen-for-round-1)), the
metric exists, and one prototype was built, measured in one A/B, taken out
and dropped. What remains:

1. **For the endpoint to give a number.** The row of `generators/fjord_16`
   measured on the base by the rule — not the two assemblies from rows of
   other runs; the value of the acceptance threshold; the raw outputs of
   the scenario — the bench passes and the PROBE lines, with their
   commands, flags and times; the publication fields of the probe lines
   beside the four counters; and the collider on the bench block, if E1 is
   to be the block as the terrain gives it
   ([5.1](5.1-measure.md#decision)).
2. **For the Fjord column, if it is tried again.** An A/B in one binary with
   the three arms — A beside B and C — read by the rule against E1, with
   the threshold stated; the oracle's tests run and green, their output
   kept; then the probe of K three times before and after, read by E2. The
   patch fits the tree at `f605c77f` and is one local file under `/tmp`,
   which does not outlive the machine
   ([5.2](5.2-fjord-column.md#what-would-overturn-the-verdict)).
3. **Where a change of the worker can show.** By the counters of the base
   the pool's one thread is outside any task for 40.2–56.9 % of the
   arrival's calm on K at `low`. A change that buys worker time shows in
   `load_usec` and `mesh_usec` before it shows in the time to calm — if it
   shows there at all, for the price of a load a block moved by 40 % between
   two runs of the base. Whether the worker is the limit anywhere on K is
   not shown: `high`, a little core, or a load the survey names — none of
   the three ran in the round
   ([5.1](5.1-measure.md#what-the-numbers-say)).
4. **What the worker's thread does outside a task on K, and how the scope's
   one CPU is split.** The owner's updates, the publication and the
   frame-wise order of a wave are not timed by the four counters. The
   publication fields of the same PROBE lines are the next thing to read
   beside them, and the `cpu.stat` of the scope the next thing to read at
   all; the two paging notes that act on the owner and on structure are the
   hypotheses concerned.
5. **The other notes.** None was prototyped; their verdicts and changed
   versions stand as in [Hypotheses](#hypotheses). One number of the round
   touches two of them: the transition passes cost 13.94 µs on a block
   whose faces carry no surface, where meshing-transition-raw-sign-typed
   estimated 4.5–6.2 µs and silicon-transition-typed-stamped-cache about
   13.9 µs ([5.1](5.1-measure.md#what-the-numbers-say)).
6. **The checks of a candidate.** ThreadSanitizer — for the task timers of
   the metric too — the render bench, real weak devices, ARM and Apple
   Silicon were not covered in the round.

### The owner's questions after round 1

Put to the notes of the round after an independent reading. Where the record
answers, the answer is here with its source; where it does not, the line
says *no answer yet*.

- **The only *keep* came 40.0 % under its control, and by the files on disk
  44.8 % under the engine's own arm. Why was the prototype taken out of the
  tree, and why *drop* before the rule of the round was applied? Who is the
  confirmer?** — *Partly.* Why the prototype was taken out, and whether the
  verdict led to that or followed it, is not in the record; the files give
  only the order of their times
  ([5.2](5.2-fjord-column.md#the-order-of-events-as-far-as-the-files-show-it)).
  The confirmer is, by its name in the facts, a step of the scenario; what
  it was shown and by what rule it set confidence 0 are not in the record.
  Its one objection — "The
  prototype did not reach measurement" — is true of the facts' A/B, which
  holds no row of arm A, and is contradicted by the files on this machine,
  which show A timed beside B and C
  ([5.2](5.2-fjord-column.md#the-confirmers-verdict)).
- **Repeat the A/B with the three arms.** — *Two commands rebuild and time
  the arms*, in [5.2](5.2-fjord-column.md#commands); they need the patch,
  which is one local file under `/tmp`. What E1 would come to, if the first
  term does not change: by the facts' rows the base at about 1.14 million
  samples a frame and arm C at about 1.47 million — the reading's
  arithmetic, repeated by the scribe, not a measurement by the rule
  ([5.2](5.2-fjord-column.md#the-ab)).
- **Save the patch into the branch or under this directory, before `/tmp`
  is cleared?** — *The owner's decision; not done.* The scribe may add no
  file the task does not name. The patch fits the tree at `f605c77f`
  (`git apply --check` passes).
- **What is the value of the acceptance threshold?** — *No answer yet.* It
  is in no record and in no file of the repository. *Round 2, on a second
  reading:* the scenario set one for a rule of its own — not for E1 — and
  it is in its code, which git ignores
  ([the scenario in its code](#round-2-the-scenario-in-its-code-and-in-the-journal-of-its-run)).
- **Where do the numbers of the facts come from, if the last passes on disk
  are different?** — *Not established.* On disk are three passes of each
  bench; for none of the nine ids the facts hold is the last run the last
  pass, and for four ids the facts' median of three cannot be the median of
  the passes on disk
  ([5.1](5.1-measure.md#the-facts-against-the-files-on-disk)). The
  scenario's raw bench output is needed to answer it. *Round 2, on a second
  reading:* the raw output of round 2's benches and probes is in the
  journal of the run; the earlier journal holds the calls of round 1's A/B
  too, whose lines the scribe has not read
  ([the scenario in its code](#round-2-the-scenario-in-its-code-and-in-the-journal-of-its-run)).
- **Why is E1 of the base not computed from the opening's row of 30.05 µs,
  if the generator did not change?** — *It can be, and it is written down —
  as an assembly, not a measurement.* The metric changed six files and none
  of a generator. 29.588 + 30.05 = 59.638 µs gives about 1.14 million
  samples a frame; by the sample on disk, 59.906 µs, about the same. The
  round's own pass of the generator, at 06:32, was overwritten by the passes
  at 08:07. Nobody has chosen a figure to stand as the base's
  ([5.1](5.1-measure.md#what-the-numbers-say)).
- **The PROBE lines print more — `publish_usec_max`, `publish_usec_sum`,
  `probe_us`, `render_ops`, `stream_starved_updates`, `pool_threads`,
  `profile`. Why were only four fields taken?** — *No answer yet.* The
  facts hold four; the scribe does not know why. The raw lines hold the
  rest, and they were not kept.
- **The worker's "room": on K the whole process gets 100 % of one CPU. If
  the main thread eats the quota during the calm, the worker's idle is not
  room. Did anyone look at `cpu.stat` or `nr_throttled`?** — *No.* Not in
  the record. The claim of the first version of the notes that the worker
  has room on the base is withdrawn. What is measured is that the pool's one
  thread is outside any task for 40.2–56.9 % of the arrival's calm; whether
  work put there would shorten the calm is open
  ([5.1](5.1-measure.md#what-the-numbers-say)).
- **The task timers are new state shared between threads. Why "no state
  shared was added", and why did the round close without a TSan test of
  them?** — *The sentence is the scenario's, as the facts give it; by the
  code it does not hold for the metric; why — no answer yet*
  ([5.1](5.1-measure.md#correctness)).
- **The rule of E2 says "all three runs the same direction". Which fields,
  and what is direction for `blocks_loaded`? The calm moves in whole frames,
  while `load_usec` a block wanders by 40 % between runs — the size of the
  gain expected. Where will E2 be visible — `high`, a slow core, the
  A16?** — *No answer yet for the rule.* The facts name the seven fields of
  E2 and say neither which of them must move nor what one direction is for
  a count that is the same in every run — `blocks_loaded` is 1 104 in all
  three arrivals. Where a change of the worker shows in a frame: by the
  survey, where the worker is the limit, at `high` or on a little core
  ([measures](survey/measures.md)); none of them ran in the round, and on
  the Galaxy A16 the frame is bound by the GPU in the older records.
- **The transition passes cost 13.94 µs on a block whose faces carry no
  surface — 2.2–3.1 times one screening's estimate. Does it change the
  order of prototypes, and which hypothesis is next?** — *Not decided.* No
  order was fixed: the plan's is a proposal. What the number changes is one
  row's *before*: meshing-transition-raw-sign-typed estimated the passes at
  4.5–6.2 µs; the other note on the passes,
  silicon-transition-typed-stamped-cache, estimated about 13.9 µs, which
  the measurement matches. Which hypothesis comes next, no one has said.
- **Which figure is *the* samples a frame of the base — about a million at
  the arrival, 0.62–0.72 million at the teleport, 0.11 million at the step
  back? And what is the target?** — *No one figure, and no target.* The
  figure of the counters is per phase: 896 237–1 042 343 at the arrival,
  616 235–721 219 at the teleport, 106 605–108 561 at the step back. E1, a
  rate of one block, has no measured value. The target is still unnamed.
- **silicon-fjord-column-lanes: *keep* at 0.8 in the table, or drop? What
  does the confirmer's drop change in the list of fifteen?** — *The table
  stands, and nothing changes in the list:* one *keep*, thirteen *rework*,
  one *drop*, all the screening's verdicts. The drop is of the prototype of
  the round. Whether the hypothesis is prototyped again is not decided.
- **Will there be a bench block with a collider, since E1 says "as the
  terrain gives it"?** — *Not decided.* The gap is written down
  ([5.1](5.1-measure.md#decision)).
- **Were the oracle's tests run, and green?** — *Not established.* The lib
  tests of the prototype failed to compile at 07:06; the saved patch has
  the line mended; executables that hold the tests were built at 07:58 and
  at 08:05, and no output of a run is kept. The bench's own check of the
  bytes held on every pass that left a row
  ([5.2](5.2-fjord-column.md#the-oracle)).
- **Will the notes of the round be committed and pushed with it?** — *The
  scenario commits and pushes each round; the scribe cannot see it from
  inside.* At the scribe's check on 2026-12-25 09:29 the two notes were
  untracked, three files of `research/` modified,
  `origin/poc_new_math_formula` at `ce1bcc91…` and `HEAD` at `f605c77f…`.

### What the decision has in front of it

1. **The verdicts, as the run gave them — not a rank.** One *keep* —
   silicon-fjord-column-lanes. Thirteen *rework* —
   field-separable-column-memo, field-column-run-fill,
   field-lane-graph-rows, meshing-transition-raw-sign-typed,
   meshing-regular-rawsign-gradmemo, meshing-blocky-exposed-words,
   paging-inline-remesh-slice, paging-plan-same-tick,
   paging-stream-miss-negative-cache, destruction-projection-memo,
   destruction-cubic-box-collider, silicon-sign-words-skip and
   silicon-transition-typed-stamped-cache. One *drop* —
   destruction-subshape-tile-collider. The confidence numbers are not one
   scale and cannot order them ([Hypotheses](#hypotheses)); the changed
   version each screening proposes is the first sentence of its block there.
   *Round 1:* the list is unchanged; the prototype of the one *keep* was
   built and dropped, and the keep itself not re-judged
   ([Hypotheses](#hypotheses), its last blocks).
2. **What the notes ask to exist before a prototype is measured.** The notes
   do not share one list; these are theirs, by name.
   - A bench with `lod_hint` set — none existed at the opening
     (`survey/meshing.md:67`): meshing-transition-raw-sign-typed,
     silicon-sign-words-skip, silicon-transition-typed-stamped-cache. And a
     block that is not uniform but carries no surface:
     meshing-transition-raw-sign-typed, silicon-sign-words-skip. *Round 1:*
     the first exists (`rust/voxel-core/benches/block_task_bench.rs:417-492`);
     the block exists — `fjord_16_dense_halo`, all rock and no surface — but
     runs without the hint (`:478-492`), so the return before the passes is
     still not timed.
   - Base and candidate in one build and one session: field-column-run-fill,
     silicon-fjord-column-lanes, silicon-transition-typed-stamped-cache. In
     alternating rounds, where the expected gain is near the daily drift
     (`rust/scripts/bench_align_series.py`, named by
     `rust/docs/RELEASE_GATE.md:685-688`): meshing-regular-rawsign-gradmemo,
     meshing-transition-raw-sign-typed.
   - An oracle of correctness that reaches the changed path: an identity
     test through `TransvoxelMesher::build` (silicon-sign-words-skip), a
     Fjord block at Bit16 (silicon-fjord-column-lanes), a column planted at
     Bit32 (field-separable-column-memo). *Round 1:* the second was written
     with the prototype, in its patch and not in the tree; whether its tests
     ran and passed is not established
     ([5.2](5.2-fjord-column.md#the-oracle)).
   - A figure the probe does not print today: the update of the first
     dispatch and the blocks loaded a tick (paging-plan-same-tick); the
     update of the first visible block (paging-inline-remesh-slice); the
     time a load spends in the stream (paging-stream-miss-negative-cache);
     the price of installing a box (destruction-cubic-box-collider).
3. **What a frame on K is expected to do, by the notes' own models — none
   of it measured.**
   - *No change of a frame at `low`:* the gain is time of the worker, which
     a frame on K at `low` does not show — field-separable-column-memo (a
     frame less only if the price A is at least 5.2–9.1 µs),
     field-column-run-fill, meshing-transition-raw-sign-typed,
     meshing-regular-rawsign-gradmemo, silicon-sign-words-skip,
     silicon-transition-typed-stamped-cache, paging-stream-miss-negative-cache.
   - *Not on the path of K's probe at all:* field-lane-graph-rows (the demo
     does not use the graph generator, `rust/demo/world.gd:48`),
     meshing-blocky-exposed-words (the Fjord is meshed by transvoxel,
     `hypotheses/meshing-blocky-exposed-words.md:131-132`), and the three
     destruction notes (the probe does not exercise the add-on: no line of
     `rust/demo/tools/stream_probe.gd` names it).
   - *A frame claimed, and doubted:* paging-inline-remesh-slice — a stroke
     in one frame instead of two for its changed version, and a frame less
     of `calm_ms` at the arrival that, by the screening, the player does
     not see; paging-plan-same-tick — a frame less of `calm_ms` or
     nothing, and no record tells which.
   - *Not derived:* silicon-fjord-column-lanes gives the worker time it
     saves and not the time to calm
     (`hypotheses/silicon-fjord-column-lanes.md:485-487`).
4. **The measures the survey found missing**, cheapest first
   ([measures](survey/measures.md), *The missing measure, set the cheapest
   way*, `:340-360`): `blocks_loaded` and `meshes_built` on the `PROBE`
   line, a time per kind of task on the worker, the per-block benches on a
   little core, the main thread outside publication. *Round 1:* the first
   two exist — the counters and the sums of the task timers
   ([5.1](5.1-measure.md#what-was-built)); the other two do not.
5. **The endpoint of R&D 5 and the rule that decides a gain**, to freeze
   before a candidate runs (`research/rd04-method/protocol.md:6-7`). What
   the notes propose to judge by, where they say it: the update of the first
   dispatch (paging-plan-same-tick), µs saved in one session
   (silicon-transition-typed-stamped-cache), the time of a task on the
   worker (`survey/measures.md:351-357`), the fields of the probe.
6. **What the opening leaves loose:** the series of the Criterion table is
   not identified against the saved files; the profile of the whole-machine
   run is not recorded; the scripts of the screening are outside the
   repository; of the fifteen confidences one is defined in the run's
   record alone and seven nowhere; the numbering of the prototypes
   (5.1, 5.2, …) is not assigned. *Round 1:* the numbering began — 5.1 is
   the metric, 5.2 the column of the Fjord. What the round leaves loose is
   under [What failed](#what-failed-or-could-not-be-done): the threshold
   without a value, the raw outputs not handed over, the patch under `/tmp`,
   and the order of the verdict.

### The owner's questions after round 2

Put by an independent reader of the records of the round, 2026-12-25, the
same day. Where the record answers — most of it after a second reading —
the answer is here with its source; where it does not, the line says so
and whose decision it is.

- **What is the value of the acceptance threshold, and who sets it?** —
  *Two thresholds, and neither is E1's.* The scenario's code takes the
  lanes at 0.8 times arm A (the scalar slice at 0.85), and the passes at
  10 % or 8 % under the block with the hint, with the control rows within
  1.5 % and no row without the hint dearer by more than 2 %; it sets them
  itself, and nobody is asked
  ([the scenario in its code](#round-2-the-scenario-in-its-code-and-in-the-journal-of-its-run)).
  The endpoint E1 still has no value, and by its rule nothing was judged.
  *To re-judge both changes by the endpoint* is not done: E1 by the rule
  needs a value and a run of its first term on a candidate's tree; E2 needs
  a reading of all three runs against a base of the same day — which exists
  for the column, and by its letter is lost on one figure and won on
  others
  ([5.2](5.2-fjord-column.md#round-2-the-probe-of-k-before-and-after),
  item 4).
- **By what rule were the passes accepted, when the conditions of their
  notes are met only in part and "before" and "after" are two sessions?
  Is the `#[inline]` held meanwhile?** — *By the scenario's rule*, which
  they met; the notes' conditions are a stricter reading, met in part
  ([5.3](5.3-transitions.md#round-2-the-decision)). Whether to hold the
  `#[inline]` until an A/B in one binary is the owner's decision. What the
  record holds for it: the blocks with the hint cheaper by 23.0 % and
  10.9 % between two sessions; the same arrays by a test that is gone; and
  the whole check green, twice.
- **Both commits went to `origin` before the whole check. What did "the
  checks are green" mean at the decision, and is a rule needed — first the
  whole check with a log, then the push?** — *Four quick checks and the
  oracle*, by the code: `cargo fmt`, `cargo clippy`, `cargo test
  --workspace` and the unwrap ratchet. The pushes came at 11:56:04 and
  14:44:30; the whole check from 15:20:58 to 15:28:49, and once more after
  the rewrite, from a cold build with a log. Whether the order is to change
  is the owner's decision; the code of round 2 chose it in a comment:
  "Документация и push — сразу по итогу прототипа, а не в конце круга".
- **Where are the raw outputs — Criterion's lines of the A/B, the PROBE
  lines of the six runs of K, the log of the check? Are the facts made a
  file?** — *In the journal of the run*, outside the repository, which the
  synchronisation kept; a full log of a whole check exists for the second
  run only
  ([The full check](#the-full-check)). To copy either under `research/` is
  the owner's decision ([After round 2](#after-round-2), item 7).
- **What is the gain at Bit32 — the depth of the demo and of K — and on
  the blocks a passage crossed?** — *Not measured.* The 44.7 % is at
  Bit16; the demo and K run at Bit32, where the lanes are the default and
  no bench times them; and no block crossed by a passage was timed anywhere.
  *Round 3:* measured — at Bit32 the lanes are 38.4 % under the closure,
  16.169 against 26.264 µs a block
  ([5.2](5.2-fjord-column.md#round-3-the-arms-at-the-depth-of-the-demo)); a
  block crossed by a passage is untimed still.
- **Android, aarch64 and Apple Silicon: built, and was the oracle run
  there? Is a switch by target needed, as the noise has?** — *Nothing ran*,
  and the whole check builds for this machine alone. On Apple Silicon the
  noise lanes are off in a release build, and the column's noise follows
  them; what a block costs there is measured by nobody — one reader's
  arithmetic puts it near arm B, and the scribe's differs, since arm A's
  noise changes too
  ([5.2](5.2-fjord-column.md#round-2-what-is-not-verified)). Whether a
  switch by target is needed is the owner's decision; the column has none.
- **The regular kernel changed in machine code and its guards were not
  run. Did the common path get faster or slower?** — *Not measured.* The
  guide's bench commands are under [The benches](#the-benches); none was
  re-run on the tree of the change by the round.
- **Why did `mesh_usec` rise after the column, and is the fall of the mesh
  after the passes the passes' doing?** — *Not measured.* No field of a
  PROBE line times the passes, and the share of the meshes of K that carry
  the hint is in no record
  ([5.2](5.2-fjord-column.md#round-2-the-probe-of-k-before-and-after),
  [5.3](5.3-transitions.md#round-2-the-probe-of-k)).
- **Is the deleted digest test brought back as an ignored or a snapshot
  test?** — *The owner's decision.* What exists is five dumps under `/tmp`
  and their DIGEST lines in [5.3](5.3-transitions.md#round-2-the-differential-test);
  the comparison cannot be repeated from the tree.
- **Is `padding_only[_lod_hint]` timed, and the passes' before and after
  made in one session or one binary with a switch?** — *Not in the round.*
  It stands under [After round 2](#after-round-2), item 3.
- **The flaky test
  `conversion_refuses_a_source_locked_by_another_writer` — is it fixed as
  a task of its own?** — *Not the round's, and not touched in it.* It is
  recorded with its lines
  ([5.2](5.2-fjord-column.md#round-2-the-oracle)), and two whole checks
  passed with it in the tree. The owner's decision.
- **Which six tests were the oracle, and what was the exact command?** —
  *Answered.* Three filters, not one; the six are named in
  [5.2](5.2-fjord-column.md#round-2-the-oracle), from the journal of the
  run.
- **Is the oracle extended to LOD 4 and 5, Bit8 and Bit64 and the home
  pad, and are the old tests weaned off the global switch?** — *The
  owner's decision.* What the oracle does not hold is listed in
  [5.2](5.2-fjord-column.md#round-2-the-oracle).
- **The table of hypotheses: the passes still *rework* and the column
  *keep* at 0.8, though the confirmers said *keep* at 0.85 and 0.8 — is it
  updated?** — *The owner's decision.* The record keeps the table as the
  screening's word; the confirmers' verdicts are in the blocks under it
  ([Hypotheses](#hypotheses)).
- **Where does "≥ 4 µs" of arm 2 come from, and is arm 2 to be made?** —
  *From the scenario's instruction to the engineer*, in its code, and from
  neither note. Whether to make arm 2 is the owner's decision; on
  `sphere_16` the hint is left at 3.602 µs.
- **Is a frame off the teleport within K's own spread?** — *It may be.*
  The base gave the teleport 82.9 ms — five frames — once at the opening
  ([The stream probe](#the-stream-probe)). Not shown either way
  ([After round 2](#after-round-2), item 8). *Round 3:* it is. In three
  runs of one base the teleport took 83.2, 99.3 and 82.7 ms, and the
  arrival 84.2, 100.4 and 100.4 — one run of three a frame longer at each
  ([After round 3](#after-round-3), item 12).
- **Who decides a default and a push — the scenario, the confirmer or the
  owner? By what rule does the confirmer count its confidence?** — *The
  scenario's code*: it decides by its thresholds, commits and pushes; the
  confirmer's verdict gates nothing, and its confidence has no formula in
  the code — it is the confirmer's own number. Every step of the round ran
  on one model
  ([the scenario in its code](#round-2-the-scenario-in-its-code-and-in-the-journal-of-its-run)).
  *Round 3:* the rule of the round wrote the order down before measuring —
  the smoke run before the push, the whole check at the end, and a
  confirmer's *keep* as a condition of a default — and by the draft's code
  a *drop* still does not stop the commit and the push of a speed-up
  ([the rule of the round](#the-rule-of-round-3-written-before-measuring),
  *What the draft holds beside the rule*); no speed-up was tried, so that
  was not exercised. The confidences the code reports for the four claims
  of the round are conditions of the code, not numbers of a judge
  ([Hypotheses](#hypotheses), its last block).
- **Is ThreadSanitizer run for the task timers of the metric?** — *Not in
  either round*; they are still without a TSan test
  ([5.2](5.2-fjord-column.md#round-2-after-this-section-was-written)). The
  owner's decision. *Round 3:* not in that round either, and the counters
  added more state of the kind
  ([5.4](5.4-counters.md#what-is-not-verified)).
- **Is the stale corrected — the title of 5.2, its two phrases "not in
  this note", the citations of 5.3 by line, "kept beside" and "measured
  only where there are no passages" in the journal row?** — *Done in this
  revision.*

### The owner's questions after the second reading of round 3

Put in the owner's name by the reader of the records of round 3. Each
answer says where the record holds it. **Nothing here was measured or run
by the scribe in this reading**, and no number is new: each stands in
[5.4](5.4-counters.md) or in the [file of facts](facts/round-3.md), with
the command that gave it under [Checks of round 3](#checks-of-round-3).
The draft and the lowered code of the run are named apart, for their line
numbers differ ([Checks of round 3](#checks-of-round-3)).

- **The counters stay after +1.8 % at a threshold of 1.5 %: are the numbers
  to be trusted, and is the round to be repeated with more runs, or the
  threshold read against the base's spread?** — *The owner's decision.* By
  the letter of the rule a move past 1.5 % means *the instrument distorts,
  and that is written down*, and nothing more is said to follow
  ([the rule](#the-rule-of-round-3-written-before-measuring), point 1).
  The counters are in the tree because the conditions of the scenario's
  code held — green quick checks, the reviewer's list empty or repaired,
  three runs of K passed and a green smoke run — and the move is not one of
  them: the code logs it and gives the row its confidence 0.5 (the lowered
  code, `:2201-2203`, `:2213-2218`, `:2258`). And the base's own runs
  spread wider than the move: a loaded block cost 20.9, 28.1 and 28.3 µs in
  them and 21.6, 28.6 and 28.7 with the counters, the first run of each
  library the fast one; the medians 28.1 and 28.6
  ([5.4](5.4-counters.md#decision)). Three runs against three show neither
  that the counters distort nor that they do not. More runs, a threshold
  read against the spread, or another first point — the owner's; by the
  rule's third point a threshold the owner changes is applied again to the
  decisions, and that is written down. **What the counters read is a
  question apart from what they cost**: whether the three sums cover the
  thread of the pool without overlap was put to the reviewer, and its
  answer is in no record.
- **Where are the reviewer's verdict and the result of the quick checks —
  for the counters and for the Bit32 rows — and is the scenario to be made
  to put them in the file of facts?** — *In no file.* The quick checks are
  four — `cargo fmt --all -- --check`, `cargo clippy --locked --workspace
  --all-targets -- -D warnings`, `cargo test --locked --workspace` and
  `python3 scripts/unwrap_ratchet.py` (the lowered code, `:702-707`) — and
  the code goes on to the reviewer, the probe and the smoke run only when
  they are green (`:740-745`), so both changes passed them: an inference
  from the two commits. What the two reviewers answered is in no record,
  not even in the client's logs, which keep no reviewer
  ([5.4](5.4-counters.md#decision),
  [5.2](5.2-fjord-column.md#round-3-the-change-in-the-tree)). The fourth
  point of the rule asks that every *number* a decision rests on lie in the
  file of facts; the code writes no verdict there. To make it write one —
  the owner's decision.
- **What does the thread of K do in the first ~19 ms, and why does it wait
  — who turns the timers on before a phase and reads `cpu.stat`, and
  when?** — *Not measured, and asked of nobody.* The 18.7–19.0 ms are the
  time of the arrival that lies before the calm and in none of the three
  sums: the sums begin when the timers go on, at the terrain's first update
  after the probe's first read of the statistics
  (`rust/voxel-gdext/src/lod_terrain.rs:887`,
  `rust/demo/tools/stream_probe.gd:280-281`), and the scribe did not trace
  what the thread did before that. If all of it was a task, the worker was
  inside its tasks for at most 62–64 % of the time before the calm; if none
  of it, for 40–45 % at least — a bound under two assumptions, not a
  measurement ([5.4](5.4-counters.md#1-the-worker-outside-its-tasks)).
  Why it waits is not measured either: the counters say how long, not for
  what. To time the thread from the first frame of a phase, or to read
  `cpu.stat` of the scope while one runs, is a change to the probe and a
  run that no code of the round makes
  ([After round 3](#after-round-3), item 4).
- **When will the probe keep the three shares of one worst update?** —
  *Not planned in any record.* The probe keeps the greatest of each part
  apart and names no update (`rust/demo/tools/stream_probe.gd:292-295`), so
  the three maxima of a phase need not be one update's. To keep them
  together is a change to the probe that no code of the round asks for.
- **Why not count the uniform share outside the timed tasks or with the
  timers off; why not take `MeshBlockBecameEmpty` as a bound; what are the
  280 meshes; which hypothesis is next?** — The scenario asked for the
  share as a counter on the PROBE line, forbade a second pass over the
  samples, and where the field was not made shut the gate of the prototype
  on it; nothing else was tried — neither outside the tasks nor with the
  timers off (the lowered code, `:2167-2169`, `:2309-2310`). An empty mesh
  does not say that the field with its halo is uniform, the header's word,
  and in the binding it is a removal, not an upload; which way the empty
  meshes would bound the share the scribe did not read in the mesher. The
  280 are two kinds that no line tells apart: meshes that came out empty
  and results dropped as stale
  ([5.4](5.4-counters.md#3-the-uniform-blocks-not-counted)). **Which
  hypothesis is next is not decided**: the next step of the scenario is a
  decision taken after this record is committed, from the counters and the
  rest of the list, and it is in no file (the lowered code,
  `:2511-2539`; [Next](#next)).
- **ThreadSanitizer for the state the counters share between threads —
  when?** — *Not scheduled.* The counters' commit touches no file under
  `rust/tsan/` (`git show --name-only eee46da`: eight files, none there),
  the whole check of the round ran without `--with-tsan` — one of its three
  skipped steps — and no record names a run to come
  ([After round 3](#after-round-3), item 9). The owner's decision.
- **Does the rule of round 3 stand if its second point was never applied,
  and what does the rule require after *the instrument distorts*?** — *The
  owner's decision, both.* The second point — the five conditions of a
  speed-up — was applied to nothing, for no speed-up was tried; whether the
  rule stands for the next round is not decided
  ([After round 3](#after-round-3), item 1). After *the instrument distorts*
  the rule requires one thing: that it is written down (point 1) — and it
  is, in [5.4](5.4-counters.md#decision). It does not say that the change
  leaves the tree, nor who decides that; the scenario's code keeps a
  measuring change on conditions that do not include the move.
- **On which tree did the whole check pass, did the five tests get in, and
  when are the file of facts and the records committed — six files were
  modified where this note said one, at 23:12?** — The entry names no
  tree: by the order of the code the check ran on `092f4ca…` with the file
  of facts uncommitted, an inference ([The full check](#the-full-check)).
  The five tests are in the tree, in the lib targets, which the script's
  second step runs; that they ran and passed is read off the verdict line,
  for no list of tests is kept. The scribe commits nothing: by the code the
  scenario commits the file of facts with the record right after this
  revision (the lowered code, `:2501-2505`). One modified file was true at
  23:12 and six at 00:01 — the five of this record among them
  ([The tree](#the-tree)).
- **Was the base library of 19:53:30 built from a clean tree?** — *Not
  recorded.* The file of facts says only *with the working tree as it stood
  when the build began* (`:226-230`). By the order of the code the two
  bench sessions of the base had appended their entries to that file before
  the build (the lowered code, `:2079-2083`), and the file was uncommitted
  from the entry of 19:08:53 on — so the tree held at least the modified
  file of facts. Under `rust/` nothing was being changed by the code at
  that moment — the engineer of the Bit32 rows starts after the base's
  probe (`:2088-2091`) — an inference, not a record. The library of the
  counters was necessarily built with its change uncommitted: the build is
  recorded at 22:23:29, the commit is of 22:26:50.
- **Is the gate's Python suite to run in the checks after a merge?** — *The
  owner's decision.* The code runs the same four quick checks after a merge
  as after a change (the draft, `:2464`), and `python3 -m unittest discover
  -s scripts/tests` is the eleventh step of the whole check alone
  (`rust/scripts/verify.sh:124`); in the round one test of it was red for
  an hour and no check saw it
  ([The full check](#the-full-check); [After round 3](#after-round-3),
  item 7).
- **Is the growth of `probe_us` on K acceptable, and is its cause
  proven?** — `probe_us` is the probe's own reading of a frame, the
  greatest of a phase: 117, 165 and 165 µs in the base and 218, 247 and 218
  with the counters, at the arrival. That the statistics carry seven keys
  more is a guess at the cause, not a measurement: nobody timed the reading
  of a key. The worst frame did not move — 17.1–17.8 ms against 17.1–18.0
  ([5.4](5.4-counters.md#measurements)). Acceptable or not is the owner's
  decision; to prove the cause is a timing nobody has made.

### The owner's questions

Put to this note after a first reading. Where the record answers, the answer
is here with its source; where it does not, the line says so.

- **Which prototype starts first, how long does the work take, and what
  does it risk?** — *No answer yet.* Nothing was estimated for time or
  risk. Each note's *Decisive experiment* says what it would run, and none
  of them was run. *Round 1:* the scenario started with
  silicon-fjord-column-lanes, without an estimate of time or risk in the
  facts; the prototype was taken out and the confirmer dropped it, the rule
  of the round unapplied ([5.2](5.2-fjord-column.md)).
- **What will a player see, by what endpoint is it judged, and when is the
  endpoint frozen?** — *Partly.* By the notes' models a player on a machine
  like K at `low` sees nothing of the generation, meshing and stream
  changes (item 3); the two paging notes claim a frame of `calm_ms`, and
  paging-inline-remesh-slice says itself that such a frame is not one the
  player sees, while paging-plan-same-tick says that no record tells
  whether it happens. The endpoint was not frozen at the opening: the 4.0
  protocol fixes the controls of a measurement
  (`research/rd04-method/protocol.md:6-7`). *Round 1:* it is frozen for the
  round — E1 and E2, and the rule of a win
  ([Method](#the-endpoint-and-the-rule-of-a-win-frozen-for-round-1)); its
  acceptance threshold is in no record the scribe has, and no candidate has
  been judged by it.
- **How many voxels a frame does the base move, and what is the target?**
  — *No number on the base at the opening, and no target for voxels a
  frame.* No probe or benchmark printed samples a frame; the survey derives
  one for the arrival by joining two records of older builds
  (`survey/measures.md:31-37`, the builds named at `:48-50`). *Round 1:* a
  number of the base, from the counters of the probe — 896 237–1 042 343
  samples a frame at the arrival, 616 235–721 219 at the teleport and
  106 605–108 561 at the step back, over three runs
  ([Baseline](#the-probe-of-the-base-with-the-counters-round-1)). The probe
  prints the counters, not the figure; it is derived from them, and it
  counts each loaded block and each built mesh — not the rate of one block
  that E1 is ([5.1](5.1-measure.md#question)). On record
  are two other open targets, as the
  survey lists them (`survey/measures.md:395-398`, `:428-429`): the owner
  lifted the target there was on the block of meshing
  (`rust/docs/RELEASE_GATE.md:703-705`), and "The A16 frame target remains
  open" (`rust/docs/BURST.md:5`).
- **Under which profile did the whole machine run?** — *Not recorded; most
  likely `high`*, by the code and by the guide's table
  ([The stream probe](#the-stream-probe)). A re-run with `--profile=low`
  would settle it. That starts Godot, which the scribe may not; whether to
  run it is the owner's decision.
- **What limits K at `low`?** — *Not known on the base at the opening.* The
  notes answer differently — the owner thread, the CPU of the one pool
  thread, or the main thread and the structure of the update
  ([Survey](#survey)) — and all of them read runs of older builds. *Round
  1:* one number — the pool's one thread is inside a task for 43.1–59.8 %
  of the arrival's calm. It does not settle the question: whether the time
  outside tasks is room is not shown, and what spends it the four counters
  do not time. The publication fields of the same lines, kept this time,
  would be the next thing to read
  ([5.1](5.1-measure.md#what-the-numbers-say)).
- **Where are the raw outputs — the probe's lines, the bench output, the
  skeptics' scripts?** — *Not in the repository.* The probe's lines of the
  run were not kept. The Criterion files of the saved series are under
  `rust/target/criterion`, a build product. The skeptics' scratch
  directories were under `/tmp`, and most were still there when this was
  written ([Checks run for this note](#checks-run-for-this-note)).
  Copying any of it into the repository is the owner's decision; this note
  changed no file but the three it names. *Round 1:* the same, and none of
  it came with the facts — the PROBE lines of the three runs and the bench
  output of the passes were not handed over, so none of the facts' numbers
  can be checked against a file on this machine
  ([5.1](5.1-measure.md#the-facts-against-the-files-on-disk)); the patch of
  the prototype is one local file under `/tmp`
  ([5.2](5.2-fjord-column.md#the-prototype)).
- **Which Criterion series is the base — this note's table or the saved
  files?** — *Not decided.* The table is the run's record, and the notes
  took their "before" from both
  ([Where the numbers come from](#where-the-numbers-come-from)). A re-run
  of the nine bench targets that keeps its output would give one series to
  set both against.
- **Has anything run on a real weak device?** — *No.* On the Galaxy A16,
  the only real weak device with a record, the frame is bound by the GPU
  before any voxel work (`survey/measures.md:297-299`,
  `rust/docs/benchmarks/android-1/README.md:88-89`), on older builds. None
  of the fifteen notes touches the renderer: the *Area* column of the table
  holds generation, meshing, paging and destruction alone.
- **When is a gain proven — is there one rule?** — *No common rule.* Each
  note's *Decisive experiment* sets its own line, and the skeptics moved
  several of them. The controls of the 4.0 protocol are the standing
  proposal (`research/rd04-method/protocol.md:6-7`). A gain read inside
  the run-to-run spread of a bench is not established
  ([Where the numbers come from](#where-the-numbers-come-from)). *Round 1:*
  one rule was frozen for the round — the median of three runs of the
  candidate in one binary below the base by more than the acceptance
  threshold, with the checks green, and three runs of K in one direction
  ([Method](#the-endpoint-and-the-rule-of-a-win-frozen-for-round-1)). It
  has judged no candidate yet, and the value of its threshold is in no
  record the scribe has.
- **Is the check of the base complete, with three steps skipped?** — *The
  twelve steps that ran passed; three were skipped*
  ([The full check](#the-full-check)). One of the three matters for the
  prototypes: TSan, for the notes that add state shared between threads —
  field-separable-column-memo (a table the pool's workers share),
  paging-stream-miss-negative-cache (absences shared by the streams of a
  process), destruction-projection-memo (a table per process, whose
  screening asks for a ThreadSanitizer test,
  `hypotheses/destruction-projection-memo.md:653`).
  `scripts/verify.sh --with-tsan` needs the nightly toolchain
  (`AGENTS.md:110`, `:146`); running it is the scenario's or the owner's
  decision. *Round 1:* the whole check ran again at the end of the round,
  on the tree with the metric and without the prototype, with the same
  count — `verify: OK, 12 steps run, 3 skipped`, the scenario's word, and
  no log of it was kept that the scribe could find. By the script's
  counting the three skipped were again the API dumps, ThreadSanitizer and
  the audit, and the smoke driver ran
  ([5.1](5.1-measure.md#correctness)). The metric's task timers are state
  shared between threads, which no TSan test covers.
- **Should the guide be corrected — the registration the probe needs from
  a fresh checkout?** — *Not decided; the owner's decision.* The steps are
  in `rust/demo/start.sh:32-36` and in no bench guide:
  `rust/docs/COAST_BENCH.md:441-466` gives the probe's commands without
  them. The scribe changed no file outside this research.
- **The one keep, silicon-fjord-column-lanes — is it where to start?**
  — *Not decided.* What the record says: its gain is time of the worker,
  and the time to calm on K after the change was not derived
  (`hypotheses/silicon-fjord-column-lanes.md:485-487`); its experiment is
  changed (step 0 out, a scalar control in, an oracle at Bit16 in); its
  0.8 is the skeptic's confidence "that the bench shows a gain past the
  confirmation line", not that a frame improves. *Round 1:* it is where the
  scenario started. Its lanes came 40.0 % under the scalar control in the
  A/B of the facts, which holds no row of the engine's own arm — though the
  files on this machine show the arm timed and the lanes 44.8 % under it;
  the confirmer dropped the prototype, the rule of the round unapplied, and
  the hypothesis is not re-judged
  ([5.2](5.2-fjord-column.md#the-decision)). *Round 2:* it was kept — the
  lanes are how the engine fills a block of the Fjord, by the rule of the
  round as the facts give it
  ([Hypotheses](#hypotheses), its block *Round 2 · silicon-fjord-column-lanes*).
- **Is the work committed?** — *The scenario commits and pushes each round;
  the scribe commits, pushes and stashes nothing.* At the scribe's check,
  on 2026-12-25 at 09:29: the opening record is committed as `ce1bcc91…`
  and is the tip of `origin/poc_new_math_formula`
  (`git ls-remote origin poc_new_math_formula`); the metric of round 1 is
  committed as `f605c77f…` and was one commit ahead of the remote
  (`git rev-list --left-right --count origin/poc_new_math_formula...HEAD`
  gives `0 1`); the notes of round 1, [5.1](5.1-measure.md) and
  [5.2](5.2-fjord-column.md), were untracked, and `research/README.md`,
  `research/PLAN.md` and this note modified (`git status --short`). The
  scenario commits and pushes them with the round, and the scribe cannot see
  from inside the round whether it has. The prototype of
  [5.2](5.2-fjord-column.md) is in no commit. The local `master` is one
  commit behind `origin/master` (`git rev-list --count master..origin/master`
  gives 1), which no round touches. *Round 2:* at the scribe's check, on
  2026-12-25 at 15:29, the notes of round 1 were committed and pushed
  (`a020a37f…`), and so were the notes of the column and of the passes
  (`cbf9eab6…`, `c3e2d672…`): `HEAD` and the tip of
  `origin/poc_new_math_formula` were both `c3e2d672…`
  (`git rev-list --left-right --count origin/poc_new_math_formula...HEAD`
  gives `0 0`), and the working tree was clean. This revision of the three
  records — this note, the journal row and the plan row — is written after
  that check and is not committed.

## Commands

Paths are from the root of the repository unless a block says otherwise.
What is verbatim from the guide has its line; what was assembled from the
guide's sentences says so.

### The tree

Read-only; run by the scribe on 2026-12-25.

```sh
git rev-parse HEAD; git rev-parse --abbrev-ref HEAD
# 97a074e5de71b8cde50401aa01c1115fd862be37
# poc_new_math_formula
git rev-list --count 5d7ee930..97a074e5                    # 1
git merge-base --is-ancestor 5d7ee930 97a074e5; echo "exit $?"   # exit 0
git for-each-ref refs/heads/master refs/remotes/origin/master
# … refs/heads/master 5d7ee930cd09b8bd6697027d4a4aa5201dd67d86 …
# … refs/remotes/origin/master 97a074e5de71b8cde50401aa01c1115fd862be37 …
git reflog -3 --date=iso
# 97a074e5 HEAD@{2026-12-25 00:59:04 +0200}: merge origin/master: Fast-forward
# 5d7ee930 HEAD@{2026-12-25 00:34:35 +0200}: checkout: moving from master to poc_new_math_formula
# 5d7ee930 HEAD@{2026-12-25 00:33:13 +0200}: clone: from https://github.com/sandsaber/Rivenfjord
git status --short                                        # after this note was written:
#  M research/PLAN.md
#  M research/README.md
# ?? research/rd05-new-math/
```

### The full check of the base

The run started it from the root of the repository; its log times
`rust/scripts/verify.sh --with-godot`. The guide's form is
`scripts/verify.sh --with-godot` from `rust/` (`AGENTS.md:108`). The script
moves into `rust/` itself (`rust/scripts/verify.sh:38`).

```sh
rust/scripts/verify.sh --with-godot
# …
# [skip] API dumps and comparison: --with-api not given
# [skip] ThreadSanitizer tests: --with-tsan not given
# [skip] cargo audit: --with-audit not given
# verify: OK, 12 steps run, 3 skipped
```

### What the run did beyond the guide's lines

Two things the run did before the probe and the benches ran. The first is a
step the guide leaves out; the second is the guide's own rule, kept in
another form.

1. **Register the extension before the probe.** The guide's command starts
   `godot` directly on `rust/demo`
   (`rust/docs/COAST_BENCH.md:459-466`), and its prerequisite names building
   and copying the library alone (`rust/docs/COAST_BENCH.md:441-450`). From
   a fresh checkout `.godot/` does not exist — it is ignored
   (`rust/demo/.gitignore:1`) — and the script that launches the demo
   registers the extension first
   (`rust/demo/start.sh:32-36`): `mkdir -p .godot`, then the line
   `res://voxel.gdextension` in `.godot/extension_list.cfg`, because GDScript
   resolves the names of the native classes before it parses the first
   scene. The file on this machine holds that one line and was written at
   00:57. From the root, the script's two steps with the path of the root in
   them (not run by the scribe: the file was already there):

   ```sh
   mkdir -p rust/demo/.godot
   grep -Fxq 'res://voxel.gdextension' rust/demo/.godot/extension_list.cfg 2>/dev/null \
       || printf '%s\n' 'res://voxel.gdextension' >> rust/demo/.godot/extension_list.cfg
   cat rust/demo/.godot/extension_list.cfg     # res://voxel.gdextension
   ```

   The library goes where `rust/demo/voxel.gdextension:7` names it for
   Linux, `res://bin/libvoxel_gdext.so`:

   ```sh
   cd rust
   cargo build --locked --release -p voxel-gdext
   install -m 755 target/release/libvoxel_gdext.so demo/bin/libvoxel_gdext.so
   find voxel-core/src voxel-gdext/src -newer demo/bin/libvoxel_gdext.so | wc -l   # 0
   ```

   (`rust/docs/COAST_BENCH.md:446-450`; the last line is the scribe's run of
   the guide's check.)

2. **Run cargo under the pinned toolchain — not a gap of the guide.** The
   guide gives its commands from `rust/` (`rust/docs/COAST_BENCH.md:441-444`),
   and `AGENTS.md` says why: from anywhere else cargo does not see
   `rust/rust-toolchain.toml` and builds with another compiler
   (`AGENTS.md:87-89`; the pin is `channel = "1.96.1"` at
   `rust/rust-toolchain.toml:2`). The run started cargo from the root of
   the repository as `env -C rust cargo …`, which puts it in `rust/` all the
   same. The build directory records the pinned one:
   `rust/target/.rustc_info.json` holds `rustc 1.96.1 (31fca3adb 2026-06-26)`.
   Every cargo line below is the guide's, run from `rust/`, or the same line
   behind `env -C rust` from the root.

### The benches

The guide's commands, from `rust/`
(`rust/docs/RELEASE_GATE.md:82-84`, `:118`, `:143-144`). They name five of
the crate's nine bench targets — `transvoxel_bench`, `block_task_bench`,
`graph_bench`, `generator_bench` and `noise_lanes_bench` — and not
`mesh_block_bench`, `variable_lod_bench`, `meshers_bench` and
`streams_bench`:

```sh
cargo bench --locked -p voxel-core --bench transvoxel_bench -- sphere_16 --warm-up-time 1 --measurement-time 3
cargo bench --locked -p voxel-core --bench block_task_bench -- 'single/sphere_16$' --warm-up-time 1 --measurement-time 3
cargo bench --locked -p voxel-core --bench block_task_bench -- parts --warm-up-time 1 --measurement-time 3
cargo bench --locked -p voxel-core --bench graph_bench -- 'single/ground_16(_fbm)?$' --warm-up-time 1 --measurement-time 3
cargo bench --locked -p voxel-core --bench generator_bench -- 'generators/fjord_16$' --warm-up-time 1 --measurement-time 3
cargo bench --locked -p voxel-core --bench noise_lanes_bench --warm-up-time 1 --measurement-time 3
```

The table of Baseline holds ids of all nine targets
(`rust/voxel-core/Cargo.toml:78-129`). The filters and the times the run
used for the whole of it are not in what this note was written from; a
target runs whole by `cargo bench --locked -p voxel-core --bench <target>`,
which is the guide's line without a filter — the scribe's extension of the
guide's form, not a command the run is known to have used. An id carries
its group in its name (`transvoxel/regular/sphere_16`,
`block_task/single/sphere_16_halo`, `meshers/blocky/lodge_library`), and
Criterion's directory joins the group with an underscore. To read the three
numbers of an id from what Criterion saved (nanoseconds; the scribe's line):

```sh
cd rust && python3 -I - <<'EOF'
import json
e = json.load(open('target/criterion/graph_single/ground_16_no_noise3d/new/estimates.json'))['median']
print(e['confidence_interval']['lower_bound'], e['point_estimate'], e['confidence_interval']['upper_bound'])
EOF
```

### The stream probe

From the root of the repository, after the library is built, copied and
registered. K is the guide's command
(`rust/docs/COAST_BENCH.md:459-466`; the same at
`rust/docs/RELEASE_GATE.md:230-237` with `--budget-msec=0`):

```sh
d=$(mktemp -d)
timeout 240 env XDG_DATA_HOME="$d" systemd-run --user --scope --quiet \
    -p CPUQuota=100% -p MemoryMax=2G taskset -c 0-1 \
    godot --headless --max-fps 60 --path rust/demo \
    --script tools/stream_probe.gd -- --budget=0 --threads=1 --edit
rm -rf "$d"
```

Three times for the rows of K. The whole machine is the guide's sentence —
"run the probe with `--edit`, `--threads=8` and without the scope too"
(`rust/docs/COAST_BENCH.md:476-477`) — in the guide's own command; the
scribe assembled the line, the run's exact one is not recorded:

```sh
d=$(mktemp -d)
timeout 240 env XDG_DATA_HOME="$d" \
    godot --headless --max-fps 60 --path rust/demo \
    --script tools/stream_probe.gd -- --budget=0 --threads=8 --edit
rm -rf "$d"
```

It passes when the exit status is 0 and the log has a `PROBE` line each for
`arrival`, `teleport`, `flight` and `back` with `max_fps=60`, ten lines of
`PROBE edit`, and neither `SCRIPT ERROR` nor `ERROR`
(`rust/docs/COAST_BENCH.md:468-470`).

### Checks run for this note

Read-only, by the scribe; none of them builds or measures. All but the one
call of Godot were run again for the second reading of the note, after the
objections of the reader, and printed what is written beside them.

```sh
lscpu | grep -E '^(Model name|CPU\(s\)|CPU max MHz)'
# CPU(s): 32 / Model name: AMD RYZEN AI MAX+ 395 w/ Radeon 8060S / CPU max MHz: 5187,5000
godot --version                                   # 4.8.stable.arch_linux.6b1d9928d — the one call of Godot
tail -n 6 /tmp/rivenfjord-verify-warm.log
# [skip] API dumps and comparison: --with-api not given
# [skip] ThreadSanitizer tests: --with-tsan not given
# [skip] cargo audit: --with-audit not given
# verify: OK, 12 steps run, 3 skipped
# rust/scripts/verify.sh --with-godot  2205,39s user 92,17s system 400% cpu 9:33,76 total
# verify rc=0 01:07:15
sed -n '8829p' /tmp/rivenfjord-verify-warm.log
# PASS: and the commit it was built from, 40 hex digits … : 97a074e5de71b8cde50401aa01c1115fd862be37
ls -la --time-style=long-iso rust/target/release/deps | grep -E '_bench-[0-9a-f]+$'   # nine binaries, 01:31 — as at the opening; twelve by the end of round 2 ([Checks of round 2](#checks-of-round-2))
grep -o 'rustc 1\.96\.1 (31fca3adb 2026-06-26)' rust/target/.rustc_info.json
ls -la --time-style=long-iso rust/demo/.godot rust/demo/bin
# extension_list.cfg, 24 bytes, 00:57; libvoxel_gdext.so, 01:01
(cd rust && find voxel-core/src voxel-gdext/src -newer demo/bin/libvoxel_gdext.so | wc -l)   # 0
timeout 90 grep -r -l -E 'PROBE (build=|arrival)' /tmp --include='*.log' --include='*.txt' --include='*.out' --include='*.md'
# /tmp/rd05_field/h1_before_patch.md — the only file; no log of the probe runs
(cd research/rd05-new-math && ls hypotheses | wc -l && ls survey | wc -l)   # 15, 9
ls -d /tmp/rd05* /tmp/skeptic* /tmp/silicon* /tmp/prior-art-pdfs 2>/dev/null
# prior-art-pdfs rd05-calc rd05_field rd05_meshing_model rd05-scratch silicon_checks
# skeptic_blocky skeptic_calc skeptic_checks skeptic_fcfr skeptic_gj_godot skeptic_h1
# skeptic_rustc_probe skeptic_src skeptic_tv_Z0nzCx skeptic_web — all still there at the second reading
find rust/target/criterion -path '*/new/estimates.json' | wc -l             # 75
```

The sums the objections quote, each recomputed by `python3 -I`:

```python
print(729 + 327)                                   # 1056 — the blocks of the band, sampled and filled by the constant fill
print(round(1056 * 30.05 / 1000, 2))               # 31.73 — the ms of field-separable-column-memo
print(round(1056 * 30.05 / 1000 + 48 * 0.0005, 1)) # 31.8 — the screening's figure, with the blocks outside the band
print(round(1272 * 30.05 / 1000, 1))               # 38.2 — the ms of silicon-fjord-column-lanes
print(round(29.109 - 25.946, 3), round(15.692 - 13.102, 3))   # 3.163 2.59 — the µs of meshing-regular-rawsign-gradmemo
print(round((1 - 2.7 / 16.67) * 100))              # 84 — the per cent of paging-plan-same-tick
```

The table of Criterion against the saved series, from `rust/`; the script
reads the table of this note and prints the smallest and the largest
difference of the medians:

```sh
python3 -I - <<'EOF'
import json, os, re
table = open('../research/rd05-new-math/README.md', encoding='utf-8').read()
rows = re.findall(r'^\| `([^`]+)` \| (ns|µs|ms) \| [\d.]+ \| ([\d.]+) \| [\d.]+ \|$', table, re.M)
scale = {'ns': 1.0, 'µs': 1e3, 'ms': 1e6}      # a row's unit, in nanoseconds
saved = 'target/criterion/%s/new/estimates.json'
diffs = []
for ident, unit, median in rows:
    # Criterion's directory: the group joined by "_", or the id as written
    path = next((p for p in (saved % ident.replace('/', '_', 1), saved % ident) if os.path.exists(p)), None)
    if path is None:
        print('no saved file for', ident); continue
    m = json.load(open(path))['median']['point_estimate']     # nanoseconds
    diffs.append((abs(m / scale[unit] - float(median)) / float(median) * 100.0, ident))
diffs.sort()
print('rows in the table:', len(rows), '| with a saved file:', len(diffs))
print('smallest difference: %.2f %% (%s)' % diffs[0])
print('largest difference: %.2f %% (%s)' % diffs[-1])
EOF
# rows in the table: 59 | with a saved file: 59
# smallest difference: 0.00 % (noise_lanes/lanes_4/3d_block)
# largest difference: 3.36 % (variable_lod/octree_motion_same_frontier)
```

The 75 saved ids are counted by
`find rust/target/criterion -path '*/new/estimates.json' | wc -l`, which
prints 75; the 16 that are not in the table are `block_task/mt/*`,
`generators/fjord_16`, `graph/parts/analysis_16`, `graph/parts/noise3d_16`,
`graph/parts/row_16`, `graph/single/ground_16`, `graph/threads/*` and
`meshers/cubes/*`.

*Round 1.* The same command prints 83 after the round: the metric left six
ids more under `block_task_single/`, written 06:31–06:32, and the bench of
the prototype left `generators/fjord_16_lanes` and `generators/fjord_16_scalar`
and wrote `generators/fjord_16` again, at 08:07 — though the prototype is
not in the tree. The nine ids the facts of the round hold numbers for have
their last two passes on disk, and none of them is the last run the facts
quote ([5.1](5.1-measure.md#the-facts-against-the-files-on-disk),
[5.2](5.2-fjord-column.md#the-ab)).

### Checks of round 1

Read-only, by the scribe; none of them builds or measures. They are written
out where they are used: the commits and the saved samples in
[5.1](5.1-measure.md#commands), the patch of the prototype, its fit to the
tree, the comparison of the symbol tables and the saved outputs of the
scenario's steps in [5.2](5.2-fjord-column.md#commands). For the second
reading of the notes, on 2026-12-25 after 09:25, the scribe ran besides:

```sh
git rev-parse --abbrev-ref HEAD; git rev-parse --short HEAD; git status --short
# poc_new_math_formula · f605c77f
#  M research/PLAN.md   M research/README.md   M research/rd05-new-math/README.md
# ?? research/rd05-new-math/5.1-measure.md   ?? research/rd05-new-math/5.2-fjord-column.md
git ls-remote origin poc_new_math_formula                 # ce1bcc919722… refs/heads/poc_new_math_formula
git rev-list --left-right --count origin/poc_new_math_formula...HEAD   # 0 1
git stash list | wc -l                                    # 0
grep -rn -i 'acceptance threshold' research rust/docs      # where the rule is quoted; no value
sed -n '11,16p;29,40p' rust/voxel-core/src/engine/thread_count.rs
sed -n '224,237p' rust/docs/RELEASE_GATE.md
sed -n '459,470p' rust/docs/COAST_BENCH.md
sed -n '352,364p' rust/demo/tools/stream_probe.gd
sed -n '437,448p' rust/voxel-core/src/meshers/builtin.rs
find rust/target/criterion -path '*/new/estimates.json' | wc -l               # 83
```

### Checks of round 2

Read-only, by the scribe, on 2026-12-25 at and after 15:29; none of them
builds, runs or measures. What the two notes of the round checked is under
[5.2](5.2-fjord-column.md#round-2-commands) and
[5.3](5.3-transitions.md#round-2-commands). *After the history rewrite:*
these commands ran in the working copy of before it, and they name its
SHAs, which are not objects of the clone (`git cat-file -t c3e2d672` says
"Not a valid object name"); the table under
[The synchronisation after the history rewrite](#the-synchronisation-after-the-history-rewrite)
says what they name now, and the binaries they list stayed in that copy.
In the clone the last block below prints `same` for the rows the
synchronisation did not re-run and `differs` for those it did, at 16:57
to 16:58. For this revision the scribe ran:

```sh
git log --format='%H %ad %s' --date=iso -12            # c3e2d672… 15:20:56 … cc6bc5c1… 10:21:11 Merge master …
git status --short                                       # nothing, before this revision
git ls-remote origin poc_new_math_formula                # c3e2d67221f7… refs/heads/poc_new_math_formula
git rev-list --left-right --count origin/poc_new_math_formula...HEAD   # 0 0
git stash list | wc -l                                   # 0
git log -1 --format='%H parents: %P' cc6bc5c1            # cc6bc5c1… parents: a020a37f… c1ab835b…
git log --format='%h %ad %s' --date=format:'%m-%d %H:%M:%S' a020a37f..cc6bc5c1^2   # c1ab835b 12-25 02:28:12 … 17f70e45 12-25 01:02:59 …
git diff --name-only cc6bc5c1^1 cc6bc5c1 | wc -l        # 65
git diff --name-only cc6bc5c1^1 cc6bc5c1 | grep -c -E 'generators/|storage/|terrain/|meshers/|stream_probe'   # 0
git show --stat --format= 9316da6a | tail -n 1          # 5 files changed, 944 insertions(+), 53 deletions(-)
git show --stat --format= f7d7d55d | tail -n 1          # 2 files changed, 1089 insertions(+), 18 deletions(-)
git log --format='%h %ad %s' --date=format:'%H:%M:%S' cc6bc5c1..HEAD -- rust   # f7d7d55d 14:44:30 … · 9316da6a 11:56:04 …
ls -la --time-style=full-iso rust/target/release/deps/ | grep -E '_bench-[0-9a-f]{16}$' | awk '{print substr($7,1,8), $9}' | sort
# twelve lines. Six are still the opening's builds of 01:31: 01:31:26 noise_lanes_bench · 01:31:26 transvoxel_bench · 01:31:27 mesh_block_bench
#   · 01:31:27 meshers_bench · 01:31:28 streams_bench · 01:31:34 variable_lod_bench. The other three of the opening's nine are on disk
#   in their later builds only. 10:42:20 generator_bench-fca278c71ac010d7 · 10:42:48 graph_bench-561c5ed7a549536f
#   · 10:44:15 block_task_bench-a8fd7d55878db059   — the base of round 2
# 11:10:14 generator_bench-dc030f3ec4e60705   — the binary that ran the A/B of the column ([5.2](5.2-fjord-column.md#round-2-the-ab-in-one-binary))
# 14:12:10 block_task_bench-f68ddd3ccd1734bf   — the binary of the "after" of the passes ([5.3](5.3-transitions.md#round-2-before-and-after))
# 14:17:40 streams_bench-839bd4618748e613      — the only rows Criterion got after 14:12 outside block_task_single are streams_block_codec's,
#                                               #   written 14:17:54 to 14:17:58 ([5.3](5.3-transitions.md#round-2-before-and-after))
ls -la --time-style=long-iso /tmp/*.log                 # rivenfjord-verify-warm.log alone, 01:07 — the opening's check
stat -c '%y' "$HOME/.local/share/godot/app_userdata/voxel_gdext_smoke_test/logs/godot.log"   # 2026-12-25 15:28:49
tail -n 1 "$HOME/.local/share/godot/app_userdata/voxel_gdext_smoke_test/logs/godot.log"      # === result: 0 failure(s) ===
find rust/target/debug/deps -maxdepth 1 -type f -perm -u+x -newermt '2026-12-25 15:00:00' ! -newermt '2026-12-25 15:30:00' | wc -l   # 70, from 15:21 to 15:26
grep -rn -i 'acceptance threshold' research rust/docs   # where the rule is quoted; no value
ls research/rd05-new-math/survey                        # 16 notes
find rust/target/criterion -path '*/new/estimates.json' | wc -l               # 84
```

The base run against the files, nine of its thirty rows shown; over all
thirty the comparison gives twenty the same — the thirteen of `graph_bench`,
`block_task/single/sphere_16`, the four of `block_task/mt` and the two of
`block_task/parts` — and ten that differ, being later passes:

```python
import json, os, time
run = {  # Criterion's folder of an id -> the facts' triple of the base run, in µs
 'generators/fjord_16': (29.960, 29.965, 29.971), 'generators_parts/fjord_noise_16': (22.844, 22.875, 22.920),
 'graph_single/ground_16': (43.587, 43.611, 43.645), 'graph_threads/1': (3163.4, 3204.2, 3248.0),
 'graph_parts/row_16': (5.7534, 5.7540, 5.7547), 'block_task_single/sphere_16': (40.515, 40.526, 40.537),
 'block_task_mt/1_threads': (971.89, 991.11, 1035.5), 'block_task_parts/gather_16': (14.036, 14.041, 14.046),
 'block_task_single/fjord_16_halo': (20.844, 20.873, 20.913)}
for d, fact in run.items():
    p = f'rust/target/criterion/{d}/new/estimates.json'
    j = json.load(open(p)); e = j['slope'] or j['mean']
    got = (e['confidence_interval']['lower_bound'], e['point_estimate'], e['confidence_interval']['upper_bound'])
    print(d, time.strftime('%H:%M:%S', time.localtime(os.path.getmtime(p))),
          'same' if all(abs(a / 1000 - b) <= max(0.0006, b * 0.0015) for a, b in zip(got, fact)) else 'differs')
# generators/fjord_16 11:24:15 differs · generators_parts/fjord_noise_16 11:24:29 differs · block_task_single/fjord_16_halo 14:17:13 differs
# graph_single/ground_16 10:42:53 same · graph_threads/1 10:43:12 same · graph_parts/row_16 10:43:37 same
# block_task_single/sphere_16 10:44:19 same · block_task_mt/1_threads 10:44:58 same · block_task_parts/gather_16 10:45:22 same
```

### Checks of the second reading (Round 2)

Read-only, by the scribe, on 2026-12-25 after the synchronisation, from
the root of the repository; nothing built, run or measured. They read the
scenario's code, which git ignores, and the journals of its runs, which are
kept beside the repository. Neither is in it: without both on the machine
the two blocks below answer nothing.

```sh
# the constants of the two rules — in the draft, and in the lowered code of the run that was executed
grep -n -E 'const (ADOPT_LANES_BELOW|ADOPT_SCALAR_BELOW|ADOPT_TRANSITION_HINT_BELOW|ADOPT_TRANSITION_FJORD_BELOW|MACHINE_DRIFT|NO_HINT_REGRESSION) = ' .zcode/workflow-drafts/poc-new-math-seed.dwf.ts
# 986:  const ADOPT_LANES_BELOW = 0.8;   987:  const ADOPT_SCALAR_BELOW = 0.85;
# 1568: const ADOPT_TRANSITION_HINT_BELOW = 0.9;   1569: const ADOPT_TRANSITION_FJORD_BELOW = 0.92;
# 1570: const MACHINE_DRIFT = 0.015;   1571: const NO_HINT_REGRESSION = 0.02;
grep -o -E '(ADOPT_LANES_BELOW|ADOPT_SCALAR_BELOW|ADOPT_TRANSITION_HINT_BELOW|ADOPT_TRANSITION_FJORD_BELOW|MACHINE_DRIFT|NO_HINT_REGRESSION) = [0-9.]+' .zcode/workflow-runs/dwfrun-a178b7be-c305-45db-8dec-b17cb38972d1.mjs | sort -u
# the same six values
grep -c -a 'column_4' ../Rivenfjord-before-rewrite/rust/target/release/deps/block_task_bench-a8fd7d55878db059 ../Rivenfjord-before-rewrite/rust/target/release/deps/block_task_bench-f68ddd3ccd1734bf
# block_task_bench-a8fd7d55878db059:0 — the binary of 10:44:15, the base run's;  block_task_bench-f68ddd3ccd1734bf:1 — that of 14:12:10
```

The journals, saved to a file outside the repository and run with
`python3 -I <file>`; what it printed follows each part as a comment:

```python
import datetime, json, re, statistics
E = '../Rivenfjord-backup-2026-12-25/evidence/workflow-journal/'   # beside the repository; not in it
def nodes(name):
    d = json.load(open(E + name, encoding='utf-8'))
    return {str(n['id']): n for n in d['nodes']}
A = nodes('dwfrun-a178b7be-c305-45db-8dec-b17cb38972d1.journal.json')   # the round from 11:15:15
B = nodes('dwfrun-b6c1fc0d-e98e-41c3-b507-6171cf1a56dd.journal.json')   # before it: the merge, the base run, the A/B
def out(ns, nid):
    r = json.loads(ns[nid]['result_json']); return (r.get('stdout') or '') + '\n' + (r.get('stderr') or '')
ROW = r'^([A-Za-z0-9_/]+)[ \t]*(?:\n[ \t]*)?time:\s+\[([\d.]+) (\S+) ([\d.]+) (\S+) ([\d.]+) (\S+)\]'
def rows(ns, nid):
    return {m.group(1): (float(m.group(2)), float(m.group(4)), float(m.group(6))) for m in re.finditer(ROW, out(ns, nid), re.M)}
def med(ns, ids, key):
    return statistics.median(rows(ns, i)[key][1] for i in ids)
# 1. the whole check of the round: exit code and the last lines of its output
r = json.loads(A['10788']['result_json']); print(r['exitCode'], r['stdout'].strip().split('\n')[-4:])
# 0 ['[skip] API dumps and comparison: --with-api not given', '[skip] ThreadSanitizer tests: --with-tsan not given', '[skip] cargo audit: --with-audit not given', 'verify: OK, 12 steps run, 3 skipped']
# 2. the oracle: the six it ran
print(sorted(re.findall(r'^test (\S+) \.\.\. ok$', out(A, '10558'), re.M)))
# six names: one of column_pass, column_lanes_give_the_closure_bits, and four channel_typed_slice* of storage::voxel_buffer
# 3. the A/B: the median of the three passes' estimates, and the last pass's triple — the facts' rows
for key in ('generators/fjord_16', 'generators/fjord_16_scalar', 'generators/fjord_16_lanes', 'generators/simple_noise_16', 'generators/parts/fjord_noise_16'):
    print(key, med(B, ['10234', '10238', '10242'], key), rows(B, '10242')[key])
# generators/fjord_16 30.386 (30.348, 30.357, 30.372) · _scalar 28.03 (28.008, 28.01, 28.012) · _lanes 16.79 (16.8, 16.84, 16.891)
# simple_noise_16 52.737 (52.717, 52.816, 52.958) · fjord_noise_16 22.849 (22.838, 22.849, 22.865)
# 4. K: the three runs after the column and the three after the passes — the facts' rows
P = r'^PROBE (arrival|teleport|flight|back) .*?calm_ms=([\d.]+) worst_ms=([\d.]+) .*? blocks_loaded=(\d+) meshes_built=(\d+) load_usec=(\d+) mesh_usec=(\d+)'
for nid in ('10610', '10612', '10614', '10757', '10759', '10761'):
    print(nid, ' | '.join(f'{m.group(1)} calm {m.group(2)} worst {m.group(3)} {m.group(4)}/{m.group(5)} load {m.group(6)} mesh {m.group(7)}' for m in re.finditer(P, out(A, nid), re.M)))
# 10610 arrival calm 83.7 worst 16.9 1104/432 load 26753 mesh 12188 | teleport calm 82.9 … — the "after" table of 5.2, run by run;
# 10757 arrival calm 100.4 worst 17.3 1104/432 load 31677 mesh 12940 | … — the table of 5.3
# 5. the passes: before and after, the medians — the facts' rows; and the control rows between the two sessions
for key in ('sphere_16_halo', 'sphere_16_halo_lod_hint', 'fjord_16_halo', 'fjord_16_halo_lod_hint'):
    k = 'block_task/single/' + key; print(key, med(A, ['10643', '10647', '10651'], k), med(A, ['10733', '10737', '10741'], k))
for key in ('streams/block_codec/decompress_deserialize_lz4', 'streams/block_codec/serialize_compress_lz4'):
    b = med(A, ['10655', '10659'], key); a = med(A, ['10745', '10749'], key)
    print(key.split('/')[-1], b, a, f'{(1 - a / b) * 100:+.2f} %')
# sphere_16_halo 29.231 29.583 · sphere_16_halo_lod_hint 43.118 33.185 · fjord_16_halo 20.923 19.829 · fjord_16_halo_lod_hint 29.536 26.33
# decompress_deserialize_lz4 … +0.78 % · serialize_compress_lz4 … +0.34 % — the largest move of the control rows: under MACHINE_DRIFT
# 6. the calls of the round in order — time, node, command (B: from 10:15; A: from 11:16, after the replay of the earlier run)
hms = lambda ms: datetime.datetime.fromtimestamp(int(ms) / 1000).strftime('%H:%M:%S')
SKIP = ('10', '/proc/loadavg', 'rev-parse', 'fetch', 'rev-list', 'status', 'diff ', 'grep', 'apply', 'merge', '-s ', 'ls-', '-c mkdir', '--with-godot')
for ns, since in ((B, (10, 15)), (A, (11, 16))):
    t0 = datetime.datetime(2026, 12, 25, *since).timestamp() * 1000
    for n in sorted(ns.values(), key=lambda n: int(n['time_created'])):
        if n['kind'] != 'world-run' or int(n['time_created']) < t0: continue
        a = json.loads(n['input_json'])['args']; argv = a[1] if len(a) > 1 and isinstance(a[1], list) else a[:1]
        cmd = ' '.join(argv)
        if cmd in ('10', '/proc/loadavg') or cmd.startswith(SKIP): continue
        print(f"{hms(n['time_created'])}–{hms(n['time_updated'])} #{n['id']} {cmd[:110]}")
# 10:20:03–10:20:04 #10148 -C rust cargo fmt --all -- --check … 10:21:11–10:21:12 #10158 push origin poc_new_math_formula
# 10:58:00–10:58:25 #10234 … cargo bench … generator_bench -- generators/ … · 10:58:49–10:59:14 #10242 …
# 11:56:04–11:56:06 #10629 push origin poc_new_math_formula … 15:20:56–15:20:58 #10786 push origin poc_new_math_formula
# — the rows of the table under [the scenario in its code](#round-2-the-scenario-in-its-code-and-in-the-journal-of-its-run)
```

### Checks of round 3

Run by the scribe on 2026-12-25 from 22:58 on, read-only, from the root
of the repository, while the round was being recorded: no `cargo`, no
Godot, no script of the repository. **No check of the round counts as passed
by the scribe's hand.** What is under `.zcode/` is ignored by git and is on
this machine alone.

**The tree.**

```sh
for m in dd516cb 8fc8e7b 10c8f1f e86b220; do for f in <the eleven files of the pipeline>; do git diff --quiet "$m^1" "$m" -- "$f" || echo "$m $f"; done; done
# dd516cb rust/voxel-gdext/src/terrain.rs        — the one of the forty-four that a merge changed
git diff --stat dd516cb^1 dd516cb -- rust/voxel-core rust/voxel-gdext rust/demo | tail -n 1   #  58 files changed, 4826 insertions(+), 62 deletions(-)
git diff --stat 8fc8e7b^1 8fc8e7b -- rust/voxel-core rust/voxel-gdext rust/demo | tail -n 1   #  28 files changed, 733 insertions(+), 68 deletions(-)
git diff --stat 10c8f1f^1 10c8f1f -- rust/voxel-core rust/voxel-gdext rust/demo | tail -n 1   #  2 files changed, 28 insertions(+), 5 deletions(-)
git diff --stat e86b220^1 e86b220 -- rust/voxel-core rust/voxel-gdext rust/demo | tail -n 1   #  1 file changed, 57 insertions(+)
git diff dd516cb^1 dd516cb -- rust/voxel-gdext/src/terrain.rs | grep '^@@'                     # @@ -224,13 +224,20 @@ impl PendingRenderSurface {
grep -n 'fn cube_faces\|cube_faces(' rust/voxel-gdext/src/terrain.rs rust/voxel-gdext/src/mine_stream.rs rust/voxel-gdext/src/meshers.rs
# rust/voxel-gdext/src/mine_stream.rs:53:         … cube_faces(&surfaces, 1.) else {
# rust/voxel-gdext/src/meshers.rs:1394:            … cube_faces(&surfaces, collision_pitch)
# rust/voxel-gdext/src/terrain.rs:227:     pub(crate) fn cube_faces(surfaces: &[Self], pitch: f32) -> Option<PackedVector3Array> {
git log --format='%h %ad %p | %s' --date=format:'%Y-%m-%d %H:%M:%S' -26    # the parents and the times of the two tables under The tree
git show --stat --format='%h %ad %s' --date=format:'%H:%M:%S' a71e8a9 69cb0ed af2bd53 1857329 0b06a49 e8e3a00 4f6c0fc eee46da 092f4ca
git rev-list --count HEAD..origin/master            # 0 — nothing of master is outside the branch
git rev-list --count 371572e..cd4acb1              # 4 — the local master, behind the tip that was merged
git rev-parse --abbrev-ref --symbolic-full-name '@{u}'; git rev-list --left-right --count 'HEAD...@{u}'
# origin/poc_new_math_formula
# 0	0   — two columns: nothing to push, nothing to fetch; not fetched   (git prints a tab between)
git reflog show --date=format:'%H:%M:%S' origin/poc_new_math_formula | head -n 12
# 092f4ca …@{22:47:50}: update by push … e8e3a00 …@{20:36:45} … 69cb0ed …@{19:01:18}: update by push
# a71e8a9 …@{18:47:09}: update by push   dd516cb …@{18:22:04}: update by push
git status --short                                  #  M research/rd05-new-math/facts/round-3.md — before this record
git diff --stat -- research/rd05-new-math/facts/round-3.md | tail -n 1   #  1 file changed, 126 insertions(+)
git stash list | wc -l                              # 0
git diff --stat b9c434f HEAD -- rust/scripts/verify.sh | wc -l   # 0 — the script of the check did not change in the round
ls research/rd05-new-math/5.5-uniform-mesh-block.md   # ls: cannot access …: No such file or directory
git log --oneline --all -- research/rd05-new-math/5.5-uniform-mesh-block.md | wc -l   # 0 — no commit on any ref holds the note
```

**The lines the depth of the demo rests on** — those of [5.2](5.2-fjord-column.md#round-3-the-depth-of-the-demo-read-from-the-code),
in its tree and in the tree now — **and the lines the inventory names.**

```sh
P='pub(crate) fn resolve_core_format\|Shared by `VoxelTerrain` and `VoxelLodTerrain`\|format.depths\[ChannelId::Sdf.index()\] = ChannelDepth::Bit32'
git show e8e3a00:rust/voxel-gdext/src/terrain.rs | grep -n "$P"   # 4621: … Shared by …   4622: pub(crate) fn resolve_core_format …   4632: … Bit32;
grep -n "$P" rust/voxel-gdext/src/terrain.rs                       # 4824: …                 4825: …                                  4835: …
grep -n 'format_resource: None\|fn ready\|resolve_core_format' rust/voxel-gdext/src/lod_terrain.rs   # 523, 631, 676
grep -n 'VoxelLodTerrain\|Quality.apply\|add_child(terrain)' rust/demo/world.gd                       # 46, 141, 151
grep -rn 'set_format(\|VoxelFormat\|format_resource' rust/demo --include='*.gd' --include='*.tscn' --include='*.tres' | wc -l   # 0
grep -c -i format rust/demo/quality.gd                             # 0
grep -n DEFAULT_SDF_CHANNEL_DEPTH rust/voxel-core/src/storage/voxel_buffer.rs | head -n 1   # 176: pub const DEFAULT_SDF_CHANNEL_DEPTH: ChannelDepth = ChannelDepth::Bit16;
grep -n 'lod_hint' rust/voxel-core/src/terrain/voxel_terrain_core.rs             # 8170: false · 12155: true · 16954: self.variable_lod.is_some()
git show 8fc8e7b:rust/voxel-core/src/terrain/voxel_terrain_core.rs | grep -n 'lod_hint'   # 8152 · 12137 · 16932 — the inventory's lines
sed -n '487,498p' rust/voxel-core/src/meshers/builtin.rs                 # if !empty_regular_mesh && input.lod_hint && … { for direction in 0..SIDE_COUNT { build_transition_mesh_with_textures(…) } }
sed -n '66,68p' rust/voxel-core/src/terrain/variable_lod_coverage/transitions.rs   # if block.lod_index >= lod_count.saturating_sub(1) { return Self::NONE; }
grep -rn 'meshes_uniform\|loads_uniform' rust/voxel-core/src rust/voxel-gdext/src rust/demo/tools | cut -c1-80   # stream_probe.gd:45 alone — the header that says they are not counted
for k in runner_parked_usec runner_dispatch_usec runner_task_usec queue_max publish_collider_usec publish_free_usec publish_array_usec meshes_uniform loads_uniform; do printf '%s:%s ' $k "$(grep -c -a $k rust/demo/bin/libvoxel_gdext.so)"; done; echo
# runner_parked_usec:1 runner_dispatch_usec:1 runner_task_usec:1 queue_max:1 publish_collider_usec:1 publish_free_usec:1 publish_array_usec:1 meshes_uniform:0 loads_uniform:0
find rust/target/criterion -type f -newermt '2026-12-25 20:34:12' | wc -l   # 0 — nothing measured there after the depth session
ls -la --time-style='+%H:%M:%S' rust/target/release/deps/ | grep -E '(generator|block_task|streams)_bench-[0-9a-f]{16}$' | awk '{print $6, $7}'
# 19:48:29 block_task_bench-f68ddd3ccd1734bf   20:29:00 generator_bench-dc030f3ec4e60705   19:51:03 streams_bench-839bd4618748e613
python3 -I -c "import json; e = json.load(open('rust/target/criterion/generators/fjord_16_b32_lanes/new/estimates.json')); print(e['slope']['confidence_interval']['lower_bound'], e['slope']['point_estimate'], e['slope']['confidence_interval']['upper_bound'])"
# 16159.75517248147 16166.868266423657 16175.195518785116 — 16.160 — 16.167 — 16.175 µs: the facts' last run of that id
```

**What fits the whole check on this machine** — read, not run.

```sh
ls -la --time-style='+%Y-%m-%d %H:%M:%S' rust/demo/bin/libvoxel_gdext.so rust/voxel-gdext/smoke_test/libvoxel_gdext.so
# 15818248   2026-12-25 22:23:29 rust/demo/bin/libvoxel_gdext.so                  — the counters' library, the one the probe ran on
# 369938240  2026-12-25 22:53:49 rust/voxel-gdext/smoke_test/libvoxel_gdext.so    — the debug build the check made
find rust/voxel-core/src rust/voxel-gdext/src rust/demo/tools -type f -newer rust/demo/bin/libvoxel_gdext.so | wc -l   # 0 — no source is newer than the probe's library
find rust/target/debug/deps -maxdepth 1 -type f ! -name '*.d' -newermt '2026-12-25 22:47:48' ! -newermt '2026-12-25 22:56:00' -printf '%TH:%TM:%.2TS\n' | sort | sed -n '1p;$p'
# 22:47:51
# 22:53:49
find rust/target/debug/deps -maxdepth 1 -type f ! -name '*.d' -newermt '2026-12-25 22:47:48' ! -newermt '2026-12-25 22:56:00' | wc -l   # 172
G=~/.local/share/godot/app_userdata/voxel_gdext_smoke_test/logs/godot.log
wc -l < $G; sed -n '3p' $G; tail -n 1 $G; grep -c -a FAIL $G; grep -c -a 'SCRIPT ERROR' $G; grep -c -a '^ERROR' $G
# 38
# === voxel-gdext shutdown failure test (R9) ===
# === result: 0 failure(s) ===
# 0
# 0
# 7
```

**The code of the run against the draft** — the rule's constants, the gate
of the uniform block and the confidences the code reports. The lowered code
of a run is one JSON string in the run's file; it is read here and never
executed.

```sh
python3 -I - <<'PY'
import json
from pathlib import Path
P = ('const R3_', 'if (r3CountersGreen && Number.isFinite(r3UniformShare)', 'confidence: r3ProbeCounters', 'id: "measure-', 'id: "paging-uniform', 'let r3UniformConfirm', 'r3CountersOutcome = "')
for run in ('88984c40-6e2b-4f65-939e-efe293a76ffb', 'bac34e4e-181d-4ef8-89f9-b0714ef03d83'):
    text = Path('.zcode/workflow-runs/dwfrun-%s.mjs' % run).read_text(encoding='utf-8')
    i = text.index('export const payload = ')
    lowered = json.JSONDecoder().raw_decode(text, i + len('export const payload = '))[0]['lowered']
    for n, line in enumerate(lowered.split('\n'), 1):
        if line.strip().startswith(P):
            print('%s %d: %s' % (run[:8], n, line.strip()[:96]))
PY
grep -n 'const R3_\|r3UniformShare >= R3_UNIFORM_SHARE' .zcode/workflow-drafts/poc-new-math-seed.dwf.ts
```

What it printed, set in two columns here — the run that executed,
`88984c40`, its lowered code of 2 543 lines; and `bac34e4e`, the file of
19:07:24, an earlier run of the round whose entry in the file of facts says
the working tree was not clean at the second merge (19:07:26): the same
lines, the constants at the same numbers and the rest five lower.

```
88984c40 1717: const R3_ADOPT_BELOW = 0.9;            1718: const R3_MACHINE_DRIFT = 0.015;
          1719: const R3_NO_REGRESSION = 0.02;        1720: const R3_UNIFORM_SHARE = 0.25;
          1722: const R3_SCRIBE_PERSONA = "Ты — летописец исследования: …   — the persona of the scribe, no constant of the rule
          2218: r3CountersOutcome = "счётчики измерены, изменение в дереве";
          2253: id: "measure-runner-outside-tasks",
          2258: confidence: r3ProbeCounters.every((run) => run.passed) && r3Distortion === "" ? 0.9 : 0.5,
          2262: id: "measure-publication-split",
          2267: confidence: r3ProbeCounters.every((run) => run.passed) ? 0.9 : 0.5,
          2300: let r3UniformConfirm = {
          2310: if (r3CountersGreen && Number.isFinite(r3UniformShare) && r3UniformShare >= R3_UNIFORM_SHARE) {
          2413: id: "paging-uniform-mesh-skip",
bac34e4e 1717–1722: the same five, at the same numbers · 2213 · 2248 · 2253 · 2257 · 2262 · 2295 · 2305 · 2408: the same lines, five lower
the draft  2112: const R3_ADOPT_BELOW = 0.9;          2113: const R3_MACHINE_DRIFT = 0.015;
          2114: const R3_NO_REGRESSION = 0.02;        2115: const R3_UNIFORM_SHARE = 0.25;
          2117: const R3_SCRIBE_PERSONA =
          2779: if (r3CountersGreen && Number.isFinite(r3UniformShare) && r3UniformShare >= R3_UNIFORM_SHARE) {
```

**The medians, the prices and the calm run by run** — every figure of the
round the scribe states on its own, from the raw lines in the file of
facts; the same divisions give the facts of the round:

```sh
python3 -I - <<'PY'
import re, statistics
from pathlib import Path
# The file of facts: three runs of the base of round 3 and three of the counters, their PROBE lines joined by commas.
text = Path('research/rd05-new-math/facts/round-3.md').read_text(encoding='utf-8').split('\n')
PH = ('arrival', 'teleport', 'flight', 'back')
def runs(label):
    out = []
    for line in text:
        m = re.match(r'^### %s, K, прогон (\d) — exit (\d+),' % re.escape(label), line)
        if not m:
            continue
        phases = {}
        for part in line.split(',PROBE ')[1:]:
            phases[part.split()[0]] = dict(re.findall(r'(\w+)=(\S+)', part))
        out.append((int(m.group(1)), int(m.group(2)), phases))
    return sorted(out)
base, cnt = runs('база круга 3'), runs('счётчики круга 3')
v = lambda r, ph, key: float(r[2][ph][key])
med, rng = statistics.median, lambda xs: '%g..%g' % (min(xs), max(xs))
print('1. runs (number, exit): base', [(r[0], r[1]) for r in base], '| counters', [(r[0], r[1]) for r in cnt])
print('2. the base of round 3 on K, medians of three runs — phase | calm_ms | worst_ms | over25 | blocks_loaded | meshes_built | load_usec | mesh_usec')
for ph in PH:
    row = [med(v(r, ph, k) for r in base) for k in ('calm_ms', 'worst_ms', 'over25', 'blocks_loaded', 'meshes_built', 'load_usec', 'mesh_usec')]
    print('   %-8s %s' % (ph, ' | '.join('%g' % x for x in row)))
print('3. the calm of the base, run by run (ms):', ' | '.join('%s %s' % (ph, [v(r, ph, 'calm_ms') for r in base]) for ph in ('arrival', 'teleport', 'back')))
print('   worst_ms %s | frames over 25 ms in the twelve lines: %d' % (rng([v(r, ph, 'worst_ms') for r in base for ph in PH]), sum(int(v(r, ph, 'over25')) for r in base for ph in PH)))
print('4. the price of a block at the arrival, medians of three runs: base -> counters')
price = lambda rr, n, d: med(v(r, 'arrival', n) / v(r, 'arrival', d) for r in rr)
for name, n, d in (('load', 'load_usec', 'blocks_loaded'), ('mesh', 'mesh_usec', 'meshes_built')):
    b, c = price(base, n, d), price(cnt, n, d)
    print('   %-5s %.3f -> %.3f us (%+.2f %%)' % (name, b, c, 100 * (c / b - 1)))
print('5. the counters, medians of three runs — phase | task, parked, dispatch in ms | inside the tasks | queue_max')
for ph in PH:
    t, p, d, q = (med(v(r, ph, k) for r in cnt) for k in ('runner_task_usec', 'runner_parked_usec', 'runner_dispatch_usec', 'queue_max'))
    print('   %-8s %.1f | %.1f | %.1f | %.0f %% | %d' % (ph, t / 1e3, p / 1e3, d / 1e3, 100 * t / (t + p + d), q))
print('6. the publication at the arrival, medians (us): colliders sum / worst | freeing sum / worst | meshes sum / worst')
a = [med(v(r, 'arrival', k) for r in cnt) for k in ('publish_collider_usec_sum', 'publish_collider_usec_max', 'publish_free_usec_sum', 'publish_free_usec_max', 'publish_array_usec_sum', 'publish_array_usec_max')]
print('   %d / %d | %d / %d | %d / %d' % tuple(a))
print('7. the rows of the two bases under `halo`, as the file prints them: the median of each id, and the price of the hint — the row with the hint minus its twin')
heads = [i for i, l in enumerate(text) if l.startswith('## Base of round 3 — block_task_bench')]
for h in heads:
    rows = {}
    for l in text[h:h + 14]:
        m = re.match(r'^- (block_task/single/(\w+)): ([\d.]+) µs', l)
        if m:
            rows[m.group(2)] = float(m.group(3))
    when = re.search(r'_Recorded ([\d-]+ [\d:]+)', text[h + 2])
    print('   %s (%s)' % (text[h][3:], when.group(1)))
    for twin in ('sphere_16_halo', 'fjord_16_halo', 'sphere_r12_halo'):
        print('     %-18s %8.3f   %-22s %8.3f   the hint: %+.3f us' % (twin, rows[twin], twin + '_lod_hint', rows[twin + '_lod_hint'], rows[twin + '_lod_hint'] - rows[twin]))
PY
```

What it printed:

```
1. runs (number, exit): base [(1, 0), (2, 0), (3, 0)] | counters [(1, 0), (2, 0), (3, 0)]
2. the base of round 3 on K, medians of three runs — phase | calm_ms | worst_ms | over25 | blocks_loaded | meshes_built | load_usec | mesh_usec
   arrival  100.4 | 17.2 | 0 | 1104 | 432 | 30977 | 12930
   teleport 83.2 | 17.3 | 0 | 792 | 256 | 22608 | 8264
   flight   0 | 17.6 | 0 | 4992 | 2272 | 182350 | 98096
   back     65.8 | 17.2 | 0 | 72 | 32 | 3194 | 1182
3. the calm of the base, run by run (ms): arrival [84.2, 100.4, 100.4] | teleport [83.2, 99.3, 82.7] | back [65.6, 66.5, 65.8]
   worst_ms 17.1..17.8 | frames over 25 ms in the twelve lines: 0
4. the price of a block at the arrival, medians of three runs: base -> counters
   load  28.059 -> 28.568 us (+1.81 %)
   mesh  29.931 -> 30.065 us (+0.45 %)
5. the counters, medians of three runs — phase | task, parked, dispatch in ms | inside the tasks | queue_max
   arrival  44.7 | 534.9 | 1.1 | 8 % | 1104
   teleport 31.2 | 567.1 | 0.8 | 5 % | 792
   flight   281.9 | 5177.3 | 6.3 | 5 % | 240
   back     4.4 | 577.3 | 0.1 | 1 % | 72
6. the publication at the arrival, medians (us): colliders sum / worst | freeing sum / worst | meshes sum / worst
   6543 / 6284 | 30 / 21 | 6721 / 5272
7. the rows of the two bases under `halo`, as the file prints them: the median of each id, and the price of the hint — the row with the hint minus its twin
   Base of round 3 — block_task_bench, filter `halo`, three runs (medians) (2026-12-25 19:04:56)
     sphere_16_halo       29.607   sphere_16_halo_lod_hint   33.710   the hint: +4.103 us
     fjord_16_halo        20.090   fjord_16_halo_lod_hint   26.634   the hint: +6.544 us
     sphere_r12_halo      20.420   sphere_r12_halo_lod_hint   31.754   the hint: +11.334 us
   Base of round 3 — block_task_bench, filter `halo`, three runs (medians) (2026-12-25 19:51:21)
     sphere_16_halo       29.594   sphere_16_halo_lod_hint   33.456   the hint: +3.862 us
     fjord_16_halo        19.838   fjord_16_halo_lod_hint   26.357   the hint: +6.519 us
     sphere_r12_halo      20.178   sphere_r12_halo_lod_hint   31.450   the hint: +11.272 us
```

**The second reading** — 2026-12-25 after 23:40 and 2026-12-26 to 00:10,
read-only, from the same root; nothing of the repository was run. The
checks of [5.4](5.4-counters.md#commands) are written there — the bound
before the calm, the five tests, the lines of the probe, the model IO logs
of the client; these are the ones of this note.

*The lines of the draft, then and now.* The rule's section and the
introduction of the file of facts cite the draft as it stood at 19:01,
when the rule was committed. The file of the draft was written again at
19:08:41, and the lowered code of the run that executed differs from that
of the run of 19:07:24 by five lines alone: the marking and the committing
of the file of facts before the second merge of master, in the section
*2b*, which stands between the rule's push and the base of the round —
`:2423-2508` of the draft, 86 lines with the blank line after it. So the
lines up to the rule's push did not move, and from the base of the round
on every line is 86 lower.

```sh
ls -la --time-style=full-iso .zcode/workflow-drafts/poc-new-math-seed.dwf.ts .zcode/workflow-runs/dwfrun-*.mjs | awk '{print $6, substr($7,1,8), $5, $9}'
# 2026-12-25 17:32:58 182663 …dwfrun-a178b7be….mjs — lowered before the round began; no `R3_` constant in it
# 2026-12-25 19:07:24 282783 …dwfrun-bac34e4e….mjs
# 2026-12-25 19:08:41 249497 poc-new-math-seed.dwf.ts
# 2026-12-25 19:08:52 283659 …dwfrun-88984c40….mjs — the run that executed
python3 -I - <<'PY'
import difflib, json, re
from pathlib import Path
def lowered(run):
    text = Path('.zcode/workflow-runs/dwfrun-%s.mjs' % run).read_text(encoding='utf-8')
    i = text.index('export const payload = ')
    return json.JSONDecoder().raw_decode(text, i + len('export const payload = '))[0]['lowered'].split('\n')
a, b = lowered('bac34e4e-181d-4ef8-89f9-b0714ef03d83'), lowered('88984c40-6e2b-4f65-939e-efe293a76ffb')
norm = lambda ls: [re.sub(r'world-read#\d+', 'world-read#N', l) for l in ls]
raw = [l for l in difflib.unified_diff(a, b, lineterm='', n=0) if l[:1] in '+-' and l[:3] not in ('+++', '---')]
d = [l for l in difflib.unified_diff(norm(a), norm(b), lineterm='', n=0) if l[:1] in '+-' and l[:3] not in ('+++', '---')]
print('lines of the lowered code: %d in the run of 19:07:24, %d in the run that executed' % (len(a), len(b)))
print('as the files stand: %d lines differ; with the counter of every world-read set equal: %d taken out, %d put in' % (len(raw), sum(l[0] == '-' for l in d), sum(l[0] == '+' for l in d)))
for l in d:
    print('  ', re.sub(r'\s+', ' ', l.strip())[:110])
draft = Path('.zcode/workflow-drafts/poc-new-math-seed.dwf.ts').read_text(encoding='utf-8').split('\n')
print('the draft: %d lines' % len(draft))
for old, new in ((2423, 2509), (2426, 2512), (2487, 2572), (2569, 2655), (2573, 2659), (2580, 2666), (2601, 2687), (2693, 2779), (2742, 2828), (2777, 2863), (2786, 2872), (2843, 2929), (2861, 2947)):
    print('   %d -> %d: %s' % (old, new, draft[new - 1].strip()[:84]))
PY
```

What the python printed — the `ls` prints the runs of the day in no order,
and its four lines are given as comments in the block:

```
lines of the lowered code: 2538 in the run of 19:07:24, 2543 in the run that executed
as the files stand: 57 lines differ; with the counter of every world-read set equal: 0 taken out, 5 put in
   + // Строки, которые предыдущий запуск успел дописать в файл фактов, — измерены на дереве до этого слияния:
   + // пометить, откуда они, и зафиксировать, иначе слияние не найдёт чистого дерева.
   + await appendFacts("Where the rows above come from", "The sections before this note, when there are any, were
   + await commitPaths("R&D 5: keep the rows measured before master came the second time", [FACTS]);
   + await __host.worldRead("hole#dd6b3303/world-read#N", "run", ["git", ["push", "origin", BRANCH]]);
the draft: 3041 lines
   2423 -> 2509: // ---------- 3. База круга ----------
   2426 -> 2512: const r3TaskBase = await benchSeriesFixed("block_task_bench", "halo", 3);
   2487 -> 2572: r3DepthAb = [...(await benchSeriesFixed("generator_bench", "fjord_16", 3)), ...(awai
   2569 -> 2655: if (r3CountersGreen) {
   2573 -> 2659: const r3LoadBase = perBlock(r3ProbeBase, "arrival", "load_usec", "blocks_loaded");
   2580 -> 2666: if (!r3CountersProbe.built || r3ProbeCounters.filter((run) => run.passed).length < 3
   2601 -> 2687: } else if (r3CountersGreen) {
   2693 -> 2779: if (r3CountersGreen && Number.isFinite(r3UniformShare) && r3UniformShare >= R3_UNIFO
   2742 -> 2828: if (r3UniformGreen) {
   2777 -> 2863: if (r3UniformConfirm.verdict === "rework" && r3UniformConfirm.objections.length > 0)
   2786 -> 2872: if (r3UniformAdopted) {
   2843 -> 2929: const r3Verify = await world.run("rust/scripts/verify.sh", ["--with-godot"], { timeo
   2861 -> 2947: `4. ${STUDY_DIR}/README.md — Method: правило круга 3 записано до измерений (раздел у
```

For a reader following a citation of the draft made before 19:08:41:

| Cited as, in the rule's section or in the file of facts | In the draft of 19:08:41 | What stands there |
| --- | --- | --- |
| `:2423-2425` | `:2509-2511` | the base of the round: its comment and its phase |
| `:2426-2432` | `:2512-2518` | the base: two bench sessions and the probe on K, written to the file of facts |
| `:2487` | `:2572-2574` | the Fjord column at two depths |
| `:2569-2576` | `:2655-2662` | the counters on K, three runs, and the two prices against the base |
| `:2580` | `:2666` | the test that fewer than three runs of K passed |
| `:2601-2609` | `:2687-2695` | the change is taken out when they did |
| `:2742-2756` | `:2828-2842` | the uniform mesh block: before and after on the bench, after on K |
| `:2777-2791` | `:2863-2877` | the confirmer's *rework* sends the engineer back; *drop* goes on |
| `:2842-2847` | `:2928-2933` | the whole check, and its entry in the file of facts |
| `:2861` | `:2947` | the closing task's *do not rewrite the rule's section* |

**What is not verified:** that nothing else changed in the draft between
19:01 and 19:07:24. The draft as it stood at 19:01 is on no file of the
machine — the run file before those two is of 17:32:58 and holds no round
3 — so the table rests on this: the shift is 86 for every one of thirteen
citations spread over `:2423-2861`, and each new line holds what its
citation says. The lines the rule's section cites up to the rule's push
did not move: `:991-996`, `:1591-1614`, `:2112-2115`, `:2146`,
`:2210-2211`, `:2222-2224`, `:2292-2301`, `:2419-2421`.

*The price of a loaded block, run by run* — the base's own spread, for the
first question under [the owner's questions after the second
reading](#the-owners-questions-after-the-second-reading-of-round-3):

```sh
python3 -I - <<'PY'
import re
from pathlib import Path
text = Path('research/rd05-new-math/facts/round-3.md').read_text(encoding='utf-8').split('\n')
def runs(label):
    out = []
    for line in text:
        m = re.match(r'^### %s, K, прогон (\d) — exit (\d+),' % re.escape(label), line)
        if m:
            phases = {part.split()[0]: dict(re.findall(r'(\w+)=(\S+)', part)) for part in line.split(',PROBE ')[1:]}
            out.append((int(m.group(1)), phases))
    return sorted(out)
for name, label in (('base', 'база круга 3'), ('counters', 'счётчики круга 3')):
    for n, p in runs(label):
        a = p['arrival']
        print('%-8s run %d  %s/%s = %.3f us a loaded block' % (name, n, a['load_usec'], a['blocks_loaded'], int(a['load_usec']) / int(a['blocks_loaded'])))
PY
```

```
base     run 1  23046/1104 = 20.875 us a loaded block
base     run 2  30977/1104 = 28.059 us a loaded block
base     run 3  31279/1104 = 28.332 us a loaded block
counters run 1  23842/1104 = 21.596 us a loaded block
counters run 2  31539/1104 = 28.568 us a loaded block
counters run 3  31712/1104 = 28.725 us a loaded block
```

### The synchronisation after the history rewrite

Written on 2026-12-25 at and after 17:00, by the assistant and directly — no
workflow ran: the run of round 2 was stopped at 16:22 for this, and nothing
of it was resumed. The first item is the owner's account; each of the
others is what was read, carried or run on this machine, and says which.

**The rewrite, by the owner's word.** The history was rewritten on the
main machine: the 4 961 commits inherited from Godot Voxel were removed,
and every commit of Rivenfjord was kept under a new SHA. What he named for
this branch was found as named — `29b97264…` at `poc_new_math_formula`,
`371572e3…` at `master`.

**The fourteen commits, before and after — read.** Paired by subject,
fourteen to fourteen, each pair with the same author date. The master the
merge took has the same tree on both sides. Eleven patches have the same
patch-id. Three differ — the first commit of the branch, the record of
round 1 and the record of the column — in one way only: the rewrite took
the local paths out of three notes, the checkout of the upstream becoming
`$GODOT_VOXEL` and the repository's own path becoming relative. Of the
1 747 entries of the two tips, those three notes differ and nothing else;
every file under `rust/` is the same blob. The notes cite the SHAs from
before the rewrite — fifteen of them, in six notes, 194 times. They were
left as written. This table is what they name now.

| Before the rewrite | After it | What it is |
| --- | --- | --- |
| `ce1bcc91` | `4f96ecc3` | Open R&D 5: measure the baseline, survey the engine and screen hypotheses for more voxels per frame |
| `f605c77f` | `d53929e5` | time the worker's tasks, count blocks on the PROBE line and bench blocks with transition faces |
| `a020a37f` | `bb076313` | record round 1 — the measure and the Fjord column prototype |
| `cc6bc5c1` | `b2aa307d` | Merge master into poc_new_math_formula |
| `331bef93` | `86807515` | inventory what master brought before round 2 |
| `9316da6a` | `c1d6e2f9` | fill a Fjord block by column, дорожки (C) by default |
| `2bb48e4f` | `49344e96` | survey how commercial destructible voxel games pay for their frame |
| `21621fd4` | `fee72493` | survey cheaper representations of a voxel field |
| `1d3a51d2` | `e7ce79d4` | survey the craft of fast voxel kernels on a CPU |
| `be47253d` | `ad0f5345` | survey open-source voxel engines and their performance work |
| `7d791365` | `1783ad4d` | survey how engines organise work across frames, and index the five engine studies |
| `cbf9eab6` | `60c5815a` | record the Fjord column of round 2 |
| `f7d7d55d` | `6fac3774` | return before the transition passes of a block without a regular mesh and inline its sampler |
| `c3e2d672` | `29b97264` | record the transition passes of round 2 |
| `c1ab835b` | `f0c768e` | the master the merge took, base of the fourteen |

**Nothing to carry as a commit — read.** The tip of the old working copy
was the tip the remote had, `c3e2d672…` by its old name. Nothing was
format-patched, applied or cherry-picked, and no merge of ours was there to
audit.

**The five documents the stopped run had not committed — carried.** This
diary's *After round 2* and *Checks of round 2*, the closing sections of
[5.2](5.2-fjord-column.md) and [5.3](5.3-transitions.md), and the two rows
of `research/README.md` and `research/PLAN.md`: 605 lines added, 43
removed, now in `567acceb…`. Four are byte for byte what the old working
copy held. The fifth, `5.2`, has a scrubbed line within its context, so it
was merged three ways outside any repository — the fresh file, the old
tip, the old working file — without a conflict; it differs from the old
working file in the ten lines of the scrub and in nothing else. The saved
patch, tried on a copy of the fresh files, applies as it is and gives the
same five files. Nothing was untracked in the old copy. Of what git
ignores, there came Criterion's saved estimates (84 ids) and `.zcode/`
with the drafts of the workflow scripts and the reverted patch of the
column; the build cache did not, and the clone built from nothing. The
old working copy stays beside the clone as it was, with the history from
before the rewrite, read from and nothing more: after the synchronisation
its entries, its uncommitted patch, its `HEAD` and its refs were compared
with the full copy of it and are the same. That copy, the bundle of its six
refs and the evidence of this section are kept on this machine — the last
two under `../Rivenfjord-backup-2026-12-25/evidence/`: `verify-cold.log`,
the log of the check from a cold build, 11 528 lines, from 16:42:52 to
16:54:21 on `29b97264…`; `step8/`, the logs of the three runs of the probe
and of the two benches; and `workflow-journal/`, the journals of the two
runs, which the second reading of round 2 read
([the scenario in its code](#round-2-the-scenario-in-its-code-and-in-the-journal-of-its-run)).
The scribe read the log's head and tail; it ran nothing there.

**Checked in the fresh clone — run.**

- The tip `29b97264…` on the branch and `371572e3…` on `master`; 759
  commits on the branch back to its root at that tip, fifteen merges among
  them; the sixteen SHAs of the old history tried — the fourteen, and the
  two masters of the old copy — are not objects of the clone.
- The working tree against the old copy, by content: of 1 746 entries, the
  three scrubbed notes differ and nothing else.
- The whole check from a cold build, and this time with its log kept:
  `verify: OK, 12 steps run, 3 skipped`, from 16:42:52 to 16:54:21, the
  twenty-one checks of the smoke driver all run, no `FAIL` and no
  `SCRIPT ERROR`. The three skipped are the API dumps, ThreadSanitizer and
  `cargo audit`, as in both rounds.
- The probe on K, three runs at 16:56 — `--budget=0 --threads=1
  --edit`, one CPU on two cores, the release library the check built:

| Run | arrival | teleport | flight | step back | worst frame | over 18 / 25 ms | worst publication, arrival / any | loaded / built | `load_usec` / `mesh_usec` of arrival |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 100.6 ms | 83.0 ms | 0.0 ms | 66.9 ms | 17.5 ms | 0 / 0 | 7 954 / 8 912 µs | 1 104 / 432 | 31 029 / 12 900 |
| 2 | 100.4 ms | 82.6 ms | 0.0 ms | 66.7 ms | 17.4 ms | 0 / 0 | 7 959 / 8 673 µs | 1 104 / 432 | 30 662 / 12 523 |
| 3 | 100.4 ms | 82.6 ms | 0.0 ms | 66.3 ms | 17.4 ms | 0 / 0 | 7 942 / 8 895 µs | 1 104 / 432 | 31 768 / 12 549 |

  Each of the ten edits was seen in 2 frames, in 32.0–33.8 ms;
  `resident_mesh_bytes` 7 785 728 in each arrival; no `SCRIPT ERROR` and no
  `ERROR` line. They are the rows of the base as round 2 left them
  ([5.3](5.3-transitions.md#round-2-the-probe-of-k), item 3): the arrival
  at six frames, the teleport at five, the step back at four.

- The benches at 16:57–16:58, against the last rows of the old copy that
  Criterion had saved — `--warm-up-time 1 --measurement-time 3`, the
  filters `fjord_16` and `halo`:

| id | µs | change |
| --- | --- | --- |
| `generators/fjord_16`, arm A | 30.354 | −0.07 % |
| `generators/fjord_16_scalar`, arm B | 28.034 | −0.04 % |
| `generators/fjord_16_lanes`, the default | 16.804 | −0.08 % |
| `block_task/single/sphere_16_halo` | 29.477 | +0.24 % |
| `block_task/single/sphere_16_halo_lod_hint` | 33.312 | +0.56 % |
| `block_task/single/sphere_r12_halo` | 20.261 | +0.21 % |
| `block_task/single/sphere_r12_halo_lod_hint` | 31.379 | −0.11 % |
| `block_task/single/fjord_16_halo` | 19.959 | +0.95 % |
| `block_task/single/fjord_16_halo_lod_hint` | 26.499 | +0.38 % |
| `block_task/single/fjord_16_dense_halo` | 9.942 | +0.77 % |
| `block_task/single/fjord_16_dense_halo_lod_hint` | 9.928 | +0.66 % |

  Criterion's word for each is no change, or a change within its threshold
  of noise. A re-run overwrites the rows it measures; the rows as the old
  copy left them are in the full copy of it.

**Not done here.** The API dumps, ThreadSanitizer and `cargo audit`, not
asked for by a flag, as in both rounds; the render bench and the weak
devices; and master was not merged.

**Afterwards, by the owner's choice.** A workflow takes the directory of
its session as its workspace, and the session that had made the clone had
been opened in the old working copy, from which no workflow could reach the
clone. So at 17:20 the two directories were renamed: the clone took the
repository's name, and the copy from before the rewrite became
`Rivenfjord-before-rewrite` beside it, its content untouched. What these
notes call the clone is the repository as it is worked in now.

**What round 3 starts from.** `master` is eight commits beyond what the
branch holds — 180 files, 11 433 lines added and 299 removed, three of the
files being ones the branch changed too since the merge: `research/PLAN.md`,
`research/README.md` and `rust/voxel-gdext/src/terrain.rs`. The subjects,
oldest first: mine frames displayed and the Android GPU's waits; three
flooded mine levels and water falling through cut rock; Jolt replayed
through a committed mine impact; tile collision and mine water updates
consolidated; cave water through cuts, eviction and restart; an evicted
Rift region recovered across two Jolt restarts; miner footing and cart
clearance through streamed collapses; the Godot Voxel import documented and
historical benchmark references reconnected. The merge of it is the first
step of the round, as before the second, then the inventory of what it
brought. The candidates are those of [the five studies](survey/engines.md#candidates-for-the-next-round),
and what the two rounds left open is under [After round 2](#after-round-2).
