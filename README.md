# Rivenfjord

A **Rust voxel engine** for editable terrain, structural destruction and water.
Run the [Rust renderer](doc/source/demos/standalone.md) on its own or
explore the larger playable scenes in **Godot 4.7+**.

[![Rivenfjord in motion. A tower breaks apart, a pick cuts gold and water floods the mine.](doc/source/media/preview.webp)](doc/source/media/rivenfjord.mp4)

**[Full reel · 31 seconds · MP4](doc/source/media/rivenfjord.mp4)** · [Demo gallery](doc/source/demos/index.md) · [Documentation](doc/source/index.md) · [API](doc/source/api/class_reference.md) · [Roadmap](ROADMAP.md)

## From the fortress to the flooded mine

| [Shattered Coast](doc/source/shattered-coast.md) | [The abandoned mine](doc/source/demos/excavation.md) | [Underflow](doc/source/demos/underflow.md) |
| --- | --- | --- |
| [![The fortress overlooking the fjord](doc/source/images/shattered/panorama.webp)](doc/source/shattered-coast.md) | [![Rails among luminous crystals](doc/source/images/demos/crystals.jpg)](doc/source/demos/excavation.md) | [![Water falling through two floors](doc/source/images/demos/cascade.jpg)](doc/source/demos/underflow.md) |
| Cut a wall or take out a pier. See what still carries the bridge. | Mine the gold seam. Break the second post and the roof falls. | Open two shafts, then save while water is between floors. |

## How much CPU time do edits and water updates take?

<picture>
  <source media="(max-width: 640px)" srcset="doc/source/images/performance/engine-defaults-mobile.svg">
  <img src="doc/source/images/performance/engine-defaults.svg" alt="Median CPU time before and after C6 for 480 mine ticks and 17 tower edits on Mac M5 Pro, Galaxy A16 and Galaxy S26 Ultra.">
</picture>

Deep Shift skips diagnostic work during play. Its 480 simulation steps
ran **3.88× to 7.33× faster** across these devices. Reusing paths to anchors
also sped up support checks. Mesh rebuilding still dominated the full
tower edit, especially on A16, where the difference changed sign between
runs. These are CPU timings for the named operations. FPS depends on the
rest of the frame.

[Measurements and method](research/c6-rollout/README.md) · [Raw samples](research/c6-rollout/measurements.csv) · [Other benchmarks](doc/source/performance.md) · [Which optimizations ship in each path](research/ADOPTION.md)

## Watch a structure fail

![Five rocks strike the walls, towers and loose roof of Shattered Coast](doc/source/images/shattered/collapse.webp)

Four impacts transfer 33,833 solid samples into moving debris.
The fifth stone hits a loose roof. Follow the [rockfall walkthrough](doc/source/shattered-coast.md#record-the-rockfall)
or see how [heat and water change timber strength](doc/source/demos/materials.md).

The [Rust support API](doc/source/setup/standalone.md#trace-structural-support)
checks what stays attached after a cut. The [portability audit](research/e1-support/README.md)
compares the same cuts in the mine, Raven tower and a harbour house
before and after the change. The [restart comparison](research/e2-retry/README.md)
follows a falling beam across a process restart and shows what happens
when an old hit arrives after the save. On [Raven tower](research/e3-contacts/README.md),
four cuts break the roof contacts while leaving the posts standing.
The [bridge crossing](research/e4-bridge/README.md) shows why the
same damaged span can carry a 5 t cart and collapse under 10 t.
In the [server restart test](research/e5-rejoin/README.md), three clients
rejoin a new Jolt process while the bridge is falling.
The [castle test](research/f2-castle/README.md) restarts twice, once
before the last wall gives way and again during the fall. All 261 frames
matched the uninterrupted run.

## Run the demos

On macOS or Linux, install [Rust, a native linker and Godot 4.7+](doc/source/setup/building.md#prerequisites).
Put `godot` on your PATH or set `GODOT` to the editor executable.
The launcher builds the extension and checks for changes on each run.

```sh
git clone https://github.com/sandsaber/Rivenfjord.git
cd Rivenfjord
bash rust/demo/start.sh
```

Press **8** and middle-click between the arched windows to knock stone
loose. Press **2** for the jetty or **1** for the cabin. **Esc** opens
the field guide and language settings. The 16 × 16 km coast streams at
four or five levels of detail. [Controls and saves](doc/source/demo.md)

For a separate scene, run one of these commands from the repository root.

| Demo | Launch |
| --- | --- |
| [Gold vein](doc/source/demos/excavation.md) | `bash rust/demo/start.sh res://mine/mine.tscn -- --ore` |
| [Lake breach](doc/source/demos/flood.md) | `bash rust/demo/start.sh res://mine/mine.tscn -- --flood` |
| [Deep Shift](doc/source/demos/deep-shift.md) | `bash rust/demo/start.sh res://mine/shift.tscn` |
| [Haul Road](doc/source/demos/haul-road.md) | `bash rust/demo/start.sh res://mine/haul.tscn` |
| [Underflow](doc/source/demos/underflow.md) | `bash rust/demo/start.sh res://mine/levels.tscn` |
| [Rift](doc/source/demos/rift.md) | `bash rust/demo/start.sh res://mine/cave.tscn` |

## Run without Godot

Try the [standalone world client](rust/standalone-world/src/main.rs)
with Rust and a native linker. It cuts across two chunks, checks the
render and collision triangles, saves the world and opens it again.
Run this from the checkout root in Bash.

```sh
cd rust
world="$(mktemp -d)/world"
cargo run --locked --manifest-path standalone-world/Cargo.toml -- "$world"
cargo run --locked --manifest-path standalone-world/Cargo.toml -- "$world" --check
```

[API walkthrough](doc/source/setup/standalone.md#edit-and-reopen-a-world) · [Audit results](research/f1-api/README.md)

### Visual host

Open the [independent Rust host](rust/riven-host/README.md) on macOS.
Click or press **Space** to cut through the two layers of the rail wall.
The cart waits until the passage clears. **R** reloads your last edit.

![Haulage 04 running directly on the Rust core and Metal](doc/source/images/demos/standalone.jpg)

```sh
cd rust/riven-host
cargo run --locked --release
```

For [Free Dig](rust/riven-host/README.md#free-dig), run
`cargo run --locked --release -- dig`. Drag to aim, right-click to
remove one voxel or press **Space** for a wider cut. **WASD** moves
the camera. The bar under the sight turns green when the background
save finishes. [See which edits survive an interrupted write](research/d5-saves/README.md)
on Mac, Galaxy A16 and Galaxy S26 Ultra.

Try `cargo run --locked --release -- roof "$(mktemp -d)"` to start by
a pair of timber supports. Cut both and watch the track close.
[The three-device comparison](research/d6-roofs/README.md) reopens
the mine halfway through the fall.

Run `cargo run --locked --release -- flood "$(mktemp -d)"` and press
**Space** to breach the underground lake. [The flood comparison](research/d7-flood/README.md)
tracks 53.76 m³ of water through the collapse and a restart.

Try `cargo run --locked --release -- twin "$(mktemp -d)"` for two
successive gaps. [See how one cut changes the second blockage](research/d10-twin/README.md)
and how the host reuses terrain on reload.

Run `cargo run --locked --release -- drift "$(mktemp -d)"` to cut
the posts, float the beams and clear a blockage. [Compare the two
openings](research/d9-drift/README.md) on Mac and both phones.

Try `cargo run --locked --release -- jam "$(mktemp -d)"` to send four
loose beams into a grille. [See how the jam changes the flow](research/d8-timber/README.md)
and when the pins break after recovery.

![Water flowing under the falling roof in the Rust host](doc/source/images/demos/free-flood.jpg)

For [Deep Shift](rust/riven-host/README.md#deep-shift), run
`cargo run --locked --release -- mine` in the same directory.
Cut across two chunk boundaries, move away with **W** and return
with **S**. [The three-device test](research/d2-stream/README.md)
kept 4–6 chunks active. [Directional prefetch](research/d3-prefetch/README.md)
now stages up to two more. On Galaxy A16 this reduced travel update
p95 from 2.47 to 1.18 ms. Use `mine-sync` for the synchronous baseline.

[Android test build](rust/riven-host/README.md#android-arm64) · [Godot and Rust comparison](research/d1-host/README.md)

### Terminal example

With Rust and a linker, run the [headless server](doc/source/demos/server.md)
from a checkout. Use an empty directory for the world.

```sh
cd rust
cargo run --locked --release -p voxel-core --example headless_server -- "$(mktemp -d)"
```

Look for `SERVER OK`. The example edits terrain, sends snapshots to
two simulated peers and verifies the world after reloading. See the
[Rust integration guide](doc/source/setup/standalone.md) to use the core
in your own host.

## Use Rivenfjord in a Godot project

From the repository root, run the desktop packager with Python 3, Rust and
Godot installed. It builds for the host and tests the ZIP in a fresh project.

```sh
cd rust
python3 scripts/package-desktop.py
```

Extract the ZIP from `rust/target/packages/` beside `project.godot`.
Open the editor and [create your first terrain](doc/source/terrain_setup.md).
See [installation](doc/source/setup/loading_in_godot.md) for a load check
and [integration](rust/docs/INTEGRATION.md) for mobile builds, library
paths and the optional `script-callbacks` and `zstd` features.

## Inside the engine

[Engineering notes by subsystem](rust/docs/README.md) · [Research plan](research/PLAN.md) · [Engine status](doc/source/status.md)

| System | What it does |
| --- | --- |
| [Terrain](doc/source/terrain_setup.md) | Page a fixed-resolution world with `VoxelTerrain` or stream several resolutions with `VoxelLodTerrain`. |
| [Generation](doc/source/generators.md) | Combine noise, images and graph nodes, or use the seeded fjord generator. |
| [Meshing](doc/source/meshers.md) | Turn signed distances into smooth Transvoxel surfaces or build coloured cubes and block models. |
| [Fracture](doc/source/fracture.md) | Voxelize imported models, edit local regions and simulate loss of support. |
| [Editing](doc/source/editing.md) | Sculpt terrain, apply mesh stamps and update [collision](doc/source/physics_collision.md). |
| [Persistence](doc/source/streams.md) | Store modified blocks in memory or region files. Send changed blocks through your own [multiplayer transport](doc/source/multiplayer.md). |
| [Instancing](doc/source/instancing.md) | Scatter meshes and scenes, attach colliders and stream instance layers. |

![A small boat moored at the jetty across the water from the forest](doc/source/images/jetty.webp)

## Games made with Rivenfjord

Using Rivenfjord in your game? We’d love to see it!
[Share your game](https://github.com/sandsaber/Rivenfjord/issues/new?template=share_game.yml)
with us. Send us the title and a public link, and we’ll add it to our list
here. Works in progress are welcome too.

## Develop and verify

The [Rust workspace](rust/) separates the engine-independent
[`voxel-core`](rust/voxel-core/) from the [Godot bindings](rust/voxel-gdext/).
The [pedestrian planner](rust/riven-crowd/) is a separate Rust crate.
Godot exposes it through `RivenCrowdGrid`. The voxel core has no
dependency on it. Run Cargo from `rust/` to use the pinned toolchain.

```sh
cd rust
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
./voxel-gdext/smoke_test/run_smoke_test.sh --script-callbacks
```

Godot API compatibility is partial. Check [current coverage](doc/source/status.md)
and the [per-class manifest](rust/voxel-gdext/api/port_status.json) before
migrating an existing game. To propose a change, see
[Contributing to Rivenfjord](CONTRIBUTING.md). The [development guide](doc/source/contributing.md)
covers the reference data, smoke suite and documentation build.

## Translations

[Русский](README.ru.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

## Credits

Rivenfjord © 2026 [sandsaber](https://github.com/sandsaber) and
Rivenfjord contributors. Released under the [MIT license](LICENSE.md).

### Original project

Marc Gilleron ([Zylann](https://github.com/Zylann)) and contributors
developed [Voxel Tools for Godot](https://github.com/Zylann/godot_voxel),
the C++ project that Rivenfjord grew out of. See the [full credits](CREDITS.md).
