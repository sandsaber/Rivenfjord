# AGENTS.md

Guidance for AI coding agents (and humans) working in this repository. Read this
first.

## What this project is

Rivenfjord is an independent voxel terrain engine for Godot 4.7+.
It ships as a Rust GDExtension with fixed and variable LOD terrain.
The original C++ module [Zylann/godot_voxel](https://github.com/Zylann/godot_voxel)
remains the compatibility reference. See [credits](CREDITS.md).

Check the [per-class manifest](rust/voxel-gdext/api/port_status.json) for
coverage. Registration alone does not establish behavioral compatibility.

The [Rust workspace](rust/) includes the [playable demo](rust/demo/README.md).
The [documentation](doc/source/index.md) builds from `doc/`.
[Contributor instructions](doc/source/contributing.md) cover rebuilding
the site and fetching the pinned C++ revision for API comparisons.

## Crate layout

The main Cargo workspace and independent packages under `rust/` include the following.

| Crate | Role | Knows about Godot? |
|---|---|---|
| [`voxel-core`](rust/voxel-core/) | The engine: math, storage, meshing, generation, terrain, streams, format. All hot paths. | **No** — pure Rust, `cargo test` without Godot. |
| [`voxel-gdext`](rust/voxel-gdext/) | Thin Godot 4 GDExtension binding. `#[func]`/`#[var]` wrappers delegate to `voxel-core`; canonical compatibility is partial. | Yes — only crate depending on the `godot` crate. |
| [`voxel-rapier`](rust/voxel-rapier/) | Opt-in 60 Hz rigid server and fixed-LOD terrain adapter. | No. |
| [`riven-crowd`](rust/riven-crowd/) | Grid-based pedestrian routing with shared reservations and congestion forecasts. | No. |
| [`tsan`](rust/tsan/) | ThreadSanitizer tests (concurrency / paging / locks). | No. |
| [`voxel-jolt`](rust/voxel-jolt/) | Opt-in Jolt server using Oxijolt. Separate workspace with a native C++ build. | No. |
| [`riven-host`](rust/riven-host/) | Standalone wgpu application that digs in a saved world through `voxel-core`. Separate workspace. | No. |
| [`fuzz`](rust/fuzz/) | `cargo-fuzz` / libFuzzer targets for byte-level parsers (vox_parser, block_serializer, region_file, fastnoise2_tree, destruction_archive, replication, instance_data, expression_parser, forest_meta, blocky_id, variant_wire); the three original parser targets also write what they read and read it back, on real temporary files. Separate workspace. | No. |
| [`cpp-baseline`](rust/cpp-baseline/) | C++ reference harnesses that regenerate parity golden data from the pinned upstream sources: the transvoxel tables, the transvoxel mesher and the FastNoiseLite engine. Not part of the runtime. | — |
| [`standalone-world`](rust/standalone-world/) | Independent Cargo workspace that edits and reopens a terrain through the public core API. | No. |
| [`vendor/`](rust/vendor/) | Local dependencies kept as published except for documented patches. | — |

**The voxel-core ↔ voxel-gdext boundary is critical.** All logic and the entire
hot path live in `voxel-core` and never pay FFI cost per call. `voxel-gdext` only
converts types and forwards. Keep new logic in `voxel-core`, wrapped (if needed)
by a thin `#[func]` in `voxel-gdext`.

## Architecture: the data pipeline

The full pipeline runs end-to-end in pure Rust (no engine dependency), exercised
by `voxel-core`'s tests:

```
GraphGenerator (24+ node kinds: SDF/Curve/Noise/math/IO; uniform output compression)
   │  or  Waves / Flat / Noise / HeightmapNoise (simple generators; shared Arc curve)
   ▼
VoxelData  (SharedVoxelData worker handle: settings lock + per-LOD map RwLocks + SpatialLock3D)
   ▼
MeshBlockTask  (gather_voxels_cpu: 3×3×3 neighbours + generator gap-fill; SharedVoxelMesher = Arc<dyn VoxelMesher>)
   ▼
VoxelMesher  ◂── TransvoxelMesher (smooth SDF, regular cells, uniform fast-path)
            ◂── CubesMesher      (greedy/simple, palette)
            ◂── BlockyMesher     (voxel-model library + AO)
   ▼
MesherOutput { surfaces: Vec<Surface>, collision_surface }
   ▼
VoxelTerrainCore (paging orchestrator: paired viewers → data/mesh box diffing → load/mesh/unload)
   ▼
VoxelEngine foundation (generational volume/viewer registry, owns ThreadedTaskRunner)
```

Key modules in `voxel-core/src/`: `storage/` (VoxelBuffer, VoxelData, channels),
`meshers/` (transvoxel/blocky/cubes), `generators/` (graph, waves, flat, noise,
fast_noise2), `streams/` (region files, memory, compressed, save/load),
`terrain/` (VoxelTerrainCore paging), `tasks/` (threaded task runner),
`edition/`, `instancing/`, `modifiers/`, `format/vox/`.

## Class-naming scheme (important)

`voxel-gdext` registers Godot classes under **canonical names matching upstream
C++** (`VoxelBuffer`, `VoxelMesherBlocky`, `VoxelTerrain`, …) via the
`#[class(rename = ...)]` attribute. The Rust structs keep a `GD` suffix
internally (`VoxelBufferGD`); ClassDB and GDScript see the canonical name.

- When adding a class whose Rust struct ends in `GD`, add `rename = <Canonical>`
  to avoid leaking the suffix.
- Two canonical classes use a `ZN_` prefix because the bare name clashes with a
  Godot builtin (matching upstream): `ZN_FastNoiseLite` and `ZN_SpotNoise`.
  `ZN_Curve` is a Rust-port helper tracked separately from the pinned upstream
  class set.

## Build, test, verify

All commands run from `rust/` — from anywhere else, cargo does not see
`rust/rust-toolchain.toml` and builds with another compiler than the pinned
one:

```sh
cargo build --workspace                 # build everything
cargo test --workspace                  # run the current test inventory
cargo clippy --workspace --all-targets  # must be warning-clean
cargo fmt -p voxel-core -p voxel-gdext -p voxel-rapier -p riven-crowd -p tsan --check
cargo build -p voxel-core --target aarch64-linux-android   # cross-compile (pure-Rust core)
```

The gate itself is one command. `scripts/verify.sh` runs the `verify` job of
[`.github/workflows/rust.yml`](.github/workflows/rust.yml) from `rust/` — its
Cargo commands, in its order — then the Python tests of `scripts/tests`,
and stops at the first step that fails. The commands live in the workflow and in
the script: change both, `scripts/tests/test_verify.py` fails where the two
lists differ. A step left out prints `[skip]` with the reason.

```sh
scripts/verify.sh                # the job's Cargo commands and the Python tests
scripts/verify.sh --with-godot   # and the smoke driver, with the two script classes
scripts/verify.sh --with-api     # and the API dumps, compared with the pinned upstream and the class reference
scripts/verify.sh --with-tsan    # and the TSan tests, on nightly
scripts/verify.sh --with-audit   # and cargo audit of all five lockfiles
scripts/verify.sh --skip-build   # without the two `cargo build` steps
scripts/verify.sh --dry-run      # prints the commands and runs none
```

The flags combine: `--with-godot --with-api --with-tsan --with-audit` is
everything a machine has the tools for. `--with-api` builds the library with
the two script classes, dumps it with `api_dump.gd` and `class_dump.gd`, and
compares the API dump with the pinned upstream. That comparison fails the run
on a differing declaration only if `compare_upstream.py` takes
`--fail-on-differ`; without the flag it reports and prints `[skip]` for the
gate. `--with-audit` prints `[skip]` with the reason where cargo-audit is not
installed or the network is down. The three that need Godot or nightly stop
before the first command when theirs is missing.

The readiness criteria of the hardening plan, each with its command, its
number on the build it ends with and its verdict, are in
[`rust/docs/RELEASE_GATE.md`](rust/docs/RELEASE_GATE.md).

> For loading the built extension into a Godot project (desktop + Android + iOS,
> debug vs release, the `.gdextension` setup), see
> [`rust/docs/INTEGRATION.md`](rust/docs/INTEGRATION.md).

Toolchain is pinned in `rust/rust-toolchain.toml` (Rust 1.101.0).

### Test categories

- **voxel-core unit** (`src/`) — the bulk of correctness tests.
- **parity** (`tests/parity_suite.rs`) — Rust output against C++ golden data
  generated by `cpp-baseline`.
- **noise parity** (`tests/fastnoise_parity.rs`) — the noise engine against
  what upstream's own FastNoiseLite C++ prints, every value in the same bits.
- **integration** (`tests/end_to_end_pipeline.rs`) — the full pure-Rust pipeline.
- **transvoxel parity / sphere / tables** and the threaded edit/load/mesh stress
  test.
- **TSan** (`tsan/`) — data-race checks, on nightly with the standard library
  instrumented; the doctests are left out, which cannot take the flag:
  `RUSTFLAGS="-Zsanitizer=thread" cargo +nightly test -p tsan -Zbuild-std --target x86_64-unknown-linux-gnu --lib --tests -- --test-threads=1`.
- **voxel-gdext unit/manifest tests** and Godot behavioral smoke scenes.

Test counts evolve during hardening. Trust current command output instead of a
copied count in documentation.

### Godot smoke tests

The Godot integration is verified with `rust/voxel-gdext/smoke_test/` (a real
Godot 4.7 project). The `.so` is a git-ignored build artifact, so on a clean
checkout build it first via the driver:

```sh
cd rust
./voxel-gdext/smoke_test/run_smoke_test.sh          # builds library + runs all 21 checks
# (api_test, runtime paging, smoke scene, runtime correctness,
#  3-LOD variable LOD, blocky terrain, voxel tools, graph function, instancer streaming,
#  instancer library, instancer collision, mesher API, modifiers,
#  LOD terrain API, blocky parity, type library, script classes,
#  replication, persistence, re-entrancy, shutdown failure)
./voxel-gdext/smoke_test/run_smoke_test.sh --script-callbacks   # the build with the two script classes
```

A plain build leaves out the script classes (a cargo feature, see the
conventions below) and the driver skips their check; `--script-callbacks`
builds with the feature and runs all twenty-one. A check fails on the failures
the scene reports, and on what only its log shows: a Rust panic, a GDScript
error (it aborts the function it is in, so the assertions after it never
run), a terrain that could not shut down, or instances left behind at exit.
The shutdown-failure check expects a fixed number of `shutdown failed`
diagnostics from its deliberate failures (the release gate's R9). Every
check rejects an attempted viewer update while shutdown is pending. The
driver skips R9 under root because root can write to its read-only test
directory, and ends by naming the checks it skipped. An interrupt at the
terminal stops the check that runs.

It runs `api_test.gd` (class registration, the `#[func]` surface, and that
every declared property is shown in the inspector or saved, with its hint),
`runtime_scene.tscn` (terrain + generator + viewer paging), `smoke_test.tscn`,
`runtime_correctness.tscn` (remesh, unload, invalid-input safety and
persistence, a format's depths and saved form, the times of the statistics
while a viewer streams, the time budget of a publication and what the
statistics say of a stream that waits behind the meshes of edits, the block
checksums of a region files stream and the switch for the geometry of
resident meshes, the methods of a buffer and its SDF as images, the tracker
of a save and the engine's threads and stats), `voxel_tool.tscn` (buffer/terrain/LOD tools, the baked mesh SDF on either
thread and A*), `graph_function.tscn` (a graph built as upstream's editor
builds one, through `VoxelGeneratorGraph.get_main_function()`: the node types
and their ids, nodes, wires and the rules of wires, parameters and the
resources a node takes, function nodes calling sub-functions, the graph saved
with its resource, the signals a handler may answer by reading the function,
a terrain generated from it, the noise nodes giving what their resources
give (the port's noise and Godot's, which are the same bits, a gradient,
`FastNoise2` and the spots) with the range each has over a box, the sphere
heightmap, the outputs other than the SDF (a type, a single texture, weights
in both texture modes, and a blocky terrain from a graph), the performance
tuning on a generator and changed while a terrain runs, the execution map
leaving out what no gathered output needs and giving the same blocks on and
off, and the port's first model of a graph on the same nodes), `mesher_api.tscn` (mesher build/material/palette behavior,
`VoxelRaycastResult` members and the loader of `.vox` files),
`instancer_library.tscn` (an instancer taking
its items from a `VoxelInstanceLibrary`: mesh levels of detail, removals,
edits under the instances, its debug draw and scene dump),
`instancer_collision.tscn` (the colliders an instancer gives its instances:
the body node per instance, its shapes, layers and groups, what freeing one
does, the colliders limited to a distance from the viewer, where "up" is on
the terrain, fading, and the typed normalmap generator override),
`modifiers.tscn` (sphere and mesh modifiers changing a `VoxelLodTerrain`),
`lod_terrain_api.tscn` (the look of a `VoxelLodTerrain`, collision by level,
its region extent, debug draw and scene dump, and that nothing loads until a
viewer is there), `blocky_parity.tscn` (cube
tiles through the terrain, the blocky library, a model's save and load,
rays against collision boxes, surface materials and the box mover, the
shadow occluders of the blocks and the tint by the color channel),
`type_library.tscn` (blocky attributes, the ids and lookups of a
`VoxelBlockyTypeLibrary`, the rotations of its types, a save and a load, the
id map text and a terrain meshed with it), `script_classes.tscn` (a generator
and a stream written in GDScript, whose callbacks the engine calls on its
paging threads, and the base surface every stream answers; only in a build
with the `script-callbacks` feature), `replication.tscn` (the edited blocks
of a server's terrain reaching a client as byte frames through a
`VoxelTerrainReplicator`: only edited blocks, each revision once, a server
with no player of its own that holds nothing without a viewer, a client
keeping the frames of blocks it does not hold), `persistence.tscn` (every stored property of every registered
Resource and Node class survives a save and a load) and `reentrancy.tscn` (the handlers of
the four lifecycle signals of a terrain, and a script's `_on_data_block_entered`
and `_on_area_edited`, read the terrain and set a property of it while the terrain
is updating, and a handler of `mesh_block_entered` that takes the terrain out
of its tree, for good or to put it back at once, after which no mesh event
that waited reaches the node), and `shutdown_failure.tscn` (fixed and
variable LOD terrains retain edits when exit and re-entry both fail to
write to a read-only stream. Paging stays paused. After the stream is
writable, an explicit fixed-LOD shutdown and variable-LOD re-entry each
persist those edits. Both nodes page the saved edit back in). A permanent check is a
`.tscn` with its `.gd` in the smoke project, listed in `run_smoke_test.sh`; a
throwaway probe lives outside the repository.
Requires `godot` (4.7+) on `PATH`.

The registered surface is checked against the pinned upstream and renders
the documentation's class reference, both from dumps Godot makes of the
extension. Dump a build with `cargo build -p voxel-gdext --features
script-callbacks`, copied into the smoke project: the committed reference
lists the two script classes, which a plain build leaves out.

```sh
cd rust/voxel-gdext/smoke_test
godot --headless --path . --script api_dump.gd -- /tmp/api_dump.json
godot --headless --path . --script class_dump.gd -- /tmp/class_dump.json
cd ../..
python3 voxel-gdext/api/compare_upstream.py /tmp/api_dump.json   # what is missing or different
python3 voxel-gdext/api/render_class_reference.py /tmp/class_dump.json \
    > ../doc/source/api/class_reference.md                        # do not edit by hand
```

`compare_upstream.py` reads the properties upstream registers (usage, order,
groups, hints and the default each one is declared with) out of the git
history, so it needs the upstream objects; its lists of untyped arrays, of
base classes the port cannot stand in for and of defaults that differ on
purpose (`DEFAULT_DEVIATIONS`) are the documented deviations. A property the
port gives another default than upstream is a difference to fix or to list,
never to leave unmentioned. `port_status.json` is validated by
`voxel-gdext/tests/port_status.rs`: a class is `complete` only with every
pinned member and a behavioral test the test can find and that the smoke
driver runs.

## Conventions

- **Classes cannot inherit each other.** gdext 0.5 cannot make one class of
  the extension inherit another, so where upstream has a base class the
  classes that extend it are its siblings here (`VoxelTool` and its tools,
  `VoxelBlockyModel` and its kinds, `VoxelGenerator` and its generators), and
  each registers the base's surface itself. A property upstream types with
  such a base takes `Resource` here and checks the class.
- **A `#[var]` alone is saved nowhere.** It registers a property with no
  usage: no inspector shows it and no scene saves it. Every property also
  carries `#[export]`, and where upstream makes an exception,
  `#[var(usage_flags = [STORAGE])]` or `[EDITOR]` next to it.
- **Use a bare identifier for a method rename.** In gdext 0.5.6
  `#[func(rename = "name")]` includes the quotes in the registered name.
  Keep a virtual's Rust name unchanged so Godot adds the underscore.
  A separate wrapper with `#[func(gd_self, rename = generate_block)]`
  registers the inherited method alongside `_generate_block`. Release all
  object borrows before calling into a script.
- **Both terrains stream by default.** `VoxelTerrain` and `VoxelLodTerrain` leave their
  `VoxelData` in the streaming mode `VoxelData::new()` picks, which is
  upstream's default: an edit needs loaded blocks, and on a LOD terrain the
  parent blocks the edit is downscaled into (that is what
  `is_area_editable` reports). Do not switch a paging terrain to the
  non-streaming flags in the binding: they make every block in bounds
  materializable, and the bounds are infinite by default. The separate
  resident-world constructor is only for explicit full-load requests and
  publishes a validated sparse snapshot before allowing edits.
- **The noise engine is vendored, and gives the bits of the C++.**
  `rust/vendor/fastnoise-lite` is the crates.io 1.1.1 with three sums of its
  3D OpenSimplex2 kernel as the C++ upstream and Godot wrap have them, taken
  through a path dependency in `rust/voxel-core/Cargo.toml`. That kernel has seams,
  where a last bit the other way becomes a jump, so a sum in it must stay
  written exactly as the C++ writes it, however equal another form looks.
  `voxel-core/tests/fastnoise_parity.rs` checks every value against what
  `cpp-baseline/dump_noise.cpp` prints from the pinned header: run it before
  changing the dependency or the copy. The copy stays as published but for
  what its `PATCH.md` lists, and is not formatted with the workspace.
- **Script callbacks are an opt-in cargo feature.** `VoxelGeneratorScript` and
  `VoxelStreamScript` (in `src/script_callbacks.rs`) need
  `godot/experimental-threads` to call GDScript on the paging threads. That
  guards every call into the extension with a mutex-guarded instance
  storage, so the two classes are not in a default build:
  `cargo build -p voxel-gdext --features script-callbacks` has them. Measured
  in release, the feature makes the smallest calls (`VoxelBuffer.get_voxel`,
  `set_voxel`) go from 0.04 µs to about 0.15 µs and a script filling a 16³
  block voxel by voxel from 0.13 ms to 0.7 ms, while the brushes and the
  array APIs, which do their work in Rust, stay within 15%. The CI workflow
  (`.github/workflows/rust.yml`) builds, lints and tests code under the
  feature with it on, and the smoke driver runs its scene with
  `--script-callbacks`. On GitHub the workflows are disabled (since
  2026-11-29), so a push starts none of them: run the commands of this file,
  or `scripts/verify.sh`, which runs the `verify` job's in its order.
  A plain build also answers the main thread only: gdext hands the engine's
  interface to that thread, so a script calling the extension from another
  one panics there. The paging threads of a terrain are Rust and run core
  code; what they owe the main thread is deferred to it.

- **Each terrain has a pool of threads of its own.** Upstream's
  `VoxelEngine` singleton owns one pool for all its volumes; here a
  `VoxelTerrainCore` makes a `ThreadedTaskRunner` and gives it
  `voxel_core::engine::thread_count()` (half the machine's threads, unless
  `set_thread_count` set one), and takes that count again on each
  `try_process`. The binding registers a `VoxelEngine` as the engine's
  singleton at the scene stage and frees it there, so a script writes
  `VoxelEngine.get_stats()`; what it reports is `runners_stats()` over every
  pool alive. A pool is resized without waiting for a task: a task can be
  waiting on the main thread, which would then wait for it. No unit test
  sets the thread count, since the tests run together: a terrain's is checked
  in Godot.

- **A signal a handler may answer by reading the emitter.** A `#[func]` that
  takes `&mut self` holds Godot's exclusive borrow of the object for the
  whole call, so every call back into it from a handler of a signal it emits
  fails, and in a build with the script callbacks waits forever.
  `VoxelGraphFunction` is read back that way (`node_name_changed`,
  `compiled`), so it keeps its state behind a `RwLock`, takes `&self` in
  every method, sends its signals through `self.to_gd().signals()`, and
  holds no lock while Godot is called back. Nor does it read another
  function under its own write lock: two functions each reading the other
  under their lock would wait forever.

- **No `unsafe`** in `voxel-core` (`#![forbid(unsafe_code)]`), including tests.
- Clippy clean, `cargo fmt` clean — enforced.
- Prefer returning `Result`/`Option` over `unwrap`/`expect` in production paths.
  `scripts/unwrap_ratchet.py` counts the `.unwrap()` and `.expect()` calls of
  `voxel-core` per top-level module, outside `#[cfg(test)]`, against
  `scripts/unwrap_baseline.json`; the Python tests of `scripts/tests` run it.
  A count above its entry fails, and one below fails until the entry is
  lowered (`python3 scripts/unwrap_ratchet.py --update`). Use `--gdext` for
  the separate Godot binding baseline. The parsers of what
  a file or a user gives — `format/vox`, `streams/region/region_file.rs`,
  `string/expression_parser.rs` — are held at zero.
- New Godot-exposed methods: `#[func]` in `voxel-gdext`, delegating to logic in
  `voxel-core`.

## Shattered Coast

The [fracture guide](doc/source/fracture.md) covers the public add-on.
Keep mesh queries, connectivity, material projection and object codecs in
`rust/voxel-core/src/destruction/`. The `RivenVolume` binding copies mesh
arrays on the main thread. Only Rust data can enter the worker queue.
Drain tiles and fragments before starting a new rebuild. Use the
[district regression](rust/demo/tools/district_check.gd) in a fresh save
directory to exercise streaming and shutdown during a write. The
[benchmark protocol](rust/docs/COAST_BENCH.md) covers uncapped measurements;
its [Android runner](rust/docs/COAST_BENCH.md#android) runs the workloads on
a device, where the display keeps its VSync on and the report comes back
through the log in pieces.
Run [checkpoint recovery](rust/demo/tools/checkpoint_check.gd),
[viewer reentry](rust/demo/tools/coverage_check.gd) and the
[quality check](rust/demo/tools/quality_check.gd) when changing publication,
streaming or the quality profiles. Build the library into `rust/demo/bin`
before any probe of the demo that starts Godot directly, and make sure no
source is newer than it. The [stream probe](rust/demo/tools/stream_probe.gd),
under `--max-fps 60`, prints for an arrival, a teleport, a flight and a step
back the way the flight went the time
to calm, the worst frame and the frames over 18 and 25 ms, the threads the
machine gives the process and the count the pool has, what its updates spent
publishing meshes and colliders (the worst update, the phase, the operations
and the uploads, and the time per one) and, once the phase has calmed, the
bytes the resident meshes and the pool of mesh buffers hold; every line of
a phase or a stroke gives how many updates gave the stream no event while one
waited behind the meshes edits asked for, and the most in a row; `--threads`,
`--budget`, `--budget-msec`, `--profile` and `--retain-geometry` set what it
runs with, and with
`--edit` it prints the latency of a stroke at rest and in flight; the
[benchmark protocol](rust/docs/COAST_BENCH.md) has its command and base
numbers. The Linux packager also tests short writes in a child process.
A worker barrier does not apply its results. Pump terrain updates until
the owner has drained completed work. Keep accepted mesh revisions immutable
when collision demand changes.

## Known deferred / out-of-scope features

Terrain GPU generation, detail normal maps, SQLite, the upstream multipass
callbacks and general-purpose networked rigid replication remain deferred.
The [live castle](rust/docs/LIVE_CASTLE.md) uses a local Jolt authority
with fixed ownership. Test it with `python3 scripts/physics/check_live.py`
and an extracted fixture directory from `rust/`. The
[standalone Rapier pilot](rust/docs/SERVER_PHYSICS.md) is a separate
workspace package outside the default build. The [native Jolt comparison](rust/docs/NATIVE_PHYSICS.md)
uses a separate workspace. Run `cargo test --locked --release --manifest-path voxel-jolt/Cargo.toml`
from `rust/` for its checks. The optional
[compute baker](rust/docs/COMPUTE_PROBE.md) prepares small object templates.
Rigid debris uses the project's Godot physics backend. The default core
build remains pure Rust. The optional Zstandard feature links a native
codec.
