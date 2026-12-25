# Rivenfjord

**A standalone Rust voxel engine with Godot integration**

[English](README.md) · [Русский](README.ru.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

[Documentation](doc/source/index.md) · [Playable demo](doc/source/demo.md) · [Class reference](doc/source/api/class_reference.md) · [Roadmap](ROADMAP.md) · [Contributing](CONTRIBUTING.md) · [MIT license](LICENSE.md)

![Shattered Coast, a stone fortress above the forested fjord in Godot](doc/source/images/shattered/panorama.webp)

Rivenfjord streams editable worlds, generates terrain, builds meshes and
splits destructible objects into fragments. Use `voxel-core` directly in
a Rust application or load `voxel-gdext` in **Godot 4.7+** to work with
scenes, rendering and rigid bodies.

The [mine guide](doc/source/mine.md) covers ore extraction, cave-ins,
streamed terrain and flooding between floors. It distinguishes engine
defaults from scene options. The [research register](research/ADOPTION.md)
links each experiment to its implementation and remaining checks.
[Before and after C6](research/c6-rollout/README.md) compares repeated
tower cuts and mine updates on desktop and Android.

## Run without Godot

From the repository root, run the [server example](rust/voxel-core/examples/headless_server.rs)
with Rust and a native linker. Use a fresh directory for the test world.

```sh
cd rust
cargo run --locked --release -p voxel-core --example headless_server -- ./target/example-world
```

The example edits terrain, sends block snapshots to two simulated peers,
saves the world and reloads it. Look for `SERVER OK`. The
[standalone guide](rust/docs/HEADLESS.md) shows how to add the library
to your project and keep procedural terrain identical across builds.

## Take a walk through the fjord

On Linux x86-64, install [rustup](https://rustup.rs/), a native linker and
Godot 4.7+ with Vulkan. Put `godot` on your PATH or set `GODOT` to the editor
executable. Cargo builds the release library and reuses it on subsequent launches.

```sh
git clone https://github.com/sandsaber/Rivenfjord.git
cd Rivenfjord
bash rust/demo/start.sh
```

The 16 × 16 km world streams at four or five levels of detail, depending
on the quality profile. Press **2** for the jetty, **3** for the cave or
**4** for the summit. Open the field guide with **Esc** or **F1** to see
the controls and choose a language. The demo starts in English and remembers
your choice of English, Russian, French, German, Japanese or Simplified Chinese.

### Shattered Coast

Press **8**, aim between two arched windows and **middle-click**.
Pieces of the wall break loose, taking their stonework and trim with
them. Scroll to change the radius. Left-click to cut a clean opening
or press **5** to fly back to the fortress overlook.

![Five rocks strike the north wall, towers and falling roof in Shattered Coast](doc/source/images/shattered/collapse.webp)

Four direct impacts transfer 33,833 solid samples into moving debris.
The fifth stone hits a loose roof. Pieces of the tower can damage the
gate and bridge on their way down. [Run the example](doc/source/shattered-coast.md#record-the-rockfall)
to see where the pieces land in your simulation.

| Smooth cut | Cube cut |
| --- | --- |
| ![A round opening between the arched windows](doc/source/images/shattered/smooth.webp) | ![A stepped opening in the same stone wall](doc/source/images/shattered/cubes.webp) |

Use **V** for the mesher, **B** for the brush, **C** for the building
material and **R** for restoration. The [fortress walkthrough](doc/source/shattered-coast.md)
covers the controls, support model and save behaviour.

### What happens when timber gets hot?

Press **7** and aim at a cedar panel by the hall entrance. Press **Y** to wet
one spot. Heat each spot with **T**, waiting for each edit to finish. Dry
wood chars on the second pulse. Wet wood takes a third. Charred wood is
the seventh building material and carries less weight.

| Small patches, then repair | Wider patches under load |
| --- | --- |
| ![The dry spot chars first, then both spots return to cedar](doc/source/images/shattered/timber-repair.webp) | ![A weakened section buckles below the lamp](doc/source/images/shattered/timber-overload.webp) |

[Material guide](rust/docs/MATERIALS.md) · [How off-centre loads break the castle](doc/source/shattered-coast.md#leave-a-bearing-intact)

### One impact, six materials

![Six panels after equal-energy impacts, from glass and timber to concrete and metal](doc/source/images/shattered/materials.webp)

Each panel receives the same 40 kJ of normal impact energy. The
[material profile](doc/source/fracture.md#use-energy-and-material-strength)
sets the threshold, radius and depth. In the fortress, a damaged pier
can still be connected but too narrow to carry the bridge. Repair it
before it gives way.

To try this on your own closed mesh, see the [impact example](doc/source/fracture.md#knock-material-loose).
The add-on can keep the original model until the first edit, transfer
UVs and materials to its voxel surface, and use a different finish
inside the cut.

![Godot recording of a Blender panel with Smooth and Blocky cuts, repairs and a Jolt collapse](doc/source/images/shattered/import-collapse.webp)

The [Blender panel](rust/voxel-gdext/tests/fixtures/panel.glb) above uses
one model and two materials. The original stays on the left. The middle
and right copies receive the same cuts. Once the last support disappears,
Jolt simulates both falling pieces.

The [demo](rust/demo/README.md#run-on-linux) uses Jolt by default.
Run `python3 scripts/package-fjord.py --godot-physics` from `rust/` for the
Godot Physics comparison build.
See the [64-body comparison](rust/docs/benchmarks/runtime/README.md#physical-debris-in-godot)
for timing, collision shape counts and the effect of sleeping.

The [Godot 4.8 report](rust/docs/benchmarks/godot-4.8/README.md)
separates results with and without another Godot workload on a Radeon
8060S. Two 1080p trials completed in the reserved window before a GPU
reset interrupted the collapse test. Long-term stability remains open.
The [earlier measurements](rust/docs/benchmarks/README.md) also cover 1440p and 4K.

The [edit storage tests](rust/docs/benchmarks/runtime/README.md#local-edits-and-rollback)
show how a one-million-sample object shares unchanged data across edits.
The [later CPU checks](rust/docs/benchmarks/runtime/README.md) cover
faster first-hit preparation, memory use and interrupted saves.

### Smooth voxel terrain

Fly out from the jetty to the wooded island. The two views below show
the same shoreline before and after carving a passage at water level.
Rivenfjord stores signed distances and uses [Transvoxel](doc/source/meshers.md#voxelmeshertransvoxel)
to build a continuous surface around the opening.

| Untouched island | After carving the arch |
| --- | --- |
| ![A grassy island with pines rising out of the bay](doc/source/images/island-before.webp) | ![A curved passage through the same island, open to the water](doc/source/images/island-arch.webp) |

### The original cabin

![A timber cabin on a pine-covered ridge above the fjord](doc/source/images/ridge.webp)

Press **1** to face the cabin. Scroll to a 1.20 m brush, left-click the
wall, press **F** to walk and jump over the sill. Right-click a
surviving edge to rebuild. Press **F5** to save.

| Before the cut | After the cut |
| --- | --- |
| ![Intact timber wall beside the cabin windows](doc/source/images/wall.webp) | ![An opening through the timber wall reveals the cabin interior](doc/source/images/breach.webp) |

The cabin uses six cells per metre. Its gables start as triangle meshes
that the demo voxelizes at startup. The desktop add-on ships the same
[destructible object component](doc/source/destructible.md) for your own
static models, including meshes split across material surfaces.

### Two ways to mesh the same model

Each sequence starts with a Godot cylinder, then shows the voxel surface
before and after a cut. The cabin component uses coloured cubes. For the
smooth version, we baked the cylinder into a signed distance field (SDF)
and [meshed it with Transvoxel](doc/source/meshers.md#smooth-mesh-edits).

| Coloured cubes | Smooth voxels |
| --- | --- |
| ![Source cylinder, cube mesh and a stepped opening](doc/source/images/mesh-conversion.webp) | ![Source cylinder, smooth voxel mesh and a round opening](doc/source/images/smooth-conversion.webp) |

[Demo walkthrough](doc/source/demo.md) · [Save format and controls](rust/demo/README.md) · [GPU measurements and limitations](rust/docs/RIVENFJORD.md)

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

## Credits

Rivenfjord © 2026 [sandsaber](https://github.com/sandsaber) and
Rivenfjord contributors. Released under the [MIT license](LICENSE.md).

### Original project

Marc Gilleron ([Zylann](https://github.com/Zylann)) and contributors
developed [Voxel Tools for Godot](https://github.com/Zylann/godot_voxel),
the C++ project that Rivenfjord grew out of. See the [full credits](CREDITS.md).
