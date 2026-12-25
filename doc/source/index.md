# Rivenfjord

**A standalone Rust voxel engine with Godot integration**

[![Tower damage, gold mining and water falling through two floors](media/preview.webp)](demos/index.md)

[Watch the reel and choose a scene](demos/index.md) · [See the measured costs](performance.md#tower-cuts-and-mine-ticks)

Use [`voxel-core` on its own](setup/standalone.md) to generate, mesh,
edit and save voxel worlds in Rust. The library also computes fractures,
structural support and collision geometry. For a playable scene, the
[Godot 4.7+ extension](setup/building.md) connects that same core to
Godot’s renderer, physics engine and editor.

## See the engine at work

| [Shattered Coast](shattered-coast.md) | [Lake breach](demos/flood.md) | [Haul Road](demos/haul-road.md) |
| --- | --- | --- |
| [![A tower above the sea](images/demos/tower.jpg)](shattered-coast.md) | [![Water breaking through a rock wall](images/demos/breach.jpg)](demos/flood.md) | [![A miner and cart approaching the gate](images/demos/haul.jpg)](demos/haul-road.md) |
| Take out a bearing. | Open a reservoir. | Block the cart route. |

## Start here

| I want to… | First steps |
| --- | --- |
| Render and edit without Godot | [Run Deep Shift or Haulage 04 in Rust](demos/standalone.md) to check streaming, collision and reload. |
| Run a server example without Godot | [Build the standalone Rust example](setup/standalone.md) and verify edits, replication and a save round trip. |
| Explore a working world | [Run the demo](demo.md), take the trail to the cave and cut an opening in the cabin. |
| Flood a mine | [Open a lake wall or cut between galleries](mine.md) and check which features run by default. |
| Bring down a bridge | [Explore Shattered Coast](shattered-coast.md) and see what happens when a pier loses support. |
| Compare dry and wet wood | [Heat two spots on a wall](shattered-coast.md#heat-a-timber-wall), then repair the damage or watch the support fail. |
| Build my own world | [Build](setup/building.md) and [load](setup/loading_in_godot.md) the add-on, then [create a terrain](terrain_setup.md). |
| Turn a model into an editable wall | [Import a static mesh](fracture.md) and save a cut through it. |
| Estimate the cost of a collapse | Compare [frame times, mesh preparation and physics](performance.md) on measured workloads. |
| Find a class or method | Search the [class reference](api/class_reference.md) generated from a running Godot build. |
| Work on the engine | Follow a block through the [runtime](concepts/architecture.md), then [run the tests](contributing.md). |

## How a world fits together

1. A [generator](generators.md) describes the initial landscape. A
   [stream](streams.md) supplies saved blocks when a player revisits a region.
2. A viewer tells the terrain which blocks it needs. Pick a
   [mesher](meshers.md) for smooth surfaces, coloured cubes or block models.
3. [Collision](physics_collision.md) allows a character to walk on the
   surface. [Instancing](instancing.md) adds repeated meshes and scenes.
4. Use a [voxel tool](editing.md) to change a loaded area, then save the
   edits. For multiple players, see [replication](multiplayer.md).

![The shoreline, jetty and cabin seen from across the bay](images/coast.webp)

## What runs today

The headless Rust example verifies streaming, edits, replication and
reload. The [Rust host](demos/standalone.md) uses wgpu for a saved wall and a streamed mine.
The full coast and mine scenes use Godot. The
[research register](https://github.com/sandsaber/Rivenfjord/blob/master/research/ADOPTION.md)
distinguishes default paths from options and experiments.

## Compatibility and origins

Rivenfjord grew out of Marc Gilleron's
[Voxel Tools for Godot](https://github.com/Zylann/godot_voxel).
It retains familiar class names and its own Rust implementation.
Check [current coverage](status.md) before migrating a project.
See the [credits](https://github.com/sandsaber/Rivenfjord/blob/master/CREDITS.md)
and [MIT license](https://github.com/sandsaber/Rivenfjord/blob/master/LICENSE.md).
