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
| **8** | North wall | Try both meshers on the stone between the windows. |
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

![The first rock opens a window-sized hole. Three more strikes release parts of the north curtain and towers.](images/shattered/collapse.webp)

[Play the full 60 FPS MP4](images/shattered/rockfall.mp4). The first rock
opens a hole in the curtain wall. The other three hits damage the two
towers and the masonry below the windows. The clip uses Jolt Physics.
The animated preview blends the end back into the opening over 0.4 seconds.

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
load. This model simulates disconnection and rigid motion. It does not
estimate stress, fatigue or the breaking strength of a beam.

Moving pieces have compound collision shapes, gravity, rotation and a
finite lifetime. You can cut them again with a sphere. Restoring a static
wall changes its own field. It does not recall pieces already in flight.
The pool defaults to 64 bodies and a 90-second lifetime. When full, it
retires sleeping or older pieces to make room. A limited number of boxes
can bridge small holes in a moving piece.

## Record the rockfall

The [capture script](https://github.com/sandsaber/Rivenfjord/blob/master/rust/scripts/capture-rockfall.gd)
loads the existing world in an isolated test session. Its four rocks
start at different edges of the camera view. Godot integrates their
motion and reports the first contact. The script sends a capsule cut
into the struck actor from that point. Larger rocks get wider brushes.
Dust and stone chips mark the impact while the mesh rebuilds.

The example passes part of the rock's momentum to newly released pieces
near the contact. Intact pieces use their original meshes and decorations
on the moving bodies. Directly damaged pieces use rebuilt surfaces.
The brush sizes and impulse limits are gameplay choices. The script
does not prescribe which pieces detach or their subsequent paths.

From `rust/`, use the Jolt demo archive and a fresh data folder on Linux.
The recording takes one image per physics tick. Allow space for 516 PNGs.

```sh
python3 scripts/package-fjord.py --jolt
work=$(mktemp -d)
unzip -q target/packages/Rivenfjord-linux-x86_64-jolt.zip -d "$work"
XDG_DATA_HOME="$work/data" bash "$work/Rivenfjord/start.sh" \
    --resolution 1280x720 --fixed-fps 60 --script "$PWD/scripts/capture-rockfall.gd"
bash scripts/encode-rockfall.sh "$work/data/godot/app_userdata/Rivenfjord/rockfall" "$work/video"
```

For a contact and motion check without saving frames, add `--headless`
to the Godot invocation and skip encoding. Require `ROCKFALL PASS` and
a clean exit. The recorded run released 19 bodies. Scheduling and contact
order can change the final pile. This fixed-step capture is separate from
the [uncapped performance measurements](performance.md).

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
