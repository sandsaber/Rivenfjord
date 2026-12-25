# Mine scenes and engine defaults

Choose a scene by what you want to test. The flooded workings, Deep Shift,
Underflow and Rift use different maps and water models. Launching a scene
starts a local simulation. The [server restart experiment](multiplayer.md#mine-contact-recovery)
runs separately.

[Watch the demo reel](demos/index.md) or start with the
[guided tour](demos/excavation.md). The expedition needs a graphics
window to prepare its materials and lights. A headless launch cannot
finish that preparation.

## Try the mine

Run one command at a time from the repository root with Rust and
[Godot 4.7+](setup/building.md) installed. The launcher builds the
extension when needed.

| Scene | Command | What to try |
| --- | --- | --- |
| [Guided expedition](demos/excavation.md) | `bash rust/demo/start.sh res://mine/mine.tscn` | Press T to follow the route or M to jump to the vein. |
| [Gold vein](demos/excavation.md#test-the-roof) | `bash rust/demo/start.sh res://mine/mine.tscn -- --ore` | Mine the vein, then break the two timber posts to bring down the roof. |
| [Lake breach](demos/flood.md) | `bash rust/demo/start.sh res://mine/mine.tscn -- --flood` | Strike the same spot twice. On a fresh run, break the striped posts first and compare the route past the rubble. |
| [Deep Shift](demos/deep-shift.md) | `bash rust/demo/start.sh res://mine/shift.tscn` | Cut through both layers of the gold wall. Follow the track, drop a span, open a bypass and walk back across the chunk boundary. |
| [Haul Road](demos/haul-road.md) | `bash rust/demo/start.sh res://mine/haul.tscn` | Follow the loaded cart through a lift gate. Press Space before the first cut to keep the roof intact. R restarts the run. |
| [Underflow](demos/underflow.md) | `bash rust/demo/start.sh res://mine/levels.tscn` | In the cutaway, strike the top floor twice at one spot. Open the middle floor farther along. Watch the water travel between the shafts. |
| [Rift](demos/rift.md) | `bash rust/demo/start.sh res://mine/cave.tscn` | [Drill a shaft across two pages](#rift), plug it and return after both pages have been evicted. |

Haul Road uses a fresh Deep Shift map and leaves your saves untouched.
Deep Shift and Underflow save separately every five simulation seconds.
Press **F5** to save now or **Esc** to save and exit. In Underflow, use
**1**, **2** or **3** to enter a gallery and **Tab** to return to the
cutaway. The gold vein and lake breach use a fresh expedition each run.
See the [demo controls](https://github.com/sandsaber/Rivenfjord/blob/master/rust/demo/README.md#abandoned-mine)
for touch input and other routes.

## Compare update policies

Append `--reference-updates` after the argument separator to select a
reference path. Run from a fresh save when comparing the same edits.

```sh
bash rust/demo/start.sh res://mine/levels.tscn -- --reference-updates
bash rust/demo/start.sh res://mine/shift.tscn -- --reference-updates
bash rust/demo/start.sh res://mine/mine.tscn -- --flood --reference-updates
```

| Scene | Default | Reference |
| --- | --- | --- |
| Underflow | Skip untouched pools and compute only the next state | Run the full water solver on all floors |
| Deep Shift | Prepare nearby chunks, warm shapes and reuse scenery | Build at crossings without background preparation or early activation |
| Lake breach | Group parcels and upload the active range | Fixed parcels and full buffer writes |

The switch leaves the graphics profile, save format and clock alone.
Individual lake flags below remain available. The [Stage A comparison](https://github.com/sandsaber/Rivenfjord/blob/master/research/stage-a/README.md)
uses the Underflow control and a separate reference for colour-grid tiles.

## What each scene runs

**Lake breach.** A uniform grid carries the flow. Airborne water travels
in parcels that can merge and split. The renderer updates the active
part of the instance buffer where supported. Append one of these flags
after `--flood` to isolate a change.

| Flag | Change |
| --- | --- |
| `--grid-water` | Disable airborne parcels. |
| `--fixed-water` | Keep parcels but disable adaptive grouping. |
| `--full-upload` | Upload the whole parcel buffer. |
| `--adaptive-grid` | Merge calm grid cells. [Classification and reconstruction](https://github.com/sandsaber/Rivenfjord/blob/master/research/water-grid/README.md) cost more than they saved in the measured runs. |

**Deep Shift.** [`RivenMineStream`](api/class_reference.md#rivenminestream)
keeps edits and a single water grid while terrain chunks come and go.
The scene prefetches terrain, prepares Jolt shapes and reuses scenery.
If a prepared chunk is stale, the scene rebuilds it synchronously.
On a reversal, it checks the saved cells and halo before building a
replacement shape. A dig updates the water bed only where it removed
the sampled rock layer.
On Galaxy A16, [warming shapes and reusing scenery](https://github.com/sandsaber/Rivenfjord/blob/master/research/mine-activation/README.md)
cut mean main-thread work at crossings from 13.64 to 8.05 ms.
The route's p95 frame interval barely changed, from 33.55 to 33.43 ms.

The [C1 replay](https://github.com/sandsaber/Rivenfjord/blob/master/research/c1-mine/README.md)
uses `dig_tracked(lo, hi, policy)` to compare a full rebuild (0),
separate passes over changed columns (1) and a single pass (2).
It returns the removed voxel count or -1 on invalid input. The caller
must rebuild dirty pages before testing the new passage. Keep advancing
water and released spans even when no brush changed the bed. The
interactive scene calls `dig` and checks only the roof spans whose
posts intersect the removed cells. Several cuts before a tick accumulate.

Deep Shift and Haul Road call `advance_play(expected)` at 30 Hz.
It returns six integers in order. The first two give the new tick
and cumulative removed count. Each roof contributes its release tick
(zero while supported) and height in millimetres. Read the updated
surface with `water_surface()`. Use `advance(expected)` on a tick that
needs the full 14 values, including flux, fingerprints and regional
volumes. Both calls advance the same clock, so calling either again
with the same expected tick returns an empty array.

**Underflow.** [`RivenMineLevels`](api/class_reference.md#rivenminelevels)
holds three independent grids at fixed elevations. The last layer of
rock seals each opening. The save includes water between floors, so a
restart during a fall preserves the [100,800 L total](https://github.com/sandsaber/Rivenfjord/blob/master/research/mine-levels/README.md).
The solver skips each initially stationary pool until water enters
or leaves it. Reloaded pools start awake. In Rust, use `grid_state_step`
for uniform water when only the next volumes and velocities are needed.
Use `grid_step` for face transfers and a render surface. In Godot, pass
`true` as the second argument to `RivenMineLevels.advance` for the
dense control.

## Combined replay checkpoints

The [C5 comparison](https://github.com/sandsaber/Rivenfjord/blob/master/research/c5-combined/README.md)
uses the synchronous [RivenEditJournal](api/class_reference.md#riveneditjournal)
world. `coupled_step(expected, edits)` uses independent local readers
(arm 5) with reload disabled. Pass an explicit arm and reload flag
for a controlled replay. `RivenWetDeck.configure` defaults to dense
stepping when the last argument is omitted.

Call `coupled_checkpoint()` after a successful step. It returns an
empty array without a world. Pass the bytes to `coupled_restore()` on a
fresh journal. The result is the next expected tick. Invalid data returns
-1 and leaves the existing world intact. The RCG1 payload contains the
grid side, gate location, tick, both water volumes and the palette cells.
It reconstructs derived state and starts without retained history. Rebuild
the visible instances and passage collider on the host.

`coupled_passage()` returns 20 bytes ordered by depth then X. Each byte
holds the lowest five occupied heights of a column. The four central
columns and five depth slices define the tested passage. This small
collision query is independent of the visible face stream. These
checkpoints are specific to the replay. Deep Shift and Rift keep their
own formats.

## Rift

Press **Space** at the starting view to drill the seam. Press **B** while
water is falling to plug the opening. The last water below the plug
continues to drain. Press **Space** again to reopen it. Pan right with
the arrow keys until the shaft leaves the window, then return. The green
pool is isolated from the shaft. Left click or tap to cut one column
through the visible depth. Right click to fill it. A plug needs space
above it to displace water. **F5** saves and **Esc** saves before exit.
Rift reads its own `user://cave-water.bin` on startup. Pass `-- --resident`
to keep all six terrain pages loaded.

### Custom cavities

Use [`RivenCaveWater`](api/class_reference.md#rivencavewater) in Godot or
`voxel_core::destruction::cave::Cave::from_cells` in Rust. Each cell is
0.5 m wide. Store signed integers in ZXY order with Y fastest, using
−1 for rock, 0 for air and up to 125,000 ml for water. The bounded
domain accepts at most 262,144 cells and 64 vertical layers.

```gdscript
var water := RivenCaveWater.new()
var cells := PackedInt32Array([0, -1, 125000])
if water.configure(Vector3i(1, 3, 1), cells):
    water.edit(Vector3i.UP, Vector3i(1, 2, 1), false)
    water.advance(0)
    water.advance(1)
    print(water.measure(Vector3i.ZERO, Vector3i.ONE))  # [125000, 125000]
```

Advance at 30 Hz with the last accepted tick. The result is the new
tick or −1 on a stale call. Boxes use an exclusive upper corner.
`measure` returns water and cavity capacity in millilitres. `region`
returns −1 for rock or invalid coordinates. Query it again after edits
because splitting a passage can change its region ID.

`page(id)` returns a padded colour buffer for a 16-cell slice along X.
The final slice may be shorter. `columns(start, end)` returns wet runs
as x, y, z and height in cells. Rebuild edited pages and neighbours that
share padding. Save with `snapshot()` and resume with `restore(bytes)`.
The graph stays resident as the host unloads terrain. The
[three-device run](https://github.com/sandsaber/Rivenfjord/blob/master/research/cave-water/README.md)
covers the drill, plug, restart and two round trips. The pressure rule
assumes vented air and does not model trapped gas.

## Which research results apply to my project?

A default applies when you call the named API. For example, a dry
grain grid can sleep even though the playable mine never creates one.

| Entry point | Default behaviour | Scope or comparison |
| --- | --- | --- |
| [Fracture surfaces](fracture.md) | Reuse geometric lookups at shared corners within a tile. For overlapping shells, try an XZ index for vertical rays. | Face attributes remain separate. The [tree traversal](https://github.com/sandsaber/Rivenfjord/blob/master/research/rd01-3-surface/README.md) handles meshes outside the index budget. |
| Greedy `VoxelMesherCubes` | Sample transparency changes to choose packed masks or scalar traversal on eligible blocks. | Call `set_packed_face_masks(false)` for the scalar reference. Simple meshing ignores the switch. |
| Dense dry grain grid | Skip movement checks after the bed settles. An occupancy change wakes it. | Call `step_awake()` in Rust to force a scan. Wet sediment has its own solver. |
| `RivenVolume.mass_frame(material, density)` | Reuse sums for unchanged pages. | Pass `false` as the third argument for a direct scan. This query leaves Jolt body frames unchanged. |
| `RivenEditJournal.selection_step` | Choose local updates or full passes by palette batch size. | Strategy 0 forces full passes and 3 forces local updates. This rule only covers synchronous palette grids. |

The [R&D 4 rollout](https://github.com/sandsaber/Rivenfjord/blob/master/research/rd04-rollout/README.md)
measured the last four changes. Other paths require an explicit choice.

- Append `--edit-journal` after `--ore` to check revisions before
  publishing the mesh, collider and support counts. The two posts still
  control the roof. The [journal trial](https://github.com/sandsaber/Rivenfjord/blob/master/research/rd04-2-shared/README.md)
  saved less than 1% of elapsed time.
- Call `RivenVolume.share_edit_pages(fields)` to share matching pages.
  The default strategy compares up to eight references directly and
  uses [PurrHash](https://github.com/sandsaber/Rivenfjord/blob/master/research/PURRHASH.md)
  above that limit. A match still requires equal page contents.
- The [wet timber deck](https://github.com/sandsaber/Rivenfjord/blob/master/research/rd04-4-deck/README.md)
  and [partial face uploads](https://github.com/sandsaber/Rivenfjord/blob/master/research/rd04-7b-faces/README.md)
  run in dedicated experiments. The latter reduced submitted face bytes
  by 70% in the mine. The measured frame costs did not justify changing
  the general renderer.
- The [GPU debris trial](https://github.com/sandsaber/Rivenfjord/blob/master/research/rd02-3-city/README.md)
  keeps decorative fragments on each city client. The server owns
  gameplay damage. The [surface scheduler](https://github.com/sandsaber/Rivenfjord/blob/master/research/rd01-11a-probes/README.md)
  also remains optional. Fewer switches came with longer p99 frame
  intervals on Galaxy A16.
