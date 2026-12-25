# Stage 9.6 · Excavation, glass and flooding

The two [test scenes](../demo/tools/sluice.gd) exercise a rock held by
editable terrain and a glass window between a reservoir and a cellar.
The rock fell only after the second excavation. The first hole in the
pane stayed dry. The second admitted 25.115341 m³ in 260 simulation steps.

[Inspect the eight traces](benchmarks/sluice-96/traces.zip).

[Stage 10](LIVE_FLOOD.md) uses this model in a separate multiplayer
scene where the castle server controls the opening and both basins.

## Excavation

The [boulder actor](../demo/addons/rivenfjord/boulder.gd) tracks an
authored stone spanning the x = 16 terrain block boundary. It uses
the [terrain contact snapshot](../voxel-core/src/destruction/ground.rs)
to count solid cells with an embedded centre or corner. It waits for
the finest terrain data and a matching collider before making a decision.
A rock placed in air never arms. A previously embedded rock needs zero
remaining contacts and a free debris slot to release.

| Tick | Embedded cells | Result on both devices |
|---:|---:|---|
| 0 | 765 | Intact rock |
| 38 | 337 | A side cut at tick 36 left the rock attached |
| 98 | 0 | The cut at tick 96 released one rigid body |
| 242 | 0 | Reload restored the cut bed and moving body |

The test overwrites part of the cut bed before pasting the saved 16³ SDF
region back and comparing the bytes. A ray then clears the old position
and hits the body below. The source retained zero solid samples and
the body owned all 8,918. The recorded centres ended 6.1 mm apart. Their
largest separation at a matching tick was 16.7 mm. This test releases a
distinct destructible object embedded in the terrain. Arbitrary islands
carved entirely from terrain still use the existing terrain tools.

## Pane and water

A seeded [glass impact](../voxel-core/src/destruction/impact.rs) divides
thin glass into radial sectors around the contact. If a sector falls
below the minimum shard size, the ordinary oblique split applies. The
test pool lets shards collide with the room and cargo. It excludes
sibling shards and the pane to avoid trapping overlapping convex hulls.

| Tick | Observation |
|---:|---|
| 16 | A 4.5 J impact leaves the pane intact. |
| 44 | The upper opening measures 0.453125 m². Six pieces separate above the waterline. |
| 100 | A lower impact raises the total opening to 3.109375 m². Nine more pieces separate. |
| 206 | Save and reload with 12.396488 m³ in the cellar. |
| 359 | The cellar holds 25.115341 m³ at a depth of 1.046 m. The crate has risen 0.686 m. |

The window retained 8,943 of its 11,424 solid samples. The 15 pieces
owned the remaining 2,481. Material IDs, mass, per-piece delta hashes
and collision ray results survived the reload.

The [flow calculation](../voxel-core/src/destruction/flood.rs) scans
the pane after a change. A column must contain original glass and now
be open all the way through local Z. Each horizontal strip contributes
its submerged area times `0.62 × sqrt(2 × 9.81 × pressure head)`.
Transfer stops at the lowest sill or equal levels, whichever comes
first. Both accounts use the same signed integer transfer in millilitres.

The [gate](../demo/addons/rivenfjord/flood_gate.gd) starts with 81.6 m³
over 32 m² and a dry 24 m² cellar on a common floor. The crate receives
lift from the submerged part of its box and vertical drag. The surface,
jet and spray visualize the flow. The ledger ignores airborne droplets
and the small volume displaced by cargo. Each basin has one level. A
second barrier behind the window or disconnected pockets would require
an additional connectivity test.

Before replacing the pane and water state from disk, the old gate
calculates the remaining 154 transfers using the original geometry.
The restored gate matches every transfer. The [core tests](../voxel-core/tests/destruction_flood.rs)
cover blind cuts, repair, reverse flow, a large time step, radial shard
geometry and archive round trips. The [trace tests](../scripts/tests/test_sluice.py)
reject early release, stale collision, lost water and an incorrect
checkpoint balance.

## Scope and reproduction

On 22 December 2026 each device ran both cases twice, once with capture.
The Mac M5 Pro used Godot 4.8 with Metal and headless repeats. The Galaxy
A16 SM-A166B used Godot 4.7.1 with Vulkan. Both ran local Jolt at 60 Hz
from `77692bf30` with these changes. The video pairs real frames every
other tick. The two water volumes, transfers, opening area and crate
height matched on all 360 ticks across the four cellar runs.

These opt-in experiments restore objects in the same process using a
local checkpoint. Server ownership, multiplayer replication and district
save migration remain open. The standalone server is unchanged.

Run from `rust/` with the [Android capture setup](PHYSICS_REPLAY.md#reproduce-from-rust),
fresh release libraries, Pillow, FFmpeg and a test phone without
`org.rivenfjord.probe96`.

```sh
cargo test --locked -p voxel-core --test destruction_flood
bash demo/start.sh --headless --fixed-fps 60 --script res://tools/ground_contact_check.gd
bash demo/start.sh --fixed-fps 60 res://tools/sluice.tscn
bash demo/start.sh --fixed-fps 60 res://tools/sluice.tscn -- --cellar
python3 -m unittest discover -s scripts/tests -p test_sluice.py
out=$(mktemp -d)
python3 scripts/physics/sluice.py "$out/Mac" --film
python3 scripts/physics/sluice.py "$out/repeat-Mac"
python3 scripts/physics/sluice.py "$out/probe.apk" --export --godot "$GODOT_ANDROID"
adb -s "$ANDROID_SERIAL" install "$out/probe.apk"
adb -s "$ANDROID_SERIAL" reverse --no-rebind tcp:42910 tcp:42910
python3 scripts/physics/sluice.py "$out/A16" --device "$ANDROID_SERIAL" --film
python3 scripts/physics/sluice.py "$out/repeat-A16" --device "$ANDROID_SERIAL"
adb -s "$ANDROID_SERIAL" reverse --remove tcp:42910
adb -s "$ANDROID_SERIAL" uninstall org.rivenfjord.probe96
python3 scripts/physics/sluice_movie.py "$out" "$out/comparison.mp4"
```
