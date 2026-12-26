# Rivenfjord · Shattered Coast

Explore a procedural Nordic coast with the Rivenfjord GDExtension for Godot 4.7+.
The terrain is 16,384 metres on each horizontal axis. Five levels of detail
stream around the player on `high`, four on `medium` and `low`. A seed
of 731 keeps the trail, cave mouths and building site in the same places on
each visit.

## Choose a scene

[Watch the reel and browse the gallery](../../doc/source/demos/index.md).
The gallery uses commands from the **repository root**. The recipes
below use the **Rust workspace** unless a section specifies another directory.
Use a graphical Godot build for the mine expedition. It waits for the
renderer to draw warmup frames before it enables player input.

| Scene | Start from `rust/` | Save behaviour |
| --- | --- | --- |
| [Fjord and fortress](../../doc/source/demo.md) | `bash demo/start.sh` | Persistent coast world |
| [Gold vein](../../doc/source/demos/excavation.md) | `bash demo/start.sh res://mine/mine.tscn -- --ore` | Fresh expedition |
| [Lake breach](../../doc/source/demos/flood.md) | `bash demo/start.sh res://mine/mine.tscn -- --flood` | Fresh expedition |
| [Deep Shift](#deep-shift) | `bash demo/start.sh res://mine/shift.tscn` | Two alternating slots |
| [Haul Road](#haul-road) | `bash demo/start.sh res://mine/haul.tscn` | Fresh run |
| [Underflow](#underflow) | `bash demo/start.sh res://mine/levels.tscn` | Separate save |
| [Rift](#rift) | `bash demo/start.sh res://mine/cave.tscn` | Separate save |

## Comparing updates

See the [mine guide](../../doc/source/mine.md#compare-update-policies)
for the shared `--reference-updates` switch and the [Stage A replay](../../research/stage-a/README.md)
for scaled tile collision and stacked water on three devices.
[C6](../../research/c6-rollout/README.md) compares the previous and
current libraries using the regular tower and mine update paths.
Run `godot --headless --path demo --script res://tools/rollin_check.gd`
from `rust/` after installing the current library to check automatic
support on four structures and compare wet deck state.

## Abandoned mine

From `rust/`, run `bash demo/start.sh res://mine/mine.tscn`. This expedition
starts on the lower walkway below the castle stairs. It uses a fresh
directory and leaves the normal coast save alone. Walk around the loaded
cart, follow the signs to the upper vein or Shaft 7 and look for the
connecting tunnel at the crystal chamber. The upper gallery overlooks the
lake. The lower line reaches the hoist.

Use WASD or the arrow keys to walk, the mouse to look, Shift to run and
Space to jump. L toggles the headlamp underground. T starts or leaves
the guided tour. R returns to the portal, H hides the hint and Esc quits.
On a touch screen, drag on the left to walk or on the right to look.
The four touch zones along the top edge are, from left to right, the
gold face, lake wall, spillway and tour. The trolley follows its track.
See the [original tour](../../research/abandoned-mine/README.md).

### Breaching the lake

From the far end of the shore line, take the timber walkway around the
west side of the lake. Descend to the crossing, turn toward the tracks
and look for LAKE 03. Press F or tap the second zone to start at the seal.
From `rust/` the shortcut is `bash demo/start.sh res://mine/mine.tscn -- --flood`.

Aim at the same spot near the centre of the wall and click twice, hold
E or tap the lower right twice. The first cut stops inside the rock.
The second opens a path for water. Widen it with the pick to increase
the flow. The readout shows discharge, water depth at your feet and
the number of remaining supports. Water slows movement and lifts the
player in deep sections.

To divert the flood, turn away from the wall and break both striped
posts under DRAIN 03 before opening the seal. Stay clear of the roof.
F returns to the wall without resetting the lake. Start a new expedition
to restore the wall, water and supports. The [flooding test](../../research/mine-flood/README.md)
compares both routes.

### Jamming the rack

Start at the seal with `bash demo/start.sh res://mine/mine.tscn -- --flood`.
Leave both roof posts standing. Open the middle of the wall, then make
two more through-cuts on either side of the opening. Turn around and
watch the striped sleepers float toward the four hanging bars.
The readout shows the load on the pins and the timber count near the
rack. If the water levels stay close the jam can hold. A large enough
difference releases the bars. F returns to the seal without repairing them.

For the reinforced control, start a fresh run with
`bash demo/start.sh res://mine/mine.tscn -- --flood --braced`.
The [timber jam measurements](../../research/mine-jam/README.md)
compare both pin strengths with an empty rack. The earlier flood probe
keeps the original setup without the rack for regression testing.

### Opening the spillway

Press G or tap the third zone to open the upper outlet and move to
SPILLWAY 04. Press G again to close it. Try it on dry rails first,
then after breaching the lake. Both openings draw from the same lake.
F returns to the wall. Water from the spillway, some of the breach jet
and spray from moving debris travel as particles until they land.

Nearby particles from the same source can merge while travelling
together. A heavy splash can divide on impact. To keep parcel detail
fixed, run `bash demo/start.sh res://mine/mine.tscn -- --flood --fixed-water`.
The [adaptive water comparison](../../research/adaptive-water/README.md)
measures the cost of both modes on the same route.

To compare with immediate delivery to the grid, run
`bash demo/start.sh res://mine/mine.tscn -- --flood --grid-water`.
The [hybrid water test](../../research/hybrid-water/README.md) measures
flight time, water volume and frame cost in both modes.

For three waterfalls, start with
`bash demo/start.sh res://mine/mine.tscn -- --flood --three-falls`
and press G. The three gates share the lake and particle pool. G closes
them together. Add `--full-upload` to compare writing the whole particle
buffer against [updating the active range](../../research/water-transfers/README.md).

To compare grid resolution, add `--adaptive-grid` to the launch command.
For example, from `rust/` run
`bash demo/start.sh res://mine/mine.tscn -- --flood --three-falls --adaptive-grid`.
Press G to open the spillways and G again to let the channel settle.
Watch the one-metre cell count, then press F and breach the lake wall.
The [grid experiment](../../research/water-grid/README.md) includes the
resolution maps and CPU costs. The default grid retains 0.5 m cells.

### Combined update replay

The [4.7 lab](../../research/rd04-7-grouping/README.md) drops a castle
tower and a mine span. It compares geometry, collision, support and
water updates under the same grid rule. Install the release extension
and run `python3 scripts/physics/grouping_lab.py "$(mktemp -d)/MacTiming"`
from `rust/`. Use a fresh directory with `--film` to capture both scenes
separately from timing.

For the [4.7a comparison](../../research/rd04-7a-transient/README.md),
use `python3 scripts/physics/transient_lab.py "$(mktemp -d)/MacTiming"`.
Both timing processes run independent, retained and transient readers.
A separate invocation with `--film` captures the three policies.

For the [4.7b buffer comparison](../../research/rd04-7b-faces/README.md),
use `python3 scripts/physics/face_lab.py "$(mktemp -d)/MacTiming"`
on a hardware renderer. The lab checks the actual GPU prefix against
a dense reference before timing. Use `--film` in a fresh directory
for the full, partial and adaptive captures.

### Haul Road

From `rust/`, run `bash demo/start.sh res://mine/haul.tscn`. The cart
starts automatically. Press Space before the first cut to keep the roof
intact or pass `-- --intact` at launch. R restarts and Esc exits.
The [B3 study](../../research/mine-haul/README.md) uses the same scene
logic with a fixed clock and separate timing and capture passes.

### Rift

From `rust/`, run `bash demo/start.sh res://mine/cave.tscn`. Press Space to
open the shaft, B to plug it, then Space to flood the chamber. Use the
arrow keys to leave and revisit the shaft. See the [interactive controls](../../doc/source/mine.md#rift)
and [B1 measurements](../../research/cave-water/README.md). Rift and
Underflow have separate saves.

The [B2 pilot](../../research/rift-eviction/README.md) runs Rift with a
native Jolt server, a delayed controller and a late observer. It uses
a disposable output directory. With the release extension in `demo/bin`,
run these commands from `rust/` for the one-client version. The driver
deliberately kills two child servers after checkpoint publication.

```bash
cargo build --locked --release --manifest-path voxel-jolt/Cargo.toml --bin rift_server
python3 scripts/physics/eviction_lab.py "$(mktemp -d)/run"
```

### Underflow

Run `bash demo/start.sh res://mine/levels.tscn` from `rust/`.
In the cutaway, click or tap the top floor twice at the same spot.
One hit removes half a metre of rock. The second cuts through.
Open the middle floor farther along the gallery and watch water
travel to the next shaft. The bottom slab stays intact.

Press 1, 2 or 3 to enter a gallery. Use WASD, the mouse and left click
to move, look and strike. Tab returns to the cutaway. F5 saves the
world and Escape saves before leaving. The scene also saves every
five simulation seconds to `user://underflow`. It keeps its own save
separate from Deep Shift.

The [comparison](../../research/mine-levels/README.md) uses a disposable
profile and checks a process restart before the first water lands.

The [contact restart](../../research/mine-rejoin/README.md) uses
a standalone Rust Jolt server and read-only physics views. From `rust/`,
build `cargo build --locked --release --manifest-path voxel-jolt/Cargo.toml --bin mine_server`.
With the release extension in `demo/bin`, run
`python3 scripts/physics/rejoin_lab.py "$(mktemp -d)/mine"` for a single
Mac client. The driver deliberately kills its own server process after
a committed collision. The three-client protocol uses local TCP and
USB forwarding and stays separate from the playable save.

### Deep Shift

Run `bash demo/start.sh res://mine/shift.tscn` from `rust/`. This separate
[streamed mine](../../research/streamed-mine/README.md) starts between two
gold walls. Aim low and strike through both layers to open a water route.
Turn around and follow the track to cut the timber posts under the stone
spans. Open the gold side walls for a way around each blockage.

Walk with WASD, look with the mouse and strike with left click or E.
On touch screens drag on the left to walk, drag on the right to look
and tap the lower right to strike. The mine saves every five simulated
seconds. F5 saves immediately and Escape saves before leaving. Returning
restores the world and starts the player on the entrance track. Closing
the window also saves the world.

The playable scene [prepares the next band](../../research/mine-prefetch/README.md)
as you move. A late or invalid chunk loads synchronously. To compare both
policies in alternating order, run
`python3 scripts/physics/shift_lab.py "$(mktemp -d)/MacTiming" --prefetch`
from `rust/`. Use `--walk` alone in a fresh directory to check the
player route and a stale neighbour after a seam edit.

The [activation comparison](../../research/mine-activation/README.md)
uses `--activation` in place of `--prefetch`. Both versions prepare the
next band. The playable version also warms Jolt shapes in an isolated
space, retains up to four scenery groups and checks the last two shapes
for exact reuse. The walk test checks the floor before and after each
transition.

The [frame pacing lab](../../research/mine-pacing/README.md) uses real
time and a separate process per walk. It measures the game surface
on Android and attaches a test-only Metal observer on Mac. Run
`python3 scripts/physics/present_lab.py "$(mktemp -d)/MacTiming"`
from `rust/` for the four Mac controls. Keep the output private.

The [recovery driver](../scripts/physics/shift_lab.py) uses a separate
profile. Run `python3 scripts/physics/shift_lab.py "$(mktemp -d)/MacTiming"`
after building the extension. It deliberately kills two test processes
to check both sides of checkpoint publication.

### Wet deck recovery

The [recovery lab](../../research/rd04-6-recovery/README.md) interrupts
a disposable Godot process after 132 physics ticks. The next process
loads the field, plays six input records and restores 12 moving bodies.
From `rust/`, after installing the release extension, run
`python3 scripts/physics/recovery_lab.py "$(mktemp -d)/Mac" --film`.
Omit `--film` for the uncaptured control. Keep the output directory
outside Git.

### CPU and GPU dispatch

The [dispatch test](../../research/rd04-5-dispatch/README.md) replays
the wet pine deck through a direct CPU path, two CPU threads and a
hardware compute device. Install the release extension and put
`glslc` on PATH. From `rust/`, run
`python3 scripts/physics/dispatch_lab.py "$(mktemp -d)/Mac" --film`.
Omit `--film` to audit exact outputs and time the three main paths
and the serial packet control. The runner compiles the shader into
a disposable copy of the demo.

### Wet timber deck

The [4.4 sluice](../../research/rd04-4-deck/README.md) compares a
reinforced deposit and erodible pine and oak trials in the mine.
From `rust/` with the release extension installed, run
`python3 scripts/physics/wet_deck_lab.py "$(mktemp -d)/Mac" --film`.
Omit `--film` for the separate control, checkpoint and timing runs.
The local benchmark uses its own 60 Hz simulation and the mine timber
catalogue. The playable mine retains its previous water model.

### Hybrid harbour room

The [hybrid trial](../../research/rd04-3a-hybrid/README.md) sends the same
cuts to a joint-only assembly, a dense grid and a hybrid room. From
`rust/` with the release extension installed, run
`python3 scripts/physics/hybrid_room_lab.py "$(mktemp -d)/Mac" --film`.
Omit `--film` for the balanced timing runs, doorway sweeps, delayed
publication and partial repair replay. This scene runs local Godot Jolt.

### Sea gate and engine defaults

The [rollout](../../research/rd04-rollout/README.md) compares scalar and
automatic mesh builds through twelve states of a bridge and two beacons.
From `rust/` with the release extension installed, run
`python3 scripts/physics/rollout_lab.py "$(mktemp -d)/Mac" --film`.
Omit `--film` to time builds, installation, dry grains, mass queries
and palette batches separately.

### Adaptive updates

The [tidal keep](../../research/rd04-3-selection/README.md) compares
dense updates and a fitted selector on 64³ grids. Run
`python3 scripts/physics/selection_lab.py "$(mktemp -d)/Mac" --film`
from `rust/` with the release extension. Omit `--film` to time
all five policies. The status shows a single occupied cell near the
gate. This experiment does not run the castle server.

### PurrHash

The [five-panel test](../../research/rd04-2e-purr/README.md) compares
independent and shared edit pages. From `rust/`, install the release
extension with the `purr-lab` feature and run
`python3 scripts/physics/purr_lab.py "$(mktemp -d)/Mac" --film`.
Omit `--film` to benchmark the eight strategies, including XXH3.

### Fragment inertia

The [inertia lab](../../research/rd04-2d-inertia/README.md) lifts a
timber loft carrying iron cargo. Two cuts separate it into three moving
bodies. Run `python3 scripts/physics/inertia_lab.py "$(mktemp -d)/Mac" --film`
from `rust/` with the release extension for the diagonal and full tensor
recordings. Omit `--film` to compare direct and cached calculations.

### Baked harbour room

The [room test](../../research/rd04-2c-room/README.md) shares a prepared
grid across two buildings. Four wall cuts release the upper room of one
building. From `rust/` with the release extension installed, run
`python3 scripts/physics/room_lab.py "$(mktemp -d)/Mac" --film` to capture
full traversal and tile support. Omit `--film` to measure all four paths.

### Packed face masks

The [arch test](../../research/rd04-2b-packed/README.md) opens a passage,
checks the cart path with Jolt and restores the wall. From `rust/` with
the release extension installed, run
`python3 scripts/physics/packed_lab.py "$(mktemp -d)/Mac" --film`.
Omit `--film` to time both meshers without capture. The playable mine
uses automatic selection. To force the scalar reference in a new
session, call `mesher.set_packed_face_masks(false)` before building.

### Dry sand and gravel

The [grain test](../../research/rd04-2a-grains/README.md) opens a hatch
beneath a sleeping column and compares the dense and active grids every
tick. From `rust/`, run `python3 scripts/physics/grain_lab.py "$(mktemp -d)/Mac" --film`
with the current release extension to capture both materials. The lab
uses a separate gallery. Its dry cells do not affect the playable mine.

### Testing timber species

The [timber lab](../../research/rd04-1a-timber/README.md) compares pine and
oak under identical centre loads in a separate mine gallery. Run
`python3 scripts/physics/timber_lab.py "$(mktemp -d)/Mac" --film` from
`rust/` with the current release extension. The launcher supplies the
capture connection. The [pack](mine/timber.json) controls the limits.
The playable mine still uses its existing pick and roof rules.

### Mining gold

Use `bash demo/start.sh res://mine/mine.tscn -- --ore --edit-journal`
to record accepted strikes and check spatial revisions before installing
the ore mesh, collider and [floor support counts](../../research/rd04-2-shared/README.md).
The counts describe the vein. The two wooden posts still control roof failure. The [journal replay](../../research/rd04-1-journal/README.md)
uses a separate rail wall to force out-of-order results.

Follow the upper vein past the broken track and cross the timber bridge
to AU 07. Press M or tap the upper left to go straight to the working face.
From `rust/` you can also start there with
`bash demo/start.sh res://mine/mine.tscn -- --ore`.

Aim the centre mark at the gold or surrounding rock. Click, hold E or
tap the lower right to swing the pick. The gold counter counts extracted
ore cells. Each yellow-banded post takes two hits. Either post can hold
the roof on its own. Step back before breaking the last one. The falling
rocks collide with the player and can cover the vein. R returns to the
portal and M returns to the face without resetting the excavation.
Start a fresh expedition to restore the vein and posts.

The pick works at this face, the lake seal and both sets of marked supports.
[Measurements and replay](../../research/ore-collapse/README.md)
cover mining with both posts in place and breaking them in either order.

### Updating the vein

The game uses `VoxelMesherCubes.build_mesh_with_collision(buffer)` after
each strike. It returns a dictionary with an ArrayMesh in `mesh` and a
ConcavePolygonShape3D in `shape`. The vein uses the default
collision pitch, so both outputs use voxel coordinates. Apply the same
uniform scale to both. [Cabin tiles](../../doc/source/meshers.md#keep-the-collision-surface-aligned)
pass the pitch explicitly and leave the collider at unit scale. When no surface remains
the dictionary is empty, so clear both resources.

This Rivenfjord method uses the mesher’s configured material slots.
It includes transparent faces in collision, matching the old trimesh
path. It targets static cube meshes. Terrain with LOD transitions uses
its own collision surface. See the [ore update measurements](../../research/ore-updates/README.md).

### Carving passages

The [layout](mine/layout.gd) samples the same curves for rails and rock.
Call `VoxelGeneratorFjord.set_passages()` before assigning the generator
to terrain. Send up to 256 triples in a `PackedVector3Array`. Each triple
contains two floor positions and a vector of radius (1.5–64 m), height
(2–96 m) and wall displacement (0–2 m). Equal endpoints form a chamber.
A slope needs horizontal extent. Keep X and Z within ±8192 m, the floor
at or above −35 m and the highest ceiling including displacement at or
below 108 m. The call replaces the runtime layout on success. Invalid
input returns false and retains the previous field. An empty array
clears the passages. Changing the seed retains the layout. Apply the
layout again on a new generator. Existing terrain blocks keep their data.

## Language

The first launch uses English regardless of the system locale. Press **Esc**
or **F1** and choose **English**, **Русский**, **Français**, **Deutsch**,
**日本語** or **简体中文**. The change is immediate. The demo remembers the
choice in `language.cfg` beside the save, independently of the world data.

The [language files](i18n/) include subsets of [Noto Sans JP](https://github.com/google/fonts/tree/main/ofl/notosansjp)
and [Noto Sans SC](https://github.com/google/fonts/tree/main/ofl/notosanssc)
under the [SIL Open Font License](i18n/OFL.txt). To add new characters, install
FontTools and run `python3 scripts/subset_demo_fonts.py 'NotoSansJP[wght].ttf' 'NotoSansSC[wght].ttf'`
from `rust/` with the original variable fonts.

## Run on Linux

You need a Vulkan-capable GPU and Godot 4.7 or later on PATH. The Linux
archive includes the native extension and game source. Extract the whole
folder and run this command inside it.

```sh
bash start.sh
```

Set `GODOT` to an absolute executable path if necessary. The first launch
creates the native extension list. You can then open `project.godot` in the
editor. From a source checkout, run `python3 scripts/package-fjord.py` from
`rust/` to rebuild and test the ZIP. In a source checkout, the launcher
asks Cargo to rebuild the release library when needed and replaces stale
copies in `bin/` atomically. The packaged demo runs without Cargo.

Each terrain takes half the threads the machine gives the game, rounded, and
at least one: a two-thread machine gets one worker, and the CPU quota of a
container counts. To set the count yourself, add `-- --threads=N` after the
other arguments, from 1 to 128. `--threads=0` is the automatic count, and
the default.

On Android the demo sets `threading/worker_pool/max_threads.android=1`
for Godot. This leaves the separate Rust terrain and object pools
multithreaded. The [Galaxy A16 measurements](../docs/GOAL_2_1.md)
include both gameplay and the extra startup time. Recheck that setting
on the devices you ship. The add-on does not change host project settings.

To try preparing intact castle fields while the terrain loads, pass
`-- --warm-templates` to the demo. This is optional. Only the undamaged
source geometry is reusable. The actual impact, ground, remaining
supports and movement still determine the break. See the
[template benchmark](../docs/COAST_BENCH.md#measure-template-preparation).

The demo also takes from the machine how much it asks of it: a quality
profile, `low`, `medium` or `high`, chosen in `quality.gd` from the threads
the machine gives the game (the count the pool is taken from, with the CPU
affinity and the container quota in account), its memory and its video
adapter. What a profile decides for the terrain is its count of levels of
detail: each level takes at least one chunk of distance, 16 voxels, whatever
smaller `lod_distance` is given, and the view distance of the viewer only
widens the last level, beyond one of its chunks, so the view distances of the
profiles, 192 and 128, change nothing. `high` streams five levels, with
colliders on the two finest; the last, of 16-voxel cells, reaches at least
256 voxels each way, 500 and more at the poses of the explore route, past the
fog, which closes at 342. `medium` and `low` stream four levels, with
colliders on the finest; the last, of 8-voxel cells, reaches 128 to 256
voxels each way, 245 and more on the route, most of the way into the fog,
and the terrain shows 70 to 77 percent of the vertices of `high` there.
Three levels would end the terrain 128 to 192 voxels from the viewer, in
sight. The profile also says how much flora to plant, as a share of the
plants in a cell and of the range around the viewer: all of them on `high`,
60 percent on `medium` and 35 on `low`, the foliage shrinking away at the
range. And `low` has the viewport render 3D at the scale of 0.75, a smaller
image stretched to the window, and leave out the smoothing of edges in screen
space; `medium` and `high` render at 1.0 and smooth.
A machine that gives the game up to four threads is `low`, from five `medium`
and from sixteen `high`; one with less than 4 GiB of memory is `low` and one
with less than 8 GiB no more than `medium`, and a software rasterizer makes
it `low`. These thresholds are starting numbers. To set the profile yourself,
add `-- --profile=low`, `medium` or `high` after the other arguments;
`--profile=auto` is the machine's own and the default. The startup log names
the profile the game took and what the machine gave to decide it, and the
F3 statistics show the profile, LOD count and requested view distance.
Low and medium share four levels and a 128-voxel request. The coast,
mine and castle use the same automatic selector. Desktop selection uses
the CPU, memory and adapter limits above. Android defaults to low except
for the tested high-profile model and GPU pair in [quality.gd](quality.gd).

The source project and standard Linux archive explicitly use Jolt Physics.
Build the comparison archive with `python3 scripts/package-fjord.py --godot-physics`
from `rust/`. The `--jolt` flag keeps the previous Jolt archive name for
existing scripts. The archives share the same save folder. Close one before
opening another.

To identify the running implementation, look for `GodotPhysicsDirectSpaceState3D` or
`JoltPhysicsDirectSpaceState3D` in the coverage or motion report. The
[castle checks](../docs/DESTRUCTION_PLAN.md#measure-the-castle) cover
ground contacts, support cuts and a reproducible recording. New worlds
use hollow towers and furnished rooms. Existing saves keep their original
meshes so the saved damage fields still match. Run `bash start.sh -- --interiors`
from this directory to use a separate persistent save. Visit the cabin
through its open porch door. From the great hall (**7**), cross the court
to Watch and climb the stairs. Follow the west wall to Crown.

Run `bash start.sh -- --split-debris` to try the
[direct impact limit](../docs/SPLIT_DEBRIS.md). The fortress keeps up to
five physical pieces per direct collision plus any structures that lose
support. Extra chips disappear locally. Existing saved bodies keep their
original shapes.

For the [secondary contact experiment](../docs/SECONDARY_CONTACTS.md), add
`--control-contacts` to rank strikes on the fortress. Add `--filter-chips`
to suppress mutual collisions between small impact pieces of the same
source. Use the same flags when reopening a save. The independent
`--surface-chips` option samples interior faces for nearby visual chips
and reduces the count for distant hits.

## Harbour gallery

Run `bash start.sh --fixed-fps 60 res://tools/gallery.tscn` from this
directory. Two posts withdraw under a 400 kg crate. Append `-- --legacy`
for the vertical section check or `-- --deep` for the deeper timber.
The [recordings and measurements](../docs/GALLERY_LOADS.md) show how the
wall and both posts share the load.

## Landing on two posts

Run `bash start.sh --fixed-fps 60 res://tools/landing.tscn` from this
directory for a 2.25 m drop. Append `-- --legacy` to see the previous
impact rule. Compare `-- --timber`, `-- --weak` and `-- --brick` at
35 cm to see how joint strength changes the first break. The
[device comparison](../docs/LANDING_JOINTS.md) includes two 3 cm drops.

## Deferred cuts

From this directory, run `bash start.sh --fixed-fps 60 res://tools/deferred.tscn`.
The rings mark the hit points. Block B finishes preparation first, then A
breaks before B. Append `-- --ordered` for the control. Only the
[separate capture runner](../docs/DEFERRED_CUTS.md) stops the process.

## Five-tower storage comparison

Run `bash start.sh --fixed-fps 60 res://tools/tower_storage.tscn` from
this directory. Append `-- --dense` for the control. Both runs keep
all 55 tower parts resident, hit Raven twice and reload the first
breach. See the [memory breakdown and recordings](../docs/TOWER_STORAGE.md).

## Excavation and flooding

Run `bash start.sh --fixed-fps 60 res://tools/sluice.tscn` from this
directory to excavate a stone across a terrain block boundary. Append
`-- --cellar` to break a window above and below the waterline and reload
while water enters the room. See the [paired trials](../docs/SLUICE.md).

## Drop the Salt tower on the quays

Start [play-impact](../docs/LIVE_IMPACT.md) and pass `--town=impact` to
each castle client. Start the collapse and split the Salt gallery as the
tower leans. The server decides which houses break on contact.

## Explore the harbour town

Use `--town=auto` with the [live castle server](../docs/LIVE_TOWN.md).
After starting a manual game, drag the top bar or use the arrow keys
to move the camera along the route. Tab switches to the cellar and back.
The houses are scenery. Players can still hit the castle and flood the
cellar.

## Play the castle and cellar

[Compare the graphics profiles](../docs/LIVE_GRAPHICS.md) on the Mac,
Galaxy A16 and Galaxy S26 Ultra. The castle client accepts
`--profile=auto`, `--profile=low`, `--profile=medium` and `--profile=high`.
On Android the live low profile skips exterior objects while the camera
is fully inside the cellar.

[Try the floating cargo scene](../docs/LIVE_DRIFT.md#play-and-reproduce-from-rust).
Break the east wall to drop a beam and two masonry blocks into the water.

[Try the three-breach scene](../docs/LIVE_BREACHES.md#play-and-reproduce-from-rust)
to open the upper and middle targets independently. Breaking the east
wall opens the lowest one.

[Start the two-player scene](../docs/LIVE_FLOOD.md#play-from-rust)
with a local Jolt server. Tap a tower section or breach the east wall,
then switch to the cellar to watch it fill. The default demo still runs
offline.

## Run from source on macOS

With Rustup and Godot 4.7 or later on PATH, run `bash start.sh` from
`rust/demo/`. The launcher builds the release GDExtension with the pinned
Rust toolchain and installs the `.dylib` in `bin/`.

## Run on Android

The demo has an `Android` preset and takes an arm64 device. It needs the
Android NDK, Godot's export templates of the editor's version, and an SDK
with the packages the export names. From `rust/`:

```sh
ANDROID_API=24 ./scripts/android-build.sh --strip
mkdir -p demo/bin/android/arm64-v8a
cp target/aarch64-linux-android/release/libvoxel_gdext.so demo/bin/android/arm64-v8a/
godot --headless --path demo --import
godot --headless --path demo --export-debug "Android" rivenfjord-demo.apk
adb install rivenfjord-demo.apk
```

A release export takes a keystore in the preset. The screen is landscape.
The tested phones report no memory size. The offline demo normally chooses
`medium` for an eight-thread mobile GPU. On the tested SM-S948B with Adreno
840, both the offline demo and the live castle choose `high`. Other Android
castle clients default to `low`. The offline demo needs a keyboard and mouse
for play. The live castle has touch controls. Use the
[Android runner](../docs/COAST_BENCH.md#android) for offline measurements.

## Explore and edit

The demo starts as a flight. The camera passes the cabin, the harbour, the
castle, the old town and the grotto in about a minute and a half and goes
on in a loop. Press **Enter** for free play. You walk with a figure, seen
from behind. **X** switches to their eyes, and **Enter** returns to the
flight. Free play goes on from the place where you left it. Start with
`bash demo/start.sh -- --play` to skip the flight.

The town belongs to the coast you start this way. Its houses are solid and
cannot be broken yet. The checks, the captures and the benchmark use the
coast without the town. Add `--town` to include it.

| Input | Action |
|---|---|
| Enter | Switch between the flight and free play |
| X | See the figure from behind or look through their eyes |
| Mouse, W A S D | Look and move |
| Shift | Move quickly |
| F | Switch between free flight and walking with collisions |
| E / Q | Ascend / descend in flight |
| Space | Jump on foot |
| Left / right mouse | Remove / add material at the reticle |
| Scroll wheel | Change brush radius |
| Middle click | Strike a structure or loose fragment, dig ground, cut the cabin or clear a plant |
| P | Visit the timber yard |
| G | Ignite a fixed wooden part |
| 0 / 1 / 2 / 3 / 4 | Overview / cabin / jetty / cave / summit |
| 5 / 6 / 7 / 8 / 9 | Fortress overlook / bridge / hall / north wall / harbour |
| V / B | Switch Smooth and Cubes / cycle sphere, box, capsule and mesh stamp |
| C / R | Cycle build materials / toggle restoration with the left button |
| T / Y | Heat timber / wet timber and put out a local fire |
| L / M | Toggle lamp / mute |
| H / F3 | Hide the interface / show live statistics |
| F5 | Save |
| Esc or F1 | Open the field guide, resume or save and quit |

Press **1** to face the cabin. Scroll up to a radius of 1.20 m and remove
a section of the wall. Switch to walking with **F** and jump over the sill.
Aim at a surviving edge to build a patch. Right-click adds timber on the cabin
and rock on terrain. Press **3** to enter the illuminated gallery and follow
the blue crystals toward the skylight. The entrance also has a trail from
the western side of the starting plateau.

The house uses a local grid of six cells per metre. The two gables start as
ordinary triangle meshes. `addons/rivenfjord/mesh_stamp.gd` bakes a signed
distance field at startup and samples the enclosed volume. The example expects a closed,
consistently wound solid spanning at most 85 cells on its longest
axis. Triangle surfaces can meet along material seams. Features thinner
than one cell can vanish. Colour comes from the lodge palette. Skinned animation, automatic material transfer, structural
collapse and debris simulation are outside this example. The jetty, boat and
crystals are scenery. The deck is walkable. Left-click to fell a tree or
clear a boulder. Grass clears around terrain edits. Water is animated and supports swimming, without a fluid solver.

## Shattered Coast

Press **P** to visit the timber yard. Middle-click a crate, then hit a
loose piece with the same button. Try **G** on the two posts with a
1.3 m brush. Press **Y** on one flame before the wood burns through.
Cut the surviving post to drop the lintel.
Read the [limits and test results](../docs/WORLD_DAMAGE.md).

Press **8** to face the north wall. Aim at the stone between two windows,
scroll to set the radius and **middle-click** to knock material loose.
The same strike can shatter glass or barely dent metal. Falling pieces
can damage a second structure. A narrowed pier can hold briefly, then fail
under its load. Restore the neck in time to keep the bridge standing.
Detached pieces collide with the world and can be cut again. If the pool
is full, the impact leaves the wall intact. Left-click for a clean cut.
Press **V** to switch between Smooth and Cubes.
Press **R** and left-click an edge to restore the original material within
your brush. Right-click adds the selected material. These controls apply
to the fortress and timber yard. The terrain and the original cabin
retain their own tools.

Press **7** and fly up to a cedar panel beside the entrance to the hall.
Press **T** twice at the same spot. The surface darkens, loses mass and
supports less weight. Try **Y** first on a fresh patch. The first heat
pulse dries it, so it takes three pulses to char. Let each edit finish
before the next. Water cools wood and leaves existing damage in place.
Use **R** and left-click to repair it. **C** also selects charred wood
for construction.
See the [material guide](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/MATERIALS.md) for the rules and save format.

Press **6** and fly below the bridge. Cut across both piers beneath the
central span to break its load paths. Try a second cut on the falling pieces.
The bridge, stairways, towers, hall and harbour use 189 named structural
parts. Decorative trim and flags follow their owner. Detached pieces have
a finite lifetime and a separate collision budget.

Try a partial cut with the box brush above the rocky base. Leave a
strip on one edge and watch for delayed failure. A quick repair can
save the pier. [Read about the load model](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/STRESS.md).

The crack below the red banner signals overload. The moving assembly
keeps its trim aligned when the player edits a fragment in flight.

The standard package also includes the five-stone example. Run
`bash start.sh --headless --resolution 1280x720 --fixed-fps 60 --script res://tools/rockfall.gd`
from the extracted directory to check the contacts and material balance.
Append `-- --cascade` to use material thresholds, secondary impacts and
overload checks with a 128-body recording pool. The default comparison
isolates the five primary contacts. Normal play enables cascades with a
64-body pool. Remove `--headless` to record 516 frames in `user://rockfall/`.

See the [fortress walkthrough](https://github.com/sandsaber/Rivenfjord/blob/master/doc/source/shattered-coast.md)
and [actor guide](https://github.com/sandsaber/Rivenfjord/blob/master/doc/source/fracture.md)
for material transfer, baking and the support model.

## Reuse the destructible object

The cabin extends `addons/rivenfjord/destructible.gd`. The desktop ZIP
ships the same component. It can turn a closed static mesh into a
single-colour editable object with collision. The cabin supplies its own
coloured grid to the component. Both use the same brush, mesh sections,
colliders and save format.

Run `tools/destructible_check.gd` with the command below to see a
two-surface wall converted, cut, saved, recreated and repaired.
[Guide and example](https://github.com/sandsaber/Rivenfjord/blob/master/doc/source/destructible.md)

## Save layout

The normal save lives in `user://fjord-v1/`. The Linux default is
`~/.local/share/godot/app_userdata/Rivenfjord/fjord-v1/`.
The terrain stream stores modified blocks and LOD parents in region files.
Two alternating JSON files store the camera, cabin edits, vegetation,
sound, fortress changes and moving fragments. The new reader accepts
version 1 files and writes version 2. Keep a backup before opening a save
with an older build. The district uses compressed deltas relative to its
source models. The game checks metadata, district checksums and native
change records before choosing a generation. A damaged latest record can
fall back to the previous slot. If neither slot is usable, keep the folder
for recovery. Move it aside before starting a new world.

One background writer per active save verifies the closed temporary file
byte for byte and checks for a stale destination before publishing it.
If a write fails, the game keeps the previous generation and reports the
failure. Free space and retry before leaving the game.
Autosave runs two seconds after the last edit. F5 and a normal window close
also save. Wait for writes to finish before copying the folder. Keep a single
process per save: the engine keeps it with a `world.lock` file in the save
folder, and a second process is refused with `world locked` instead of
writing. Region writes and player metadata are separate operations,
so the metadata fallback cannot roll back a region file.

## Reproduce the checks

Use a fresh save directory for verification. The two invocations must share
it. The controls check uses its own test save.

```sh
export XDG_DATA_HOME="$(mktemp -d)"
bash start.sh --headless -- --verify-write
bash start.sh --headless -- --verify-read
bash start.sh --headless --script res://tools/controls.gd
bash start.sh --headless --script res://tools/quality_check.gd
bash start.sh --headless --script res://tools/wall_benchmark.gd
bash start.sh --headless --script res://tools/destructible_check.gd
bash start.sh --headless --script res://tools/fracture_check.gd
bash start.sh --headless --script res://tools/debris_check.gd
bash start.sh --headless --script res://tools/impact_check.gd
bash start.sh --headless --script res://tools/damage_check.gd
bash start.sh --headless --script res://tools/load_check.gd
bash start.sh --headless --script res://tools/workers_check.gd
bash start.sh --headless --script res://tools/compute_check.gd
bash start.sh --headless --script res://tools/checkpoint_check.gd
bash start.sh --headless --script res://tools/coverage_check.gd
bash start.sh --headless --fixed-fps 60 --script res://fortress/check.gd
bash start.sh --headless --script res://tools/district_check.gd -- --write
bash start.sh --headless --script res://tools/district_check.gd -- --read
bash start.sh --resolution 1920x1080 --disable-vsync --max-fps 0 -- --stress --seconds=120
bash start.sh --resolution 1920x1080 --disable-vsync --max-fps 0 -- --coast-bench --scenario=collapse --seconds=30
bash start.sh --resolution 1920x1080 -- --capture
```

The wall benchmark measures 100 alternating cuts and repairs on a separate
cabin after ten warm-up strokes. It prints microseconds per stroke and
leaves your save untouched.

The quality check prints the table of the classifier, by threads, by memory
and by adapter; the settings each profile reads back as from a terrain, its
viewer and the viewport, the last the scale 3D is rendered at and whether
edges are smoothed in screen space; what each profile streams at three poses,
the one the demo opens with and two of the explore route, its meshes and
colliders by level of detail; the load of each profile there, the vertices of
the meshes of the terrain and the instances the flora plants, with the share
of `high` each is; and the profile `auto` picks on your machine. A
`QUALITY hold` line for each share at a pose says of each profile whether it
is within the fraction the check fails on, a `QUALITY target` line says
whether the terrain of each profile has reached the share it is to reach one
day, and the last line counts the checks. The check fails when the flora of
`low` plants more than half of what `high` does at any of the poses, or the
flora of `medium` more than three quarters, or when the terrain of `low` or
`medium` shows more than four fifths of the vertices of `high`. The target is
half for `low` and three quarters for `medium`, and neither is there: four
levels are 77 percent of five at these poses, and three, the only step below,
end the terrain within sight (`COAST_BENCH.md` has the numbers). The `target`
lines say so and fail nothing. In a scope that gives the game one CPU on two
cores (`COAST_BENCH.md` has it) the `auto` line names `low`.

The quality check is the gate of the profiles: a change to `quality.gd` or
to what a profile asks of the terrain, its viewer or the viewport stands
while the check ends in `QUALITY PASS`. Run it in that scope to see the
profile a weak machine gets. The numbers of the check and of the stream probe
on the final build are in `rust/docs/RELEASE_GATE.md`.

The stress route runs the actual renderer. It opens and repairs the house,
sculpts the shore four times, saves, enters the cave, climbs above the bay
and streams new terrain at up to 32 m/s. After 45 seconds it continues on
a circular route. The startup and one second of warm-up are reported
separately from wall-clock frame times. `user://stress.json` includes the
GPU name, viewport, drawn frames, timing percentiles, every frame over
16.67 ms, mesh replacement times, block counts and sampled memory use.
The test requires at least 60 frames in each full rolling second and a
99th-percentile frame time at or below 16.67 ms. Capture saves 19 PNGs
under `user://`, or 156 with `--movie`. Neither mode uses the player save.

## Capture the fortress

Use separate data directories for footage and timing runs. These capture
commands use a fixed simulation step. Both record actual edits on the live
world. They write PNGs to `user://shattered/` and print the absolute path.

```sh
bash start.sh --resolution 1920x1080 --fixed-fps 30 --script res://tools/coast_capture.gd
bash start.sh --resolution 1280x720 --fixed-fps 30 --script res://tools/coast_capture.gd -- --movie
```

From the output directory, encode the sequence with FFmpeg.

```sh
ffmpeg -framerate 30 -i fall-%04d.png -c:v libx264 -crf 17 -pix_fmt yuv420p Shattered-Coast.mp4
```

The [benchmark protocol](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/COAST_BENCH.md)
covers the eight uncapped workloads. The [compute report](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/COMPUTE_PROBE.md)
explains how to validate hardware baking on a compatible Vulkan device.
