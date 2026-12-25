# Round 3 · The file of facts

_Opened on 2026-12-25, before the first measurement of round 3 — the
scenario's word, with what the scribe checked itself under the rule in
the README — on the tree at `a71e8a9`. The introduction is the scribe's,
written from the script's header, the two guides and the scenario's
draft; nothing was built or run for it. Every entry after it is the
scenario's._

## What this file holds

The rule of the round is in the
[README](../README.md#the-rule-of-round-3-written-before-measuring); its
fourth point puts here every number a decision rests on. The scenario
appends an entry itself, by its own code and through no model: a heading,
the line `_Recorded <time> from the output of the commands._`, and the
text as the commands printed it — the draft,
`.zcode/workflow-drafts/poc-new-math-seed.dwf.ts:2131-2142`, which git
ignores and which is on this machine alone; the line numbers here are
the draft's. The round leaves four kinds of entry.

- **The library of a probe** — the HEAD the library was built from
  (`:2203-2211`). It is `git rev-parse HEAD` at the build, and the
  library was built from the working tree as it stood: a change not yet
  committed is in the library and not in that HEAD. The change is in the
  commit the scenario makes after the probe if it was accepted, and in
  no commit if it was taken out.
- **A bench session** — a line per id: `- <id>: <the median over the
  runs> (медиана N прогонов; последний: <the row of Criterion>)`
  (`:321-323`, `:1591-1614`). The median is over the session's N runs of
  the estimate of Criterion's `time:` line (`:1576-1583`), and
  `последний` is the row of the last run. **The rows of the other runs
  are not in the file.** The flags of a run are under *The flags* below.
- **A probe session on K** — three runs; for each a heading
  `### <label> — exit <code>`, then its four phase lines and its ten
  `PROBE edit` lines, as they were printed (`:2190-2191`,
  `:2222-2224`). The labels are the scenario's, in Russian (`:2216`).
  **`exit` is the status of the process, not the scenario's verdict on
  the run**: a run passes when the status is 0, there are four phase
  lines and ten edit lines, and the output has neither `SCRIPT ERROR` nor
  `ERROR` (`:2192-2194`). The file shows the first two only: the
  `PROBE build=… godot=…` line (`rust/demo/tools/stream_probe.gd:131`)
  and any `ERROR` line are not copied.
- **The whole check** — its command and its last line, `verify: OK, N
  steps run, M skipped`, or its exit code with the end of its output
  (`:2843-2847`). **No HEAD is written with it.**

What the draft appends in the round, in its order: the base —
`block_task_bench` under `halo`, three runs; `streams_bench` under
`block_codec`, two runs, the control rows; the probe on K, three runs
(`:2426-2432`); the Fjord column at two depths (`:2487`); the counters
on K (`:2569-2572`); the uniform mesh block, before and after on the
bench and after on K (`:2742-2756`); the whole check (`:2842-2847`). An
entry that is not there was not made: a change that was not built green
measures nothing.

## How to read a PROBE line

The reading agreed on is the header of `rust/demo/tools/stream_probe.gd`
(`:4-46`); the fields stand in the order the script prints them (`:359`).
A phase line, field by field:

| Field | What it is | The header |
| --- | --- | --- |
| `<phase>` | `arrival`, `teleport`, `flight` or `back`, a step back the way the flight went | `:4-5` |
| `max_fps` | the cap the process runs under; the probe refuses any but 60 | `:2`; the check, `:128-130` |
| `budget`, `budget_msec` | what an update may publish, in meshes and in ms; zero is none; without the flags eight ms and no budget in meshes | `:33-36` |
| `threads` | the count of the pool, `--threads=N`; 0 is the automatic one | `:32-33` |
| `profile` | the profile of the demo the probe ran with | `:36-39` |
| `retain` | whether `--retain-geometry` is on; the run without the flag keeps the default | `:28-31` |
| `hardware_threads`, `pool_threads` | the threads the machine gives the process, and the count the pool has | `:7-8` |
| `calm_ms` | the time to calm: an empty pool and no new mesh for half a second | `:4-6` |
| `worst_ms`, `over18`, `over25` | the worst frame, and the frames over 18 and 25 ms | `:6-7` |
| `probe_us` | the longest time the probe's own reading of a frame took — the strokes it makes and its read of the terrain's statistics; **the header does not describe it** | — (`:240-269`) |
| `publish_usec_max`, `publish_usec_sum` | what the updates spent publishing meshes and colliders: the worst update, and the whole phase | `:8-10` |
| `render_ops`, `render_uploads` | the operations the updates applied, and those among them that gave a block its mesh | `:10-12` |
| `publish_usec_op`, `publish_usec_upload` | the publication per operation, and the uploads per upload: the price of a block on the main thread | `:12-14` |
| `resident_mesh_bytes`, `retained_mesh_bytes` | the capacity the meshes the terrain holds reserve once the phase has calmed, and the capacity its pool of mesh buffers keeps for reuse — at most 8 MiB | `:14-16` |
| `stream_starved_updates`, `longest_stream_starved_run` | how many updates gave the stream no event while one waited behind the meshes edits asked for, and the most in a row | `:17-20` |
| `blocks_loaded`, `meshes_built`, `load_usec`, `mesh_usec` | what the workers did in the phase: the data blocks loaded, the meshes built, and the time the load tasks and the mesh tasks took on the workers, in µs | `:23-27` |

The phase lines are printed before the first stroke (`:21-22`). A
`PROBE edit` line (`:369`) is one stroke of the demo's brush, five at
rest and five in flight: `frames` and `ms` until one of the 27 mesh
blocks around the stroke has another mesh than when the stroke was made;
`outside` counts a stroke the terrain could not take, and `left` one the
flight outran (`:40-45`). A terrain that does not calm down fails the
probe with a `PROBE stalled` line (`:45-46`, `:222`).

At `a71e8a9` the phase line ends with `mesh_usec=` (`:359`). The counters
of round 3 add their fields to the right of it; each is described in the
header of the commit the library was built from. Read them there: this
introduction was written before they existed.

What the rule reads from the lines: `calm_ms` of each phase and `frames`
of each edit line, the median over three runs (the draft,
`:2293-2301`); and the price of a block at the arrival — `load_usec /
blocks_loaded` and `mesh_usec / meshes_built` of each run, the median
over the runs (the draft, `:1617-1627`, `:2573-2576`).

## The flags the numbers were taken with

**The probe on K**: `--budget=0 --threads=1 --edit`, under `--max-fps 60`,
on one CPU on two cores — `CPUQuota=100%`, `MemoryMax=2G`, `taskset -c
0-1` — with the profile `low`, three runs. The command as the scenario's
draft runs it (`:2155-2187`; the coast guide gives the same one with
`env` inside `timeout`, `rust/docs/COAST_BENCH.md:459-466`), from the
root of the repository, after the library was built and installed
(`rust/docs/COAST_BENCH.md:441-452`; the draft, `:2204-2209`):

```sh
env XDG_DATA_HOME=<a private data folder> timeout 240 systemd-run --user --scope --quiet \
    -p CPUQuota=100% -p MemoryMax=2G taskset -c 0-1 \
    godot --headless --max-fps 60 --path rust/demo \
    --script tools/stream_probe.gd -- --budget=0 --threads=1 --edit
```

- **The profile is not a flag.** The command has no `--profile`: `auto`
  is the default, and within the scope it is `low`
  (`rust/docs/COAST_BENCH.md:434-436`,
  `rust/docs/RELEASE_GATE.md:225-226`). What a run had is in the
  `profile=` of each of its lines.
- **The budget in milliseconds stays.** `--budget=0` removes the budget
  in meshes; without `--budget-msec` the probe takes the demo's, eight,
  and every line prints `budget=0 budget_msec=8`
  (`rust/demo/tools/stream_probe.gd:33-36`, `:85`). These are the coast
  guide's flags, not the release gate's, whose probe runs
  `--budget-msec=0 --edit` (`rust/docs/RELEASE_GATE.md:230-237`).
- **K is an emulation**: one CPU on two cores, given to a Godot that
  renders nothing (`rust/docs/RELEASE_GATE.md:10-17`).

**Criterion**: `cargo bench --locked -p voxel-core --bench <bench> --
<filter> --warm-up-time 1 --measurement-time 3`, from `rust/` (the
draft, `:1596-1600`); a session is three runs of one binary for the
target rows and two for the control rows (`:2426-2427`), and the number
the rule reads is the median over the runs, per id (`:1608-1612`).

## Base of round 3 — block_task_bench, filter `halo`, three runs (medians)

_Recorded 2026-12-25 19:04:56 from the output of the commands._

- block_task/single/sphere_16_halo: 29.607 µs (медиана 3 прогонов; последний: 29.695 µs — 29.820 µs — 29.987 µs)
- block_task/single/sphere_16_halo_lod_hint: 33.710 µs (медиана 3 прогонов; последний: 33.494 µs — 33.710 µs — 33.974 µs)
- block_task/single/sphere_r12_halo: 20.420 µs (медиана 3 прогонов; последний: 20.287 µs — 20.358 µs — 20.451 µs)
- block_task/single/sphere_r12_halo_lod_hint: 31.754 µs (медиана 3 прогонов; последний: 31.708 µs — 31.754 µs — 31.798 µs)
- block_task/single/fjord_16_halo: 20.090 µs (медиана 3 прогонов; последний: 19.800 µs — 19.827 µs — 19.858 µs)
- block_task/single/fjord_16_halo_lod_hint: 26.634 µs (медиана 3 прогонов; последний: 26.347 µs — 26.387 µs — 26.442 µs)
- block_task/single/fjord_16_dense_halo: 10.032 µs (медиана 3 прогонов; последний: 10.031 µs — 10.037 µs — 10.044 µs)
- block_task/single/fjord_16_dense_halo_lod_hint: 9.972 µs (медиана 3 прогонов; последний: 10.024 µs — 10.028 µs — 10.031 µs)

## Base of round 3 — streams_bench, filter `block_codec`, two runs (the control)

_Recorded 2026-12-25 19:04:56 from the output of the commands._

- streams/block_codec/serialize_compress_lz4: 4.893 µs (медиана 2 прогонов; последний: 4.8922 µs — 4.8990 µs — 4.9074 µs)
- streams/block_codec/decompress_deserialize_lz4: 1.041 µs (медиана 2 прогонов; последний: 1.0349 µs — 1.0352 µs — 1.0355 µs)

## The library of the probe — база круга 3

_Recorded 2026-12-25 19:07:14 from the output of the commands._

Built from 69cb0ed5a852969c9abd0caadb92aed1efc996a0, with the working tree as it stood when the build began.

## Master merged again, at the owner's request

_Recorded 2026-12-25 19:07:26 from the output of the commands._

Commits of master that were waiting:
8685a24 18:53 Reuse anchor paths on repeated cuts and skip unused mine diagnostics
5f07dce 18:19 Verify coupled updates across collapse, checkpoint recovery and rendered passage checks

Outcome: 2 коммитов master ждут: рабочее дерево нечистое. HEAD after it: 69cb0ed5.

## Where the rows above come from

_Recorded 2026-12-25 19:08:53 from the output of the commands._

The sections before this note, when there are any, were written on the tree before master was merged the second time, at the owner's request. The base of the round is measured again after that merge, below.
