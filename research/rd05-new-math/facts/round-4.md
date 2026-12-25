# Round 4 · The file of facts

_Opened on 2026-12-26, before the first measurement of round 4 — the
scenario's word, with what the scribe checked itself under the rule in
the README — on the tree at `d837e1a`. The introduction is the scribe's,
written from the task the scenario gave it and from the scenario's
draft; nothing was built or run for it. At `d837e1a` the probe prints no
`TRACE` and no `sweep` line, so the ladder line and the trace line are
described below as the scenario asked for them, not from code that
exists. Every entry after the introduction is the scenario's._

## What this file holds

The rule of the round is in the
[README](../README.md#the-rule-of-round-4-written-before-measuring); its
fifth point puts here every number a decision rests on. The scenario
appends an entry itself, by its own code and through no model: a heading,
the line `_Recorded <time> from the output of the commands._`, and the
text (`appendFactsR4`, the draft
`.zcode/workflow-drafts/poc-new-math-seed.dwf.ts:3210-3221`, which git
ignores and which is on this machine alone; the line numbers here are the
draft's as it stood at 00:48:39 of 2026-12-26 — it changed twice while
this introduction was written; the lowered code of the run,
`dwfrun-c77f9b39…` under `.zcode/workflow-runs/`, holds the same round
at `:2540-3154` and this appender at `:2591`). The first half of the
round leaves these entries:

- **A merge of master** — the commits that were waiting, the outcome and
  the files changed under the paths the round measures (`:3533-3538`);
  after it, if any changed, the scout's words on them — its words, not a
  measurement (`:3547`).
- **The owner's word** that opened the strand of the physics, as the
  scenario quotes it (`:3556-3560`).
- **The library of a probe** — the HEAD the library was built from, with
  the working tree as it stood when the build began (`:3284-3285`). As in
  round 3: a change not yet committed is in the library and not in that
  HEAD. Two are planned, the base and the instruments (`:3565`, `:3632`).
- **A probe session on K, raw lines** — three runs; for each a heading
  `### <label> — exit <code>`, the label `<tag>, K, прогон <run>` with
  the tag `base` or `instruments` (`:3291`), and its lines as printed.
  **The base**: four phase lines and ten `PROBE edit` lines
  (`:2222-2224`, `:3567`). **With the instruments**: the same, and after
  them one `PROBE sweep` line for each of the ten steps (`:3653-3656`).
  Neither copies the `PROBE build=…` line
  (`rust/demo/tools/stream_probe.gd:157`) nor an `ERROR` line, and
  neither names the flags of its run: they are under *The flags* below,
  the same for every run of a session. `exit` is the status of the
  process, not the scenario's verdict: a run passes when it is 0, the
  lines are all there and the output has neither `SCRIPT ERROR` nor
  `ERROR` (`:3261-3266`).
- **The ladder and the capacity** — a line to a step, then the capacity
  of each run, its median over three and the samples a frame (`:3657`).
  These are the scenario's arithmetic over the raw lines
  (`sweepTableR4`, `capacityLinesR4`, `:3355-3391`), not text a command
  printed.
- **The instrument against the base** — the verdict of the rule's first
  point, and the list of the trace files (`:3658-3661`).
- **When the runs with the instruments do not pass** — the end of each
  run's output, and the instruments taken out (`:3665-3673`).

**Not in the file, by the draft as it stands:** the outcome of the whole
check with the tree and the flags, which the fifth point asks for — no
code of round 4 runs the whole check yet (the draft's round 4 ends with
the record of its first half, `:3791-3875`); a criterion line — no bench
runs after `:3034`; the lines of an attempt that was repeated after a
repair, and its traces, overwritten by the next (`:3289`,
`:3633-3645`). In round 3 the same appender left the lines of one run on
one line, joined by commas ([`round-3.md`](round-3.md); `:3210-3221` as
`:2131-2142`): read the lines of this file by their `PROBE`, whether or
not they are so joined.

## How to read a PROBE line

**The four phase lines and the ten edit lines** are read as in round 3:
[How to read a PROBE line](round-3.md#how-to-read-a-probe-line), field by
field. At `d837e1a` the header of the script is
`rust/demo/tools/stream_probe.gd:2-72`; the phase line is printed at
`:402` and the edit line at `:414`, each with its fields in the order
printed. The ten fields the counters of round 3 added to the right of
`mesh_usec`, which the introduction of round 3 left to that header:

| Field | What it is | The header |
| --- | --- | --- |
| `runner_parked_usec` | the time the threads of the pool spent in the phase waiting for work, counted as it grows | `:29-31` |
| `runner_dispatch_usec` | their time in the loop of a worker outside a task: taking one from the queue and accounting for its end | `:31-33` |
| `runner_task_usec` | their time inside the tasks of every kind | `:33-34` |
| `queue_max` | the most tasks that waited at once in the queue of the pool in the phase; the worst update's is kept | `:34-35`, `:297` |
| `publish_collider_usec_sum`, `publish_collider_usec_max` | the shapes of collision made and updated: over the updates of the phase, and the worst of them | `:36-39` |
| `publish_free_usec_sum`, `publish_free_usec_max` | the meshes and the buffers dropped of the blocks that go | `:39-41` |
| `publish_array_usec_sum`, `publish_array_usec_max` | the meshes assembled and uploaded, their surfaces and their `ArrayMesh` | `:41-42` |

What the publication spent on none of the three is the rest of
`publish_usec_sum` (`:42-44`). The three sums are the differences between
the start and the end of the phase (`:398-400`).

**A ladder line**, `PROBE sweep speed=<s>`: the same fields, in the same
order, as `flight` (the scenario's task to the engineer, `:3589-3590`).
`speed` is the multiplier of the viewer's step a frame; the step is 4
blocks along -Z (`rust/demo/tools/stream_probe.gd:76`), and the counters
of the line cover the step's flight of 300 frames (`:79`; the draft,
`:3140`). Every step starts from a calm terrain at one point, `HOME +
(0, 0, 8000)` (`:3589`). `calm_ms` is the tail after the last frame of
motion — the time to calm counted from that frame, as `_report` counts
it for a flight (`:380-381`); in the six standing `flight` lines of
round 3 it was `0.0`. `over25` is the number of the step's frames longer
than 25 ms (`:262`). By the second point of the rule a step holds when
`over25` is 0 and `calm_ms` is at most 50, and the capacity is the
largest step up to which every step holds (`sweepHoldsR4`,
`capacityR4`, `:3323-3337`).

**A trace line.** One file to a run with the instruments,
`facts/round-4/trace-K-<tag>-<run>.txt` (`:3289`; the tag of the round's
runs is `instruments`), written only while `--trace=<file>` is given;
opened at the start of the probe and closed before it exits, an older
file overwritten (`:3588`). One line to a frame:
`TRACE <phase> f=<n> dt_us=… main_us=… …`, every value a whole number
(`:3583-3584`). The fields, as the scenario's task names them and their
sources (`:3585-3587`):

| Field | What it is | Its source |
| --- | --- | --- |
| `<phase>` | `arrival`, `teleport` and `back` — every frame of the phase; `flight` — every tenth frame; `sweep<speed>` — every tenth frame of the step, `speed` written as the step's `PROBE sweep` line writes it | — |
| `f` | the number of the frame from the start of the phase, from 1 | — |
| `dt_us` | the time from the previous frame of the phase; 0 in the first | — |
| `main_us`, `physics_us` | the time of the main thread in `process` and in `physics` — of the previous frame | `Performance.TIME_PROCESS`, `Performance.TIME_PHYSICS_PROCESS` |
| `pending` | how many tasks stand and run in the pool | `VoxelEngine.get_pending_count()` |
| `loaded`, `meshed` | how many blocks have been loaded and meshes built since the terrain began | `blocks_loaded`, `meshes_built` of the terrain's statistics |
| `task_us`, `parked_us`, `dispatch_us` | the work of the threads of the pool in tasks, in waiting and in the loop of the runner | `runner_task_usec`, `runner_parked_usec`, `runner_dispatch_usec` |
| `publish_us` | what the last update spent on publishing | `time_process_update_responses` |
| `collider_us`, `array_us` | its part on the colliders and on the meshes | `publish_collider_usec`, `publish_array_usec` |
| `queue_max` | the most tasks that stood in the queue since the update began | `queue_max` |

**Both descriptions of the new lines are the scenario's word, not code
the scribe read.** The instruments are built after this file is opened,
and the engineer is asked to describe both flags and the `TRACE` line in
the header of the script (`:3591`): read there, in the commit the
library was built from, what was built, and check a line against the
table above before counting on it.

**What the rule reads from the lines.** By the second point: `over25` and
`calm_ms` of each `PROBE sweep` line, and `blocks_loaded` on the step of
the capacity. By the first: `load_usec / blocks_loaded` and `mesh_usec /
meshes_built` at the arrival and at the teleport, and `calm_ms` of the
four phases, each a median of three runs against the base's
(`judgeInstrumentR4`, `:3394-3415`). The third point's reading on K — the
time to calm of the phases and the frames of the edits — has no code yet
(the draft's round 4 ends at `:3875` with the next part unwritten).

## The flags the numbers were taken with

**The probe on K**, three runs to a session (`releaseAndProbeKR4`,
`:3277-3294`):

- **The base**: `--budget=0 --threads=1 --edit` (`:3565`).
- **With the instruments**: the same, and `--trace=<file>` —
  `facts/round-4/trace-K-instruments-<run>.txt`, one to a run — and
  `--sweep=1,2,2.5,3,4,5,6,8,10,12` (`:3225`, `:3141`, `:3632`). Without
  the two flags the probe is to go the way it went before (the scenario's
  task to the engineer, `:3582`).

Both under `--max-fps 60`, on one CPU on two cores — `CPUQuota=100%`,
`MemoryMax=2G`, `taskset -c 0-1` — with the profile `low`. The command as
the draft runs it (`:3226-3258`), from the root of the repository, after
the library is built and installed (`:3278-3283`):

```sh
env XDG_DATA_HOME=<a private data folder> timeout 240 systemd-run --user --scope --quiet \
    -p CPUQuota=100% -p MemoryMax=2G taskset -c 0-1 \
    godot --headless --max-fps 60 --path rust/demo \
    --script tools/stream_probe.gd -- --budget=0 --threads=1 --edit \
    --trace=<the root of the repository>/research/rd05-new-math/facts/round-4/trace-K-instruments-<run>.txt \
    --sweep=1,2,2.5,3,4,5,6,8,10,12
```

without the last two lines for the base. It is the command of round 3
(`:2155-2187`) with the two flags of the instruments.

- **The profile is not a flag, and the budget in milliseconds stays**, as
  the introduction of round 3 has it
  ([there](round-3.md#the-flags-the-numbers-were-taken-with)): this
  command has neither `--profile` nor `--budget-msec` (`:3226-3258`),
  and what a run had is in the `profile=`, `budget=` and `budget_msec=`
  of each of its lines — every line of round 3 says `profile=low`. The
  scribe of round 4 did not read again the lines of the guides and of
  the script that round 3 cites for it.
- **K is an emulation**: one CPU on two cores, given to a Godot that
  renders nothing — the introduction of round 3 again.
- **No bench in the first half**: the draft calls none after `:3034`, so
  the flags of a bench session are not written here yet.
