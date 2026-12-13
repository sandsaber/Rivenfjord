# Shattered Coast

![The towers and sea gate above the fjord](images/shattered/panorama.webp)

Walk from a cave to the upper court, cut through a wall and take a pier out
of the bridge. The 175 structural pieces start as ordinary meshes. The first
edit turns the target into a voxel field. The rest of the fortress can keep
its original geometry.

## Find the fortress

[Launch the Linux demo](demo.md#launch-on-linux). You can fly between the
landmarks or use the number keys. The field guide and the on-screen
controls are in Russian.

| Key | Destination | What to try |
| --- | --- | --- |
| **3** | Crystal cave | Follow the passage towards daylight. Climb the wooden stairs through the skylight to the bridge. |
| **5** | North overlook | Inspect the wall panels, buttresses and tower foundations. |
| **6** | Causeway | Walk across the arches into the court. Fly below the deck to inspect the supports. |
| **7** | Great hall | Enter the timber hall and look for the fireplace and windows. |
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
| **C** | Select stone, wood, brick, concrete, metal or glass for construction. |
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

## Watch a structure lose support

![Five stones hit the fortress. Masonry breaks away and the last stone strikes a falling roof.](images/shattered/collapse.webp)

[Play the chain reaction](images/shattered/cascade.mp4) or
[compare the original five hits](images/shattered/rockfall.mp4). Watch the
trim around the first window. The stones around it break away, carrying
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

| Before foundation cuts | After the fall begins |
| --- | --- |
| ![The intact curtain and bridge](images/shattered/intact.webp) | ![The towers and span drop away from the curtain](images/shattered/fallen.webp) |

Within each object, Rust checks face-connected solid cells against anchors.
Between objects, a directed graph links parts to their supports. Losing a
contact can break a link. An alternative connected support can carry the
load. A narrow, connected pier can still fail if the weight above it
exceeds the capacity of a damaged layer. In the [bridge regression](https://github.com/sandsaber/Rivenfjord/blob/master/rust/demo/tools/load_check.gd),
a timely repair saves the pier. The same cuts left alone cause the
narrowest overloaded layer to crumble and the capital above it to fall.
This [upright support model](fracture.md#chain-impacts-and-overload)
omits bending and fatigue.

Moving pieces have [convex or compound collision](physics_collision.md#rigid-debris),
gravity, rotation and a finite lifetime. You can cut them again with a
sphere. Restoring a static wall changes its own field. It does not
recall pieces already in flight.
The pool defaults to 64 bodies and a 90-second lifetime. Impacts require
space for the entire batch. An ordinary brush cut can still retire
sleeping or older pieces to make room.

## Record the rockfall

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
cosmetic chips are separate. Both recordings produced the same four
direct transfers.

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
changes and fragment poses and velocities. Use a copy of your save to test
large collapses. Wait for writes to complete before copying it.

![A side view of the cliff-top bridge](images/shattered/cliff.webp)
