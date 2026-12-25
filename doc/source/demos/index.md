# Demo gallery

<video class="rf-reel" controls playsinline preload="metadata" poster="../images/demos/tower.jpg" aria-label="Rivenfjord gameplay reel, 31 seconds">
  <source src="../media/rivenfjord.mp4" type="video/mp4">
</video>

[Play the MP4](../media/rivenfjord.mp4) · [Compare CPU times](../performance.md#tower-cuts-and-mine-ticks)

The silent reel follows a tower cut, a trip underground, a roof collapse,
a lake breach, a blocked cart and a cascade through three floors.

Start with the [fjord](../demo.md) for a free flight or [Haul Road](haul-road.md)
for a ten-second ride. Each page gives you a command, a change to make and
a way to check the result. The screenshots come from Rivenfjord runs.

<div class="rf-catalogue" markdown="1">

- [![An opening at the waterline of a wooded island](../images/island-arch.webp)](../demo.md)
  *Terrain*
  **[The fjord](../demo.md)**
  Carve a tunnel through the island and walk through a cabin wall.
- [![Raven tower above the sea gate](../images/demos/tower.jpg)](../shattered-coast.md)
  *Destruction*
  **[Shattered Coast](../shattered-coast.md)**
  Cut between two arches, switch meshers and bring down a bridge.
- [![Cedar panels and the fireplace inside the great hall](../images/shattered/hall.webp)](materials.md)
  *Destruction*
  **[Wood and stone](materials.md)**
  Wet one panel before heating it. Compare six materials under the same impact.
- [![Rails through a chamber of blue and violet crystals](../images/demos/crystals.jpg)](excavation.md)
  *Destruction*
  **[The abandoned mine](excavation.md)**
  Follow the mine tracks, extract gold and break the last roof support.
- [![Water pouring onto the rails through a hole in the lake wall](../images/demos/breach.jpg)](flood.md)
  *Water*
  **[Lake breach](flood.md)**
  Breach the seal, divert the flow with rubble and jam a timber rack.
- [![A flooded rail cutting between two gold walls](../images/demos/shift.jpg)](deep-shift.md)
  *Streaming*
  **[Deep Shift](deep-shift.md)**
  Flood a gallery, open a bypass and revisit a cut after the terrain unloads.
- [![A miner follows a loaded cart beneath a gate](../images/demos/haul.jpg)](haul-road.md)
  *Streaming*
  **[Haul Road](haul-road.md)**
  Compare a clear run with a roof fall on the same stretch of track.
- [![Water flowing between three stacked mine levels](../images/demos/cascade.jpg)](underflow.md)
  *Water*
  **[Underflow](underflow.md)**
  Open two floors in different places and follow the water between galleries.
- [![A shaft connects two blue pools above a separate green pool](../images/demos/rift.jpg)](rift.md)
  *Water*
  **[Rift](rift.md)**
  Drill across a page boundary. Seal the shaft and leave one pool isolated.
- [![A cart enters the crystal gallery in the Rust renderer](../images/demos/standalone.jpg)](standalone.md)
  *Rust*
  **[Dig and explore in Rust](standalone.md)**
  Aim at a voxel, widen a passage and reopen the saved mine without Godot.
- [![Example terminal output from the headless server](../images/demos/server.svg)](server.md)
  *Rust*
  **[Headless server](server.md)**
  Edit, replicate and reload a world in Rust. This example runs in a terminal.

</div>

## Run from source

For a Rust window on macOS, go directly to the [Rust host](standalone.md).
The [server example](server.md) runs in a terminal. Both work without Godot.

For the other scenes, run commands from the repository root in Bash on macOS or Linux.
Install [Rust, a linker and Godot 4.7+](../setup/building.md#prerequisites).
The launcher builds the extension and checks for changes on each run.

```sh
git clone https://github.com/sandsaber/Rivenfjord.git
cd Rivenfjord
bash rust/demo/start.sh
```

If `godot` is missing from your PATH, set `GODOT` to the editor executable.
On macOS, for example, run
`export GODOT=/Applications/Godot.app/Contents/MacOS/Godot`.
Arguments following a separate `--` go to the scene.
For your own project, follow the [add-on installation guide](../setup/loading_in_godot.md).

## Start fresh or continue

| Scene | On the next launch |
| --- | --- |
| Fjord and Shattered Coast | The same world loads, including fortress damage. Use `-- --interiors` for another persistent world. |
| Mine expedition, gold vein and lake breach | The expedition starts fresh. Moving between sites in one session keeps your changes. |
| Haul Road | The cart starts a fresh run. |
| Free Dig and Deep Shift in Rust | Separate pairs of save slots preserve edits when chunks unload and the process exits. |
| Haulage 04 in Rust | A local block file restores the wall and the edit cursor. |
| Deep Shift, Underflow and Rift | Each has its own persistent save. Follow the [save guide](../streams.md#demo-saves) to keep an untouched copy. |

For repeatable engineering comparisons, see [performance](../performance.md)
and [which optimizations each scene uses](../mine.md).
