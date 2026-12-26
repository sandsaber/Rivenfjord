# Stage 6.1 · Furnished interiors

[Plan](DESTRUCTION_PLAN.md)

![A writing desk in Watch](../../doc/source/images/shattered/writing-desk.jpg)

## Walk and break things

Run `bash demo/start.sh -- --interiors` from `rust/`. This opens a separate
persistent world. Omitting the flag opens the usual save. A new world in
either location starts with these rooms.

| Movie time | Location | Interaction |
| --- | --- | --- |
| 0 s | Forest cabin | Walk up the sloped porch. Cut a flower, the table or a wall. |
| 7.3 s | Fortress | Look for the two open parapets and three copper spires. |
| 10 s | Great hall | Follow the runner between the tables. The masonry arch carries the flue. |
| 13.7 s | Watch | Walk in from the court and middle-click the desk. |
| 22.2 s | Watch to Crown | Climb both flights and follow the west wall to the raised entrance. |
| 29.5 s | Raven | Look behind the stairs for the bunk, then cut through the north wall from outside. |
| 36.8 s | Raven | Sever the lower stairs and the bearing wall together. Watch the roof fall. |

The five rooms have 0.75 m stone walls on solid plinths. The plinths
meet the terrain at the twelve corners of their footprint. Crown retains
its buried footing with a separate pedestal up to the west wall walk.
The high ground there reaches into a room at court level. Raven and
Salt have bunks. Beacon, Watch and Crown have desks and chairs.
Each tower has a chest and a timber gallery with an open stairwell.
A sloping collision surface under the treads lets the player climb
without jumping. The three pointed roofs have hollow copper shells
bearing on timber posts.

The 189 fortress sources and ten yard sources share the district.
A table, seat, chest or bunk is an editable object with its own support
links. Books, flowers, table settings, bedding, rails and rafters follow
their parent fragments as trim. A continuous parapet on each open tower
keeps the normal 64-member pool available for moving furniture. The
cabin has its own voxel grid. Even the bouquet can be cut. Removing
the cells under a porch plank retires its ramp collider. The cabin
does not participate in the district's rigid collapse simulation.

The district samples furniture on a 0.1 m grid and everything else on
0.25 m. A desk leg is 0.24 m thick, one sample of the wall grid. In the
[check](../demo/tools/furniture_check.gd) a 0.35 m blow breaks a chair into
at least four parts. On the wall grid it broke into two.

District layouts 1 and 2 retain the meshes used by their saved deltas.
Layout 3 has the meshes of today with its furniture on the wall grid.
New districts use layout 4. Cabin layout 1 keeps the closed door and
the original cell coordinates. Cabin layout 2 adds the porch ramp,
open door and furnishings. A build cannot load a district of a newer
layout.

## Checks on 21 December 2026

The release extension was built from `1c0da5619` with demo changes in
the working tree. Godot 4.8 on Apple M5 Pro ran both Jolt and Godot
Physics. The fixed-step fixtures checked the five climbs, hollow voxel
fields, a desk cut and a masonry breach through restore, the seeded
tower failure order, ground edits, prior layouts, contacts and handoff.
These are single observations of the final layout, not frame benchmarks.

| Backend | Supports cut | Moving members | Largest first step (m) | Largest rise (m) |
| --- | ---: | ---: | ---: | ---: |
| Jolt | 1 | 12 | 0.0074 | 0.0000 |
| Jolt | 6 | 36 | 0.0476 | 0.0752 |
| Jolt | 10 | 60 | 0.0805 | 0.2040 |
| Godot Physics | 1 | 12 | 0.0054 | 0.0000 |
| Godot Physics | 6 | 36 | 0.0054 | 0.0579 |
| Godot Physics | 10 | 60 | 0.0054 | 0.0583 |

Both engines passed the normal uncapped checkpoint and world damage
commands. With an extra `--max-fps 60`, the checkpoint probe could
submit an additional stroke. In the capped Godot Physics yard run the
watered post also lost material, and the drop did not always cut the
ground. These failures reproduced with the previous demo at `1c0da5619`.
They remain open. The Android and Linux packages were not tested.

## Reproduce

From `rust/` with the current release extension in `demo/bin`, run the
following checks. The cabin fixture includes an isolated lawn. The
fortress walk streams the real coast beneath the authored meshes.

```sh
godot --headless --path demo --fixed-fps 60 --script res://fortress/check.gd
godot --headless --path demo --fixed-fps 60 --script res://tools/cabin_interior_check.gd
godot --headless --path demo --fixed-fps 60 --script res://tools/tower_interior_check.gd
godot --headless --path demo --fixed-fps 60 --script res://tools/ground_contact_check.gd
godot --headless --path demo --script res://tools/checkpoint_check.gd
godot --headless --path demo --script res://tools/world_damage_check.gd
```

The [recording](../scripts/capture-interiors.gd) uses scripted camera
positions and the live world. It strikes the desk and cuts the wall
through the game tools. The last shot issues two box cuts directly
on the stair and wall actors. The physics solver moves the pieces.
To record the 2,520 frames and synchronized audio with a display, run

```sh
work=$(mktemp -d)
godot --path demo --fixed-fps 60 --resolution 1920x1080 \
    --write-movie "$work/tour.avi" --script "$PWD/scripts/capture-interiors.gd" \
    -- "$work/frames" > "$work/capture.log" 2>&1
bash scripts/encode-castle.sh "$work/frames" "$work/tour.avi" \
    "$work/capture.log" "$work/interiors.mp4"
```
