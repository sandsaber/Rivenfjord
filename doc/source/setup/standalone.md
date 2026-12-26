# Use Rust without Godot

Use `voxel-core` in a server, offline tool or another engine. You need
Rust and a native linker. The default build is pure Rust. Only the optional
`zstd` feature requires a C compiler.

## Edit and reopen a world

The [independent package](https://github.com/sandsaber/Rivenfjord/tree/master/rust/standalone-world)
has its own Cargo workspace and one direct dependency, `voxel-core`.
It runs without a renderer, physics engine or demo assets. From the
checkout root in Bash, run

```sh
cd rust
world="$(mktemp -d)/world"
cargo run --locked --manifest-path standalone-world/Cargo.toml -- "$world"
cargo run --locked --manifest-path standalone-world/Cargo.toml -- "$world" --check
```

The first command requires a new directory. It cuts a pit across
`x = 0`, checks both sides, saves two blocks and verifies the reopened
world. The second command checks the pit in a fresh process. Both print
`WORLD OK` on success.

1. [Open and page](https://github.com/sandsaber/Rivenfjord/blob/master/rust/standalone-world/src/main.rs).
   Acquire the region writer lock. Supply the original bounds, generator
   and mesher each time. Request both features in `MeshDemand` and drive
   `try_process` with the viewer until the required blocks are resident.
2. **Edit.** Use `VoxelTerrainToolAccess::apply` for one brush operation.
   Its result includes input errors and errors publishing the voxel edit.
   For an unloaded area, move the viewer or wait for the data, then retry.
   Keep pumping the terrain to accept the replacement meshes.
3. [Read meshes and collisions](https://github.com/sandsaber/Rivenfjord/blob/master/rust/standalone-world/src/view.rs).
   Match each accepted upload's revision to its collider. A block can
   have active demand and an empty payload. Only nonempty surfaces need
   a collider. This client retains geometry and uses `TerrainSync` at
   fixed LOD0. It compares triangle positions with the collision sink.
4. **Save and unload.** Check `flush_pending_saves`, remove the viewer
   and reconcile the sink again to remove old colliders. Check
   `shutdown_and_flush` and drop the owner and stream before reopening.
   Use a new `TerrainSync` for the new terrain owner.

The [audit](https://github.com/sandsaber/Rivenfjord/blob/master/research/f1-api/README.md)
lists the limitations and the negative tests.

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

For a Rust package beside the Rivenfjord checkout, add the following
dependency to its manifest. Keep the checkout's `rust/vendor` directory.

```toml
[dependencies]
voxel-core = { path = "../Rivenfjord/rust/voxel-core" }
```

The core now selects its vendored FastNoiseLite directly. If you configure
noise, import the corresponding types from `voxel_core::generators::noise`
so the sampler and configuration types agree. Older revisions required a
workspace patch to reproduce the generator. See the
[standalone guide](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/HEADLESS.md#depending-on-the-core)
for Git dependencies and migration advice.

## Trace structural support

From `rust/`, run the [standalone example](https://github.com/sandsaber/Rivenfjord/blob/master/rust/voxel-core/examples/support_paths.rs).

```sh
cargo run --locked -p voxel-core --example support_paths
```

The example removes two columns carrying a landing and a rail.
It also checks an eight-layer voxel post. Both use
`voxel_core::destruction::support::SupportLayout`.

```rust
use voxel_core::destruction::support::{SupportError, SupportLayout};

fn check() -> Result<(), SupportError> {
    let layout = SupportLayout::new(4, &[(0, 2), (1, 2), (2, 3)])?;
    let roots = [0, 1];
    let partial = layout.supported(&roots, &[0])?;
    assert_eq!(partial, [false, true, true, true]);

    let lost = layout.analyze(&roots, &[0, 1])?;
    assert_eq!(lost.collapse, [vec![2], vec![3]]);
    Ok(())
}
```

An edge `(a, b)` lets a carry b. Add the reverse edge only when the
relationship works both ways. Removed members carry no load and do
not appear in collapse waves. Each query takes the complete removed
set. Reuse the layout as long as the contacts stay the same.

For up to 64 members, `supported_mask(foundations, removed)` uses
one bit per member and allocates no heap memory during a query.
`SupportLayout::grid([nx, ny, nz])` connects face neighbours in both
directions. The index is `x + nx * (y + ny * z)`. A layout accepts
up to 65,536 members and 1,048,576 links. Use the existing dense
fragment algorithms for larger volumes.

### Repeat a cut

For a fixed layout of up to 64 members, start with
`layout.state(foundations, absent)?`. Keep the revision from when the
player chose a target. Pass it to `state.cut(expected, members)?` with
a bit mask of the original targets. A stale revision fails before any
change. At the current revision, hitting an empty cell returns two empty
masks.

Use `removed` for the direct hits and `released_ids()` for neighbours
that lost their last support. Restore the saved cuts with `layout.state`
and load the bodies from that same save. Replay no release events.
The revision identifies the attached set within a single destructive
lifetime. Start a new host generation if you repair or replace the object.

The [E2 replay](https://github.com/sandsaber/Rivenfjord/blob/master/research/e2-retry/README.md)
shows this sequence on a falling beam and tests a delayed Jolt wall cut.

### Change the contacts themselves

Use `voxel_core::destruction::support::contact_change` when an edit can
break a joint without removing either endpoint. Supply the same member
indices and foundations for both snapshots. Each snapshot supplies its
active directed edges and absent members. One surviving patch keeps a
link active. Pass an empty edge list when all joints have failed.

`released` lists newly unsupported members in wave order. `collapse`
includes earlier losses still waiting for handoff. Reconcile this list
with current body ownership before creating bodies. Advance your contact
revision on a changed patch even if the released list is empty. On load,
rebuild the contacts from saved fields and reject work from the previous
world instance.

### Move a load across a span

Call `voxel_core::destruction::stress::span_response` with two `Seat`
values and a slice of `Load` values. Each seat specifies a contact
centroid in metres, an area in m² and a pressure limit in Pa. Include
the span's own mass, the loads it carries and each moving load once.
For shared piers, pass only the loads on this span.

The result gives forces in newtons, pressure at each seat and the
longitudinal moment that would remain after an overloaded seat failed.
Check both overload flags. Losing both seats means free fall even when
the reported moment is zero. The host decides whether to crush a seat
and when to transfer bodies to physics. See the
[bridge experiment](https://github.com/sandsaber/Rivenfjord/blob/master/research/e4-bridge/README.md)
for the assumptions and measured limits.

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
