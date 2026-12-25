# F1 · A Rust client outside the engine workspace

The [client](../../rust/standalone-world/src/main.rs) creates a world,
loads it around a viewer, cuts a pit, checks the render and collision
triangles and saves the edit. A second process can open that directory
and check the same pit. The package has its own Cargo root and lockfile.
Its only direct dependency is `voxel-core`. It needs no scene, renderer,
physics engine, display or Godot installation.

## API audit

| Operation | Public API | Host responsibility |
| --- | --- | --- |
| Open | `RegionFilesStream::new`, `lock_for_writing`, `VoxelTerrainCore::new` | Choose the directory, generator, bounds and mesher. Keep the same world settings on reload. |
| Page | `ViewerUpdate`, `MeshDemand`, `try_process` | Drive the owner until the required blocks arrive. A worker barrier alone cannot publish them. |
| Edit | `VoxelTerrainToolAccess::apply`, `VoxelToolOps::do_sphere` | Select the SDF channel and removal mode. Handle an unavailable region or failed publication. |
| Render | `mesh_blocks`, `accepted_upload`, `geometry` | Check the accepted revision and payload. Upload or retain the arrays as needed. Empty blocks can still have active demand. |
| Collide | `TerrainSync::sync`, `TerrainCollisionSink` | Accept block-local triangle vertices and a world origin. Replace and remove colliders. This adapter requires fixed LOD0 and retained geometry. |
| Save | `flush_pending_saves`, `shutdown_and_flush` | Check errors while the terrain still exists. Drop the owner and stream to release the writer lock. |

The old [headless server](../../rust/voxel-core/examples/headless_server.rs)
checks paging, replication and saved voxels in the main workspace. Its viewer
requests collision only. F1 exercises both visual and collision output
from a separate dependency graph.

## Observations

- A sphere of radius 3.5 centred at (0, 8, 8) crossed the boundary
  between blocks (−1, 0, 0) and (0, 0, 0). Each changed from 512 to 600
  triangles. The other two surface blocks stayed unchanged. Two edited
  blocks went to region files.
- The [sink](../../rust/standalone-world/src/view.rs) checked the origin,
  revision and every triangle vertex against the render indices. The
  client compared all SDF samples and triangle positions of the surface
  blocks after reopening. It checked the bottom of the pit on both sides
  and verified that unloading left no live meshes or colliders.
- The [consumer tests](../../rust/standalone-world/tests/consumer.rs)
  reject a missing world, refuse to overwrite an existing one and check
  that a second process cannot acquire the writer lock. After the lock
  is released, another process checks the saved pit.
- This test uses one flat generator and a Transvoxel surface without LOD
  transitions. Other meshers can have distinct collision surfaces.
  The in-memory sink checks collision data. A real rigid backend still
  owns contact resolution.

## External noise mismatch

An independent package using the former core dependency without a root
patch resolved crates.io FastNoiseLite 1.1.1. The repository's own tests
passed, but the same [C++ comparison](../../rust/voxel-core/tests/fastnoise_parity.rs)
in that consumer found 81 differences among 15,872 values. The progressive
warp at (0.25, 0.5, 0.75) crossed a noise seam.

The [core manifest](../../rust/voxel-core/Cargo.toml) now selects the
[vendored kernel](../../rust/vendor/fastnoise-lite/PATCH.md) by path.
Both parity tests passed outside the repository after the change, with
zero differences. The core re-exports configuration types through
`generators::noise`. A project that previously generated terrain using
the registry implementation should check its old seed and world settings
before reopening saved edits. See [migration notes](../../rust/docs/HEADLESS.md#depending-on-the-core).

## Castle checkpoint compatibility

The [slot reader](../../rust/voxel-jolt/src/bin/castle_server/world.rs)
can pair a compact save with its static geometry and art before creating
a solver. This lets a caller use [verified replay](../e5-rejoin/README.md)
with the existing slot format. The controlled test repeats a known impulse
through step 12, checks the checkpoint and compares 30 more steps.
It rejects a missing impulse, changed terrain and mismatched art. A second
test keeps the poses identical but omits a queued future wall cut. The
payload check rejects that replay too.

The live castle still restores the newest valid slot directly. The room
test recovered at ticks 564 and 600 and admitted late clients at 573 and
630. Live replay needs a durable input history, including when a command
was accepted and when it is due. Neither slot currently supplies that
history. No world format changed.

## Reproduce

From `rust/` with the pinned Rust toolchain, run

```bash
set -e
world="$(mktemp -d)/world"
cargo tree --locked --manifest-path standalone-world/Cargo.toml -e normal
cargo run --locked --manifest-path standalone-world/Cargo.toml -- "$world"
cargo run --locked --manifest-path standalone-world/Cargo.toml -- "$world" --check
cargo test --locked --manifest-path standalone-world/Cargo.toml
cargo test --locked -p voxel-core --test fastnoise_parity
```

The [verification script](../../rust/scripts/verify.sh) runs the independent
consumer alongside the main workspace. The castle checks use the optional
native Jolt workspace and an extracted [server fixture](../../rust/docs/LIVE_CASTLE.md).

```bash
cargo test --locked --release --manifest-path voxel-jolt/Cargo.toml
cargo build --locked --release --manifest-path voxel-jolt/Cargo.toml --bin castle_server
python3 scripts/physics/check_rooms.py "$CASTLE_FIXTURE"
```
