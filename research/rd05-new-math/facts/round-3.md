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

## Master merged again, at the owner's request

_Recorded 2026-12-25 19:16:31 from the output of the commands._

Commits of master that were waiting:
8685a24 18:53 Reuse anchor paths on repeated cuts and skip unused mine diagnostics
5f07dce 18:19 Verify coupled updates across collapse, checkpoint recovery and rendered passage checks

Outcome: влито ещё 2 коммитов master. HEAD after it: 8fc8e7bb.

## Master merged a third time, by hand, at the owner's request

_Recorded 2026-12-25 19:28:50 from the output of the commands._

The second merge took `8685a24` as the tip of master. Master had one commit more at that moment, `50b80e6` ("Show Rivenfjord demos, gameplay footage and measured CPU costs before setup", committed 19:13:34), which the fetch of that merge did not see. It was merged by hand while the scout of the second merge was reading and before the base of the round was measured: `10c8f1f`, "Merge master into poc_new_math_formula a third time, at the owner's request", parents `8fc8e7b` and `50b80e6`, 66 files, no conflict, nothing of master left outside the branch.

What the commit touches: 43 `.md`, 12 `.jpg`, 3 `.svg`, 2 `.py` (`rust/scripts/physics/rollin_chart.py` and `rust/scripts/tests/test_demo_guides.py`, both new), `doc/mkdocs.yml`, `.gitignore`, and four files of the site under `doc/source/` (`.js`, `.css`, `.webp`, `.mp4`). No Rust source, no scene or script of the demo: the benches and the probe measure the same binaries as before it.

The one step of the gate the commit could touch was run at once from `rust/`: `python3 -m unittest discover -s scripts/tests` gave 449 tests, 1 failure — `test_consolidation.Consolidation.test_every_study_names_a_consumer_and_scope`: the register `research/ADOPTION.md`, which master brought with `1288eeb`, names no consumer for `rd05-new-math/README.md`. The failure was the branch's own, a study directory without a row in the register. It had been red since the merge `dd516cb` at 18:22 brought the test, and no one saw it: the fast gates the scenario runs after a merge are `cargo fmt`, `cargo clippy`, `cargo test` and the unwrap ratchet, and the whole check waits for the end of the round. A row was added to the register (`1857329`: scope Default, consumer `rust/voxel-core/src/generators/fjord.rs`, the study open), and the same command gave 449 tests, OK.

```
10c8f1f | 19:23:01 | Merge master into poc_new_math_formula a third time, at the owner's request   (parents 8fc8e7b 50b80e6)
1857329 | 19:28:26 | R&D 5: register the study in the adoption register
master commits not in the branch after the merge: 0
```

## Base of round 3 — block_task_bench, filter `halo`, three runs (medians)

_Recorded 2026-12-25 19:51:21 from the output of the commands._

- block_task/single/sphere_16_halo: 29.594 µs (медиана 3 прогонов; последний: 29.560 µs — 29.611 µs — 29.663 µs)
- block_task/single/sphere_16_halo_lod_hint: 33.456 µs (медиана 3 прогонов; последний: 33.513 µs — 33.517 µs — 33.521 µs)
- block_task/single/sphere_r12_halo: 20.178 µs (медиана 3 прогонов; последний: 20.156 µs — 20.162 µs — 20.167 µs)
- block_task/single/sphere_r12_halo_lod_hint: 31.450 µs (медиана 3 прогонов; последний: 31.370 µs — 31.373 µs — 31.376 µs)
- block_task/single/fjord_16_halo: 19.838 µs (медиана 3 прогонов; последний: 19.834 µs — 19.838 µs — 19.842 µs)
- block_task/single/fjord_16_halo_lod_hint: 26.357 µs (медиана 3 прогонов; последний: 26.234 µs — 26.236 µs — 26.239 µs)
- block_task/single/fjord_16_dense_halo: 9.916 µs (медиана 3 прогонов; последний: 9.8942 µs — 9.8976 µs — 9.9041 µs)
- block_task/single/fjord_16_dense_halo_lod_hint: 9.916 µs (медиана 3 прогонов; последний: 9.9079 µs — 9.9098 µs — 9.9115 µs)

## Base of round 3 — streams_bench, filter `block_codec`, two runs (the control)

_Recorded 2026-12-25 19:51:21 from the output of the commands._

- streams/block_codec/serialize_compress_lz4: 4.877 µs (медиана 2 прогонов; последний: 4.8667 µs — 4.8680 µs — 4.8703 µs)
- streams/block_codec/decompress_deserialize_lz4: 1.030 µs (медиана 2 прогонов; последний: 1.0323 µs — 1.0332 µs — 1.0340 µs)

## The library of the probe — база круга 3

_Recorded 2026-12-25 19:53:30 from the output of the commands._

Built from 0b06a497ca5f6a2a776e3543e662c3166ff236ab, with the working tree as it stood when the build began.

## Base of round 3 — the probe on K, three runs, raw lines

_Recorded 2026-12-25 19:54:26 from the output of the commands._

### база круга 3, K, прогон 1 — exit 0,,PROBE arrival max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=84.2 worst_ms=17.2 over18=0 over25=0 probe_us=117 publish_usec_max=6139 publish_usec_sum=10428 render_ops=593 render_uploads=152 publish_usec_op=18 publish_usec_upload=61 resident_mesh_bytes=7785728 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=1104 meshes_built=432 load_usec=23046 mesh_usec=9685,PROBE teleport max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=83.2 worst_ms=17.3 over18=0 over25=0 probe_us=158 publish_usec_max=8005 publish_usec_sum=13544 render_ops=965 render_uploads=115 publish_usec_op=14 publish_usec_upload=104 resident_mesh_bytes=10201856 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=792 meshes_built=256 load_usec=17572 mesh_usec=5907,PROBE flight max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=0.0 worst_ms=17.6 over18=0 over25=0 probe_us=244 publish_usec_max=9157 publish_usec_sum=347051 render_ops=8433 render_uploads=1023 publish_usec_op=41 publish_usec_upload=310 resident_mesh_bytes=28626944 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=4992 meshes_built=2272 load_usec=183689 mesh_usec=98096,PROBE back max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=65.6 worst_ms=17.2 over18=0 over25=0 probe_us=203 publish_usec_max=5401 publish_usec_sum=6126 render_ops=367 render_uploads=8 publish_usec_op=17 publish_usec_upload=661 resident_mesh_bytes=28626944 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=72 meshes_built=32 load_usec=3194 mesh_usec=1504,PROBE edit rest n=1 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=32.1 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=2 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=33.0 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=3 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=32.6 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=4 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=32.6 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=5 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.4 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=1 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=33.1 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=2 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.2 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=3 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=32.7 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=4 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=32.5 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=5 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.4 stream_starved_updates=0 longest_stream_starved_run=0
### база круга 3, K, прогон 2 — exit 0,,PROBE arrival max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=100.4 worst_ms=17.2 over18=0 over25=0 probe_us=165 publish_usec_max=7953 publish_usec_sum=14410 render_ops=633 render_uploads=152 publish_usec_op=23 publish_usec_upload=84 resident_mesh_bytes=7785728 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=1104 meshes_built=432 load_usec=30977 mesh_usec=13145,PROBE teleport max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=99.3 worst_ms=17.3 over18=0 over25=0 probe_us=161 publish_usec_max=8480 publish_usec_sum=18302 render_ops=965 render_uploads=115 publish_usec_op=19 publish_usec_upload=145 resident_mesh_bytes=10201856 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=792 meshes_built=256 load_usec=22608 mesh_usec=8264,PROBE flight max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=0.0 worst_ms=17.5 over18=0 over25=0 probe_us=273 publish_usec_max=9105 publish_usec_sum=346520 render_ops=8433 render_uploads=1023 publish_usec_op=41 publish_usec_upload=309 resident_mesh_bytes=28626944 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=4992 meshes_built=2272 load_usec=182350 mesh_usec=99340,PROBE back max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=66.5 worst_ms=17.4 over18=0 over25=0 probe_us=141 publish_usec_max=5442 publish_usec_sum=6216 render_ops=367 render_uploads=8 publish_usec_op=17 publish_usec_upload=665 resident_mesh_bytes=28626944 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=72 meshes_built=32 load_usec=3551 mesh_usec=1182,PROBE edit rest n=1 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=32.7 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=2 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=32.7 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=3 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=32.4 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=4 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=33.2 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=5 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.0 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=1 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=32.9 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=2 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.1 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=3 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=32.7 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=4 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=32.8 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=5 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.3 stream_starved_updates=0 longest_stream_starved_run=0
### база круга 3, K, прогон 3 — exit 0,,PROBE arrival max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=100.4 worst_ms=17.1 over18=0 over25=0 probe_us=165 publish_usec_max=7950 publish_usec_sum=14053 render_ops=604 render_uploads=152 publish_usec_op=23 publish_usec_upload=83 resident_mesh_bytes=7785728 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=1104 meshes_built=432 load_usec=31279 mesh_usec=12930,PROBE teleport max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=82.7 worst_ms=17.2 over18=0 over25=0 probe_us=168 publish_usec_max=8610 publish_usec_sum=17546 render_ops=965 render_uploads=115 publish_usec_op=18 publish_usec_upload=137 resident_mesh_bytes=10201856 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=792 meshes_built=256 load_usec=23154 mesh_usec=8683,PROBE flight max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=0.0 worst_ms=17.8 over18=0 over25=0 probe_us=270 publish_usec_max=9016 publish_usec_sum=347733 render_ops=8433 render_uploads=1023 publish_usec_op=41 publish_usec_upload=310 resident_mesh_bytes=28626944 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=4992 meshes_built=2272 load_usec=175377 mesh_usec=93672,PROBE back max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=65.8 worst_ms=17.2 over18=0 over25=0 probe_us=169 publish_usec_max=4914 publish_usec_sum=5621 render_ops=367 render_uploads=8 publish_usec_op=15 publish_usec_upload=606 resident_mesh_bytes=28626944 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=72 meshes_built=32 load_usec=3120 mesh_usec=956,PROBE edit rest n=1 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=32.6 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=2 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=32.8 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=3 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.0 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=4 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=33.0 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=5 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=32.8 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=1 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=32.6 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=2 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.3 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=3 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.3 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=4 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=32.7 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=5 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.3 stream_starved_updates=0 longest_stream_starved_run=0

## Where each row runs: the depth of the SDF channel, read from the code

_Recorded 2026-12-25 20:12:20 from the output of the commands._

Read from the tree, not measured; written by Accretia after the engineer of this step asked whether rows `_b32` were wanted in `block_task_bench`, and after a reading of the same lines.

- **The demo sets no format.** No `set_format(`, `VoxelFormat` or `format_resource` in `rust/demo` (`*.gd`, `*.tscn`, `*.tres`). A `VoxelLodTerrain` takes `resolve_core_format(None)`, which gives the SDF channel `Bit32` — `rust/voxel-gdext/src/terrain.rs:4622-4634`. So the demo, and the probe on K that runs it, hold the SDF at Bit32. The quality profile does not touch it either (the engineer's reading of `rust/demo/quality.gd:172-186`: `apply` writes LOD counts, distances and the viewport).
- **The core's own default is `Bit16`** — `rust/voxel-core/src/storage/voxel_buffer.rs:176`. The binding is what makes the depth of the demo Bit32.
- **`generator_bench`.** The rows of rounds 1 and 2 — `generators/fjord_16`, `fjord_16_scalar`, `fjord_16_lanes` — fill a buffer at Bit16 (`rust/voxel-core/benches/generator_bench.rs:139-141`). The A/B of round 2, 30.386 → 16.790 µs a block, was taken at a depth the demo does not run.
- **`block_task_bench`.** Its four Fjord rows — `fjord_16_halo`, `fjord_16_halo_lod_hint`, `fjord_16_dense_halo`, `fjord_16_dense_halo_lod_hint` — already take their format with the SDF at Bit32 (`rust/voxel-core/benches/block_task_bench.rs:257-263`); its sphere rows are at Bit16 (`:196`). No row `_b32` was added there: it would have been an exact duplicate of its row.
- **What this step adds:** three rows of the generator at Bit32 — `generators/fjord_16_b32`, `fjord_16_b32_scalar`, `fjord_16_b32_lanes` (`generator_bench.rs:142-144`): the same generator, block, origin and arm as their rows at Bit16, the depth alone different.

So the table below reads so: in `generator_bench` the rows without `_b32` are at Bit16 and those with it at Bit32; in `block_task_bench` every Fjord row is at Bit32, the depth of the demo.

## The Fjord column at two depths — generator_bench and block_task_bench, filter `fjord_16`, three runs (medians)

_Recorded 2026-12-25 20:34:11 from the output of the commands._

- generators/fjord_16: 29.681 µs (медиана 3 прогонов; последний: 29.780 µs — 29.865 µs — 29.978 µs)
- generators/fjord_16_scalar: 28.321 µs (медиана 3 прогонов; последний: 28.403 µs — 28.623 µs — 28.864 µs)
- generators/fjord_16_lanes: 16.853 µs (медиана 3 прогонов; последний: 16.812 µs — 16.853 µs — 16.906 µs)
- generators/fjord_16_b32: 26.264 µs (медиана 3 прогонов; последний: 26.140 µs — 26.155 µs — 26.174 µs)
- generators/fjord_16_b32_scalar: 23.913 µs (медиана 3 прогонов; последний: 24.294 µs — 24.452 µs — 24.635 µs)
- generators/fjord_16_b32_lanes: 16.169 µs (медиана 3 прогонов; последний: 16.160 µs — 16.167 µs — 16.175 µs)
- block_task/single/fjord_16_halo: 19.821 µs (медиана 3 прогонов; последний: 19.901 µs — 19.972 µs — 20.067 µs)
- block_task/single/fjord_16_halo_lod_hint: 26.361 µs (медиана 3 прогонов; последний: 26.242 µs — 26.304 µs — 26.390 µs)
- block_task/single/fjord_16_dense_halo: 9.965 µs (медиана 3 прогонов; последний: 9.9614 µs — 9.9651 µs — 9.9691 µs)
- block_task/single/fjord_16_dense_halo_lod_hint: 9.951 µs (медиана 3 прогонов; последний: 10.004 µs — 10.014 µs — 10.027 µs)

## Master merged a fourth time, by hand, at the owner's request

_Recorded 2026-12-25 20:34:24 from the output of the commands._

Three commits of master had landed after the base of the round was measured: `92751d0` ("Render and edit a saved rail wall in a standalone Rust host on Metal and Vulkan", 19:44:58), `3d76b90` ("Stream and restore Deep Shift chunks across edited seams in the Rust host", 20:04:22) and `4376541` ("Prefetch mine chunks and reject stale geometry after cuts and reversals", 20:30:15). They were merged by hand while the step of the demo depth was in its repair, between two git operations of the scenario: `e86b220`, "Merge master into poc_new_math_formula a fourth time, at the owner's request", parents `0b06a49` and `4376541`, 53 files, no conflict, nothing of master left outside the branch.

None of the 53 is under `rust/voxel-core/` or `rust/voxel-gdext/`, and none is the probe, `quality.gd` or `world.gd` of the demo. `rust/Cargo.toml` and `rust/Cargo.lock` are not among them: `rust/riven-host`, 17 files, is not a member of the measured workspace. So the base of the round, taken on `0b06a49`, and what is measured after this merge come from the same sources. The one file of the demo is `rust/demo/tools/host_control.gd`, which nothing under `rust/demo` names beside itself.

The gate's Python tests, from `rust/`: `python3 -m unittest discover -s scripts/tests` — 456 tests, OK, seven more than after the third merge, among them master's `test_prefetch_report.py` and `test_stream_report.py`. The register got three rows from master (D1, D2, D3); the row of R&D 5 stayed.

```
e86b220 | 20:33:18 | Merge master into poc_new_math_formula a fourth time, at the owner's request   (parents 0b06a49 4376541)
master commits not in the branch after the merge: 0
```

## The library of the probe — счётчики круга 3

_Recorded 2026-12-25 22:23:29 from the output of the commands._

Built from 4f6c0fcedade2c5ddb71e3248b4639eae65bf2ad, with the working tree as it stood when the build began.

## The counters of round 3 — the probe on K, three runs, raw lines

_Recorded 2026-12-25 22:24:25 from the output of the commands._

### счётчики круга 3, K, прогон 1 — exit 0,,PROBE arrival max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=84.0 worst_ms=17.2 over18=0 over25=0 probe_us=218 publish_usec_max=5915 publish_usec_sum=10174 render_ops=593 render_uploads=152 publish_usec_op=17 publish_usec_upload=59 resident_mesh_bytes=7785728 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=1104 meshes_built=432 load_usec=23842 mesh_usec=9597 runner_parked_usec=530968 runner_dispatch_usec=821 runner_task_usec=33545 queue_max=1104 publish_collider_usec_sum=4596 publish_collider_usec_max=4394 publish_free_usec_sum=20 publish_free_usec_max=13 publish_array_usec_sum=4732 publish_array_usec_max=3416,PROBE teleport max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=82.6 worst_ms=17.1 over18=0 over25=0 probe_us=253 publish_usec_max=8400 publish_usec_sum=17227 render_ops=965 render_uploads=115 publish_usec_op=18 publish_usec_upload=133 resident_mesh_bytes=10201856 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=792 meshes_built=256 load_usec=22937 mesh_usec=8174 runner_parked_usec=567097 runner_dispatch_usec=764 runner_task_usec=31211 queue_max=792 publish_collider_usec_sum=11540 publish_collider_usec_max=7773 publish_free_usec_sum=49 publish_free_usec_max=26 publish_array_usec_sum=4280 publish_array_usec_max=3735,PROBE flight max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=0.0 worst_ms=17.4 over18=0 over25=0 probe_us=276 publish_usec_max=9244 publish_usec_sum=344431 render_ops=8433 render_uploads=1023 publish_usec_op=41 publish_usec_upload=308 resident_mesh_bytes=28626944 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=4992 meshes_built=2272 load_usec=184575 mesh_usec=98000 runner_parked_usec=5159973 runner_dispatch_usec=6330 runner_task_usec=283402 queue_max=240 publish_collider_usec_sum=270643 publish_collider_usec_max=8212 publish_free_usec_sum=759 publish_free_usec_max=40 publish_array_usec_sum=50567 publish_array_usec_max=2485,PROBE back max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=66.0 worst_ms=17.1 over18=0 over25=0 probe_us=248 publish_usec_max=5006 publish_usec_sum=5793 render_ops=367 render_uploads=8 publish_usec_op=16 publish_usec_upload=611 resident_mesh_bytes=28626944 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=72 meshes_built=32 load_usec=3452 mesh_usec=1378 runner_parked_usec=577323 runner_dispatch_usec=110 runner_task_usec=4845 queue_max=72 publish_collider_usec_sum=4744 publish_collider_usec_max=4457 publish_free_usec_sum=4 publish_free_usec_max=2 publish_array_usec_sum=421 publish_array_usec_max=421,PROBE edit rest n=1 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.2 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=2 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=32.8 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=3 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=32.8 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=4 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=32.8 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=5 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=32.8 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=1 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=32.9 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=2 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.5 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=3 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=32.9 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=4 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=33.3 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=5 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=32.9 stream_starved_updates=0 longest_stream_starved_run=0
### счётчики круга 3, K, прогон 2 — exit 0,,PROBE arrival max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=100.6 worst_ms=17.1 over18=0 over25=0 probe_us=247 publish_usec_max=7984 publish_usec_sum=14642 render_ops=621 render_uploads=152 publish_usec_op=24 publish_usec_upload=87 resident_mesh_bytes=7785728 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=1104 meshes_built=432 load_usec=31539 mesh_usec=12988 runner_parked_usec=535869 runner_dispatch_usec=1073 runner_task_usec=44673 queue_max=1104 publish_collider_usec_sum=6705 publish_collider_usec_max=6428 publish_free_usec_sum=35 publish_free_usec_max=26 publish_array_usec_sum=6797 publish_array_usec_max=5469,PROBE teleport max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=99.7 worst_ms=17.5 over18=0 over25=0 probe_us=223 publish_usec_max=8445 publish_usec_sum=17664 render_ops=965 render_uploads=115 publish_usec_op=18 publish_usec_upload=140 resident_mesh_bytes=10201856 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=792 meshes_built=256 load_usec=22788 mesh_usec=7748 runner_parked_usec=568629 runner_dispatch_usec=728 runner_task_usec=30634 queue_max=792 publish_collider_usec_sum=11742 publish_collider_usec_max=7818 publish_free_usec_sum=59 publish_free_usec_max=29 publish_array_usec_sum=4587 publish_array_usec_max=3756,PROBE flight max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=0.0 worst_ms=17.6 over18=0 over25=0 probe_us=278 publish_usec_max=9007 publish_usec_sum=348723 render_ops=8433 render_uploads=1023 publish_usec_op=41 publish_usec_upload=310 resident_mesh_bytes=28626944 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=4992 meshes_built=2272 load_usec=176768 mesh_usec=93201 runner_parked_usec=5188780 runner_dispatch_usec=6232 runner_task_usec=270796 queue_max=240 publish_collider_usec_sum=272705 publish_collider_usec_max=8098 publish_free_usec_sum=804 publish_free_usec_max=28 publish_array_usec_sum=50977 publish_array_usec_max=2192,PROBE back max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=65.8 worst_ms=17.2 over18=0 over25=0 probe_us=236 publish_usec_max=4975 publish_usec_sum=5682 render_ops=367 render_uploads=8 publish_usec_op=15 publish_usec_upload=608 resident_mesh_bytes=28626944 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=72 meshes_built=32 load_usec=2843 mesh_usec=1408 runner_parked_usec=561922 runner_dispatch_usec=104 runner_task_usec=4264 queue_max=72 publish_collider_usec_sum=4746 publish_collider_usec_max=4464 publish_free_usec_sum=5 publish_free_usec_max=3 publish_array_usec_sum=413 publish_array_usec_max=413,PROBE edit rest n=1 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=32.6 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=2 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=33.3 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=3 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=32.5 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=4 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=32.6 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=5 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=32.7 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=1 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=33.0 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=2 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.2 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=3 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=32.9 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=4 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=33.0 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=5 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=32.8 stream_starved_updates=0 longest_stream_starved_run=0
### счётчики круга 3, K, прогон 3 — exit 0,,PROBE arrival max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=100.4 worst_ms=17.7 over18=0 over25=0 probe_us=218 publish_usec_max=7980 publish_usec_sum=14331 render_ops=604 render_uploads=152 publish_usec_op=24 publish_usec_upload=85 resident_mesh_bytes=7785728 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=1104 meshes_built=432 load_usec=31712 mesh_usec=13562 runner_parked_usec=534913 runner_dispatch_usec=1085 runner_task_usec=45424 queue_max=1104 publish_collider_usec_sum=6543 publish_collider_usec_max=6284 publish_free_usec_sum=30 publish_free_usec_max=21 publish_array_usec_sum=6721 publish_array_usec_max=5272,PROBE teleport max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=83.0 worst_ms=17.3 over18=0 over25=0 probe_us=239 publish_usec_max=8671 publish_usec_sum=17588 render_ops=965 render_uploads=115 publish_usec_op=18 publish_usec_upload=136 resident_mesh_bytes=10201856 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=792 meshes_built=256 load_usec=23185 mesh_usec=8778 runner_parked_usec=550494 runner_dispatch_usec=759 runner_task_usec=32063 queue_max=792 publish_collider_usec_sum=11794 publish_collider_usec_max=7957 publish_free_usec_sum=46 publish_free_usec_max=24 publish_array_usec_sum=4357 publish_array_usec_max=3756,PROBE flight max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=0.0 worst_ms=18.0 over18=0 over25=0 probe_us=280 publish_usec_max=9069 publish_usec_sum=348825 render_ops=8433 render_uploads=1023 publish_usec_op=41 publish_usec_upload=310 resident_mesh_bytes=28626944 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=4992 meshes_built=2272 load_usec=181879 mesh_usec=99187 runner_parked_usec=5177262 runner_dispatch_usec=6700 runner_task_usec=281926 queue_max=240 publish_collider_usec_sum=272589 publish_collider_usec_max=8106 publish_free_usec_sum=825 publish_free_usec_max=41 publish_array_usec_sum=51865 publish_array_usec_max=2264,PROBE back max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=65.8 worst_ms=17.4 over18=0 over25=0 probe_us=261 publish_usec_max=5356 publish_usec_sum=6191 render_ops=367 render_uploads=8 publish_usec_op=17 publish_usec_upload=655 resident_mesh_bytes=28626944 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0 blocks_loaded=72 meshes_built=32 load_usec=3266 mesh_usec=1151 runner_parked_usec=578326 runner_dispatch_usec=104 runner_task_usec=4430 queue_max=72 publish_collider_usec_sum=4968 publish_collider_usec_max=4652 publish_free_usec_sum=5 publish_free_usec_max=3 publish_array_usec_sum=542 publish_array_usec_max=542,PROBE edit rest n=1 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.5 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=2 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=33.6 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=3 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=32.6 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=4 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=33.2 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit rest n=5 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=32.5 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=1 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=32.4 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=2 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.5 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=3 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=32.7 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=4 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=33.1 stream_starved_updates=0 longest_stream_starved_run=0,PROBE edit flight n=5 max_fps=60 budget=0 budget_msec=8 threads=1 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.1 stream_starved_updates=0 longest_stream_starved_run=0

## The whole check at the end of round 3

_Recorded 2026-12-25 22:55:44 from the output of the commands._

rust/scripts/verify.sh --with-godot

verify: OK, 12 steps run, 3 skipped
