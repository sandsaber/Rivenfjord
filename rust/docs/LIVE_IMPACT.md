# Stage 10.5 · The Salt tower hits the harbour

[Inspect the logs, timings and receipts](benchmarks/impact-105/runs.zip).

## What broke

In the recording the A16 started the collapse and split the Salt
gallery at server tick 86. The eaves struck lot 110 at tick 337
(13.38 m/s). The tower wall struck lot 109 at tick 371 (12.05 m/s).
Both houses stood on the westernmost of the three long eastern quays.
Their 24 panels stopped simulating at ticks 547 and 581. Six lots kept
static collision near the fallen tower. The other 120 had no town bodies
at the end. The Mac and both phones acknowledged all 261 snapshots
with identical checksums. The last was `88e7fb8e`.

The film pairs viewport images by arrival time on the Mac. It uses
428 Mac, 189 A16 and 322 S26 Ultra frames. The median spread in the
latest accepted ticks was six ticks (100 ms), p95 nine (150 ms) and
maximum twelve (200 ms). This includes capture and transfer time.
The 2.5× crops follow the impact. Playback slows to half speed around
first contact. The frame-rate numbers come from separate runs.

## Timing · 22 December 2026

| Device | Median FPS | FPS range | Median p95 frame |
|---|---:|---:|---:|
| Mac M5 Pro | 60.0 | 60.0–60.0 | 19.13 ms |
| Galaxy A16 | 45.8 | 36.3–51.0 | 33.17 ms |
| Galaxy S26 Ultra | 117.9 | 113.7–118.7 | 8.61 ms |

Three 13-second sessions ran without viewport capture. The Mac hosted
the server and ran Godot 4.8 on Metal with a 60 FPS cap. The phones
ran Godot 4.7.1 over USB on Vulkan. The A16 used low detail. The Mac
and S26 Ultra used high detail. The A16 varied substantially. These
short samples do not establish thermal stability. The camera route
differs from stage 10.4, so the numbers cannot isolate the cost of
destruction. Across 2,340 server steps the longest measured work
interval including checkpoint waits was 15.52 ms.

The server received the gallery split at tick 84 in one trial and at
85 in the other two. Two houses broke in the first case and four in
each of the others. All three trials peaked at six lots with colliders.
Each client acknowledged the same 261 snapshots within its session.

## Local physics

The [town planner](../demo/tools/harbour_town.gd) places 126 merchant
houses. The [server plan](../voxel-jolt/src/town_sites.json) stores each
lot as five integers in the same order as the client signature. They give
x, y and z in centimetres, yaw in hundredths of a radian and the model
index. The server snaps yaw to quarter turns. The client checks the plan
CRC before accepting any poses. After a layout edit, export the bytes
from `town.plan_bytes()` after building with seed 731 and rerun the town
check. The static [10.4 flyover](LIVE_TOWN.md) still works independently.

The [Jolt adapter](../voxel-jolt/src/town.rs) starts with zero town bodies.
Each tick it compares the rotated compound bounds of castle bodies with
the lots. It includes a margin for motion over one step. A moving host
can activate a deck and an intact shell with two pitched roof faces.
Slow or sleeping hosts retain nearby supports. The server keeps up to
24 lots, prioritizing live ruins and then proximity. A lot outside that
set has no collider. The cap can miss impacts during a larger simultaneous
collapse. This test scans all 126 sites per host.

A new [contact](../voxel-jolt/src/impacts.rs) must exceed both 1.5 m/s
closing speed and 1,000 N·s estimated impulse at a contact point.
The strongest qualifying hit per house wins. The server removes the
shell and releases four walls per storey and two roof slabs into the same
world. The initial kick depends on the contact point and incoming speed.
Jolt handles collisions from there. Up to eight houses can shed panels
at once. At 210 ticks (3.5 s), the server freezes their last poses and
removes the dynamic bodies, even if some are still moving.

This is a coarse fracture model. A house breaks as a unit. Panels can
collide but cannot trigger another house fracture. Markets, landmarks
and boats remain scenery. Decks approximate the supporting ground.
Exterior debris has no water forces. The cellar keeps its separate
[buoyancy simulation](LIVE_DRIFT.md).

## Replication and recovery

`packed6` adds a complete set of damaged lots to the castle and cellar
checksum. The little-endian header holds a u32 tick and three byte counts
for lots with colliders, live ruins and all ruins. Each sorted entry holds
a byte lot ID, a byte panel count, a u32 break tick and seven float32
values per panel (position and xyzw rotation). The client checks the
entire snapshot before changing the scene. The A16 removes a broken
house from both detail bands. Other profiles hide its individual mesh.
Sending frozen poses on every update costs bandwidth as damage grows.

A new break forces a checkpoint before publication. Format 6 stores
the active lot list, impact ticks, source members, poses and velocities.
Recovery recreates native handles and leaves frozen rubble inactive.
The [loopback test](../scripts/physics/check_impact.py) joined at tick
420, killed the process after the tick 450 commit and compared the first
restored town packet byte for byte. Two clients then agreed through
tick 780. This checks the saved boundary and continued motion. It does
not guarantee identical future contacts across separate runs.

## Play and reproduce from rust/

Use the [live setup](LIVE_DRIFT.md#play-and-reproduce-from-rust) with
a fresh fixture and loopback ports. For manual play start `play-impact`
in place of `play-drift`. Pass `--town=impact` to the desktop client and
`--town impact` to the Android exporter. With two or more players, press
Space or tap to start, then hit the Salt tower as it leans. The camera
follows the strike. Drag the top bar or use the arrow keys to change
viewpoint. Tab still switches to the cellar.

For the comparison use the [town runner](LIVE_TOWN.md#play-and-reproduce-from-rust)
with both phones connected. After defining `run_town`, run these commands
and follow the stage 10.2 device cleanup instructions.

```sh
cargo test --locked --release --manifest-path voxel-jolt/Cargo.toml
cargo build --locked --release --manifest-path voxel-jolt/Cargo.toml --bin castle_server
godot --headless --path demo --script res://tools/town_check.gd
python3 scripts/physics/check_impact.py "$out"
for index in 1 2 3; do run_town impact "bench$index" || break; done
run_town impact session --record
python3 scripts/physics/graphics_movie.py --impact "$out" "$out/impact.mp4"
python3 -m unittest discover -s scripts/tests -p test_impact_session.py
```
