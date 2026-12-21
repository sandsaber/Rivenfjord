# Cold restart during a castle collapse · stage 8.1

[Stage 8.2](LIVE_CASTLE.md) adds multiplayer and late join to this fixture.
[Stage 8.6](CASTLE_RECOVERY.md) kills the server during live edits and
reconnects both devices to a new process.

Inspect the [recorded boundary checks](benchmarks/server-restart.json).
The standalone server runs Jolt at 60 Hz. Godot exports the initial
district and later renders the recorded poses. Neither server process
loads Godot.

## Recorded run

On 21 December 2026 on an M5 Pro, process 35044 saved at tick 300 with
Salt tower moving at 3.59 m/s and exited. Process 35046 started in an
empty directory with only the checkpoint as input. The video holds tick
300 for two seconds to show the change of process. It covers 13 seconds
of simulation in 15 seconds of playback.

| Check | Result |
|---|---|
| Save and cold load, excluding process startup | 69 ms and 135 ms |
| Synchronous, uncompressed checkpoint | 29,369,941 bytes |
| Inventory on both sides | 25 bodies, 60 members, 231,424 solid samples |
| Collision geometry | 700 static meshes, 2,302 shapes in total |
| Member damage at the boundary | 12 records, unchanged |
| Position, orientation, linear and angular velocity | Zero measured difference on all 25 bodies |
| Sleep state | All flags matched |
| First step vs uninterrupted run, Salt tower | 0.013 mm position difference, 0.00094 m/s velocity difference |
| Tower drop over the next 480 ticks | 43.46 m |

The [driver](../scripts/physics/restart.py) waits for each process to exit.
It checks the source inventory, body identities and generations on every
frame, the saved district checksum, contact damage, and all poses at the
boundary. A third process runs the same scene without stopping. The driver
requires the same initial motion through tick 300 and checks that Salt
immediately continues falling on tick 301.

The cold world rebuilds contacts. Oxijolt's in-memory rollback buffer only
works in the original world. In the recorded trial, by tick 780 Salt's
model origin was 2.32 m from its uninterrupted counterpart and its chest
was 10.28 m away. The runs ended with damage on 18 and 17 members
respectively. This is a continuous handoff with divergent later contacts.
Use server poses for network correction. The water is visual only.

## Server contract

- [Server::save and load](../voxel-jolt/src/checkpoint.rs) operate between
  completed ticks. The caller supplies the matching JSON district payload.
  The castle includes original source IDs, actor and fragment deltas, group
  metadata and furnishings. Stored body descriptors own the current poses
  and velocities. The supplied district describes the release geometry.
- One versioned RVJOLT01 file contains the tick, capacity, body and member
  generations including retired IDs, mass and shape data, collision meshes
  and revisions, damage and contact episodes, material manifest checksum
  and the district. Native handles stay private. Writes use a sibling
  temporary file, file sync, atomic replacement and on Unix directory sync.
  Keep a single writer. A failed directory sync leaves durability uncertain.
  The CRC-32C guards against accidental corruption. Load trusted local
  files up to 256 MiB into a new server. The game must supply source assets
  to display or edit saved voxel deltas.
- [TerrainSync](../voxel-core/src/terrain/collision_sync.rs) shares fixed
  LOD0 mesh publication across Jolt and Rapier. Save its snapshot alongside
  the matching terrain if the owner stays alive. Reset the mapping before
  syncing a new owner whose revisions start over. The castle builds a
  larger seed-731 Fjord at startup so both falling towers can reach the
  seabed. The six-second comparison fixture ended too close to the shore.
  The checkpoint stores collision surfaces for this bounded region.
  Persistent streaming of arbitrary edited voxel regions remains separate.
- [Server::enable_damage](../voxel-jolt/src/impacts.rs) enables Jolt
  contact estimates. A compound child maps to a member. The strongest
  approaching point per pair and contact episode drives the core material
  response. The normal impulse is Jolt's estimate. Motion-only benchmarks
  leave the callbacks off. For a standalone volume the host can call
  `fracture` with its corresponding source and fresh IDs, then store the
  returned crop deltas. One validated replacement retires the parent.
  The castle records impacts on released components and keeps their
  compound membership fixed. The [voxel fracture test](../voxel-jolt/tests/destruction.rs)
  exercises cutting a struck volume, reloading the crops and checking
  their mass and samples.
- The [checkpoint tests](../voxel-jolt/src/checkpoint.rs) interrupt a
  staged replacement, check that the previous generation is readable,
  retry, and reject corruption, invalid generations and duplicate owners.
  [Terrain tests](../voxel-jolt/tests/terrain.rs) cover sleep, edits,
  collider retirement and reattachment. No live multiplayer, arbitrary
  queued jobs, whole-machine power-loss test or mobile qualification is
  included in this stage.

## Reproduce from rust/

Use the pinned Rust toolchain, CMake, a C++ compiler, Python 3, Godot 4.8
and FFmpeg. Build and install the [demo extension](INTEGRATION.md) in
`demo/bin` first. Use a fresh directory.

```sh
cargo build --locked --release --manifest-path voxel-jolt/Cargo.toml --bins
cargo test --locked --release --manifest-path voxel-jolt/Cargo.toml
cargo test --locked -p voxel-rapier --test terrain
out=$(mktemp -d)
godot --headless --path demo --fixed-fps 60 \
    --script "$PWD/scripts/physics/export.gd" -- "$out" restart
python3 scripts/physics/restart.py "$out"
```

The driver prepares counter-clockwise static district meshes, checks
the restart and writes `proof.json`. To continue independently with no
Godot or export directory, copy `world.rvj` and run

```sh
voxel-jolt/target/release/castle_server resume "$out/world.rvj" 780 "$out/replay.json"
```

For the film, keep the exported art and both traces in the original folder.

```sh
godot --path demo --fixed-fps 60 --resolution 1920x1080 --write-movie "$out/film.avi" \
    --script "$PWD/scripts/physics/restart.gd" -- "$out" "$out/frames" > "$out/film.log" 2>&1
bash scripts/encode-castle.sh "$out/frames" "$out/film.avi" "$out/film.log" "$out/restart.mp4"
```
