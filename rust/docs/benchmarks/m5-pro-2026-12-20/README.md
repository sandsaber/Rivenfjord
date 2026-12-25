# Rivenfjord review and measurements

20 December 2026 · Apple M5 Pro · 18 hardware threads · 64 GiB · macOS arm64 · Godot 4.8 stable · Rust 1.96.1

The review covers 74 commits from `a15b451a5` to `1d568cade`. The fixes and
localizations were committed as [dfb9e8457](https://github.com/sandsaber/Rivenfjord/commit/dfb9e8457ff6624053083fb89537e75eb001ecd5).
The test builds embedded `1d568cade` because the changes were still in the
working tree during measurement. Save and recovery checks used fresh worlds.

## Findings and checks

| Area | Failure observed or identified in review | Change and regression coverage |
| --- | --- | --- |
| Scene publication | A topology change could overtake a pending exit or activate child coverage before the payloads arrived. A priority edit could announce entry on the stale upload. | Keep mesh lifetimes and topology in queue order. Announce entry on first publication. Test the one-event budget and render clipboxes and octrees at 16 and 32 voxels. |
| Scene callbacks | Exiting the tree or replacing the grid inside a handler left old notifications and operations in progress. | Invalidate the current publication on exit or a successful grid change. Rebuild the grid twice in one callback on both terrain classes. |
| Collision and mesh retention | A delayed collider could regain active layers after collisions were disabled. Restoring retention could leave a block with no arrays when demand returned. | Reapply current activity when installing the collider. Base rebuild decisions on the accepted upload. Test fixed and variable LOD, plus live policy changes in Godot. |
| Edit backlog | Every tick removed and reinserted already ordered edits with a quadratic scan. | Detect an ordered inbox in one pass. Stable sorting preserves the FIFO suffix and edit ordering when work arrives out of order. |
| Region files | Conversion or writes to other slots could conceal a lost entry. Some copy, metadata and shared-handle paths lacked the writer lock. | Refuse affected operations and keep the writer lock through publication. Test damaged and misdirected entries, conversion and independent processes. The on-disk format is unchanged. |
| Replication | A rejected session change could discard pending data. Stale cached data could survive an oversized replacement. Repeated positions accumulated in peer queues and old sessions survived node reuse. | Check acceptance before reset, invalidate superseded data, deduplicate pending positions and reset state on role or tree changes. Test cache limits, repeated changes and same-peer rejoin. |
| Expressions and models | Deep function calls could exhaust a small stack. Malformed adjacent operands and cycles below or apart from a unique scene root could pass validation. | Use explicit parser and constant-folding stacks, validate operands and check scene graph edges iteratively. Cover 255 nested calls on 256 KiB and both reachable and disconnected cycles, allowing shared children. |
| Generation | Four-lane tails could evaluate coordinates beyond the block. Inverted raw slab bounds changed the scalar fill order. | Compute only active voxel coordinates using widened offsets. Exercise signed coordinate limits, scalar parity and inverted bounds. |
| Destruction | A first impact missing the object left the idle actor marked eager. | Clear priority on a miss. Check the actor and available debris slots after it settles. |
| Benchmark tools | The runner assumed a Linux library, user data location and process table. Darwin can return EPERM when signalling an exited child group. | Select the native library, isolate HOME on Darwin and inspect process groups with ps. Test process filtering, cleanup and resolved temporary paths. Use Python 3.14 on this Mac for os.waitid. |

## Boundaries

A known lost table entry now blocks other writes in that region and conversion until repaired. Preserve a backup. Multiple lost entries may require recovery from an earlier copy. The project still documents two ambiguous recovery states for a damaged undo record. The review leaves the four-level low profile and existing recovery format in place.

Headless quality checks enforce an 80% terrain vertex ceiling. At the heaviest tested pose low and medium each used 77.4% of high. The longer-term targets of 50% and 75% remain unmet there. The upstream comparison permits missing members tracked by the port manifest. Cross-compiles cover the Rust core only. This run does not establish phone performance, release readiness on other platforms or long-session stability.

## Verification

| Run | Outcome |
| --- | --- |
| `scripts/verify.sh --with-godot --with-api --with-audit` | 19 steps passed. The script's Linux-only TSan step was run separately on Darwin. Rustfmt and all three Clippy configurations passed with warnings denied. |
| Default workspace | 3,153 passed, 6 ignored. |
| All features | 3,155 passed, 6 ignored. The script-callbacks-only run passed 157. These counts overlap with the default build. |
| Release tests | 2,201 passed across the core unit suite, pipeline, noise parity and extreme input tests. Two manual timings excluded here. |
| ThreadSanitizer | All 18 passed with nightly, instrumented std and aarch64-apple-darwin. |
| Godot | All 20 smoke checks passed with script callbacks. The pinned upstream comparison found zero differing declarations. The manifest still tracks 19 missing methods, 36 properties, one signal and 22 constants. |
| Release demo | 18 checks passed, including separate save/write and read processes, recovery, coverage, district streaming, impacts, workers and import. |
| Metal rendering | 40 settled views passed with a temporary 1,000 µs publication budget in the LOD render test. Every view covered all 76,800 pixels and showed an LOD fade. This samples settled views, not every intermediate frame. |
| Metal compute | All five test cases matched the CPU samples with a maximum quantized difference of zero. |
| Server | Eight strokes, 18 changed blocks, two peers and a reload of 1,000 blocks passed. A second process was refused while the writer held the world. |
| RustSec | No findings from cargo-audit 0.23.0 with warnings denied on the 114 workspace and 36 fuzz lockfile dependencies. |
| Seed checks and libFuzzer | Six tests passed. AddressSanitizer enabled, 60-second limit per target. No crashes in 1,748,510 runs. |
| Cross builds | Android and iOS arm64 core builds passed. |
| Tools | 177 Python tests passed. Strict MkDocs build passed. |

| Fuzz target | Runs |
| --- | ---: |
| VOX parser | 668,173 |
| Block serializer | 45,929 |
| Region file | 5,804 |
| FastNoise2 tree | 654,224 |
| Destruction archive | 374,380 |

The last Rust edit added a test for platform selection and corrected a test assumption that lanes always start enabled. The complete default and all-feature runs above include that extra test. The targeted checks include the corresponding Clippy and formatting checks. The production library was unchanged by this test edit. The Python count includes one later regression for the display-state check, run in the full Python suite after the combined gate.

## Interface and repository languages

English is the source language. Open the guide with Esc or F1 to select a language. Each of the five additional catalogs has 103 entries. The selection is stored in a separate `language.cfg` under the current save directory. A missing or unknown choice falls back to English.

[English](../../../../README.md) · [Русский](../../../../README.ru.md) · [Français](../../../../README.fr.md) · [Deutsch](../../../../README.de.md) · [日本語](../../../../README.ja.md) · [简体中文](../../../../README.zh-CN.md)

The initial Metal run under a Russian locale started in English. A second process read the last choice, Simplified Chinese. The controls test clicked all six language buttons and checked persistence, coverage, CJK glyphs and the unchanged save generation. The first rendering exposed missing Han characters. The demo now bundles two subsets of Noto Sans under the SIL OFL. Each localized root README has the same 72 link and image destinations and three shell blocks as the English original. The translations have not had an independent native-speaker review.

## Performance investigation

The initial run covered 75 Criterion cases in all nine bench targets. The paired noise kernel comparisons favored scalar sampling in all 13 cases on this M5 Pro. To verify the impact on terrain, a temporary harness ran the same block generators with both kernels in a single release executable. Two series alternated order over 13 measured pairs, with one warm-up pair and 500 blocks per observation. The paired measurements are medians per block in µs.

| Generator | Scalar, first / second | Four lanes, first / second |
| --- | ---: | ---: |
| Fjord | 38.72 / 42.05 | 40.80 / 43.97 |
| Simple noise | 58.30 / 60.43 | 73.16 / 75.97 |
| Terrain graph | 80.61 / 80.36 | 86.19 / 89.75 |
| Terrain graph with FBm | 186.16 / 181.72 | 229.16 / 230.99 |

The release default for macOS arm64 now uses scalar OpenSimplex2 calls inside the same batches. Other targets and debug builds retain the original selection. The benchmark for the four-lane path explicitly enables it. Measurements on one M5 Pro do not establish the best choice for every Apple Silicon generation.

The [initial rendered matrix](gpu.csv) used Godot 4.8 Metal Mobile at 1920 × 1080, the automatic medium profile, smooth meshes, disabled VSync and no requested frame cap. Seven ordinary workloads ran for six seconds each after two seconds of warm-up. The initial endurance run rendered only 3,145 of 4,601 process frames. Its FPS was discarded. A [foreground repeat](gpu-retry.csv) rendered all 4,203 frames over 35 seconds. The short matrix is a functional benchmark. Frame rates clustered around 120 FPS, so they cannot establish maximum throughput.

The localized build initially reported implausibly high rates, including 1,499 FPS in exploration. CoreGraphics showed the primary display was asleep even though Godot reported drawn frames and GPU timestamps. Those values are excluded from the results. The final matrix used a temporary display power assertion and a once-per-second monitor. The runner now rejects rendered trials if a check finds a sleeping or missing primary display on macOS. Its check runs at startup, at two-second intervals and at exit. A regression test covers a transition to sleep during a run.

## Final results

Both [Criterion runs](cpu.csv) used the same nine targets with 300 ms of warm-up, one second of requested measurement time and 15 samples per case unless the harness overrode the count. The first and second series ran separately. The percentages below compare these two local runs, not a reference Linux machine or a previous release.

| 16³ block | Four-lane default, µs | Final macOS default, µs | Time saved |
| --- | ---: | ---: | ---: |
| Simple noise | 66.65 | 51.48 | 22.8% |
| Fjord | 38.05 | 35.98 | 5.4% |
| Graph | 74.71 | 70.91 | 5.1% |
| Graph with FBm | 205.37 | 160.23 | 22.0% |

The manual CPU timings include the five performance cases ignored by the normal test suite. The ignored snapshot dumper is a diagnostic.

### Streaming and edits

At 60 FPS with the medium profile, nine worker threads and an 8 ms publication budget, all 20 edits reached the scene in two frames. Each run covered five edits at rest and five during flight. No measured phase had a frame over 25 ms. These two headless probes overlapped compiler activity. Treat the results as functional measurements. The byte counts below cover core mesh arrays and the reuse pool, excluding Godot objects and GPU memory.

| Retain geometry | Arrival, ms | Teleport, ms | Worst frame, ms | Resident after flight, MiB | Pool after flight, MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| On | 68.7 | 81.2 | 24.7 | 27.94 | 0.00 |
| Off | 67.2 | 86.1 | 24.8 | 0.00 | 8.00 |

### Rendered demo

[Final matrix](gpu-final.csv) on the localized build, with the same resolution, profile and durations as the original matrix. All FPS values are means. The p99 and maximum refer to elapsed frame intervals.

| Scenario | Frames drawn | FPS | p99, ms | Maximum, ms |
| --- | ---: | ---: | ---: | ---: |
| collapse | 716 | 119.24 | 11.403 | 15.37 |
| debris | 718 | 119.55 | 11.417 | 12.863 |
| edit | 708 | 117.94 | 10.448 | 12.749 |
| endurance | 4154 | 118.63 | 12.094 | 13.605 |
| explore | 720 | 119.97 | 9.326 | 9.506 |
| save | 715 | 119.14 | 9.973 | 12.557 |
| stream | 720 | 119.98 | 9.858 | 11.55 |
| voxelize | 720 | 119.94 | 9.775 | 10.54 |
