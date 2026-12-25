# paging-stream-miss-negative-cache — a load that can find nothing stops paying the filesystem for it

Hypothesis note, R&D 5. Lens: paging and memory (I/O on the load path). Area:
paging. Branch `poc_new_math_formula` at `97a074e5`, written 2026-12-25.
Read-only on the repository: nothing was built or run from it, no `cargo`,
no Godot, no script of the repository. Numbers are the ask's PROBE lines
(**ask**), a committed document at its build (**doc**), read from the code
(**counted**), measured by a C program written for this note and run on this
machine (**proxy** — not the repository's code), or arithmetic on those by
`python3 -I` (**derived**). Paths are from the root of the repository; K is
the release gate's scope (`rust/docs/RELEASE_GATE.md:10-17`), a quota on
this same desktop.

## Claim

A region-files stream remembers two absences it has already paid for: that
the forest has no `meta.vxrm` yet, and which region files are not there. A
load that would miss is answered from that memory with one hash lookup,
instead of one failed open for the meta and, per probe, two path
resolutions, a `stat` and a failed open — twice at LOD 0, which also tries
the legacy layout. This process's first save drops what it wrote; the rest
is probed again at most every T_probe.

## Derivation

**What one miss costs today**, on a world nothing was ever saved to. The
load task asks the stream first and generates only on `NotFound`
(`rust/voxel-core/src/terrain/voxel_terrain_core.rs:18416-18419`, `:18431-18441`).

1. `load_voxel_block` (`rust/voxel-core/src/streams/region/region_files_stream.rs:1298-1345`)
   begins with `ensure_meta_loaded` (`:1299`, body `:1133-1171`). With no
   meta the state is `loaded && !saved`, so `saved` does not return early
   (`:1140-1142`) and `RegionForestMeta::load` runs on every call (`:1149`):
   a `PathBuf` join and `std::fs::read_to_string` of `meta.vxrm`
   (`rust/voxel-core/src/streams/region/forest_meta.rs:171-191`) — **one
   failed open**.
2. `get_or_open_region(key, false, …)` (`:1331`, body `:1042-1098`): a miss
   in the cache of 64 regions (`:25`, `:1029-1036`), then
   `region_path` (`:1008-1016`: two `format!` and two joins) and
   `open_shared_region` (`:1397-1424`), whose `region_identity_path`
   (`:1426-1463`) does `canonicalize(path)` — which fails — then
   `canonicalize(parent)` and `metadata(parent)` and one more join; then
   `shared_region` (`:1469-1480`): the registry's mutex, a lookup by
   `PathBuf`, a `retain` over it, an `Arc<SharedRegionFile>` with a clone of
   the path and a `Weak` inserted; then `SharedRegionFile::open`
   (`:488-523`): its mutex and `RegionFile::open…` — **one failed open**.
3. At LOD 0 the legacy layout repeats step 2 (`:1074-1080`).
4. `Ok(None)` → `LoadResult::NotFound` (`:1331-1333`).

Nothing remembers step 1, 2 or 3. The kernel caches the failed lookup (its
negative dentries), so what is left is the syscalls and the allocations
above.

**Proxy, this machine** (`/tmp` is tmpfs here; the probe's world is under
`XDG_DATA_HOME="$d"` with `d=$(mktemp -d)`, `rust/docs/RELEASE_GATE.md:230-237`,
and `user://test-<pid>/terrain`, `rust/demo/tools/stream_probe.gd:139-141`).
A C program timed the three operations of one miss 200 000 times, thrice;
medians: `realpath` of the missing file 0.857 µs, `realpath` of the existing
parent 0.243 µs, `stat` of the parent 0.170 µs, `open` of the missing file
0.493 µs. So one region probe is 0.857 + 0.243 + 0.170 + 0.493 = **1.76 µs**
in syscalls; with the meta, **2.26 µs at LOD > 0** and **4.02 µs at LOD 0**
with the legacy probe. This is a lower bound: the probe's path has more
components, and the rest of a miss is not in it — its allocations (the two
`format!` strings and joins of `region_path`, `:1008-1016`; the canonical
parent and its join, `:1458`; the `Arc` at `:1477` and the registry's clone
of the path at `:1478`), its two mutexes (`:1471`, `:495`) and the
registry's `retain` (`:1476`). For scale, taking a world costs 6.7–7.0 µs
on tmpfs (doc, `rust/docs/RELEASE_GATE.md:661-665`).

**The rule.** In `RegionFilesStream`:

- `MetaState` keeps `absent_since: Option<Instant>`. `ensure_meta_loaded`
  answers `Ok(false)` without I/O while `loaded && !saved` and
  `absent_since.elapsed() < T_probe`; otherwise it probes as today. A probe
  that finds the meta sets `saved` as today; a save through this stream
  sets `saved` in `persist_meta_from_block` (`:1245-1248`) as today.
- An `absent_regions: Mutex<HashSet<RegionKey>>`. `load_voxel_block`
  returns `NotFound` when the key is in it. A probe that finds no file in
  either layout inserts the key; `get_or_open_region(create = true)` removes
  it; the set is cleared when it exceeds 4096 keys, on a meta probe, on
  `flush` and on a change of directory.

Per load, then: one lock and one lookup while the absence is remembered.

**An exact variant for other writers.** Instead of T_probe, validate the
remembered absence with one `stat` of the LOD directory: a region file
cannot appear in it without the directory's mtime changing. That one call
(0.17 µs here) replaces a probe's path operations — two `canonicalize`, a
`metadata` and the open (`:1443-1462`, `:506`), twice at LOD 0 — and the
meta's open; how many syscalls those make was not counted (`strace` is not
installed here). It relies on the directory's mtime, which not every
filesystem keeps with a fine resolution.

## Cost model

- **Arrival on K**, 1104 data blocks (`rust/docs/benchmarks/android-1/README.md:118-119`),
  216 of them at LOD 0 (the 4×4×4 box of `rust/docs/COAST_BENCH.md:653-656`
  plus one block of padding a side, `rust/docs/HEADLESS.md:222-225`), every
  one a miss in the probe's empty directory:
  216 × 4.02 + 888 × 2.26 = **2.87 ms of syscalls = 2.9 % of the 100.2 ms**,
  a lower bound. If the user-space part costs what the syscalls do,
  ≈5.7 ms, 5.7 %.
- Where that sits: by the tick model of `paging-inline-remesh-slice.md` the
  pool of K finishes the arrival — loads, then the mesh tail of ≈7 ms —
  inside (66.7, 83.3] ms in runs 1 and 3 and inside (83.3, 100] in run 2,
  16.7 ms after the update that staged the loads. So the 1104 loads take
  43–76 ms of wall time, 39–69 µs a load, of which the
  fjord's generator is 21.5 µs (72 % of the blocks in its band, counted from
  `fjord.rs:22-24`, `:485-492` and the boxes' heights, × 30.05 µs, **stored**
  `rust/target/criterion/generators/fjord_16/new/estimates.json`, written
  2026-12-25 01:36). The rest — 17–48 µs a load in wall time — is
  everything else a load pays, on a CPU it may share with the owner; the
  miss is 2.3–4.0 of it by the proxy.
- **A flight on K**: 25 loads a frame at 4 voxels a frame (751 blocks a
  second at 2 voxels a frame on the desktop, `rust/docs/benchmarks/README.md:118-119`,
  doubled) × 2.26–4.02 µs = **57–100 µs a frame**, 4–10 % of a pool frame
  estimated at 1.0–1.6 ms (25 × (21.5 + 14…38) + 3.5 × 29.1 µs; the 14…38 is
  the bracket above times the share the pool gets, 0.8 — a model).
- **After:** one lookup a load, under 0.1 µs.
- **In `calm_ms`**: 2.9–5.7 ms is under a frame; the arrival loses a frame
  only if its end was that close to the update before. Not the measure of
  this hypothesis.
- **A16**: no number. Its syscalls and its flash are slower than tmpfs and
  nothing measured says by how much (`survey/paging.md`, hot spot 5).

**A neighbouring idea, costed and not claimed here.** Generating the
one-block data halo inside the mesh task instead of loading it (a seed of
`survey/paging.md`) would remove 713–824 of the 1104–1272 loads of the
arrival, misses included. For the demo's generator it is not worth its
depth: the padding as `generate_missing_voxel_regions` fills it today, in 26
calls (`rust/voxel-core/src/meshers/mesh_block_task.rs:1037-1070`), costs
71 µs an in-band mesh block — 746 column evaluations, counted from the
regions' footprints against 361 distinct columns — more than the 55–71 µs of
generator time the halo loads cost; in one call over 19³ the arrival saves
5–10 ms; a generator that costs per voxel saves 6–13 ms (the sphere) to
39–49 ms (graph with fBm). It also touches the rule the owner kept — "the
gather is not changed" (doc, `rust/docs/RELEASE_GATE.md:711-715`) — and the
four places that pin the halo (`rust/voxel-core/src/terrain/lod_clipbox.rs:289-299`,
`coverage_hold_ledger.rs:713`, `clipbox_coordinator/octree.rs:113`,
`voxel_terrain_core.rs:5357-5383`), which upstream has too
(`terrain/variable_lod/voxel_lod_terrain_update_clipbox_streaming.cpp:343-349`
at the pin: "To account for meshes requiring neighbor data chunks").

## Experiment

**A bench of the miss, the smallest thing that decides.** One case in
`rust/voxel-core/benches/streams_bench.rs`, which already works in a
directory of the system's temporary ones (`:19-21`):
`streams/region_block/miss_fresh_world` — a `RegionFilesStream` over a new
empty directory, `load_voxel_block` for `(i, 0, 0)`, i = 0…N, at LOD 1 and
at LOD 0, `Throughput::Elements(1)`.

`cargo bench --locked -p voxel-core --bench streams_bench -- 'miss_fresh_world'`

- **confirms**: before the change ≥ 3 µs a call at LOD > 0 and ≥ 4.5 µs at
  LOD 0 on this machine (the proxy's syscalls plus the allocations); after
  it ≤ 0.5 µs, four times less or better.
- **refutes**: before the change < 1.5 µs a call — then on this filesystem
  the miss is already cheap and only a slower one could show the gain.

Then, to see it in the pipeline: the probe on K
(`rust/docs/RELEASE_GATE.md:230-237`), three runs a row, `calm_ms` of the
arrival and `PROBE flight` compared with the ask's rows; one expects no
change or one frame less, and `worst_ms` ≤ 18.

**Not run here:** the bench does not exist. The proxy is not the
repository's code and measures tmpfs only. No syscall count was taken
(`strace` is not installed on this machine).

## Correctness

- **Bits.** A miss returns `NotFound` as before and a hit takes the same
  path as before; nothing that reaches a block or a mesh changes. To keep
  green: the tests of `region_files_stream.rs`, the fuzz targets
  `region_file` and `block_serializer` (`rust/fuzz/`), `cargo test --workspace`.
- **One process writing** (the demo, the probe, the headless server): exact.
  A block this process saves is loaded afterwards — the save drops its
  region from the set on its way through `get_or_open_region(create = true)`
  (`:1257-1290`) and the first save sets `saved` (`:1245-1248`).
- **Another process writing the same directory**: today a load probes the
  file when the load happens; after, a remembered absence is re-probed at
  most every T_probe (1 s) and on `flush`. A block another process saves is
  therefore seen up to T_probe later, and a block this process generated in
  that window stays the generated one until it leaves residency. That is a
  widening of a race the code already has and documents — "another stream
  may have saved since this instance last observed an absent sidecar"
  (`:1226-1228`); "A reader in another process during a write has no
  protection but the checks of the file itself" (`rust/docs/RELEASE_GATE.md:664-665`)
  — not a new one; the variant with the directory `stat` keeps it as it is.
  This is the cost to weigh, said plainly.
- **Memory**: the set is bounded (4096 keys of a few bytes, then cleared);
  the probe's regions are 16³ blocks (`stream_probe.gd:141`), so an arrival
  touches a handful.
- **Tests to add, by name**:
  `a_block_saved_in_this_process_is_loaded_after_a_cached_miss`,
  `a_cached_absent_meta_is_probed_again_after_the_interval`.

## Prior art

- **Upstream has the same miss and says so.** At the pinned revision
  `44ef4bf1` (`rust/voxel-gdext/api/port_status.json`), read through the
  GitHub API, `streams/region/voxel_stream_region_files.cpp:140-149`:
  ```cpp
  if (!_meta_loaded) {
      // TODO This is sub-optimal when loading a terrain from scratch when there hasn't been anything saved yet.
      // It pretty much tries to open the file for every chunk, fails and then returns "OK_FALLBACK", but the
      // repeated IO is wasting time
  ```
  The port inherits it and adds the two path resolutions a probe and the
  legacy probe. Fixing it changes timing, not upstream behaviour.
- **The kernel's negative dentries** are the same idea one layer down: the
  dentry cache "also keeps track of files that don't exist", because
  "repeated attempts to look up a non-existent file are also common" (LWN,
  [Negative dentries, 20 years later](https://lwn.net/Articles/890025/)).
  They are why a miss here is syscalls and not a seek; what the hypothesis
  removes is the syscalls.
- **In this repository**: the seed under "Stream miss before generation" of
  `survey/paging.md` and missing-measure 7 of `survey/measures.md`. Not a
  transfer of a published voxel-engine technique: none was found that
  caches absent regions (upstream's source and the LWN series were read;
  nothing else was searched).

## Checks run for this note

Read-only on the repository. Outside it:

```sh
findmnt -T /tmp                      # tmpfs
cc -O2 -o miss miss.c && ./miss <empty dir on tmpfs> 200000   # three times; the medians above
python3 -I                           # the sums above
gh api "repos/Zylann/godot_voxel/contents/streams/region/voxel_stream_region_files.cpp?ref=44ef4bf1e9914fed7c02b5577c494ff11342d2d2"
```

In the repository, with the file reader: `region_files_stream.rs`
(`:18-30`, `:472-523`, `:1000-1463`), `forest_meta.rs:150-217`,
`voxel_terrain_core.rs:18380-18590`, `fjord.rs:14-30`, `:481-540`,
`streams_bench.rs:1-24`, `stream_probe.gd:136-152`.

## Not verified

- The time of one miss in the repository's own code on any filesystem; the
  proxy leaves out the allocations and the locks.
- The share of a load that is not the generator on K: 17–48 µs of wall time
  by a tick model, not a measurement.
- Anything on the Galaxy A16: no stream bench ran there
  (`rust/docs/benchmarks/android-1/README.md:193-202`).
- Whether the demo ever runs two processes on one save directory; the world
  lock exists for that (`rust/docs/RELEASE_GATE.md:661-665`) and was not
  read further.

## Screening

Skeptic's pass, 2026-12-25, `poc_new_math_formula` at `97a074e5`. Read-only
on the repository: no `cargo`, no Godot, no script of it ran. What is below
is read from the code (**read**), from the survey and the docs (**doc**), or
measured by a C program written for this pass, outside the repository, on
this machine (**proxy** — tmpfs `/tmp`, glibc 2.44, kernel 7.4.0-4-cachyos,
AMD RYZEN AI MAX+ 395; not the repository's code, removed after). The
upstream file was read through a fetch tool that paraphrases, so its
comments are quoted as that tool gave them.

```sh
findmnt -T /tmp; getconf GNU_LIBC_VERSION          # tmpfs; glibc 2.44
cc -O2 -Wall -Wextra -o miss miss.c
RD05_WORLD=<scratch> ./miss time 200000            # per-operation medians, three passes
RD05_WORLD=<scratch> ./miss count <op>             # syscalls of one operation, under ptrace
python3 -I                                        # the sums below
```

### Objections

1. **The derivation counts syscalls a fresh world does not make, and omits
   one it makes on every load.** When the parent of a probe cannot be
   resolved, `region_identity_path_with` answers `None` and
   `open_shared_region` returns at `:1406-1417`: no `metadata`, no registry
   entry, no open (`:1452-1454`). So the current-layout probe of a fresh
   world is two failing `canonicalize` calls and nothing more; the `stat`
   and the failed open of the note happen only where the directory exists,
   which in a fresh world is the legacy probe at LOD 0 alone. In K and in
   the demo the stream directory itself is absent: the probe makes none
   (`rust/demo/tools/stream_probe.gd:140`), and `archive.gd:111-114` makes
   the save folder but not `<folder>/terrain`. There `pin_physical_forest`
   (`:1177-1185`, called at `:1138`, before the `saved` return of
   `:1140-1142`) fails to pin and pays one more failing `canonicalize` on
   every `ensure_meta_loaded`. The rule as the note places it leaves that
   one in. Counted by the proxy: glibc's `realpath` is one `readlink` a path
   component, the missing one included. On K's path
   (`$d/godot/app_userdata/Rivenfjord/test-<pid>/terrain`, seven components
   to the missing one; `rust/docs/COAST_BENCH.md:353`) one miss is **22
   syscalls at LOD > 0 and 36 at LOD 0**, 1 `openat` and the rest
   `readlink`. (That the directory is absent is read from the code, not
   observed on a running probe.)
2. **The unit of "2.9 % of 100.2 ms" is CPU time on the pool thread, and
   the arrival's time is not set by it.** K has one pool thread
   (`rust/docs/RELEASE_GATE.md:226`), so the saving is wall time on that
   thread, but the survey's arithmetic says the arrival at `low` runs at a
   third of one thread's ceiling and that "the structure sets the time to
   calm at this load, not the CPU" (`survey/measures.md:274-283`). `calm_ms`
   is whole frames of 16.67 ms and differs by one between identical runs
   (100.2, 117.3, 100.3 in the ask's rows); the whole-machine row, with
   eight threads, calms later than K (150.4 against 100.2 ms). A saving of
   a few CPU-ms cannot be seen in it in either direction. In flight the
   calm is already 0 and the worst frame is 17.0–17.5 ms in every phase.
3. **"One process writes — exact" holds for one stream instance, not for
   one process.** The code makes the streams of a process one: they share
   handles through the registry (`:1469-1480`) and the lock (`:684-689`),
   and the docs say so ("A process is one writer … each region file is
   opened once for all of them", `rust/docs/HEADLESS.md:314-318`), with
   tests over two streams and two aliases (`:2741-2803`, `:2807-2900`). A
   per-stream `absent_regions` answers `NotFound` after another instance of
   the same process saved the block; the meta's `absent_since` likewise
   keeps `has_meta` false (`:1319-1330`) while another instance has
   committed `meta.vxrm`, so that load takes `RegionFormat::default()` and
   skips the format check of `:1335`.
4. **A probe that overlaps a save re-inserts a stale absence.**
   `loads_racing_the_first_save_into_a_missing_directory_all_finish`
   (`:3658-3720`) runs seven loaders against a first save and requires the
   load at `:3716` to be `Found`. A loader whose probes ended before the
   file existed inserts its key after the saver's removal; from then on the
   set answers first and the key is never probed again. The insertion rule
   of the note has no order for this, and the set must be cleared or the
   test fails — by reading, with near certainty in each of its 100 repeats.
5. **The bound "re-probed at most every T_probe" does not hold for regions
   of a saved world.** The meta is probed only while it is absent: with
   `saved` set, `ensure_meta_loaded` returns at `:1140-1142`. The region set
   is cleared "on a meta probe", so once `meta.vxrm` exists a remembered
   region absence lives until a flush (a checkpoint only:
   `rust/voxel-core/src/terrain/voxel_terrain_core.rs:8868`, `:14403`), the
   4096 cap, or a save through this stream. Since only edited blocks are
   saved (`rust/docs/HEADLESS.md:243`), that is the state of most worlds:
   for a region file another process creates, the staleness goes from none
   to unbounded, not to one second.
6. **Taking the world is not among the invalidations.** `WorldWriter::acquire`
   has the files this process only read opened again, because another
   process may have written them meanwhile (`:334-341`, `:370-384`;
   `rust/docs/HEADLESS.md:326-333`). A remembered absence is the same
   knowledge and the note does not clear it there. After it a block the
   other process saved is generated instead of loaded, and is written over
   the other's block if edited before it leaves.
7. **A second consumer of the answer, on the main thread.**
   `StreamProbe::is_stored` (`voxel_terrain_core.rs:18303-18335`) decides
   in `can_regenerate` (`:4086-4095`) whether a resident block is replaced
   by the generator's; `refresh_modifiers` calls it from the main thread for
   every resident unedited block of an area at every level
   (`rust/voxel-gdext/src/lod_terrain.rs:482-500`). A remembered miss says
   "not stored" for a block another process saved. The note does not count
   this caller; the demo has no modifier in its scripts and the probe
   neither, so no row measures it.
8. **Not a fresh world only.** With only edited blocks saved, every
   generated block is a miss for as long as its region has no file: the tax
   is on every load of every unedited block. In a world whose LOD directory
   exists a probe is 19 syscalls, about 3.3 µs at LOD > 0 by the same proxy
   (two `realpath`, a `stat`, an open of the absent file, the registry).
9. **No objection on** memory (4096 keys of 16 bytes, under 100 KiB, then
   cleared), on LOD seams (the key carries the level, `:427-431`) or on
   blocks (a miss answers `NotFound` as before). At the expiry of T_probe
   every thread of a pool may probe at once unless `absent_since` is reset
   under the meta lock before the probe.

### Gain estimate

Proxy, per miss, syscalls only; the user-space part of the miss in the
repository's code was not measured (no `cargo`).

| Operation | Syscalls | Median ns |
|---|---|---|
| `openat` of the absent `meta.vxrm` | 1 | 360–510 |
| `realpath` failing at the 5th / 6th / 8th / 9th component | 5 / 6 / 8 / 9 `readlink` | 800–809 / 980–990 / 1340–1350 / 1520–1540 |
| `realpath` of an existing directory, 7 / 8 components | 7 / 8 | 1020–1040 / 1200–1210 |
| `stat` of an existing directory | 1 `newfstatat` | 220–230 |
| `openat(O_RDWR)` of an absent file | 1 | 390–400 |

- A `readlink` is 165–190 ns here; at K's seven components a failing
  `canonicalize` is 1.1–1.26 µs.
- **One miss on K's path: 3.7–4.3 µs at LOD > 0 (22 syscalls) and 5.9–6.8 µs
  at LOD 0 (36)**; the note's proxy has 2.26 and 4.02 (a shallower path, and
  no pin).
- **Arrival:** 216 × 5.9–6.8 + 888 × 3.7–4.3 = **4.5–5.3 ms of syscalls**,
  against the note's 2.88. That is 4.5–5.3 % of the 100.2 CPU-ms of the one
  pool thread, or 9–11 % of the 47–50 CPU-ms the survey accounts for
  (`survey/measures.md:274-279`); of a load of 39–69 µs it is 5–17 %.
- **Flight** at 25 loads a frame (the note's model): 92–170 µs of pool time
  a frame, 0.55–1.02 % of 16.67 ms, on a pool whose calm is already 0.
- **After:** no syscall, or one `stat` where the memory is validated.
- **In K's `calm_ms` and `worst_ms`: 0 expected.** On the Galaxy A16: no
  number; a syscall there is dearer than on tmpfs and nothing measures by
  how much (the probe did not run there,
  `rust/docs/benchmarks/android-1/README.md:198`).

So the model's mechanism holds and its number is low by 35–45 % (2.88
against 4.5–5.3 ms); what it counts is CPU time on a thread that is not the
limit in any phase measured.

### Prior art

- **Upstream names this technique and has not built it.** At the pin
  `44ef4bf1`, in `open_region` of `streams/region/voxel_stream_region_files.cpp`:
  "Things we could do for optimization: - Cache the fact the file doesn't
  exist, so we won't need to do a system call to actually check it every
  time. - No need to read the header again when it has been read once, we
  assume no other process will modify region files." At `master` today the
  comment is still there and nothing implements it. The note cites the meta
  TODO of the same file and concludes "not a transfer"; the region half of
  the idea is upstream's own listed optimization.
- **Both variants are old outside voxel engines.** Python's import system
  keeps a negative cache without a timer — "`None` is stored" for a path
  without a finder (`sys.path_importer_cache`, PEP 302,
  <https://docs.python.org/3/library/sys.html>) — and validates a cached
  directory listing with `stat` calls, documenting the race of a coarse
  timestamp ("Because cache staleness relies upon the granularity of the
  operating system's state information of the file system",
  `importlib.machinery.FileFinder`,
  <https://docs.python.org/3/library/importlib.html>): that is the note's
  "exact variant", with its known weakness. Negative dentries (LWN, in the
  note) are the kernel's.
- **No implemented voxel-engine version found.** Searches (voxel terrain
  "negative cache" missing chunk file; Minecraft `RegionFileCache` "does
  not exist") returned a Reddit thread on chunk save layouts and Minecraft's
  MC-10976, neither opened; `survey/prior-art.md` has no row for it (§D has
  T18–T21; its gap 8 says there is no Android streaming budget).
- The novelty statement does not hold as written: as an idea this is
  upstream's TODO and a standard negative cache; what is not found is a
  published implementation in a voxel engine.

### Decisive experiment

The proposed bench does not measure K's miss and its thresholds may not
fire either way.

- **Wrong state and depth.** `fresh_stream` creates the directory
  (`rust/voxel-core/benches/streams_bench.rs:84-88`); in K and in the demo
  it is absent. `ScratchDir` is `/tmp/voxel-core-streams-bench-<pid>/<name>`
  (`:61-70`), three components; K's is seven to the missing one. By the
  proxy the proposed case measures about 1.8 µs at LOD > 0 and 3.6 µs at
  LOD 0 in syscalls, against K's 3.7–4.3 and 5.9–6.8.
- **Thresholds.** "Confirms" asks for ≥ 3 µs at LOD > 0, which needs more
  than 1.2 µs of user space; "refutes" for < 1.5 µs, which needs less than
  none. A guess of the user-space part (about 20 allocations and 3 mutexes)
  is 0.5–1 µs, which lands at 2.3–2.8 µs: neither. Prediction, not run.
- **K is not a measure of it.** One frame less is a coin flip on this base
  (Objection 2); the three runs cannot tell it from the run-to-run spread.

As a skeptic would run it:

1. **The share in situ, before any cache.** Two `Instant`s around
   `stream.load_voxel_block` in `LoadBlockForTerrainTask::run`
   (`voxel_terrain_core.rs:18417`), summed into the statistics the probe
   reads each frame (the survey's cheapest missing measure,
   `survey/measures.md:351-357`): `stream_usec_sum` and a count of loads on
   the `PROBE` line, on K, three runs. This is the miss on the real path,
   in the pipeline, on the pool thread — the number the hypothesis rests on,
   which no proxy has given. It is worth a cache only if it is ≥ 5 % of the
   pool's busy time in a phase where the pool is the limit; at `low` on K it
   will not be, and the change is then a CPU-time cleanup, to be judged as
   one.
2. **Count, and on the right path.** Two cases, `miss_absent_directory`
   (the stream directory is not made — K, the demo's first start;
   `:2633-2640` is its test) and `miss_empty_directory`, at LOD 1 and LOD 0,
   the scratch path as deep as K's; every load asserted `NotFound`. Syscalls
   per miss under a `ptrace` tracer (`strace` is not installed): before 22 /
   36 and 17 / 34, after at most 2 (the validating `stat`). The bench decides
   nothing about a frame.
3. **Tests that must exist before the change is believed**:
   `:3658-3720` unchanged; a second stream of the process loads a block the
   first saved after a miss of its own; a miss remembered before the world
   is taken is probed again after `lock_for_writing`.

### Verdict

**Rework.** The miss is real and syscall-bound (22–36 syscalls on K's path,
about 4–7 µs on tmpfs, on every load of every unedited block), so the
change is worth a bench; as written its memory is stale for the streams of
one process, re-inserts itself over a first save, lives without bound in a
saved world, survives the taking of the world, and its experiment measures
another directory than K's with thresholds that may not fire. Reworked: an
absent region is a tombstone in the existing `RegionCache` under its own
mutex (a save's `cache_region` overwrites it; a probe re-checks the cache
under that lock before it inserts), shared by the streams of the process as
the handles are, forgotten where an open file is read again
(`WorldWriter::acquire`) and on flush; `ensure_meta_loaded` answers from
`absent_since` before `pin_physical_forest`; where another process may have
ended an absence, one `stat` of the LOD directory validates the memory
instead of a timer. No `calm_ms` is promised: the gain is CPU time on the
pool thread, 4.5–5.3 ms of syscalls on an arrival of 1104 loads, and it
shows in a frame only where the pool is the limit. Confidence that an
experiment shows a real gain: 0.3 — the bench will show the syscalls go
(near certain, by construction), K's rows will not move, and the device
where it would matter has no measurement.

### Not verified in this pass

- The user-space cost of a miss in the repository's code, on any filesystem;
  the proposed bench's figures are a prediction from the proxy.
- That the directory of the probe's world is absent while it pages: read
  from the code; no run was inspected.
- Anything on the Galaxy A16.
- The exact text of upstream's comments (a fetch tool paraphrased them) and
  the two pages the searches named and I did not open.
