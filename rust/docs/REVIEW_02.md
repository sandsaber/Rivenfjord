# Review 02 · Findings and decisions

The 26 December audit predates [Review 01](REVIEW_01.md). This pass
starts at `4fd8388f1`. Numbers below follow the findings in the body
of the audit.

## Saving and recovery

| ID | Change or decision | Evidence and limits |
|---|---|---|
| 1 | Both terrain nodes expose `shutdown_and_flush()`. A failed exit keeps the core alive and stops paging. Re-entry retries once. The world and mine keep the scene open on a failed save. Explicit discard exits with status 1. | The R9 smoke test denies writes, retries on both terrain types, reopens the region and resumes paging. The node must survive until a successful retry. Freeing a failed node still drops its journal. |
| 2 | Refused worker submissions return the owned input. Cut reduction restores the batch and reports `failed = true`, `done = false` and zero submitted bytes. | The pool and binding tests saturate the byte budget, release capacity and resubmit without rebuilding. Only visual simplification was at risk. |
| 3 | Script streams reject a missing save callback and forward the optional boolean `_flush()` checkpoint. | The script smoke scene exercises a missing implementation, a buffered store, rejection, retry and readback. The upstream save signature is void. A script that implements an empty body still violates the writer contract undetectably. |
| 4 | Keep v3 as the default. Review 01 already added file synchronization and best-effort parent directory synchronization on Unix. | Changing the default would affect older readers. Neither power-loss durability nor hardware failure recovery was tested. |
| 5 | Preserve the refusal to write other slots in a region with a lost table entry. | A regression interrupts an in-place overwrite and damages its table entry. Even a same-size neighboring save could truncate the only undo payload. The refused call leaves every byte intact. |
| 6 | Both terrain nodes expose the first uncertain I/O operation and accept an explicit decision tied to its node, scene generation and physical attempt. | [Recovery procedure](../../doc/source/streams.md#uncertain-writes). A missing undo record cannot prove a write succeeded. Rust tests inject panics inside save and flush. Godot checks rejection without a matching operation. |
| 7 | A failed district snapshot names the blocking edited object and retains the previous snapshot and live actors. | The district check forces an empty snapshot, restores the object, pages out and back in, then reopens the save. Persistent failure intentionally keeps the district resident to protect edits. |

## Paging and performance

| ID | Change or decision |
|---|---|
| 8 | Fixed LOD walks entering and leaving slabs. Demand changes update the overlap. Replacements and retries still validate ownership even when the net reference delta is zero. Review 01 already indexed snapshot lookups. |
| 9–10 | Viewer IDs persist across reordering. Direct-child signals maintain viewer and instancer caches. Mesh nodes stay where existing scenes expect them. Script notifications and the legacy octree preserve child priority. |
| 11 | Keep immutable upload snapshots and the default geometry retention policy. The binding converts core vectors and attributes into Godot types. Unique ownership alone cannot transfer those typed buffers. A direct packed-array path remains a separate measured change. |
| 12 | Candidate collection scans the smaller of the requested cells and resident map, then visits sparse targets directly. Region probes run on the existing serial lane. The owner checks revisions before publication. Read failure protects the block. Failed preparation retains the queue prefix. The explicit synchronous drain can still perform I/O. |
| 13 | Copy dirty entries in one map walk per LOD. Capture a coherent cut, release each guard after copying that LOD, and sort outside locks. A concurrent edit rejects the draft. A separate dirty index needs complete coverage of mutable block access first. |
| 14–15 | Keep existing Transvoxel arithmetic, SDF depths and noise implementations. Review 01 addressed nonfinite normals and reuse of graph output capacity. See the measurements below. |
| 16 | Uniform blocky air avoids materializing IDs or visiting every voxel and keeps empty material slots. Cubes retain their current transparent collision behavior. |
| 17 | [Terrain setup](../../doc/source/terrain_setup.md#variable-lod-updates) explains the per-terrain pool, cached CPU policy and inactive compatibility settings. |
| 18 | Share the dispatch eligibility rule and the variable journal's retry authorization. Check attempt capacity before clearing errors. Report an uncertain write arising during an explicit drain. Fixed and variable publication still use distinct transactions. |
| 19 | All three scenes use one automatic profile policy. Desktop selection uses CPU, memory and adapter. Android keeps the tested high-profile exception and a low fallback. F3 displays LOD count and view distance. Low and medium retain the same terrain to avoid exposing the edge through the fog. |

## Measurements

For one 16-voxel step along X with visuals and collisions active, a
temporary counter recorded fixed-transaction block snapshot reads. The
256-voxel probe raised the distance cap. Dispatch, pending work and dirty
capture were excluded.

| View distance | Before | After |
|---|---:|---:|
| 128 | 6,156 | 648 |
| 256 | 40,460 | 2,312 |

These counts describe map accesses. They do not measure frame time.

Two local Criterion runs on macOS used 100 samples after a three-second
warmup. Run `cargo bench --locked -p voxel-core --bench block_task_bench -- block_task/single/sphere_16 --noplot`
from `rust/`. The final run followed the builds and tests with no
other project jobs running. The host was not isolated.

| Padding | Initial estimate | Final estimate | Final confidence interval |
|---|---:|---:|---:|
| Generated | 32.761 µs | 32.724 µs | 32.698–32.750 µs |
| Resident halo | 24.354 µs | **24.411 µs** | 24.355–24.499 µs |

The resident halo took 25.4% less time in the final run. This compares
two inputs on the same mesher. It does not measure a code speedup.

The `graph_bench` filter `graph/parts/(row_16|noise3d_16)` measured
8.966 µs for two rows and 50.372 µs for sixteen noise rows. The
sixteen-row lane case measured 62.515 µs. Their raw times cover
different work. Keep bit parity as a prerequisite for SIMD changes.

## Verification scope

Both locked workspace runs passed. The default configuration ran 3,466
tests and the all-features configuration ran 3,469. Each ignored nine.
Clippy passed with warnings denied in both configurations, as did
formatting, both unwrap ratchets and 481 Python tests. The release
smoke driver passed 20 scenes with the optional script scene skipped.
The debug build with script callbacks and Zstandard passed all 21.

The API comparison against `44ef4bf1e` found zero differing declarations
among present members. Gaps remain at 19 methods, 36 properties, one
signal and 22 constants. Regenerating the reference also picked up
three previously undocumented RivenVolume methods.

The concurrency suite now holds a tracked save while variable LOD uses
a one-mesh upload budget, shuts down under concurrent reads and loads
the edited voxel in a new terrain. The stable test run uses no sanitizer.
The local toolchains do not include nightly. No remote workflows were
enabled. Local smoke and package runs used Godot 4.8 on macOS arm64.

## Rockfall variability

The final standalone `python3.14 -u scripts/package-fjord.py` run passed
all 32 packaged checks with Jolt after other project jobs finished.
Ordinary and cascade follow-through reached 1.406 m and 1.303 m.
The macOS arm64 ZIP passed the archive checksum check.

Three earlier package runs passed checkpoint, quality, interaction, coverage and
district write/read checks. The ordinary Rockfall route then failed its
one-metre final displacement requirement at 0.958 m, 0.921 m and 0.784 m.
All five contacts were recorded in each run. The first run preceded
the final changes to octree priority and explicit instance shutdown.

A separate headless comparison alternated the previous local demo ZIP
with the updated project. Every run used a fresh save directory, Jolt,
a 1280 × 720 viewport and 60 fixed frames per second. The route script
was byte-identical across the two versions.

| Build | Ordinary follow-through, metres | Cascade, metres |
|---|---|---|
| Previous ZIP | 0.184, 1.256, 0.627 | — |
| Updated project | 2.437, 2.057, 2.797 | 1.886 |

The previous ZIP also fails intermittently. These trials cannot attribute
a change in physics to the patch. The test still checks final displacement,
and its threshold and timing remain unchanged.
