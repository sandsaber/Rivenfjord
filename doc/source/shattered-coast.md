# Shattered Coast

![The towers and sea gate above the fjord](images/shattered/panorama.webp)

Walk from a cave to the upper court, cut through a wall and take a pier out
of the bridge. The 189 structural pieces start as ordinary meshes. The first
edit turns the target into a voxel field. The rest of the fortress can keep
its original geometry. The yard near the cabin adds ten separate
pieces. Press **P** to visit.

All five towers have 75 cm stone walls, open windows and a timber stair
to the gallery. Enter Raven, Beacon, Salt and Watch from the court.
Crown stands over a rock outcrop. Climb Watch and follow the west wall
to the doorway above the rock. Raven and Salt have bunks. The other
three have desks and chairs. The heavy plinths remain solid.

In the great hall, aim at a table leg or cut the brick arch around the
hearth. The tables, benches, hearth and flue have their own fields.
Flowers, plates and books follow the pieces they rest on. Existing
saves retain their previous geometry. Launch with `-- --interiors` to
explore a separate save.

![Flowers, ink and a writing desk beside the window in Watch](images/shattered/writing-desk.jpg)

[Watch the tower cut](demos/index.md) · [Compare six materials](demos/materials.md#compare-six-impact-responses)

## Find the fortress

From a source checkout, [install the prerequisites](setup/building.md#prerequisites)
and launch the coast from the repository root.

```sh
bash rust/demo/start.sh
```

Launch the demo on [macOS](demo.md#launch-on-macos) or [Linux](demo.md#launch-on-linux). You can fly between the
landmarks or use the number keys. Press **Esc** or **F1** to open the field guide and
[choose a language](demo.md#language).

| Key | Destination | What to try |
| --- | --- | --- |
| **3** | Crystal cave | Follow the passage towards daylight. Climb the wooden stairs through the skylight to the bridge. |
| **5** | North overlook | Inspect the wall panels, buttresses and tower foundations. |
| **6** | Causeway | Walk across the arches into the court. Fly below the deck to inspect the supports. |
| **7** | Great hall | [Heat the cedar panels](#heat-a-timber-wall) beside the entrance. |
| **8** | North wall | Middle-click the masonry between windows to knock pieces loose. |
| **9** | Harbour | Follow the two flights of stairs to the sea gate. |

![A walk across the causeway towards the western gate](images/shattered/causeway.webp)

| Harbour steps | Inside the hall |
| --- | --- |
| ![Timber stairs lead up to the sea gate](images/shattered/harbour.webp) | ![The fireplace and glazed windows in the hall](images/shattered/hall.webp) |

## Open a passage

Press **8**, then aim at the stone between the two openings. Roll the
wheel to enlarge the brush. Left-click to remove stone. If the wall is
still solid, aim deeper into the cut. Switch to walking with **F** and
step through once the collider has caught up.

![The on-screen brush and material controls on the north wall](images/shattered/controls.webp)

| Input | Effect on a fortress piece |
| --- | --- |
| **V** | Switch between smooth Transvoxel and coloured cubes. Both meshers read the same edited field. |
| **B** | Cycle through sphere, box, capsule and a closed crystal mesh. |
| **C** | Select stone, wood, brick, concrete, metal, glass or charred wood for construction. |
| **T** / **Y** | Heat or wet a fixed wooden part. |
| **R** | Toggle between cutting and restoring original samples with the left button. |
| Middle mouse | Strike the static piece at the reticle. Roll the wheel to set the impact radius. |
| Right mouse | Add the selected material within the object's build margin. |
| **H** / **F3** | Hide the interface or show performance statistics. |
| **F5** | Save once outstanding edits finish. |

![The wall before the cut](images/shattered/wall.webp)

| Smooth | Cubes |
| --- | --- |
| ![Rounded opening through the masonry](images/shattered/smooth.webp) | ![Stepped opening through the same wall](images/shattered/cubes.webp) |

The two screenshots apply a sphere of radius 1.72 m to the same point on
a fresh wall. In both cases the bricks retain their source material.
Exposed stone uses a separate finish. The [actor guide](fracture.md)
explains how to apply the same tools to your own models.

## Heat a timber wall

Press **7** and fly up to the cedar wall beside the hall entrance. Pick
two spots on opposite sides of the lantern. Keep the brush small enough
that the circles do not overlap.

1. Press **Y** on the right spot only.
2. Aim at each spot in turn and press **T** once. Wait for each edit
   to finish. The first pulse heats the left side and dries the right.
3. Repeat. The left side chars. The right side needs one more pulse.
4. Press **R** and left-click each patch to restore the cedar.

![The dry spot chars one pulse before the wet spot. Both patches disappear on repair.](images/shattered/timber-repair.webp)

Water cools the wood and absorbs one heat pulse. Earlier damage stays
until repair. The colour changes when the material becomes charred
wood. No heat spreads between brush strokes.

### When the wall gives way

Enlarge the brush and repeat the experiment at the same height. A
wider band of charred wood can leave the wall too weak to carry the
roof. Watch the boards below the lamp. The narrow horizontal break
appears without a cutting stroke.

![The weakened section below the lantern breaks and the upper wall settles.](images/shattered/timber-overload.webp)

The tests use radii of 0.48 m and 0.63 m on the same panel.
The second recording leaves the damage in place. In this run one
section failed and three pieces separated. The labels and circles
are recording overlays. The [material guide](fracture.md#heat-water-and-repair)
explains the actor calls and save format.

## Watch a structure lose support

![Five stones hit the fortress. Masonry breaks away and the last stone strikes a falling roof.](images/shattered/collapse.webp)

Watch the trim around the first window. The stones around it break away, carrying
individual pieces of the arch with them. The next three hits break the
towers and a section beneath the curtain wall. The final stone catches
the roof after it has already lost its supports. Jolt resolves that
collision between two moving bodies. The preview blends the end back
into the opening over 0.4 seconds.

Try the same [impact operation](fracture.md#knock-material-loose) with
**8** and a middle click. Each hit transfers solid samples into moving
pieces. Left-click if you want to remove material with the selected
brush. Both operations check the remaining structure for lost support.

To try the bridge, fly below it and cut through **both** piers that hold
up the middle span. A small hole leaves a load path around it. Extend
the cut across the section until the top separates from the foot.
The remaining anchor holds the stump. The next unsupported parts join
the physics simulation in waves.

![Ten foundation cuts leave the front tower tipping out first, followed by the side towers.](images/shattered/foundation-cuts.webp)

This run cuts ten supports in one frame. The front tower tips first.
The side towers follow as separate groups lose support. The recording
uses fixed 60 Hz simulation steps, so it shows the order of motion
without measuring device frame rate.

| Before foundation cuts | After the fall begins |
| --- | --- |
| ![The intact curtain and bridge](images/shattered/intact.webp) | ![The towers and span drop away from the curtain](images/shattered/fallen.webp) |

Keep the same foundation under the reticle as you fly. After 100 ms the
district requests the ground collision it will need if you cut. Turning
to a foundation at the instant of the cut gives it no advance warning.
The [desktop measurements](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/MOTION_LATENCY.md)
include both approaches.

Jolt and a Rapier 3D server received the same 60 released parts in 25 rigid bodies. Each camera
replays the same ten-support cut from the beginning. Watch the roof of
Salt tower, the writing desk in Watch and the north wall landing.
This isolates motion after release. The playable demo keeps Jolt.
The [server report](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/SERVER_PHYSICS.md)
includes desktop and Galaxy A16 measurements.

Standalone Jolt and Rapier ran without Godot on Mac and Galaxy A16. Jolt
was several times faster and is the server backend now.
The [native measurements](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/NATIVE_PHYSICS.md)
include serial runs and the number of steps over budget.

At five seconds the first process saves and exits. Watch the process ID
change while the clock holds at tick 300 for two seconds. The new server
continues from the saved poses and velocities. The [recovery report](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/CASTLE_RESTART.md)
compares the next step and later landings with an uninterrupted run.

The phone requests the release. Both clients follow the same Jolt server.
In the second test the Mac resumes
at tick 300 and the phone joins at tick 422. See [multiplayer](multiplayer.md#live-castle)
for capture and transport details.

One test sends complete JSON snapshots. The other sends only changed
bodies between keyframes. Both tests use the Godot clients
and the same simulated 1 Mbit/s link.

The Mac removes part of the east wall. The A16 splits the tower at the
gallery and the Mac knocks the spire off in midair.

During a gap, clients keep the last accepted pose. Each device
rejoins the running simulation after its connection closes.

The process ID changes on both devices. The new server resumes at the
last saved tick and accepts another hit on the detached tower.

On Galaxy A16 the share of frames over 25 ms fell from 28% to 12.2%
in the networked collapse. The mobile presets reduce directional shadow
range and water geometry.

At five seconds the server stops mid-fall. Both clients reconnect
to a new process at the saved tick.

Within each object, Rust checks face-connected solid cells against the
joints it still rests on. Cut a beam twice and the middle falls. Cut it
once and each half falls too, unless its weight still lies over its own
end. The same rule lets go of a whole beam or a bridge span that lost one
of its supports. The neighbours can still jam it: two spans between the
bank and the tower lean on each other like an arch and only sag. Such a
piece does not expire while it hangs there. Hits only chip it, but cut it
through and the part without a hold falls.
Between objects, a directed graph links parts to their supports. Losing a
contact can break a link. An alternative connected support can carry the
load. A narrow, connected pier can still fail if the weight above it
exceeds the capacity of a damaged layer. In the [bridge regression](https://github.com/sandsaber/Rivenfjord/blob/master/rust/demo/tools/load_check.gd),
a timely repair saves the pier. The same cuts left alone cause the
narrowest overloaded layer to crumble and the capital above it to fall.
The [upright support model](fracture.md#chain-impacts-and-overload)
accounts for off-centre weight and local material strength.

Moving pieces have [convex or compound collision](physics_collision.md#rigid-debris),
gravity, rotation and a finite lifetime. You can cut them again with a
sphere or strike them again with the middle button. Restoring a static wall changes its own field. It does not
recall pieces already in flight.
The pool defaults to 64 bodies and a 90-second lifetime. Impacts require
space for the entire batch. Before a hit the game retires pieces at rest,
the lightest first, until 12 slots are free, so what earlier hits left
does not refuse the next one. An ordinary brush cut can still retire
sleeping or older pieces to make room.

## Leave a bearing intact

![A dark fracture opens along the ledge below the banner. Dust and fragments emerge as the tower starts to lean.](images/shattered/section-detail.webp)

Look below the red banner. A crack grows across the exposed bearing
while the remaining stone carries the load. A repair can clear the
warning. A committed break releases dust and chips towards the opening.
Nearby hard contacts share one sound cue. The preview above is a
slowed crop. The video plays at the original 60 steps per second.

### Compare the fixed camera

![A partial notch leaves a strip of stone supporting the front tower. The strip breaks under load and the tower tips.](images/shattered/section-failure.webp)

Eight partial cuts leave between 33.5% and 44% of the width of the
supports. No launch impulse is applied. Watch the tower with the red
banner, then the bridge. In this run six sections failed under load
and 61 moving pieces were released. The same cuts left all eight
supports standing in the earlier axial compression model.

Try a box brush with **B**. Cut into one side of a pier above the
rock and leave a continuous strip on the other side. Press **R** and
left-click the notch to restore it before failure. The surrounding
rock may still support a cut close to the ground.

To reproduce the inputs from `rust/`, use a fresh directory, a graphical
display and the release extension in `demo/bin/`.

```sh
work=$(mktemp -d)
godot --path demo --fixed-fps 60 --resolution 1920x1080 --audio-driver Dummy \
    --script "$PWD/scripts/capture-castle.gd" -- "$work/frames" --high --notches
ffmpeg -framerate 60 -i "$work/frames/%04d.jpg" -c:v libx264 -pix_fmt yuv420p \
    -crf 17 -movflags +faststart "$work/castle.mp4"
```

The capture logs `SECTION` on each failure. The record includes the
source ID, section height, load and direction. Contact timing and the
final arrangement of debris can vary.

## Record the timber comparison

From `rust/`, use a [release build](setup/building.md) installed in
`demo/bin/`, a graphical display, FFmpeg with libx264 and `img2webp`
from the WebP tools. The script runs the real actor strokes in a fresh
test world. It checks the material IDs and the outcome of the load test.

```sh
work=$(mktemp -d)
capture_timber() {
    godot --path demo --fixed-fps 60 --resolution 1600x900 --audio-driver Dummy \
        --script "$PWD/scripts/capture-timber.gd" -- "$@"
}
capture_timber "$work/repair" && capture_timber "$work/overload" &&
bash scripts/encode-timber.sh "$work/repair" "$work/overload" "$work/video"
```

Both runs should print `TIMBER PASS 450`. Each MP4 preserves all 450
frames. Each looping WebP samples the same 7.5 seconds at 20 FPS.
The [castle capture](https://github.com/sandsaber/Rivenfjord/blob/master/rust/scripts/capture-castle.gd)
uses its own camera and 720 frames. Pass `--high --cold` after its output
directory to include preparation after the foundation cuts.

## Record the rockfall

Each column runs the same five stones. The labels track which object
struck which target. Compare the original queue, ranked strikes and
ranked strikes with selected chip collisions disabled.
The [contact report](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/SECONDARY_CONTACTS.md)
also covers the controlled pair test.

Append `--split-debris` alongside `--cascade` to limit direct impacts
to five editable pieces each. The four hits displace the same amount of
material in both modes. Watch how different pieces hit nearby walls.
The [debris report](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/SPLIT_DEBRIS.md)
includes the repeats and missed motion checks.

The scheduled rows hold the original colliders until the selected tick.
The four direct swaps line up when each impact gets its own target.
Secondary damage can still differ. The [timing report](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/PUBLICATION_REPLAY.md)
covers the cost and missed deadlines.

Each device simulates its own castle. Watch the spire with and without
the fifth stone, then compare one and four voxel workers. The last graph
uses a separate native Jolt replay. The [measurements and instructions](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/PHYSICS_REPLAY.md)
explain why the displacement at the end can miss a large excursion.

The [capture script](https://github.com/sandsaber/Rivenfjord/blob/master/rust/scripts/capture-rockfall.gd)
loads the playable world with a separate test save. It gives each stone
an initial position and velocity. Jolt supplies the contact point and the
struck object. A hit on a static actor starts a rough capsule fracture
along the inward contact direction. The stone stays in the simulation.

The default recording isolates the initial contacts. Its impulse budget
comes from the stone's mass and change in velocity. Append `-- --cascade`
to the Godot command below to use the normal closing speed, material
profiles, compression checks and two generations of secondary impacts.
The cascade recording allows 128 bodies so the earlier pieces can stay
in view. Normal play enables both secondary impacts and overload with
the usual limit of 64.

The actor prepares the changed tiles and rigid bodies together. Each
direct hit logs its sample count before the fracture and checks the sum
of the remaining field and the bodies visible at handoff. Dust and small
cosmetic chips are separate. Both recordings used the older solid towers and produced the same four
direct transfers. New worlds use different amounts of stone.

| Hit | Before | Still attached | Transferred | Bodies at handoff |
| --- | ---: | ---: | ---: | ---: |
| Window wall | 6,072 | 5,219 | 853 | 7 |
| Beacon tower | 12,640 | 1,924 | 10,716 | 12 |
| Curtain foundation | 25,296 | 15,607 | 9,689 | 12 |
| Raven tower | 12,640 | 65 | 12,575 | 13 |
| **Total** | **56,648** | **22,815** | **33,833** | **44** |

Of those 44 bodies, 39 came from the contact regions and five from
sections that lost support within the hit objects. Seven more parts
detached in subsequent support waves in the original comparison.
Whole sections can retain their
original mesh. Shutters, trim and flags follow the nearest remaining
attachment points. Fracture radius, splitting planes and the distribution
of impulse between pieces are gameplay approximations.

In the original comparison, the four contacts occurred on frames 99, 171, 239
and 290. The old surfaces held until frames 104, 178, 246 and 297, when
the new walls and their debris became visible together. The fifth contact
on frame 362 moved the loose spire without creating another hole.
The frame numbers describe this recording. Interactive latency requires
a separate measurement.

In the cascade recording, the first piece from Beacon hit the adjacent
wall on frame 182. At frame 453, the fallen spire struck the bridge
railing. The [event log](measurements/cascade.csv) records the source,
target, generation, sample counts and body count at each handoff.

| Cause | Releases | Occupied samples transferred | Moving bodies |
| --- | ---: | ---: | ---: |
| Stone against static masonry | 4 | 33,833 | 44 |
| Structural support lost | 7 | 16,039 | 7 |
| Debris against other structures | 20 | 1,095 | 39 |
| **Total** | **31** | **50,967** | **90** |

Of the 20 secondary releases, 14 came from the first generation and six
from the second. No body expired or was evicted. The fifth stone made
contact with the already moving roof and produced no new voxel release.
These counts belong to the recorded run. Different contact orders can
change the result.

From `rust/`, use the Jolt demo archive and a fresh data folder on Linux.
The recording takes one image per physics tick. Allow space for 516 PNGs.
Omit the last two arguments on the Godot line for the original comparison.

```sh
python3 scripts/package-fjord.py --jolt
work=$(mktemp -d)
unzip -q target/packages/Rivenfjord-linux-x86_64-jolt.zip -d "$work"
XDG_DATA_HOME="$work/data" bash "$work/Rivenfjord/start.sh" \
    --resolution 1280x720 --fixed-fps 60 --script res://tools/rockfall.gd -- --cascade
bash scripts/encode-rockfall.sh "$work/data/godot/app_userdata/Rivenfjord/rockfall" "$work/video"
```

For a contact and motion check without saving frames, add `--headless`
to the Godot invocation and skip encoding. Require `ROCKFALL PASS` and
a clean exit. The packaged Jolt check runs both variants headlessly.
The published clips used Godot 4.8, Jolt and the llvmpipe software Vulkan
renderer. Each of the 516 frames corresponds to one simulation step.
Scheduling and contact order can change the final pile. The playback
rate is independent of [uncapped performance measurements](performance.md).

## Leave and return

Fly more than 435 metres from the district centre to unload the editable
actors and bodies. Come back within 350 metres to restore them. The gap
prevents rapid reloads at the boundary. The original source meshes remain
cached. Motion and lifetime pause while the district is unloaded.

The [normal save directory](demo.md#saves-and-repeatable-checks) remains
the same. Existing version 1 cabin and terrain metadata starts with an
intact district. Version 2 adds a checksummed district record with compressed
changes and fragment poses and velocities. The object deltas inside
that record now use `RVD2` to preserve heat, moisture, damage and the
material manifest. The new reader accepts `RVD1`. Back up your save
before upgrading if you need to open the world in an older build.
Wait for writes to complete before copying it.

![A side view of the cliff-top bridge](images/shattered/cliff.webp)
