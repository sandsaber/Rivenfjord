# Rivenfjord migration report

**A standalone Rust voxel engine with Godot integration**

The [Rust engine](rust/docs/HEADLESS.md) runs independently.
A GDExtension integrates it with Godot 4.7+.
The original C++ module supplied the reference implementation. The
[reference harnesses](rust/cpp-baseline/README.md) remain available for
comparison. Building the extension requires no C++ module or custom Godot
executable.

For current capabilities, see the [feature matrix](doc/source/status.md),
[demo gallery](doc/source/demos/index.md) and [engineering notes](rust/docs/README.md).
The [roadmap](ROADMAP.md) explains the remaining API gaps. This report
records the migration decisions and the measurements behind them.

## From pilot to playable terrain

| Date | Milestone | What the evidence established |
|---|---|---|
| 2026-07-03 to 2026-07-06 | Phase 0 pilot | Regular-cell Transvoxel geometry matched the C++ fixtures. Rust met the pilot performance target and produced mobile cross-builds. |
| 2026-08-03 | M1–M4 migration review | The Rust runtime replaced the C++ module. The review recorded workspace tests, lint and formatting checks, a release build, Godot 4.7 loading and an Android arm64 cross-build. API coverage was still partial. |
| 2026-12-13 | [Terrain and demo merge](https://github.com/sandsaber/Rivenfjord/commit/f41cc597e232d1914e9b007e47ad3ac9a1016bb2) | The engine supports live mesh grid changes, clipbox and octree streaming, and persistent instance layers in memory. The [Linux demo](rust/demo/README.md) exercises the seeded fjord generator, terrain edits, collision and saves. |

The migration review counted registered classes and tests. Neither count
establishes compatibility. Today the [manifest](rust/voxel-gdext/api/port_status.json)
records behavior, test references and remaining gaps for each pinned class.
The default build uses pure Rust dependencies for the engine core. The
optional `zstd` feature adds a native C library.

## Phase 0 pilot

The team chose to proceed with Rust after the four checks below. The pilot
ran on Linux x86-64 on the former `rust/pilot` branch, with Rust 1.96.1 and
Android NDK r29. The July 6 update added the upstream C++ mesh fixtures.

### H1 — Regular-cell mesh equivalence

The [table test](rust/voxel-core/tests/transvoxel_tables_parity.rs) compares
regular-cell lookup tables byte for byte. The
[mesh test](rust/voxel-core/tests/transvoxel_parity.rs) checks counts,
indices and integer masks exactly and allows a small tolerance for floating
point arrays. These fixtures use untextured spheres.

| Fixture | Vertices | Indices | Triangles |
|---|---:|---:|---:|
| `sphere_16` | 888 | 3,912 | 1,304 |
| `sphere_32` | 3,696 | 18,600 | 6,200 |

The comparison exposed a sign mismatch. The C++ mesher checks raw signed
distance values to skip empty cells, then uses `sdf_as_float` for case
selection, interpolation and normals. Matching those two paths fixed the
Rust output. These fixtures cover regular cells only.

### H2 — Meshing performance

The pilot allowed the Rust kernel to take up to 15% longer than the C++
harness. On the 16³ sphere, the Rust release build used fat LTO, one codegen
unit and `panic = "abort"`. The [current release profile](rust/Cargo.toml)
uses `panic = "unwind"`.

| Implementation | Time per 16³ sphere | Cells per second |
|---|---:|---:|
| Rust, Criterion | 28.5 µs | 143 million |
| C++ reference harness | 44.1 µs | 93 million |

The Rust kernel met the target. The C++ harness used an uncompressed float
vector. The measurement excluded paging, mesh upload and Godot rendering.
See the [harness notes](rust/cpp-baseline/README.md) for reproduction details.

### H3 — Tooling

The pilot recorded a cold build of about 30 seconds, 32 passing tests,
one ignored fixture generator, and clean Clippy and formatting checks.
The [toolchain file](rust/rust-toolchain.toml) selects the compiler when
running Cargo from `rust/`. Current verification commands live in
[AGENTS.md](AGENTS.md).

### H4 — Cross-compilation

| Pilot artifact | Target | Verification boundary |
|---|---|---|
| Core static archive | Android arm64 and x86-64 | Rust produced archives using its bundled `llvm-ar`. |
| Shared library | Android arm64 and x86-64 | NDK r29 linked ELF libraries against Android libc at API 21. |
| Core static archive | iOS and macOS arm64 | Linux produced Mach-O archives without an Apple SDK. |

During the pilot, the LLVM 21 linker in NDK r29 rejected LLVM 22 objects
from Rust 1.96.1 with `Unknown attribute kind 103`. The build used the NDK
Clang driver for its sysroot and libc and selected Rust's bundled LLD.

These cross-builds established that the compiler could produce the artifacts.
Loading the extension in an exported mobile game needs separate device
verification. Use the [integration guide](rust/docs/INTEGRATION.md) and
[Android helper](rust/scripts/android-build.sh) for the current toolchain.

## Later performance observations

The following measurements come from earlier development runs. Hardware,
workloads and code revisions varied. Each comparison applies only within
its own row.

| Workload | Recorded result |
|---|---|
| [Graph generation](rust/voxel-core/benches/graph_bench.rs), two noises and a plane in 16³ blocks | Per-thread scratch storage and graph execution changes reduced single-thread time from 464 to 93 µs per block. Sixteen-thread throughput rose from 1,900 to 86,000 blocks per second. |
| [Stationary LOD viewer](rust/voxel-core/benches/variable_lod_bench.rs), Linux x86-64, three levels, 48-voxel distance | After convergence, avoiding redundant demand transactions reduced a core tick from 15.34 µs before optimization to 0.44–0.52 µs. No drawing or new generation was involved. |
| Legacy octree, Linux x86-64, one-voxel motion at radius 128 | Reusing an unchanged frontier reduced the measured tick from about 440 to 5 µs. Crossing a split threshold still rebuilds demand. |
| [Mesh grid](rust/scripts/bench-mesh-grid.gd), flat terrain with collision, 64-voxel view distance | Switching from 16³ to 32³ reduced visible meshes from 64 to 16. Median replacement time after a one-voxel edit rose from 0.52–0.61 ms to 1.87–2.02 ms across two headless runs. Each size used two warm-ups and ten samples. |
| [Mesh tasks](rust/voxel-core/benches/block_task_bench.rs), macOS arm64, before padding-only gap fill | A 16³ sphere with a resident center took about 58 µs. Generating all 27 blocks took about 280 µs single-threaded. Throughput rose by 2.0×, 4.0× and 4.9× on two, four and eight threads, including thread startup. |
| [Transvoxel kernel](rust/voxel-core/benches/transvoxel_bench.rs), macOS arm64 | The 16³, 32³ and 64³ sphere cases took about 25, 147 and 909 µs respectively. |

For end-to-end rendering measurements, see the [demo stress report](rust/docs/RIVENFJORD.md).
It records the GPU, renderer, frame timings and one shutdown stall after
the first run wrote its results. Later runs exited normally. The cause
of the stall remains unknown.
