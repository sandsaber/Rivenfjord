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

## Master merged at the opening of round 4

_Recorded 2026-12-26 01:00:39 from the output of the commands._

Commits of master that were waiting:
118c8d8 12-26 00:45 Measure moving loads and release a damaged bridge on bearing failure
2279646 12-25 23:41 Track castle contact revisions and preserve untouched bearings across cuts
ca44614 12-25 23:06 Track support changes across repeated cuts and world recovery
0419a52 12-25 22:49 Share structural support queries across the mine, citadel and harbour rooms
5d0a1ed 12-25 22:32 Track repeat blockages and reuse validated mine chunks on reload
a7a2122 12-25 22:17 Release rotating beams from cut supports and restore a flooded mine jam
786912c 12-25 22:04 Couple floating timber to mine water and restore a jam before it breaks
d0b9c94 12-25 21:43 Flood the Rust mine and restore moving water during a roof collapse
db2d0b8 12-25 21:19 Drop unsupported mine roofs in Free Dig and resume a fall after restart
51bfabc 12-25 21:05 Save Free Dig snapshots in the background and verify interrupted writes
7801ebb 12-25 20:43 Aim and persist free-form voxel cuts in the Rust mine

Outcome: влито 11 коммитов master. HEAD after it: 2962a644.

Files under the paths the round measures, changed between 33aba9fd and 2962a644:
- none

## The owner's word that opened the strand of physics

_Recorded 2026-12-26 01:00:39 from the output of the commands._

On 2026-12-26, after the first half of round 4 had begun, the owner wrote: «обрати внимания пожалуйста еще на физику, она как часть разрушения, взаимодействия и этого всего прочего, тоже должна быть быстрой, многопоточной». The physics of destruction and interaction — fast and multithreaded — is part of what the study is to find. Its strand begins with two readings, of the threads of a cut and of the measures that exist; its rule is written before its first measurement.

## The library of the probe — base

_Recorded 2026-12-26 01:02:58 from the output of the commands._

Built from 2962a644224d2342d3628c2d2c608d34aaf17ccc, with the working tree as it stood when the build began.

## Base of round 4 — the probe on K, three runs, raw lines

_Recorded 2026-12-26 01:03:53 from the output of the commands._

### base, K, прогон 1 — exit 0,,PROBE arrival max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=83.5 worst_ms=16.8 over18=0 over25=0 probe_us=117 publish_usec_max=6493 publish_usec_sum=10285 render_ops=593 render_uploads=152 publish_usec_op=17 publish_usec_upload=61 resident_mesh_bytes=7785728 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=1104 meshes_built=432 load_usec=22266 mesh_usec=9568 runner_parked_usec=533073 runner_dispatch_usec=649 runner_task_usec=31934 queue_max=1104 publish_collider_usec_sum=4735 publish_collider_usec_max=4575 publish_free_usec_sum=20 publish_free_usec_max=10 publish_array_usec_sum=4862 publish_array_usec_max=3184,PROBE teleport max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=82.8 worst_ms=16.8 over18=0 over25=0 probe_us=108 publish_usec_max=8344 publish_usec_sum=11953 render_ops=965 render_uploads=115 publish_usec_op=12 publish_usec_upload=92 resident_mesh_bytes=10201856 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=792 meshes_built=256 load_usec=16069 mesh_usec=6529 runner_parked_usec=559814 runner_dispatch_usec=552 runner_task_usec=22671 queue_max=792 publish_collider_usec_sum=7965 publish_collider_usec_max=7616 publish_free_usec_sum=38 publish_free_usec_max=18 publish_array_usec_sum=3051 publish_array_usec_max=2440,PROBE flight max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=0.0 worst_ms=16.8 over18=0 over25=0 probe_us=155 publish_usec_max=8692 publish_usec_sum=330980 render_ops=8433 render_uploads=1023 publish_usec_op=39 publish_usec_upload=303 resident_mesh_bytes=28626944 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=4992 meshes_built=2272 load_usec=171512 mesh_usec=88506 runner_parked_usec=5199944 runner_dispatch_usec=5191 runner_task_usec=260781 queue_max=240 publish_collider_usec_sum=267879 publish_collider_usec_max=7900 publish_free_usec_sum=649 publish_free_usec_max=25 publish_array_usec_sum=47283 publish_array_usec_max=2151,PROBE back max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=66.3 worst_ms=16.7 over18=0 over25=0 probe_us=66 publish_usec_max=5140 publish_usec_sum=5776 render_ops=367 render_uploads=8 publish_usec_op=16 publish_usec_upload=635 resident_mesh_bytes=28626944 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=72 meshes_built=32 load_usec=3654 mesh_usec=1471 runner_parked_usec=577747 runner_dispatch_usec=102 runner_task_usec=5141 queue_max=72 publish_collider_usec_sum=4870 publish_collider_usec_max=4618 publish_free_usec_sum=6 publish_free_usec_max=3 publish_array_usec_sum=426 publish_array_usec_max=426,PROBE edit rest n=1 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.2 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=2 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=33.1 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=3 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.1 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=4 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=33.1 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=5 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.2 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=1 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=33.2 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=2 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.1 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=3 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.2 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=4 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=33.2 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=5 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.1 stream_starved_updates=0 longest_stream_starved_run=0
### base, K, прогон 2 — exit 0,,PROBE arrival max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=100.3 worst_ms=16.8 over18=0 over25=0 probe_us=114 publish_usec_max=7971 publish_usec_sum=14224 render_ops=604 render_uploads=152 publish_usec_op=24 publish_usec_upload=85 resident_mesh_bytes=7785728 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=1104 meshes_built=432 load_usec=32018 mesh_usec=13849 runner_parked_usec=534169 runner_dispatch_usec=1045 runner_task_usec=46011 queue_max=1104 publish_collider_usec_sum=6648 publish_collider_usec_max=6410 publish_free_usec_sum=35 publish_free_usec_max=26 publish_array_usec_sum=6607 publish_array_usec_max=5281,PROBE teleport max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=82.8 worst_ms=16.8 over18=0 over25=0 probe_us=103 publish_usec_max=8588 publish_usec_sum=16685 render_ops=965 render_uploads=115 publish_usec_op=17 publish_usec_upload=131 resident_mesh_bytes=10201856 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=792 meshes_built=256 load_usec=23278 mesh_usec=8493 runner_parked_usec=566805 runner_dispatch_usec=813 runner_task_usec=31870 queue_max=792 publish_collider_usec_sum=11380 publish_collider_usec_max=7905 publish_free_usec_sum=51 publish_free_usec_max=25 publish_array_usec_sum=4197 publish_array_usec_max=3614,PROBE flight max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=0.0 worst_ms=16.9 over18=0 over25=0 probe_us=144 publish_usec_max=8930 publish_usec_sum=333268 render_ops=8433 render_uploads=1023 publish_usec_op=40 publish_usec_upload=305 resident_mesh_bytes=28626944 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=4992 meshes_built=2272 load_usec=172477 mesh_usec=90079 runner_parked_usec=5197572 runner_dispatch_usec=5223 runner_task_usec=263337 queue_max=240 publish_collider_usec_sum=270297 publish_collider_usec_max=8113 publish_free_usec_sum=642 publish_free_usec_max=26 publish_array_usec_sum=47403 publish_array_usec_max=2060,PROBE back max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=66.4 worst_ms=16.9 over18=0 over25=0 probe_us=103 publish_usec_max=5139 publish_usec_sum=5769 render_ops=367 render_uploads=8 publish_usec_op=16 publish_usec_upload=635 resident_mesh_bytes=28626944 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=72 meshes_built=32 load_usec=2685 mesh_usec=897 runner_parked_usec=579317 runner_dispatch_usec=73 runner_task_usec=3593 queue_max=72 publish_collider_usec_sum=4888 publish_collider_usec_max=4630 publish_free_usec_sum=6 publish_free_usec_max=3 publish_array_usec_sum=422 publish_array_usec_max=422,PROBE edit rest n=1 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.1 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=2 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=33.1 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=3 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.1 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=4 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=33.1 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=5 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.1 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=1 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=33.2 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=2 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.1 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=3 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.2 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=4 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=33.2 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=5 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.2 stream_starved_updates=0 longest_stream_starved_run=0
### base, K, прогон 3 — exit 0,,PROBE arrival max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=100.3 worst_ms=16.8 over18=0 over25=0 probe_us=118 publish_usec_max=7993 publish_usec_sum=14386 render_ops=593 render_uploads=152 publish_usec_op=24 publish_usec_upload=85 resident_mesh_bytes=7785728 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=1104 meshes_built=432 load_usec=32808 mesh_usec=13572 runner_parked_usec=550201 runner_dispatch_usec=1090 runner_task_usec=46530 queue_max=1104 publish_collider_usec_sum=6653 publish_collider_usec_max=6388 publish_free_usec_sum=39 publish_free_usec_max=29 publish_array_usec_sum=6748 publish_array_usec_max=5379,PROBE teleport max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=99.6 worst_ms=16.8 over18=0 over25=0 probe_us=122 publish_usec_max=8209 publish_usec_sum=17292 render_ops=965 render_uploads=115 publish_usec_op=18 publish_usec_upload=137 resident_mesh_bytes=10201856 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=792 meshes_built=256 load_usec=23642 mesh_usec=8241 runner_parked_usec=583427 runner_dispatch_usec=757 runner_task_usec=31985 queue_max=792 publish_collider_usec_sum=11567 publish_collider_usec_max=7500 publish_free_usec_sum=46 publish_free_usec_max=24 publish_array_usec_sum=4554 publish_array_usec_max=3752,PROBE flight max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=0.0 worst_ms=17.4 over18=0 over25=0 probe_us=135 publish_usec_max=9015 publish_usec_sum=337300 render_ops=8433 render_uploads=1023 publish_usec_op=40 publish_usec_upload=309 resident_mesh_bytes=28626944 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=4992 meshes_built=2272 load_usec=173101 mesh_usec=87748 runner_parked_usec=5197946 runner_dispatch_usec=6501 runner_task_usec=261623 queue_max=240 publish_collider_usec_sum=273505 publish_collider_usec_max=8234 publish_free_usec_sum=632 publish_free_usec_max=25 publish_array_usec_sum=48087 publish_array_usec_max=2012,PROBE back max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=66.4 worst_ms=16.8 over18=0 over25=0 probe_us=121 publish_usec_max=5066 publish_usec_sum=5687 render_ops=367 render_uploads=8 publish_usec_op=15 publish_usec_upload=627 resident_mesh_bytes=28626944 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=72 meshes_built=32 load_usec=2605 mesh_usec=874 runner_parked_usec=579699 runner_dispatch_usec=70 runner_task_usec=3488 queue_max=72 publish_collider_usec_sum=4823 publish_collider_usec_max=4568 publish_free_usec_sum=4 publish_free_usec_max=2 publish_array_usec_sum=417 publish_array_usec_max=417,PROBE edit rest n=1 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.2 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=2 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=32.9 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=3 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.2 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=4 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=33.1 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=5 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.0 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=1 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=33.2 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=2 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.2 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=3 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.2 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=4 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=33.2 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=5 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.1 stream_starved_updates=0 longest_stream_starved_run=0

## The library of the probe — instruments

_Recorded 2026-12-26 01:37:04 from the output of the commands._

Built from 2962a644224d2342d3628c2d2c608d34aaf17ccc, with the working tree as it stood when the build began.

## K with the trace and the ladder — three runs, raw lines

_Recorded 2026-12-26 01:41:06 from the output of the commands._

### instruments, K, прогон 1 — exit 0

PROBE arrival max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=100.3 worst_ms=17.4 over18=0 over25=0 probe_us=226 publish_usec_max=7945 publish_usec_sum=14737 render_ops=593 render_uploads=152 publish_usec_op=25 publish_usec_upload=87 resident_mesh_bytes=7785728 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=1104 meshes_built=432 load_usec=31682 mesh_usec=13153 runner_parked_usec=533908 runner_dispatch_usec=1114 runner_task_usec=44986 queue_max=1104 publish_collider_usec_sum=6589 publish_collider_usec_max=6313 publish_free_usec_sum=40 publish_free_usec_max=32 publish_array_usec_sum=6982 publish_array_usec_max=5576
PROBE teleport max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=83.2 worst_ms=17.2 over18=0 over25=0 probe_us=280 publish_usec_max=8563 publish_usec_sum=16980 render_ops=965 render_uploads=115 publish_usec_op=18 publish_usec_upload=134 resident_mesh_bytes=10201856 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=792 meshes_built=256 load_usec=22575 mesh_usec=8543 runner_parked_usec=568333 runner_dispatch_usec=755 runner_task_usec=31219 queue_max=792 publish_collider_usec_sum=11473 publish_collider_usec_max=7857 publish_free_usec_sum=47 publish_free_usec_max=25 publish_array_usec_sum=4278 publish_array_usec_max=3682
PROBE flight max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=0.0 worst_ms=17.4 over18=0 over25=0 probe_us=285 publish_usec_max=9114 publish_usec_sum=352604 render_ops=8433 render_uploads=1023 publish_usec_op=42 publish_usec_upload=312 resident_mesh_bytes=28626944 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=4992 meshes_built=2272 load_usec=182846 mesh_usec=98841 runner_parked_usec=5175510 runner_dispatch_usec=7075 runner_task_usec=282530 queue_max=240 publish_collider_usec_sum=273961 publish_collider_usec_max=8141 publish_free_usec_sum=939 publish_free_usec_max=50 publish_array_usec_sum=52148 publish_array_usec_max=2284
PROBE back max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=66.4 worst_ms=17.4 over18=0 over25=0 probe_us=245 publish_usec_max=5365 publish_usec_sum=6161 render_ops=367 render_uploads=8 publish_usec_op=17 publish_usec_upload=656 resident_mesh_bytes=28626944 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=72 meshes_built=32 load_usec=2971 mesh_usec=1646 runner_parked_usec=562037 runner_dispatch_usec=104 runner_task_usec=4633 queue_max=72 publish_collider_usec_sum=4955 publish_collider_usec_max=4659 publish_free_usec_sum=6 publish_free_usec_max=3 publish_array_usec_sum=547 publish_array_usec_max=547
PROBE edit rest n=1 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=32.5 stream_starved_updates=0 longest_stream_starved_run=0
PROBE edit rest n=2 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=32.8 stream_starved_updates=0 longest_stream_starved_run=0
PROBE edit rest n=3 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=32.7 stream_starved_updates=0 longest_stream_starved_run=0
PROBE edit rest n=4 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=33.3 stream_starved_updates=0 longest_stream_starved_run=0
PROBE edit rest n=5 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.5 stream_starved_updates=0 longest_stream_starved_run=0
PROBE edit flight n=1 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=33.2 stream_starved_updates=0 longest_stream_starved_run=0
PROBE edit flight n=2 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.3 stream_starved_updates=0 longest_stream_starved_run=0
PROBE edit flight n=3 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.0 stream_starved_updates=0 longest_stream_starved_run=0
PROBE edit flight n=4 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=33.1 stream_starved_updates=0 longest_stream_starved_run=0
PROBE edit flight n=5 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=32.6 stream_starved_updates=0 longest_stream_starved_run=0
PROBE sweep speed=1 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=66.3 worst_ms=17.7 over18=0 over25=0 probe_us=285 publish_usec_max=9105 publish_usec_sum=308330 render_ops=8204 render_uploads=967 publish_usec_op=38 publish_usec_upload=289 resident_mesh_bytes=30034304 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=5532 meshes_built=2704 load_usec=212751 mesh_usec=96509 runner_parked_usec=5232357 runner_dispatch_usec=7185 runner_task_usec=310212 queue_max=276 publish_collider_usec_sum=238069 publish_collider_usec_max=8199 publish_free_usec_sum=749 publish_free_usec_max=35 publish_array_usec_sum=47250 publish_array_usec_max=2333
PROBE sweep speed=2 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=33.3 worst_ms=17.6 over18=0 over25=0 probe_us=278 publish_usec_max=9330 publish_usec_sum=624003 render_ops=16113 render_uploads=1974 publish_usec_op=39 publish_usec_upload=292 resident_mesh_bytes=28098304 retained_mesh_bytes=5517312 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=10848 meshes_built=5328 load_usec=419790 mesh_usec=189475 runner_parked_usec=4907722 runner_dispatch_usec=14222 runner_task_usec=611125 queue_max=276 publish_collider_usec_sum=489317 publish_collider_usec_max=8504 publish_free_usec_sum=1540 publish_free_usec_max=37 publish_array_usec_sum=96468 publish_array_usec_max=2447
PROBE sweep speed=2.5 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=66.8 worst_ms=17.6 over18=0 over25=0 probe_us=353 publish_usec_max=9054 publish_usec_sum=767739 render_ops=20509 render_uploads=2534 publish_usec_op=37 publish_usec_upload=281 resident_mesh_bytes=34683520 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=13764 meshes_built=6736 load_usec=517611 mesh_usec=209814 runner_parked_usec=4803559 runner_dispatch_usec=16582 runner_task_usec=729609 queue_max=276 publish_collider_usec_sum=604973 publish_collider_usec_max=8260 publish_free_usec_sum=1838 publish_free_usec_max=36 publish_array_usec_sum=117454 publish_array_usec_max=2581
PROBE sweep speed=3 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=100.2 worst_ms=17.8 over18=0 over25=0 probe_us=305 publish_usec_max=9173 publish_usec_sum=856655 render_ops=21634 render_uploads=2970 publish_usec_op=40 publish_usec_upload=269 resident_mesh_bytes=29884928 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=16536 meshes_built=8096 load_usec=621381 mesh_usec=246649 runner_parked_usec=4706760 runner_dispatch_usec=22562 runner_task_usec=870631 queue_max=276 publish_collider_usec_sum=677176 publish_collider_usec_max=8376 publish_free_usec_sum=2142 publish_free_usec_max=50 publish_array_usec_sum=130833 publish_array_usec_max=2415
PROBE sweep speed=4 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=66.9 worst_ms=17.6 over18=0 over25=0 probe_us=384 publish_usec_max=9536 publish_usec_sum=1011707 render_ops=21495 render_uploads=3807 publish_usec_op=47 publish_usec_upload=254 resident_mesh_bytes=32647168 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=21996 meshes_built=10768 load_usec=790993 mesh_usec=314360 runner_parked_usec=4433543 runner_dispatch_usec=23871 runner_task_usec=1108681 queue_max=276 publish_collider_usec_sum=806543 publish_collider_usec_max=8687 publish_free_usec_sum=2505 publish_free_usec_max=41 publish_array_usec_sum=159301 publish_array_usec_max=2325
PROBE sweep speed=5 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=83.5 worst_ms=17.9 over18=0 over25=0 probe_us=331 publish_usec_max=9254 publish_usec_sum=1052170 render_ops=25564 render_uploads=4547 publish_usec_op=41 publish_usec_upload=220 resident_mesh_bytes=27479808 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=27636 meshes_built=13536 load_usec=911316 mesh_usec=355095 runner_parked_usec=4285261 runner_dispatch_usec=27884 runner_task_usec=1270198 queue_max=348 publish_collider_usec_sum=830086 publish_collider_usec_max=8442 publish_free_usec_sum=2865 publish_free_usec_max=38 publish_array_usec_sum=172720 publish_array_usec_max=2685
PROBE sweep speed=6 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=82.3 worst_ms=26.4 over18=1 over25=1 probe_us=366 publish_usec_max=14417 publish_usec_sum=1142454 render_ops=30219 render_uploads=5522 publish_usec_op=38 publish_usec_upload=197 resident_mesh_bytes=24337664 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=33000 meshes_built=16160 load_usec=938514 mesh_usec=381289 runner_parked_usec=4213559 runner_dispatch_usec=28666 runner_task_usec=1323655 queue_max=348 publish_collider_usec_sum=906442 publish_collider_usec_max=13810 publish_free_usec_sum=3250 publish_free_usec_max=44 publish_array_usec_sum=185696 publish_array_usec_max=2317
PROBE sweep speed=8 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=82.5 worst_ms=33.1 over18=3 over25=3 probe_us=284 publish_usec_max=30944 publish_usec_sum=1602835 render_ops=36079 render_uploads=7530 publish_usec_op=44 publish_usec_upload=203 resident_mesh_bytes=28710272 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=44100 meshes_built=21504 load_usec=1204232 mesh_usec=524728 runner_parked_usec=3796218 runner_dispatch_usec=37074 runner_task_usec=1733769 queue_max=519 publish_collider_usec_sum=1287548 publish_collider_usec_max=30752 publish_free_usec_sum=5839 publish_free_usec_max=100 publish_array_usec_sum=246104 publish_array_usec_max=9832
PROBE sweep speed=10 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=83.1 worst_ms=50.2 over18=9 over25=4 probe_us=31923 publish_usec_max=46689 publish_usec_sum=1687376 render_ops=30745 render_uploads=8762 publish_usec_op=55 publish_usec_upload=185 resident_mesh_bytes=18703104 retained_mesh_bytes=6902976 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=54996 meshes_built=24358 load_usec=1434517 mesh_usec=520735 runner_parked_usec=3527420 runner_dispatch_usec=104310 runner_task_usec=1961097 queue_max=589 publish_collider_usec_sum=1361440 publish_collider_usec_max=46111 publish_free_usec_sum=8436 publish_free_usec_max=1363 publish_array_usec_sum=268104 publish_array_usec_max=5284
PROBE sweep speed=12 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=83.9 worst_ms=49.6 over18=14 over25=10 probe_us=279 publish_usec_max=36460 publish_usec_sum=1727155 render_ops=34381 render_uploads=9716 publish_usec_op=50 publish_usec_upload=167 resident_mesh_bytes=25145792 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=65880 meshes_built=26894 load_usec=1866226 mesh_usec=615520 runner_parked_usec=3074323 runner_dispatch_usec=51848 runner_task_usec=2489162 queue_max=627 publish_collider_usec_sum=1332970 publish_collider_usec_max=36182 publish_free_usec_sum=7932 publish_free_usec_max=129 publish_array_usec_sum=332026 publish_array_usec_max=25904
### instruments, K, прогон 2 — exit 0

PROBE arrival max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=84.2 worst_ms=17.4 over18=0 over25=0 probe_us=173 publish_usec_max=5762 publish_usec_sum=10153 render_ops=593 render_uploads=152 publish_usec_op=17 publish_usec_upload=59 resident_mesh_bytes=7785728 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=1104 meshes_built=432 load_usec=22974 mesh_usec=8808 runner_parked_usec=547994 runner_dispatch_usec=818 runner_task_usec=31888 queue_max=1104 publish_collider_usec_sum=4553 publish_collider_usec_max=4368 publish_free_usec_sum=21 publish_free_usec_max=14 publish_array_usec_sum=4714 publish_array_usec_max=3523
PROBE teleport max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=83.2 worst_ms=17.3 over18=0 over25=0 probe_us=256 publish_usec_max=8411 publish_usec_sum=17065 render_ops=965 render_uploads=115 publish_usec_op=18 publish_usec_upload=132 resident_mesh_bytes=10201856 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=792 meshes_built=256 load_usec=22615 mesh_usec=7654 runner_parked_usec=568970 runner_dispatch_usec=762 runner_task_usec=30369 queue_max=792 publish_collider_usec_sum=11412 publish_collider_usec_max=7778 publish_free_usec_sum=54 publish_free_usec_max=26 publish_array_usec_sum=4254 publish_array_usec_max=3703
PROBE flight max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=0.0 worst_ms=17.5 over18=0 over25=0 probe_us=345 publish_usec_max=9143 publish_usec_sum=351069 render_ops=8433 render_uploads=1023 publish_usec_op=42 publish_usec_upload=311 resident_mesh_bytes=28626944 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=4992 meshes_built=2272 load_usec=186363 mesh_usec=99609 runner_parked_usec=5172277 runner_dispatch_usec=6837 runner_task_usec=286818 queue_max=240 publish_collider_usec_sum=273449 publish_collider_usec_max=8165 publish_free_usec_sum=894 publish_free_usec_max=60 publish_array_usec_sum=51985 publish_array_usec_max=2362
PROBE back max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=65.4 worst_ms=17.4 over18=0 over25=0 probe_us=247 publish_usec_max=4924 publish_usec_sum=5615 render_ops=367 render_uploads=8 publish_usec_op=15 publish_usec_upload=607 resident_mesh_bytes=28626944 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=72 meshes_built=32 load_usec=3475 mesh_usec=1382 runner_parked_usec=560903 runner_dispatch_usec=117 runner_task_usec=4871 queue_max=72 publish_collider_usec_sum=4671 publish_collider_usec_max=4415 publish_free_usec_sum=5 publish_free_usec_max=3 publish_array_usec_sum=414 publish_array_usec_max=414
PROBE edit rest n=1 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.0 stream_starved_updates=0 longest_stream_starved_run=0
PROBE edit rest n=2 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=32.4 stream_starved_updates=0 longest_stream_starved_run=0
PROBE edit rest n=3 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=32.9 stream_starved_updates=0 longest_stream_starved_run=0
PROBE edit rest n=4 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=33.6 stream_starved_updates=0 longest_stream_starved_run=0
PROBE edit rest n=5 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.5 stream_starved_updates=0 longest_stream_starved_run=0
PROBE edit flight n=1 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=32.7 stream_starved_updates=0 longest_stream_starved_run=0
PROBE edit flight n=2 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.7 stream_starved_updates=0 longest_stream_starved_run=0
PROBE edit flight n=3 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.1 stream_starved_updates=0 longest_stream_starved_run=0
PROBE edit flight n=4 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=33.2 stream_starved_updates=0 longest_stream_starved_run=0
PROBE edit flight n=5 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.2 stream_starved_updates=0 longest_stream_starved_run=0
PROBE sweep speed=1 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=66.7 worst_ms=17.7 over18=0 over25=0 probe_us=325 publish_usec_max=9139 publish_usec_sum=311795 render_ops=8204 render_uploads=967 publish_usec_op=38 publish_usec_upload=292 resident_mesh_bytes=30034304 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=5532 meshes_built=2704 load_usec=215023 mesh_usec=96116 runner_parked_usec=5229479 runner_dispatch_usec=7461 runner_task_usec=312089 queue_max=276 publish_collider_usec_sum=239898 publish_collider_usec_max=8261 publish_free_usec_sum=786 publish_free_usec_max=52 publish_array_usec_sum=48058 publish_array_usec_max=2303
PROBE sweep speed=2 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=33.2 worst_ms=17.6 over18=0 over25=0 probe_us=276 publish_usec_max=8945 publish_usec_sum=618963 render_ops=16113 render_uploads=1974 publish_usec_op=38 publish_usec_upload=290 resident_mesh_bytes=28098304 retained_mesh_bytes=5517312 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=10848 meshes_built=5328 load_usec=405943 mesh_usec=183512 runner_parked_usec=4927603 runner_dispatch_usec=13849 runner_task_usec=591227 queue_max=276 publish_collider_usec_sum=485673 publish_collider_usec_max=8186 publish_free_usec_sum=1464 publish_free_usec_max=30 publish_array_usec_sum=95629 publish_array_usec_max=2440
PROBE sweep speed=2.5 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=66.7 worst_ms=17.5 over18=0 over25=0 probe_us=343 publish_usec_max=9195 publish_usec_sum=756342 render_ops=20509 render_uploads=2534 publish_usec_op=37 publish_usec_upload=277 resident_mesh_bytes=34683520 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=13764 meshes_built=6736 load_usec=505796 mesh_usec=204358 runner_parked_usec=4837028 runner_dispatch_usec=17496 runner_task_usec=712258 queue_max=276 publish_collider_usec_sum=598021 publish_collider_usec_max=8340 publish_free_usec_sum=1818 publish_free_usec_max=36 publish_array_usec_sum=114829 publish_array_usec_max=2477
PROBE sweep speed=3 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=100.2 worst_ms=17.8 over18=0 over25=0 probe_us=369 publish_usec_max=9220 publish_usec_sum=857557 render_ops=21634 render_uploads=2970 publish_usec_op=40 publish_usec_upload=270 resident_mesh_bytes=29884928 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=16536 meshes_built=8096 load_usec=612678 mesh_usec=242382 runner_parked_usec=4721854 runner_dispatch_usec=19975 runner_task_usec=857588 queue_max=276 publish_collider_usec_sum=678830 publish_collider_usec_max=8347 publish_free_usec_sum=2059 publish_free_usec_max=36 publish_array_usec_sum=131693 publish_array_usec_max=2443
PROBE sweep speed=4 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=66.9 worst_ms=18.0 over18=0 over25=0 probe_us=334 publish_usec_max=9511 publish_usec_sum=1024023 render_ops=21495 render_uploads=3807 publish_usec_op=48 publish_usec_upload=257 resident_mesh_bytes=32647168 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=21996 meshes_built=10768 load_usec=808254 mesh_usec=329192 runner_parked_usec=4383578 runner_dispatch_usec=25334 runner_task_usec=1140770 queue_max=276 publish_collider_usec_sum=814828 publish_collider_usec_max=8667 publish_free_usec_sum=2525 publish_free_usec_max=36 publish_array_usec_sum=161930 publish_array_usec_max=2316
PROBE sweep speed=5 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=83.4 worst_ms=17.6 over18=0 over25=0 probe_us=322 publish_usec_max=9108 publish_usec_sum=1044828 render_ops=25564 render_uploads=4547 publish_usec_op=41 publish_usec_upload=219 resident_mesh_bytes=28009728 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=27636 meshes_built=13536 load_usec=911316 mesh_usec=341548 runner_parked_usec=4296118 runner_dispatch_usec=29706 runner_task_usec=1257077 queue_max=348 publish_collider_usec_sum=822492 publish_collider_usec_max=8256 publish_free_usec_sum=2829 publish_free_usec_max=36 publish_array_usec_sum=172788 publish_array_usec_max=2266
PROBE sweep speed=6 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=83.4 worst_ms=18.0 over18=0 over25=0 probe_us=354 publish_usec_max=10061 publish_usec_sum=1141380 render_ops=30219 render_uploads=5522 publish_usec_op=38 publish_usec_upload=197 resident_mesh_bytes=24154368 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=33000 meshes_built=16160 load_usec=931286 mesh_usec=374375 runner_parked_usec=4243341 runner_dispatch_usec=29616 runner_task_usec=1309456 queue_max=348 publish_collider_usec_sum=907731 publish_collider_usec_max=9479 publish_free_usec_sum=3261 publish_free_usec_max=78 publish_array_usec_sum=183468 publish_array_usec_max=2542
PROBE sweep speed=8 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=83.2 worst_ms=40.5 over18=3 over25=3 probe_us=449 publish_usec_max=37892 publish_usec_sum=1541468 render_ops=26220 render_uploads=7577 publish_usec_op=59 publish_usec_upload=196 resident_mesh_bytes=28226944 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=44100 meshes_built=21600 load_usec=1238646 mesh_usec=495897 runner_parked_usec=3813860 runner_dispatch_usec=40124 runner_task_usec=1739355 queue_max=385 publish_collider_usec_sum=1246843 publish_collider_usec_max=35974 publish_free_usec_sum=5874 publish_free_usec_max=127 publish_array_usec_sum=234238 publish_array_usec_max=3240
PROBE sweep speed=10 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=83.9 worst_ms=49.0 over18=3 over25=2 probe_us=294 publish_usec_max=31790 publish_usec_sum=1617318 render_ops=30763 render_uploads=8735 publish_usec_op=53 publish_usec_upload=176 resident_mesh_bytes=18314944 retained_mesh_bytes=5732608 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=54924 meshes_built=24388 load_usec=1546308 mesh_usec=557177 runner_parked_usec=3443183 runner_dispatch_usec=48795 runner_task_usec=2109078 queue_max=579 publish_collider_usec_sum=1280953 publish_collider_usec_max=31445 publish_free_usec_sum=17677 publish_free_usec_max=4761 publish_array_usec_sum=268262 publish_array_usec_max=5455
PROBE sweep speed=12 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=83.1 worst_ms=41.7 over18=14 over25=10 probe_us=270 publish_usec_max=39835 publish_usec_sum=1831441 render_ops=34365 render_uploads=9760 publish_usec_op=53 publish_usec_upload=180 resident_mesh_bytes=23763328 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=65664 meshes_built=26661 load_usec=1823582 mesh_usec=656726 runner_parked_usec=3021350 runner_dispatch_usec=75433 runner_task_usec=2486745 queue_max=720 publish_collider_usec_sum=1379427 publish_collider_usec_max=39476 publish_free_usec_sum=7913 publish_free_usec_max=117 publish_array_usec_sum=384885 publish_array_usec_max=24681
### instruments, K, прогон 3 — exit 0

PROBE arrival max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=84.0 worst_ms=17.2 over18=0 over25=0 probe_us=218 publish_usec_max=6058 publish_usec_sum=10989 render_ops=593 render_uploads=152 publish_usec_op=19 publish_usec_upload=63 resident_mesh_bytes=7785728 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=1104 meshes_built=432 load_usec=23003 mesh_usec=9929 runner_parked_usec=531160 runner_dispatch_usec=790 runner_task_usec=33037 queue_max=1104 publish_collider_usec_sum=4715 publish_collider_usec_max=4507 publish_free_usec_sum=21 publish_free_usec_max=13 publish_array_usec_sum=5301 publish_array_usec_max=3962
PROBE teleport max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=82.6 worst_ms=17.3 over18=0 over25=0 probe_us=223 publish_usec_max=8511 publish_usec_sum=17272 render_ops=965 render_uploads=115 publish_usec_op=18 publish_usec_upload=134 resident_mesh_bytes=10201856 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=792 meshes_built=256 load_usec=22983 mesh_usec=7773 runner_parked_usec=551574 runner_dispatch_usec=747 runner_task_usec=30857 queue_max=792 publish_collider_usec_sum=11574 publish_collider_usec_max=7876 publish_free_usec_sum=55 publish_free_usec_max=27 publish_array_usec_sum=4281 publish_array_usec_max=3729
PROBE flight max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=0.0 worst_ms=17.7 over18=0 over25=0 probe_us=281 publish_usec_max=8624 publish_usec_sum=350603 render_ops=8433 render_uploads=1023 publish_usec_op=42 publish_usec_upload=311 resident_mesh_bytes=28626944 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=4992 meshes_built=2272 load_usec=188159 mesh_usec=100689 runner_parked_usec=5169189 runner_dispatch_usec=6865 runner_task_usec=289697 queue_max=240 publish_collider_usec_sum=273018 publish_collider_usec_max=7885 publish_free_usec_sum=894 publish_free_usec_max=55 publish_array_usec_sum=52001 publish_array_usec_max=2336
PROBE back max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=65.9 worst_ms=17.3 over18=0 over25=0 probe_us=250 publish_usec_max=5070 publish_usec_sum=5865 render_ops=367 render_uploads=8 publish_usec_op=16 publish_usec_upload=625 resident_mesh_bytes=28626944 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=72 meshes_built=32 load_usec=3532 mesh_usec=1272 runner_parked_usec=577988 runner_dispatch_usec=128 runner_task_usec=4818 queue_max=72 publish_collider_usec_sum=4811 publish_collider_usec_max=4517 publish_free_usec_sum=6 publish_free_usec_max=4 publish_array_usec_sum=446 publish_array_usec_max=446
PROBE edit rest n=1 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.2 stream_starved_updates=0 longest_stream_starved_run=0
PROBE edit rest n=2 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=32.8 stream_starved_updates=0 longest_stream_starved_run=0
PROBE edit rest n=3 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=32.3 stream_starved_updates=0 longest_stream_starved_run=0
PROBE edit rest n=4 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=32.5 stream_starved_updates=0 longest_stream_starved_run=0
PROBE edit rest n=5 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=32.4 stream_starved_updates=0 longest_stream_starved_run=0
PROBE edit flight n=1 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=33.1 stream_starved_updates=0 longest_stream_starved_run=0
PROBE edit flight n=2 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.5 stream_starved_updates=0 longest_stream_starved_run=0
PROBE edit flight n=3 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=32.8 stream_starved_updates=0 longest_stream_starved_run=0
PROBE edit flight n=4 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=33.3 stream_starved_updates=0 longest_stream_starved_run=0
PROBE edit flight n=5 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.4 stream_starved_updates=0 longest_stream_starved_run=0
PROBE sweep speed=1 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=66.4 worst_ms=17.6 over18=0 over25=0 probe_us=291 publish_usec_max=8738 publish_usec_sum=306770 render_ops=8204 render_uploads=967 publish_usec_op=37 publish_usec_upload=286 resident_mesh_bytes=30034304 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=5532 meshes_built=2704 load_usec=208428 mesh_usec=89277 runner_parked_usec=5260691 runner_dispatch_usec=7316 runner_task_usec=298618 queue_max=276 publish_collider_usec_sum=237092 publish_collider_usec_max=7960 publish_free_usec_sum=810 publish_free_usec_max=39 publish_array_usec_sum=45503 publish_array_usec_max=2310
PROBE sweep speed=2 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=33.3 worst_ms=17.5 over18=0 over25=0 probe_us=292 publish_usec_max=9242 publish_usec_sum=618938 render_ops=16113 render_uploads=1974 publish_usec_op=38 publish_usec_upload=291 resident_mesh_bytes=28098304 retained_mesh_bytes=5517312 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=10848 meshes_built=5328 load_usec=402756 mesh_usec=186921 runner_parked_usec=4927172 runner_dispatch_usec=14042 runner_task_usec=591502 queue_max=276 publish_collider_usec_sum=486626 publish_collider_usec_max=8427 publish_free_usec_sum=1459 publish_free_usec_max=30 publish_array_usec_sum=95794 publish_array_usec_max=2363
PROBE sweep speed=2.5 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=66.6 worst_ms=17.7 over18=0 over25=0 probe_us=288 publish_usec_max=8839 publish_usec_sum=767487 render_ops=20509 render_uploads=2534 publish_usec_op=37 publish_usec_upload=281 resident_mesh_bytes=34683520 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=13764 meshes_built=6736 load_usec=513431 mesh_usec=205843 runner_parked_usec=4828581 runner_dispatch_usec=16297 runner_task_usec=721406 queue_max=276 publish_collider_usec_sum=605490 publish_collider_usec_max=8063 publish_free_usec_sum=1874 publish_free_usec_max=49 publish_array_usec_sum=116451 publish_array_usec_max=2463
PROBE sweep speed=3 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=100.0 worst_ms=17.4 over18=0 over25=0 probe_us=353 publish_usec_max=9112 publish_usec_sum=858377 render_ops=21634 render_uploads=2970 publish_usec_op=40 publish_usec_upload=271 resident_mesh_bytes=29884928 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=16536 meshes_built=8096 load_usec=611057 mesh_usec=242533 runner_parked_usec=4724390 runner_dispatch_usec=19580 runner_task_usec=856118 queue_max=276 publish_collider_usec_sum=679878 publish_collider_usec_max=8308 publish_free_usec_sum=2129 publish_free_usec_max=51 publish_array_usec_sum=131552 publish_array_usec_max=2351
PROBE sweep speed=4 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=66.9 worst_ms=17.9 over18=0 over25=0 probe_us=415 publish_usec_max=9617 publish_usec_sum=1028191 render_ops=21495 render_uploads=3807 publish_usec_op=48 publish_usec_upload=258 resident_mesh_bytes=32647168 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=21996 meshes_built=10768 load_usec=816449 mesh_usec=323060 runner_parked_usec=4379708 runner_dispatch_usec=27123 runner_task_usec=1142864 queue_max=276 publish_collider_usec_sum=816641 publish_collider_usec_max=8758 publish_free_usec_sum=2580 publish_free_usec_max=40 publish_array_usec_sum=163383 publish_array_usec_max=2467
PROBE sweep speed=5 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=83.5 worst_ms=17.7 over18=0 over25=0 probe_us=362 publish_usec_max=9208 publish_usec_sum=1032092 render_ops=25564 render_uploads=4547 publish_usec_op=40 publish_usec_upload=215 resident_mesh_bytes=27888384 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=27636 meshes_built=13536 load_usec=903863 mesh_usec=360058 runner_parked_usec=4268617 runner_dispatch_usec=28494 runner_task_usec=1268728 queue_max=348 publish_collider_usec_sum=814176 publish_collider_usec_max=8351 publish_free_usec_sum=2834 publish_free_usec_max=38 publish_array_usec_sum=169849 publish_array_usec_max=2968
PROBE sweep speed=6 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=82.9 worst_ms=17.8 over18=0 over25=0 probe_us=390 publish_usec_max=12199 publish_usec_sum=1152337 render_ops=30219 render_uploads=5522 publish_usec_op=38 publish_usec_upload=197 resident_mesh_bytes=24204544 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=33000 meshes_built=16160 load_usec=961201 mesh_usec=372687 runner_parked_usec=4199590 runner_dispatch_usec=29115 runner_task_usec=1337737 queue_max=348 publish_collider_usec_sum=910660 publish_collider_usec_max=10610 publish_free_usec_sum=3281 publish_free_usec_max=52 publish_array_usec_sum=191048 publish_array_usec_max=6143
PROBE sweep speed=8 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=82.4 worst_ms=34.5 over18=2 over25=2 probe_us=470 publish_usec_max=32575 publish_usec_sum=1529319 render_ops=26260 render_uploads=7558 publish_usec_op=58 publish_usec_upload=194 resident_mesh_bytes=28604800 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=44100 meshes_built=21536 load_usec=1226578 mesh_usec=506567 runner_parked_usec=3792829 runner_dispatch_usec=37090 runner_task_usec=1737922 queue_max=590 publish_collider_usec_sum=1224487 publish_collider_usec_max=32105 publish_free_usec_sum=7052 publish_free_usec_max=1080 publish_array_usec_sum=249450 publish_array_usec_max=11581
PROBE sweep speed=10 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=67.1 worst_ms=52.5 over18=5 over25=4 probe_us=455 publish_usec_max=46376 publish_usec_sum=1648653 render_ops=30806 render_uploads=8751 publish_usec_op=54 publish_usec_upload=180 resident_mesh_bytes=18845952 retained_mesh_bytes=3432448 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=54996 meshes_built=24451 load_usec=1493780 mesh_usec=579468 runner_parked_usec=3436478 runner_dispatch_usec=54085 runner_task_usec=2078907 queue_max=609 publish_collider_usec_sum=1319075 publish_collider_usec_max=43970 publish_free_usec_sum=7687 publish_free_usec_max=328 publish_array_usec_sum=269796 publish_array_usec_max=8770
PROBE sweep speed=12 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=83.4 worst_ms=54.5 over18=16 over25=5 probe_us=524 publish_usec_max=27348 publish_usec_sum=1707418 render_ops=34092 render_uploads=9736 publish_usec_op=50 publish_usec_upload=167 resident_mesh_bytes=26235200 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=65880 meshes_built=26944 load_usec=1855090 mesh_usec=628526 runner_parked_usec=3064094 runner_dispatch_usec=54419 runner_task_usec=2490115 queue_max=627 publish_collider_usec_sum=1322167 publish_collider_usec_max=27132 publish_free_usec_sum=10801 publish_free_usec_max=1820 publish_array_usec_sum=321117 publish_array_usec_max=17883

## The ladder of speeds on K — three runs (medians), and the capacity

_Recorded 2026-12-26 01:41:06 from the output of the commands._

- speed 1: держится 0 из 3; кадров длиннее 25 мс за прогон — 0/0/0; хвост за прогон, мс — 66.3/66.7/66.4; худший кадр 17.7 мс; загружено блоков 5532, мешей 2704; публикация — сумма 308.3 мс, худшее обновление 9.1 мс, на меш 319 мкс
- speed 2: держится 3 из 3; кадров длиннее 25 мс за прогон — 0/0/0; хвост за прогон, мс — 33.3/33.2/33.3; худший кадр 17.6 мс; загружено блоков 10848, мешей 5328; публикация — сумма 619.0 мс, худшее обновление 9.2 мс, на меш 314 мкс
- speed 2.5: держится 0 из 3; кадров длиннее 25 мс за прогон — 0/0/0; хвост за прогон, мс — 66.8/66.7/66.6; худший кадр 17.6 мс; загружено блоков 13764, мешей 6736; публикация — сумма 767.5 мс, худшее обновление 9.1 мс, на меш 303 мкс
- speed 3: держится 0 из 3; кадров длиннее 25 мс за прогон — 0/0/0; хвост за прогон, мс — 100.2/100.2/100.0; худший кадр 17.8 мс; загружено блоков 16536, мешей 8096; публикация — сумма 857.6 мс, худшее обновление 9.2 мс, на меш 289 мкс
- speed 4: держится 0 из 3; кадров длиннее 25 мс за прогон — 0/0/0; хвост за прогон, мс — 66.9/66.9/66.9; худший кадр 17.9 мс; загружено блоков 21996, мешей 10768; публикация — сумма 1024.0 мс, худшее обновление 9.5 мс, на меш 269 мкс
- speed 5: держится 0 из 3; кадров длиннее 25 мс за прогон — 0/0/0; хвост за прогон, мс — 83.5/83.4/83.5; худший кадр 17.7 мс; загружено блоков 27636, мешей 13536; публикация — сумма 1044.8 мс, худшее обновление 9.2 мс, на меш 230 мкс
- speed 6: держится 0 из 3; кадров длиннее 25 мс за прогон — 1/0/0; хвост за прогон, мс — 82.3/83.4/82.9; худший кадр 18.0 мс; загружено блоков 33000, мешей 16160; публикация — сумма 1142.5 мс, худшее обновление 12.2 мс, на меш 207 мкс
- speed 8: держится 0 из 3; кадров длиннее 25 мс за прогон — 3/3/2; хвост за прогон, мс — 82.5/83.2/82.4; худший кадр 34.5 мс; загружено блоков 44100, мешей 21536; публикация — сумма 1541.5 мс, худшее обновление 32.6 мс, на меш 204 мкс
- speed 10: держится 0 из 3; кадров длиннее 25 мс за прогон — 4/2/4; хвост за прогон, мс — 83.1/83.9/67.1; худший кадр 50.2 мс; загружено блоков 54996, мешей 24388; публикация — сумма 1648.7 мс, худшее обновление 46.4 мс, на меш 188 мкс
- speed 12: держится 0 из 3; кадров длиннее 25 мс за прогон — 10/10/5; хвост за прогон, мс — 83.9/83.1/83.4; худший кадр 49.6 мс; загружено блоков 65880, мешей 26894; публикация — сумма 1727.2 мс, худшее обновление 36.5 мс, на меш 177 мкс

- вместимость по прогонам (множитель шага): n/a, n/a, n/a; медиана n/a
- instruments, K, прогон 1: не держится на ступени 1: кадров длиннее 25 мс — 0, хвост — 66.3 мс
- instruments, K, прогон 2: не держится на ступени 1: кадров длиннее 25 мс — 0, хвост — 66.7 мс
- instruments, K, прогон 3: не держится на ступени 1: кадров длиннее 25 мс — 0, хвост — 66.4 мс

## The instrument against the base — by the rule of the round

_Recorded 2026-12-26 01:41:06 from the output of the commands._

The four standing phases of the three runs with the instruments against the base of the round:
- outside the tolerance of the rule: arrival: загрузка блока 29.0 → 20.8 мкс; arrival: меш блока 31.4 → 23.0 мкс; teleport: меш блока 32.2 → 30.4 мкс.

The traces, one file to a run:
- research/rd05-new-math/facts/round-4/trace-K-instruments-1.txt
- research/rd05-new-math/facts/round-4/trace-K-instruments-2.txt
- research/rd05-new-math/facts/round-4/trace-K-instruments-3.txt
