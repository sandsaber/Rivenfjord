# Release gate

The fifteen criteria the plan of the hardening set for its end, each with
the command that measures it, the number it gave on the build the plan ends
with, `858322359` of 19 December 2026, the threshold and the verdict. The
plan was drawn from an audit of `570dd19f9`; where a criterion is a change
against that audit, the base is a copy of that commit's tree built outside
the repository, and the two sides ran in turn, in one series, on one day.

**On a real weak machine and a weak video card only the owner measures this
gate: the configuration K is an emulation.** K is one CPU on two cores,
given by a systemd scope (`CPUQuota=100%`, `MemoryMax=2G`, `taskset -c 0-1`)
to a Godot that renders nothing, under `--max-fps 60`, on a desktop of 32
hardware threads. It shows what the paging costs on one thread. It shows
nothing of a weak GPU, of slow memory, of a phone that throttles or of a
drive that seeks: no number here says how the demo looks or runs on weak
hardware.

Every number is of this machine and this day, which another session shared:
run a command again before quoting its number elsewhere. The library of the
demo was built from the tree of `858322359` and names it: every line of the
probe below begins `PROBE build=858322359 godot=4.8-stable (arch_linux)`. The
probe reads that from `VoxelEngine.get_version_git_hash()`, which the build
script embeds; a cached run of that script could carry an empty hash, as the
library of an earlier series of runs on the same sources did. The script
embeds an empty hash no longer: it watches the directories git names for
the checkout, a worktree's included, so that a new commit runs it again,
and where git names no commit it embeds `not-a-git-checkout` and, inside
a checkout, warns. Where `build=` prints neither a hash nor that marker,
delete the
`target/release/build/voxel-gdext-*/` whose `output` holds an empty
`VOXEL_GIT_HASH` and build again.

Toolchain 1.96.1, Godot 4.8.stable. Commands run from `rust/`, the Godot
ones from the root of the repository.

## The criteria

| # | Criterion | Number on `858322359` | Threshold | Verdict | What remains |
|---|---|---|---|---|---|
| 1 | Optimization: generation of a graph, the compiled path | `ground_16` 42.48 µs, the base 93.55: 2.20 times; `ground_16_fbm` 112.8 against 235.1: 2.08 times; the voxels in the same bits | `ground_16` ≤ 66.6 µs (1.4 times), the plan's goal 1.8 times; `ground_16_fbm`: the kernel 1.5 times faster a value; the same voxels | met | nothing for the plan |
| 2 | Optimization: the noise kernel, bits against the crate and the C++, speed | 0 different from the crate and from the C++ golden (9 tests, debug and release); a value: 2D 8.63 → 4.09 ns (2.11 times), 3D 17.73 → 7.36 (2.41), the least of any set 1.87; the fractals and the rotations 2.50–2.72 | 0 different; ≥ 1.5 times for 2D and for 3D | met | NEON on one device only, under [Not verified](#not-verified) |
| 3 | Optimization: the Fjord generator of the demo | `fjord_16` 29.87 µs, the base 49.26: 1.65 times; the voxels in the same bits | ≥ 1.12 times; the same voxels | met | nothing for the plan |
| 4 | Optimization: the block of meshing | `single/sphere_16` 42.68 µs at the median of twelve pairs, the base 42.45: 0.5 per cent more; the block prints as generation 13.22, assembly 2.55, kernel 26.58 and output 0.32 µs. Measured again after the decision, the base `570dd19f9` and `70a05dada` from clean checkouts: the block 43.33 against 43.40 µs, the means of six pairs, HEAD dearer in three; the kernel alone 27.88–28.10 against 26.87–27.08 in three series, dearer in each of twenty pairs; with the functions of both aligned to 64 bytes 26.91 against 26.89 | ≤ 38.0 µs (−10 per cent) where D1 finds an article of a quarter of the block outside the kernel, to be taken by X4; otherwise the block not dearer than the base and the decomposition printed; the first branch dropped by the owner on 20 December 2026 | **met** by the owner's decision of 20 December 2026: the block is not dearer than its base, on the day of the audit and after the decision, and the decomposition is printed | nothing for the plan; the kernel alone reads 3.7–4.0 per cent dearer at HEAD as the two are built, which is the place of its code in the binary — aligned otherwise the two are equal, and HEAD's kernel alone 4.2 per cent quicker, a lead for the extension under [Not verified](#not-verified); the 42.68 µs is the block of the bench, whose gather generates the padding, and the block a terrain gives a task is `single/sphere_16_halo`, not yet measured on a quiet host |
| 5 | Optimization: publication on K | with the demo's budget of 8000 µs the arrival calms in 100.2 ms and the teleport in 83.0–83.1, without one in 100.2–100.3 and 83.0–83.1; no frame over 18 or 25 ms either way; the worst update is at most 0.40 ms over the budget at the teleport and 0.85 in the flight, and the costliest operation on K is 1.41–1.86 ms | for the demo's budget: the worst update within the costliest operation of the budget in all three runs, at most one frame over 25 ms a phase in each and none in two of them, and a time to calm at most 1.6 times that without the budget, in both phases, in each run | met | nothing for the plan |
| 6 | Optimization: the latency of an edit on `VoxelLodTerrain` | with the demo's budget a stroke shows in 2 frames in flight (33.0–33.3 ms) and in 2 at rest (32.8–33.3 ms), 15 strokes each over three runs; none refused, none outrun; the stream waited 0 updates | in flight ≤ 3 frames (50 ms) in all three runs; at rest ≤ 2 frames | met | nothing for the plan |
| 7 | Weak machines: threads by policy | `set_thread_count(0)` is taken: on K `get_hardware_threads()` gives 1 and the pool 1 thread; on the whole machine 32 and 16 | exactly 1 on K and 16 on 32; `get_hardware_threads()` on K ≤ 2; the demo starts on the automatic count | met | the demo's own start without arguments was read in `world.gd:90`, not run |
| 8 | Weak machines: the `low` profile on K | `auto` picks `low`; `apply(low)` reads back 4 levels, colliders on LOD 0, the viewer at 128 voxels, the viewport at 0.75; the terrain of `low` is 77.4 per cent of `high` in vertices at three poses and so is `medium`'s; the flora 3.8–4.2 and 17.5–19.3 per cent; no frame over 25 ms on `low` or `medium`; `QUALITY PASS 103 checks` | `low` ≤ 50 per cent of `high`, `medium` ≤ 75; frames by the rule of criterion 5 | **not met** for the terrain, by the owner's decision of 18 December 2026: `low` keeps four levels | nothing for the plan; three levels for `low` would end the terrain 131–189 voxels from the viewer where the fog is less than half closed, and go only with a fog by profile, which nobody has asked for |
| 9 | Server: the core without Godot from end to end | `SERVER OK`; 0 crates named godot in the tree of the core | the line `SERVER OK`; 0 | met | nothing for the plan |
| 10 | Server: integrity of a region | 238 920 single-bit flips in a file of version 4 and 5 584 in one of version 3: 0 unnoticed, 0 palette changes, in debug and in release | every flip refused or the same blocks and the same palette; 0 unnoticed | met in the states the test takes; **not reached** for the undo record of an interrupted save in two of its states, by the owner's decision of 20 December 2026 | nothing for the plan: a save keeps its commit point and the two states stay as they are; `doc/source/streams.md` has them |
| 11 | Server: replication | 41 tests, among them `block_is_serialized_once_for_every_peer` and `new_session_is_applied_after_server_restart` | a block serialized once for every peer, the frames in the same bits; the session of the server in the frame, frames of version 1 taken as before | met | nothing for the plan |
| 12 | Production: the whole check in one command | `scripts/verify.sh --with-godot --with-api` on `0e5dfbffc`: rc = 0 and `verify: OK, 17 steps run, 2 skipped`, twice that evening, once from the workflow and once with its log kept; its 11 commands in the order of the job; the smoke driver's 20 checks with 0 failures; the Python tests 150; over its four `cargo test` commands 77 results of test binaries: 6433 passed, 0 failed, 12 ignored, a test counted for each command that runs it | the commands of the job in its order; rc = 0 | met | nothing for the plan; the two skipped are the ThreadSanitizer tests and the audit, which `--with-tsan` and `--with-audit` add |
| 13 | Production: the API against upstream in CI | `compare_upstream.py --fail-on-differ` is a step of `--with-api` and of the workflow; the Python tests hold both of its exits. On `0e5dfbffc`, on the dump of the build with the two script classes (83 classes) against upstream `44ef4bf1e`, rc = 0 on `0 declarations differ`: of 390 upstream properties present, 0 with another usage, order, group or hint and 17 resource hints left generic; of 305, 0 with another default; missing 19 methods, 36 properties, 0 accessors, 1 signal and 22 constants | with the flag rc = 0 on «0 declarations differ» and rc = 1 on any differing declaration, on a dump of the build with the two script classes | met | nothing for the plan; the missing members are the incompleteness of the port, which `port_status.json` tracks |
| 14 | Production: no panic on an input | the expression parser 23 tests in debug and in release; `.vox` 35 and 35; five fuzz targets 60 s each, 1 252 220, 39 669, 6 960, 21 274 338 and 1 913 932 runs, no crash; the ratchet of `unwrap` and `expect` holds | deep and malformed inputs give `Err` in both profiles; a model without models gives `Err`; the ratchet grows in no module | met | nothing for the plan; the window of 300 s of the workflow was not run, under [Not verified](#not-verified) |
| 15 | Optimization: the memory of resident meshes | the geometry retained: 7 785 728, 10 201 856, 28 626 944 and 28 626 944 bytes resident after the arrival, the teleport, the flight and the step back, 0 retained; released: 0 resident and 6 547 968–6 598 144, 7 184 384–7 199 744, 8 371 200–8 388 608 and 8 335 360–8 380 416 retained; the same time to calm, the same frames | both counts printed and held; released, the resident bytes ≤ 50 per cent of the base and the calm and the frames on K within 10 per cent of it | met | nothing for the plan; the switch stays on by default, by the decision of X10 |

Thirteen of the fifteen are met: ten with nothing remaining for the plan,
the two of production by the final verification of the third part, which ran
the whole of `scripts/verify.sh` with the smoke driver and the dumps against
upstream on `0e5dfbffc` and got rc = 0 and `0 declarations differ`, and the
block of meshing by the owner's decision of 20 December 2026, the block not
being dearer than its base. Two of the thirteen keep a part the owner chose
to leave as it is: the terrain of the `low` profile (8) and the undo record
of an interrupted save in two of its states (10). No criterion waits for a
decision; what was open and what was decided is in
[Decisions of the owner](#decisions-of-the-owner).

## Optimization: the graph, the noise and the block (1–4)

The base is a copy of the tree of `570dd19f9` outside the repository with two
harnesses it lacks, both taken from `05264cb41`: `generator_bench`, with its
entry in the manifest of the core, and the FBm block of `graph_bench`. For
the ids measured the harnesses are those of HEAD: `generator_bench.rs` has
not changed since, and `graph_bench.rs` differs from HEAD's in `graph/parts`
alone. The block was measured by each side with its own harness; the setup
of `single/sphere_16` is the same code in both. Base and HEAD ran in turn,
one run a side, 19 December 2026, 21:14–21:24, the load average of the
machine 2.1–2.5 at the start of each series. The times are the medians
criterion reports, in µs.

```sh
cargo bench --locked -p voxel-core --bench block_task_bench -- 'single/sphere_16$' --warm-up-time 1 --measurement-time 3
cargo bench --locked -p voxel-core --bench graph_bench -- 'single/ground_16(_fbm)?$' --warm-up-time 1 --measurement-time 3
cargo bench --locked -p voxel-core --bench generator_bench -- 'generators/fjord_16$' --warm-up-time 1 --measurement-time 3
```

| Benchmark | Base `570dd19f9` | HEAD `858322359` | The base over HEAD |
|---|---|---|---|
| `block_task/single/sphere_16` | 42.45 (42.23–42.93), 12 runs | 42.68 (42.32–43.56), 12 runs | 1.00 times |
| `graph/single/ground_16` | 93.55 (93.26–93.88), 5 runs | 42.48 (42.35–42.73), 5 runs | 2.20 times |
| `graph/single/ground_16_fbm` | 235.1 (232.9–236.9), 5 runs | 112.8 (112.5–113.4), 5 runs | 2.08 times |
| `generators/fjord_16` | 49.26 (49.00–49.48), 5 runs | 29.87 (29.74–30.18), 5 runs | 1.65 times |

A line of it, the first pair of the block, base then HEAD:

```
block_task/single/sphere_16
                        time:   [42.195 µs 42.229 µs 42.278 µs]
block_task/single/sphere_16
                        time:   [42.671 µs 42.710 µs 42.760 µs]
```

**The graph (1).** `ground_16` is 2.20 times quicker than the base, under the
66.6 µs of the criterion and past the 1.8 times the plan asked of the
compiled path; `ground_16_fbm` is 2.08 times quicker, and the kernel it goes
through is 2.50 times faster a value (`3d_fbm_block` in the table below),
over the 1.5 of X3. `end_to_end_pipeline` holds the compiled graph to the
single samples in the same bits on the lanes and off them: 8 tests pass.

**The noise kernel (2).** The base has no kernel to measure: the lanes are
read against the API of the crate in the same binary, on 4096 positions an
iteration. `noise_lanes_parity` passes its 9 tests in debug and in release,
`noise_lanes_extremes` its 3.

```sh
cargo test --locked -p voxel-core --test noise_lanes_parity
cargo test --locked -p voxel-core --release --test noise_lanes_parity
cargo bench --locked -p voxel-core --bench noise_lanes_bench --warm-up-time 1 --measurement-time 3
```

| Set of positions | The crate's API, ns a value | Four lanes | The crate over the lanes |
|---|---|---|---|
| `2d_block` | 8.63 | 4.09 | 2.11 |
| `2d_fjord` | 8.64 | 4.09 | 2.11 |
| `2d_random_signs` | 7.67 | 4.10 | 1.87 |
| `3d_block` | 17.73 | 7.36 | 2.41 |
| `3d_block_at_origin` | 16.06 | 7.37 | 2.18 |
| `3d_random_signs` | 17.05 | 7.44 | 2.29 |
| `2d_fbm_block` | 28.64 | 11.43 | 2.51 |
| `3d_fbm_block` | 53.44 | 21.25 | 2.51 |
| `3d_fbm_5_block` | 86.26 | 34.51 | 2.50 |
| `3d_ridged_block` | 54.65 | 21.23 | 2.57 |
| `3d_pingpong_block` | 60.74 | 22.47 | 2.70 |
| `3d_block_improve_xy` | 20.00 | 7.36 | 2.72 |
| `3d_block_improve_xz` | 19.31 | 7.40 | 2.61 |

**The Fjord generator (3).** 1.65 times quicker than the base, over the 1.12
of the criterion; `fjord_gives_the_same_bits_with_and_without_lanes` passes.

**The block (4).** D1 takes the block apart, and the bench prints it:

```sh
cargo bench --locked -p voxel-core --bench block_task_bench -- parts --warm-up-time 1 --measurement-time 3
cargo bench --locked -p voxel-core --bench transvoxel_bench -- sphere_16 --warm-up-time 1 --measurement-time 3
```

```
block_task/parts/generate_16
                        time:   [13.202 µs 13.224 µs 13.256 µs]
block_task/parts/gather_16
                        time:   [15.766 µs 15.774 µs 15.783 µs]
transvoxel/regular/sphere_16
                        time:   [26.557 µs 26.582 µs 26.621 µs]
```

`gather_16` is the padded buffer assembled with the 26 regions the generator
fills, so the assembly alone is 15.77 − 13.22 = 2.55 µs, 6.0 per cent of the
42.68 of the block; the output is the rest, 0.32. The criterion keeps its
threshold of 38.0 µs where D1 finds an article of a quarter of the block
outside the kernel, to be taken by X4. D1 found one: the generation of the
padding, 13.2 µs, 31 per cent of the block. So the threshold was not lifted,
and the block was 4.7 µs over it: **not met** as the criterion stood. X4 was
gated on the assembly alone being a quarter of the block; at 6.0 per cent it
is not, and no item of the plan has taken the generation since. Against its
base the block is within the day's spread: in twelve pairs HEAD is dearer in
six by 1.0–2.9 per cent and not dearer in six (−0.8 to +0.05 per cent), the
medians of all the runs are 42.68 against 42.45, 0.5 per cent, and the
quietest run of each 42.32 against 42.23; two runs of the base on the day of
the audit differed by 0.5 per cent as well.

On 20 December 2026 the owner dropped the target of −10 per cent, the
article it was set for being taken by no item of the plan, and kept the
other branch: the block not dearer than its base, the decomposition printed.
The kernel was then measured alone, on the base `570dd19f9` and on
`70a05dada`, each from a clean checkout of its commit, on one day with the
desktop in use (load average 2.7–4.1 on 32 threads), the binaries run in
turn — the first series under the machine's shared lock, the rest under its
exclusive one:

```sh
cargo bench --locked -p voxel-core --bench transvoxel_bench -- sphere_16 --warm-up-time 1 --measurement-time 3
cargo bench --locked -p voxel-core --bench block_task_bench -- single/sphere_16 --warm-up-time 1 --measurement-time 3
```

| Build | `transvoxel/regular/sphere_16` | `single/sphere_16` |
|---|---|---|
| base `570dd19f9` | 26.87, 27.08, 27.08 µs | 43.40 µs |
| HEAD `70a05dada` | 27.88, 28.17, 28.10 µs | 43.33 µs |
| base, its functions aligned to 64 bytes | 26.89 µs | — |
| HEAD, its functions aligned to 64 bytes | 26.91 µs | — |

The kernel's figures are the means of six, six and eight runs: six pairs
with the base first, six with the order inside the pair alternating, and
eight rounds of the four builds with the first of them rotating. As the two
are built, HEAD's kernel is dearer in each of the twenty pairs, by 1.5–5.9
per cent and 3.7–4.0 over a series. The block does not show it: HEAD is
dearer in three pairs of six by 0.6–1.7 per cent and not dearer in three by
0.9–1.5, as in the twelve of the audit. Of the code the kernel runs, one
function changed between the two commits, `get_default_indices_raw_value`,
which a buffer takes at its creation. Built once more with
`RUSTFLAGS="-C llvm-args=-align-all-functions=6"`, the sources the same,
HEAD's kernel takes 4.2 per cent less, the ranges of its eight runs apart;
the base's is within its spread, and the two are equal, HEAD dearer in four
rounds of eight. So the dearerness of the three series is read as the place
of the code in the binary, not as a cost of the plan. **Met** by the owner's
decision: the block is not dearer than its base, before it and after it,
and the decomposition is printed. The alignment is a lead for the extension,
which is another binary; it is under [Not verified](#not-verified).

**What the block of the bench is.** `single/sphere_16` is measured with the
centre block alone resident, so its gather leaves the padding to the
generator: the 13.2 µs of the generation are the configuration of the bench,
not of a terrain. A terrain asks for the mesh of a block only once the data
blocks around it are there, and the gather then copies the padding from them;
a task of a terrain does not pay the generation. Of those 13.2 µs about 10.4
are the generator on the 2,763 voxels of the padding, at 3.8 ns a voxel; the
rest is the scratch buffer each region is generated in. The bench has the
block of a terrain too since 20 December 2026, `single/sphere_16_halo`, the
3×3×3 data blocks resident, and checks that it meshes the same vertices; it
is under [Not verified](#not-verified) until it runs on a quiet host.

## Publication on K and the latency of an edit (5, 6)

The [stream probe](../demo/tools/stream_probe.gd) on K, from the root of the
repository, three runs a row for each row of the table, 21:44–21:48. Within
the scope the demo's profile is `low` and its pool has one thread; the
budget of the demo is 8000 µs (`--budget-msec=8`, what the probe takes
without the argument) and none is `--budget-msec=0`.

```sh
d=$(mktemp -d)
timeout 240 env XDG_DATA_HOME="$d" systemd-run --user --scope --quiet \
    -p CPUQuota=100% -p MemoryMax=2G taskset -c 0-1 \
    godot --headless --max-fps 60 --path rust/demo \
    --script tools/stream_probe.gd -- --budget-msec=0 --edit
rm -rf "$d"
```

All 24 runs of that series ended with status 0 and no `ERROR` in their log.
The range is over the three runs of a row.

| Budget, runs | Time to calm in ms: arrival, teleport, flight, step back | Worst frame in ms | Frames over 18 ms, over 25 ms | The worst update's publication in µs: arrival, teleport, flight, step back |
|---|---|---|---|---|
| 8000 µs, 3 | 100.2, 83.0–83.1, 0, 66.3–66.5 | 16.8–17.4 | 0, 0 | 7897–7938, 8045–8396, 8358–8382, 3846–4199 |
| none, 3 | 100.2–100.3, 83.0–83.1, 0, 66.4–66.5 | 16.7–17.1 | 0, 0 | 9112–9418, 9409–9868, 10387–10607, 3968–4489 |
| 8000 µs, `--edit`, 3 | 100.2, 82.5–83.2, 0, 66.4–66.5 | 16.7–17.2 | 0, 0 | 7904–7937, 8045–8433, 8664–9158, 3876–4503 |
| none, `--edit`, 3 | 100.2, 82.9–83.1, 0, 66.4–66.5 | 16.7–17.2 | 0, 0 | 9026–9362, 9537–9852, 10370–10512, 3824–4002 |

A line of it, the arrival of the first run with the demo's budget:

```
PROBE build=858322359 godot=4.8-stable (arch_linux)
PROBE arrival max_fps=60 budget=0 budget_msec=8 threads=0 profile=low retain=1 hardware_threads=1 pool_threads=1 calm_ms=100.2 worst_ms=16.8 over18=0 over25=0 probe_us=63 publish_usec_max=7897 publish_usec_sum=10703 render_ops=573 render_uploads=152 publish_usec_op=19 publish_usec_upload=62 resident_mesh_bytes=7785728 retained_mesh_bytes=0 stream_starved_updates=0 longest_stream_starved_run=0
```

**Publication (5).** With the demo's budget no phase of any run has a frame
over 18 ms, let alone 25: the rule asks at most one over 25 a phase in each
run and none in two of three. The arrival calms in 100.2 ms with the budget
and in 100.2–100.3 without, the teleport in 83.0–83.1 both ways: the ratio
of the rule is 1.00 in both phases, against the 1.6 it allows. On this build
the budget costs no time on K in the profile the demo takes there, `low`; on
the build that introduced the budget, whose terrain was the five levels of
`high`, the same 8000 µs took 1.2–1.3 times as long to calm as none
([COAST_BENCH.md](COAST_BENCH.md#probe-the-paging-without-rendering)). The
count budget of six meshes, to which the spare rule of the criterion falls
back, takes 500.2–500.3 ms at the arrival and 383.0–383.2 at the teleport on
this build, three runs: 5 and 4.6 times the demo's budget.

The first condition of the rule is that the worst update stay within the
costliest operation of the budget. The probe and the statistics print sums
and averages, and the probe takes no budget under a millisecond, so the
costliest operation was read by a throwaway copy of the probe outside the
repository: the same phases with the budget at one microsecond, where the
gate gives an update one mesh event — the first of a batch always comes and
each next one only while the budget lasts
(`voxel-core/src/terrain/publication_gate.rs`) — and a line with what each
update published. No update of these runs uploaded more than one mesh. Three
runs without strokes and one with, 22:22–22:27, all with status 0; the range
over the three, the one with strokes in parentheses:

| Phase | Updates of one mesh | The costliest upload alone, µs | The publication of its update, µs | An update of other operations, at most µs |
|---|---|---|---|---|
| arrival | 152 | 970–1422 (807) | 990–1437 (857) | 0 |
| teleport | 115 | 1411–1859 (1665) | 1424–1873 (1682) | 303–331 (310) |
| flight, 60 frames | 208 | 1441–1479 (1567) | 1455–1494 (1587) | 112–149 (125) |
| step back | 15 | 838–1491 (1337) | 849–1505 (1355) | 322–338 (324) |

An upload is the mesh of a block with its collider when one is due; on K one
costs up to 1.86 ms. The worst update of the six plain runs of the day is
under the budget at the arrival, at most 0.40 ms over it at the teleport
(7977–8396 µs) and 0.85 ms over in the flight (8358–8849); of the six runs
with strokes at most 0.43 ms over at the teleport (8035–8433) and 1.16 in the
flight (8444–9158). Each is inside one operation of its phase: the condition
holds in every run. The second series of the day, 22:24–22:25, the same
probe with the demo's budget, calmed in 100.2–100.3, 82.9–83.2, 0 and
66.3–66.4 ms and showed every stroke in 2 frames; its worst updates are
within the ranges above.

**The latency of an edit (6).** After R7 the mesh of an edit passes the
older meshes of the stream. The strokes of `--edit`, five at rest with an
empty pool and five in flight, in all three runs of each budget:

| Budget | A stroke in flight | At rest | Strokes |
|---|---|---|---|
| 8000 µs | 2 frames, 33.0–33.3 ms | 2 frames, 32.8–33.3 ms | 15 and 15: none refused, none outrun; the stream waited 0 updates |
| none | 2 frames, 33.0–33.2 ms | 2 frames, 33.0–33.2 ms | the same |

```
PROBE edit rest n=1 max_fps=60 budget=0 budget_msec=8 threads=0 profile=low retain=1 mode=add editable=1 outside=0 left=0 frames=2 ms=33.2 stream_starved_updates=0 longest_stream_starved_run=0
PROBE edit flight n=1 max_fps=60 budget=0 budget_msec=8 threads=0 profile=low retain=1 mode=remove editable=1 outside=0 left=0 frames=2 ms=33.1 stream_starved_updates=0 longest_stream_starved_run=0
```

Two frames is the least there is between a stroke made before the update of
its frame and the frame after the one that applies it: in flight every
stroke is one frame under the 3 frames (50 ms) of the criterion, and at rest
at its 2. Before C3 and R7 a stroke in flight took 5–6 frames under a budget
of six meshes and 2–3 under eight milliseconds
([COAST_BENCH.md](COAST_BENCH.md#probe-the-paging-without-rendering)). A
series of the same sources an hour earlier, 21:25–21:29, gave the same: the
arrival in 100.2–100.3, the teleport in 83.0–83.2 and every stroke in
2 frames.

## Threads by policy (7)

The probe calls `VoxelEngine.set_thread_count(0)` — `--threads=0`, its
default — and prints `VoxelEngine.get_hardware_threads()` and the count of
the pool of `VoxelEngine.get_stats()` in every line:

```
# in the scope, every run of the day
hardware_threads=1 pool_threads=1
# without the scope, --threads=0
hardware_threads=32 pool_threads=16
```

Zero is taken as «not set», and a pool takes `thread_count_for_hardware` of
the core (`voxel-core/src/engine/thread_count.rs`): half the threads the
process has, rounded, at least one, and one of them left to the rest of the
program. That is 1 on K, where the operating system still counts 32
(`processor_count=32` in the line of the quality check below), and 16 on the
32 of the machine. `get_hardware_threads()` gives 1 on K, under the 2 of the
criterion. The demo sets the same zero when it is started without an
argument (`world.gd:90`); that is read in its code, not run.

## The profiles on K (8)

```sh
d=$(mktemp -d)
timeout 240 env XDG_DATA_HOME="$d" systemd-run --user --scope --quiet \
    -p CPUQuota=100% -p MemoryMax=2G taskset -c 0-1 \
    godot --headless --max-fps 60 --path rust/demo --script tools/quality_check.gd
rm -rf "$d"
```

Twice, with the same lines:

```
QUALITY apply low lod_count=4 lod_distance=24 secondary_lod_distance=24 collision_lod_count=1 view_distance=128 scale_3d=0.75 screen_space_aa=0
QUALITY apply medium lod_count=4 lod_distance=24 secondary_lod_distance=24 collision_lod_count=1 view_distance=128 scale_3d=1.00 screen_space_aa=1
QUALITY apply high lod_count=5 lod_distance=24 secondary_lod_distance=24 collision_lod_count=2 view_distance=192 scale_3d=1.00 screen_space_aa=1
QUALITY share pose=0 terrain_vertices low=77.4% medium=77.4% of high
QUALITY share pose=0 flora_instances low=3.9% medium=17.7% of high
QUALITY share pose=1 terrain_vertices low=77.4% medium=77.4% of high
QUALITY share pose=1 flora_instances low=3.8% medium=19.3% of high
QUALITY share pose=2 terrain_vertices low=77.4% medium=77.4% of high
QUALITY share pose=2 flora_instances low=4.2% medium=17.5% of high
QUALITY target pose=0 terrain_vertices low=not met, 77.4% of high against 1 in 2 medium=not met, 77.4% of high against 3 in 4
QUALITY auto profile=low threads=1 memory_mb=31714 adapter=[] processor_count=32
QUALITY PASS 103 checks
```

The classifier takes its threads from `VoxelEngine.get_hardware_threads()`,
1 in the scope, and `auto` names `low`. `apply(low)` reads back as 4 levels,
colliders on LOD 0, the viewer at 128 voxels and the viewport at 0.75 with
no smoothing in screen space. The plan wrote the viewer at 80 voxels; E3
moved it to 128, since below one chunk of the last level the distance streams
the same. The check is the gate of the profiles and passes; against the
criterion the flora of `low` is under the half of `high` and that of `medium`
under the three quarters, but the terrain of `low` is 77.4 per cent of `high`
in vertices at each of the three poses — 98 664 against 127 480, 99 775
against 128 962 and 150 388 against 194 396 — and so is the terrain of
`medium`. **The half and the three quarters are not met.** A level's distance
is in whole chunks of 24 voxels, one at least, and four levels are as few as
the terrain's settings give without ending the world in sight: three levels
reach 36–56 per cent over the nine poses of the route and end the terrain 131
to 189 voxels from the viewer, where the fog, which runs from 48 to 342, is
less than half closed. That is how `low` is to look, and the owner's to
decide.

The probe with the demo's budget, `--threads=0`, three runs for each of
`medium` and `high`; `low` is the `auto` of the rows above:

| Profile | Time to calm in ms: arrival, teleport, flight, step back | Worst frame in ms | Frames over 18 ms, over 25 ms |
|---|---|---|---|
| `low` | 100.2, 83.0–83.1, 0, 66.3–66.5 | 16.8–17.4 | 0, 0 |
| `medium` | 100.2–100.3, 83.1–83.2, 0, 66.3–66.5 | 16.7–17.5 | 0, 0 |
| `high` | 133.6, 99.8–99.9, 0, 65.8–66.5 | 16.7–17.2 | 0, 0 |

On `low` and on `medium` no frame went over 25 ms in any run, by the rule of
criterion 5.

## The core without Godot (9)

```sh
d=$(mktemp -d) && timeout 120 cargo run --locked --release -p voxel-core --example headless_server -- "$d"; rm -rf "$d"
cargo tree -p voxel-core -e normal | awk '{print $1" "$2}' | grep -c -i '^godot'
```

```
SERVER paging threads=16 meshes=512 blocks=1000 calm_us=48786 max_process_us=5726
SERVER edit strokes=8 edited=18 remeshed=18 calm_us=32823 max_process_us=148
SERVER replication peer=1 frames=10 bytes=47912
SERVER replication peer=2 frames=2 bytes=9059
SERVER save blocks=18 save_us=6373 shutdown_us=4596
SERVER reload blocks=1000 calm_us=48191 max_process_us=4964 total_us=192715
SERVER OK
0
```

The exit status is 0. [HEADLESS.md](HEADLESS.md) has what the example does
and what a server is to know.

## The integrity of a region (10)

```sh
cargo test --locked -p voxel-core single_bit_flips
cargo test --locked -p voxel-core --release --lib single_bit_flips
```

Both profiles print the same:

```
version 4: 238920 flips, 0 undetected, 0 palette changes: 228645 refused, 10275 changed nothing
version 3: 5584 flips, 0 undetected, 0 palette changes: 256 refused, 5328 changed nothing
test streams::region::region_file::tests::single_bit_flips_in_a_file_of_version_3_or_4_are_refused_or_change_nothing ... ok
```

Every bit of every significant byte of eleven files of version 4 is flipped
and the file refused or read whole; the release run takes `--lib` so that one
binary is built. Not in the count, and not met: two states of an interrupted
save. A flip in their undo record is answered by no error, and one of two
valid blocks, each under its sum, is served where the intact file serves the
other; no damaged byte is read. To answer it with an error is to change where
a save commits: the owner decided on 20 December 2026 that a save keeps its
commit point, so the two states stay as they are, and
`doc/source/streams.md` has them. A file of version 3 has sums of blocks
nowhere and is taken where its record stands only.

## Replication (11)

```sh
cargo test --locked -p voxel-core replication
```

```
running 41 tests
test terrain::replication::tests::block_is_serialized_once_for_every_peer ... ok
test terrain::replication::tests::new_session_is_applied_after_server_restart ... ok
test terrain::replication::tests::a_version_1_frame_is_taken_as_it_was ... ok
test result: ok. 41 passed; 0 failed; 0 ignored; 0 measured; 2119 filtered out; finished in 0.05s
```

The first holds a block to one serialization for the peers it goes to, the
second that a client follows a restarted server by the session in the frame
of version 2, the third that a frame of version 1 is taken as before.

## One command and the API (12, 13)

The final verification of the third part measured these two, after its last
commit. `scripts/verify.sh --with-godot --with-api` ran three times that
evening and each time ended with rc = 0: from the workflow, after the fixes
on `2afef62dd` and after the measurements on `0e5dfbffc`, and once more on
`0e5dfbffc` with its log kept. The kept log ends `verify: OK, 17 steps run, 2
skipped`: the eleven commands in the order of the job, the smoke driver with
its 20 checks and 0 failures, the Python tests (150), and the two dumps with
the comparison. Over its four `cargo test` commands it holds 77 results of
test binaries: 6433 passed, 0 failed, 12 ignored; a test is counted for each
command that runs it. `cargo fmt --check` and the three clippy runs under
`-D warnings` were clean. The two skipped are the ThreadSanitizer tests and
the audit, which `--with-tsan` and `--with-audit` add; the TSan tests ran
beside it in the final verification and passed. The tree was clean at that
commit; it was not a fresh clone.

The comparison ran with `--fail-on-differ` on the dump of the build with the
two script classes, 83 classes, against upstream `44ef4bf1e` (73 classes, 335
methods, 315 properties, 626 property accessors, 10 signals, 270 constants)
and exited with 0:

```
inspector layout of 390 upstream properties present: 0 with another usage (saved, shown), 0 classes in another order, 0 with other groups, 0 with another hint, 17 resource hints left generic

defaults of 305 upstream properties present: 0 with another default

missing: 19 methods, 36 properties, 0 accessors of present properties, 1 signals, 22 constants; 0 declarations differ, 18 take any Resource where upstream names a base class (the registered ones are siblings) or an engine one
```

For this document itself, before that run, what was run is the list and the
tests of the scripts:

```sh
scripts/verify.sh --dry-run
```

```
>> cargo fmt --all -- --check
>> cargo test --locked --workspace
>> cargo clippy --locked --workspace --all-targets -- -D warnings
>> cargo clippy --locked -p voxel-gdext --all-targets --features script-callbacks -- -D warnings
>> cargo test --locked -p voxel-gdext --features script-callbacks
>> cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
>> cargo test --locked --workspace --all-features
>> cargo build --locked --workspace --release
>> cargo test --locked -p voxel-gdext --test port_status
>> cargo build --workspace
>> python3 -m unittest discover -s scripts/tests
[skip] Godot smoke driver: --with-godot not given
[skip] API dumps and comparison: --with-api not given
[skip] ThreadSanitizer tests: --with-tsan not given
[skip] cargo audit: --with-audit not given
verify: dry run, 11 commands to run, 4 skipped
```

The exit status is 0. `test_verify.py` holds this list equal to the job's
in `rust.yml` and runs `compare_upstream.py` with and without
`--fail-on-differ`, and the workflow runs it with the flag after a dump of
the build with the two script classes.

## No panic on an input (14)

```sh
cargo test --locked -p voxel-core expression_parser
cargo test --locked -p voxel-core --release --lib expression_parser
cargo test --locked -p voxel-core format::vox
cargo test --locked -p voxel-core --release --lib format::vox
```

```
running 23 tests                                            (the parser, debug)
test string::expression_parser::tests::refuses_function_calls_nested_past_the_limit ... ok
test string::expression_parser::tests::refuses_a_constant_tree_past_the_limit ... ok
test string::expression_parser::tests::refuses_a_tree_one_deeper_than_the_limit ... ok
test generators::graph::expression_node::tests::expression_parser_depth_limit_evaluates_on_a_256_kib_stack ... ok
test string::expression_parser::tests::parentheses_are_iterative_and_their_counter_is_checked ... ok
test result: ok. 23 passed; 0 failed; 0 ignored; 0 measured; 2137 filtered out; finished in 0.05s
running 5 tests                                             (parity_suite, the same filter)
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 670 filtered out; finished in 0.00s
running 23 tests                                            (the parser, --release --lib)
test result: ok. 23 passed; 0 failed; 0 ignored; 0 measured; 2137 filtered out; finished in 0.02s
running 35 tests                                            (`.vox`, debug and --release --lib)
test format::vox::tests::write_model_with_no_models_is_an_error ... ok
test format::vox::tests::a_root_node_of_id_minus_one_is_the_root ... ok
test result: ok. 35 passed; 0 failed; 0 ignored; 0 measured; 2125 filtered out; finished in 0.01s
```

The parenthetical words say which run a line is from; the lines are as
printed. Since 20 December 2026 the test `a_root_node_of_id_minus_one_is_the_root`
is `a_root_node_of_id_minus_one_is_refused_as_upstream_does`, the owner
having chosen the refusal of upstream for a root of that id; the count is
the same. A function nested past 256 calls, a tree deeper than 256 nodes and
a counter of parentheses run over are refused with `ErrorId::TooDeep`, and a
buffer without models is an error on write, each in both profiles.

The fuzz targets, from `rust/fuzz`, nightly, 60 s each with the seeds of the
repository as the second corpus, so that the new units go to a folder
outside it:

```sh
cargo +nightly fuzz run <target> <a folder outside the repository> seed_corpus/<target> -- -max_total_time=60 -max_len=4096
```

| Target | `max_len` | Runs in 61 s | Coverage, features | Corpus at the end | Exit |
|---|---|---|---|---|---|
| `vox_parser` | 4096 | 1 252 220 | 1319, 3441 | 491 | 0 |
| `block_serializer` | 4096 | 39 669 | 1613, 5107 | 583 | 0 |
| `region_file` | 4096 | 6 960 | 1702, 4670 | 273 | 0 |
| `fastnoise2_tree` | 4096 | 21 274 338 | 1642, 7617 | 1190 | 0 |
| `destruction_archive` | 65536 | 1 913 932 | 986, 2752 | 436 | 0 |

No crash, no timeout, no artifact. The ratchet and the tests of the scripts:

```
python3 scripts/unwrap_ratchet.py                 exit 0
python3 -m unittest discover -s scripts/tests    Ran 150 tests in 10.889s, OK
```

The run of the fuzzer added `wide` to the dependencies of the core in
`fuzz/Cargo.lock`, which had lacked it since B2; the lock has named it since
`70a05dada`, so `--locked` holds in that workspace.

## The memory of resident meshes (15)

The probe's last two byte counts of a phase, on K with the demo's budget,
three runs a row with `retain_mesh_geometry` on and three with
`--retain-geometry=0`:

| `retain_mesh_geometry` | `resident_mesh_bytes` after the arrival, the teleport, the flight, the step back | `retained_mesh_bytes` after the four |
|---|---|---|
| on | 7 785 728, 10 201 856, 28 626 944, 28 626 944 | 0, 0, 0, 0 |
| off | 0, 0, 0, 0 | 6 547 968–6 598 144, 7 184 384–7 199 744, 8 371 200–8 388 608, 8 335 360–8 380 416 |

Both counts are printed and held by the tests of the core (X5). With the
arrays released no resident block holds its mesh, which is the half of the
base asked and past it, and the two counts together are 15–16 per cent less
after the arrival, 29–30 after the teleport and 71 after the flight. The
calm and the frames are those of the switch on: 100.2–100.3, 83.0–83.1, 0 and
66.4 ms against 100.2, 83.0–83.1, 0 and 66.3–66.5, a worst frame of 16.7–17.5
against 16.8–17.4 ms, and no frame over 18 ms either way — within the 10 per
cent of X10. The price is where the viewer comes back: the step back
publishes 61 meshes against 8 and spends 14.0–14.6 ms publishing against
4.4–4.7. The record of X10 has that step at 82–83 ms to calm against 66 on
its build, before R7; on this build it is 66.4 against 66.3–66.5. The switch
stays on by default, by the decision of X10.

## The exit with a failed shutdown (R9)

The re-entrancy scene covers the exit with a successful shutdown and the
exit with an immediate return; the failure itself was never run in Godot,
because the smoke driver stops on the `shutdown failed` of the log. It runs
now, as the driver's 21st check. The scene `shutdown_failure.tscn` gives a
terrain a `VoxelStreamRegionFiles` over a directory the driver has made
read-only (`VOXEL_R9_SAVE_DIR`, made before the check and removed after
it; under root the driver says so and skips the check, for a mode bit
refuses a root process nothing), edits a block of it, and takes the node
out of its tree. The flush of the exit cannot make its file, with the
driver's temporary directory in place of `<save dir>`:

```
ERROR: VoxelTerrain shutdown failed: 1 terrain block saves remain unsaved
ERROR: VoxelTerrain shutdown retained save: block=(0, 0, 0) lod=0 revision=2 generation=1 retries=8 cause=stream I/O error: region <save dir>: open <save dir>/world.lock: Permission denied (os error 13)
```

The driver asks for the first line in this check alone, and fails on it in
every other. Nothing is written, and the block is no longer resident data
of the core the failure keeps, as the scene sees through `has_data_block`:
it stays in the save journal. Put back in its tree, the node gets no
update until a shutdown attempt succeeds: `VoxelTerrain.process` answers
`terrain shutdown persistence retry is pending`, a line the driver asks
for too. The scene makes the directory writable again, puts the node back
and takes it out once more: the same core flushes what it held, and the
region file it wrote carries the edit, a value the voxel did not hold,
which the scene reads back through a stream of its own. The process
exits 0, and no other check stops refusing the line.

```sh
./voxel-gdext/smoke_test/run_smoke_test.sh --script-callbacks
```

## Not verified

- **A real weak machine and a weak video card.** K is an emulation: a quota
  on the cores of a fast desktop and no renderer. Only the owner measures
  the gate on the hardware itself.
- **NEON (aarch64) of the lane noise kernel: one device.** The
  [Android record](benchmarks/android-1/README.md#parity-on-the-device) ran
  `noise_lanes_parity` on a Galaxy A16 5G from `2afef62dd`, 9 passed, and
  the kernel is HEAD's: `generators/noise_lanes.rs` and the vendored crate
  have not changed since. No other ARM64 device, Apple Silicon or another
  SoC, has run it, nor any test of the tree of HEAD itself. The build is
  `scripts/android-build.sh --test noise_lanes_parity`; an x86_64 emulator
  runs SSE code and proves nothing of NEON.
- **The lock of a world** (`fs4`, X9) was not run on Windows, where it is
  `LockFileEx`; on wasm32 the target is not installed and the lock is a stub
  behind `cfg`, so a world is written as before. Its timings, 6.7–7.0 µs to
  take a world, are of tmpfs; NFS was not tried. A reader in another process
  during a write has no protection but the checks of the file itself.
- **The window of 300 s of fuzzing in CI** was not run on GitHub: the
  workflows are disabled there. It ran locally for the three targets X1
  changed, and 60 s a target here.
- **The fallback of the session's seed** never ran: the seed of a session
  comes from `/dev/urandom`, which this machine has.
- **The endurance band of the benchmark protocol.** The arena limit
  record has its eight endurance runs since 20 December 2026, every
  verdict passing: the five that remained were launched on a locked
  desktop at load averages of 1.5 or less, and other programs took 0.15
  to 0.36 cores in three of them and 2.2 in two. The two endurance runs
  of the fourth measurement itself have no repeat of their own on a
  quiet host: that measurement repeats three of its lanes there.
  [COAST_BENCH.md](COAST_BENCH.md#nothing-accumulates) has the eight.
- **The alignment of the functions of the release build.** With
  `-C llvm-args=-align-all-functions=6` the kernel of meshing takes 4.2 per
  cent less in its own bench, 26.91 against 28.10 µs in eight rounds each,
  and as much as the base's (the block of meshing, above).
  The extension is another binary, with another place for the code: the
  flag was neither built into it nor measured in the demo, and the gain of
  the bench is not the gain of the demo. Every bench of the core is run in
  the two builds of the same sources by
  [`scripts/bench_align_series.py`](../scripts/bench_align_series.py), in
  turns of three rounds, on a quiet machine. No whole series has run: that
  of 20 December 2026 was stopped after its first benches, a game running
  on the host, under which two per cent are not to be read.
- **The block a terrain gives a task, `single/sphere_16_halo`.** The bench
  has it since 20 December 2026 and checks that it meshes the same
  vertices as `single/sphere_16`; it was not yet measured on a quiet host,
  so the block of a terrain has no figure of its own: the 42.68 µs of the
  criterion is the block of the bench, whose gather generates the padding
  (the block (4), above).

## Decisions of the owner

What this gate left open, and what the owner decided. The first three close
criteria of the table; the rest were put to the owner with the gate.

- **The block of meshing (4), 20 December 2026.** The target of −10 per cent
  is lifted: the generation of the padding that D1 found is taken by no item
  of the plan. The criterion is the block not dearer than its base, the
  decomposition printed and the kernel measured alone; the generation of the
  padding is an item for a later plan, if wanted. The owner decided before
  the kernel was measured alone. Measured, it reads 3.7–4.0 per cent dearer
  at HEAD as the two are built and equal with their functions aligned
  otherwise: the place of the code in the binary, which changes no verdict.
  Later that day the owner asked for the generation of the padding. It is
  the configuration of the bench: a terrain copies the padding from the
  data blocks around, which are there before the mesh is asked (the block
  (4), above). What stays of the item is the figure of the block as a
  terrain gives it, `single/sphere_16_halo`; the gather is not changed.
- **The `low` profile (8), 18 December 2026.** `low` keeps four levels. Its
  terrain stays at 77.4 per cent of `high`; three levels would end the world
  where the fog is not closed and go only with a fog by profile.
- **The undo record of an interrupted save (10), 20 December 2026.** A save
  keeps its commit point: the two states stay as they are, and no damaged
  byte is read in either.
- **The arenas of glibc, 20 December 2026.** Nothing changes: no limit in
  the demo and no `mallopt` in the extension. A server on glibc sets
  `MALLOC_ARENA_MAX=2` in its own environment if its memory is worth the jobs
  of the [arena limit record](benchmarks/arena-limit/README.md).
- **A hardware CRC-32C, 20 December 2026.** Not done: the safe table sum
  stays, with its price on the worlds of version 4 (F3, F4).
- **A `.vox` file whose only root node has id −1, 20 December 2026.**
  Refused, as upstream refuses it (`format/vox/parser.rs`).
- **The endurance band of the arena limit record, 20 December 2026.** The
  five trials that remain run once, at an hour the owner is not at the
  desktop, and stop for good at a second reset of the GPU. They ran that
  night, from 01:21 to 02:25: all five passed and no reset came.
- **The alignment of the functions of the release build, 20 December
  2026.** Measured before it is taken: the flag goes into the build only on
  a gain that the series of every bench shows, and is dropped under 2 per
  cent.
