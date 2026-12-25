# Use Rust without Godot

Use `voxel-core` in a server, offline tool or another engine. You need
Rust and a native linker. The default build is pure Rust. Only the optional
`zstd` feature requires a C compiler.

## Run the visual host

The [Rust application](../demos/standalone.md) opens a single block in
Haulage 04 or streams Deep Shift chunks. Both modes update rendering
and collision together and reopen edits from disk. Its Cargo workspace contains the window and
renderer dependencies, keeping the core server build independent.
The desktop run uses Metal on macOS and the Android build uses Vulkan.

## Run the server example

From a checkout, use the toolchain pinned in `rust/rust-toolchain.toml`.
The commands use Bash. See the [terminal demo](../demos/server.md) for the output fields.
Choose a fresh path for the test world. The example edits existing data
if you point it at a world that already exists.

```sh
cd rust
cargo tree --locked -p voxel-core -e normal
cargo run --locked --release -p voxel-core --example headless_server -- "$(mktemp -d)"
```

The dependency tree shows the runtime crates used by the library. It has no
Godot dependency. The [example](https://github.com/sandsaber/Rivenfjord/blob/master/rust/voxel-core/examples/headless_server.rs)
loads blocks around a viewer, applies eight brush strokes, encodes snapshots
for two simulated peers and verifies the saved blocks after reopening the
world. It prints `SERVER OK` and exits. Both peers run in the same process.
The example opens no network port.

## Replay a material change

From `rust/`, run the [material example](https://github.com/sandsaber/Rivenfjord/blob/master/rust/voxel-core/examples/material_replay.rs)
to transfer one detached timber panel over a local TCP connection.

```sh
cargo run --locked -p voxel-core --example material_replay
```

The peers compare their material tables before exchanging the panel.
The first peer heats the wood and sends the fragment. The receiver
applies a second heat pulse and checks that the charred panel weighs
less. Look for `REPLAY OK`. The [pack guide](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/MATERIALS.md)
describes the schema and the difference between legacy and extended saves.

## Add the library to a project

For a Rust package beside the Rivenfjord checkout, add the dependency to
your package and the patch to the **root manifest of your workspace**.
Adjust the paths relative to their respective manifests.

```toml
[dependencies]
voxel-core = { path = "../Rivenfjord/rust/voxel-core" }

[patch.crates-io]
fastnoise-lite = { path = "../Rivenfjord/rust/vendor/fastnoise-lite" }
```

The patch keeps procedural terrain consistent with the bundled Godot
extension. Cargo ignores patches in dependency manifests. Check
`cargo tree -p voxel-core` in the consuming workspace to confirm it uses
the vendored copy. The [standalone guide](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/HEADLESS.md#depending-on-the-core)
also shows how to pin both dependencies to one Git revision.

## What the host supplies

| Task | Provided by the core | Provided by the host |
| --- | --- | --- |
| Terrain | Generation, storage, paging, mesh data and edits | Viewers, update loop and optional rendering |
| Fracture | Voxelization, connectivity, fragments, mass properties and collision geometry | Rigid bodies, contact resolution and presentation |
| Multiplayer | Snapshots and replication state | Peer connections, game rules and reliable delivery |
| Saving | Streams, block formats and save tracking | Storage location, world metadata and shutdown handling |

Drive `VoxelTerrainCore::try_process` with the current viewers and consume
the returned events. Wait for the target blocks to load before editing.
Keep driving updates to apply worker results. Flush pending saves and check
the shutdown result before dropping the terrain.

To use Godot for the host, [build the extension](building.md) and
[load it into your project](loading_in_godot.md). The playable demo and
the editor tools use this integration.
