# Stage 11.3 · Removing building supports

## Player input

Start from the [castle setup](LIVE_CASTLE.md). Run the following in
`rust/` with the extracted fixture and a fresh world directory.

```sh
voxel-jolt/target/release/castle_server play-rooms "$fixture/ready.json" "$fixture/restart.visual.json" "$world" 42821
```

Connect two or three clients with `--town=rooms` and omit `--auto-cut`.
Drag the top bar to choose a view. Tap or click a ground-floor wall.
The client tests the ray against the four wall boxes in each house's
local coordinates and requests the nearest remaining bearing. The
server checks the epoch, sequence, lot, wall and requested tick. A
house already broken by a tower cannot enter this experiment.

## Physics

The [room implementation](../voxel-jolt/src/town/rooms.rs) supports the
126 house sites. It replaces a house proxy on the first cut. Each cut
releases one ground wall with a 4 m/s outward velocity and a 1.5 rad/s
rotation. The collider has 6.5 cm of vertical clearance at each end.
Flush boxes wedged between the ceiling and deck in the first test.
Removed walls remain real Jolt objects.

Any surviving bearing holds the upper storeys. When the fourth wall
goes, gravity acts on the floor, walls and roof. The connected mode
uses a single hollow compound with the sum of the panel masses. Its
pose uses the building origin. The control gives each part its own
body. Neither mode kicks the upper floor. Three-storey buildings
release the two upper storeys together. The test models a support
connection as present or absent. It does not compute wall capacity,
fatigue, room furnishing or individual joist damage.

A four-bit mask records attached walls. The server persists the mask,
pending inputs and body motion in format 12. Packed12 uses source 254
for these buildings and sends one pose for the connected upper storeys.
Client meshes share that transform. Earlier modes keep their codecs.

## Three-client recording

| Server tick | Client | Wall removed at house 117 | Walls left |
|---|---|---|---:|
| 450 | Galaxy A16 | Front | 3 |
| 504 | Galaxy S26 Ultra | Side | 2 |
| 564 | Mac | Back | 1 |
| 630 | Mac | Opposite side | 0 |

All 261 states matched across three clients in each recording. The last
world hashes were `ba7c4112` for loose pieces and `d836a48f` for the
compound. The two-storey house used seven upper bodies in the control
and one in the connected run. The separate roof slopes flattened on
landing. The connected room retained its shape and dropped 2.55 m.

| Device | Loose FPS | Room FPS | Room p95 / p99 ms | Frames over 25 ms |
|---|---:|---:|---:|---:|
| Mac, capped at 60 | 60.0 | 60.0 | 16.94 / 17.43 | 0 of 791 |
| Galaxy A16, low | 57.4 | 56.8 | 22.91 / 29.04 | 11 of 749 |
| Galaxy S26 Ultra, high | 115.9 | 119.3 | 8.55 / 9.48 | 0 of 1,573 |

One uncaptured timing run per mode cannot establish an FPS improvement.
Server physics p99 was 1.745 ms for the control and 1.797 ms for the
compound. The last cut took 11.31 ms including 10.59 ms for a required
save in the compound run. Frame bytes per peer fell from 762,211 to
751,003. Both modes peaked at seven hot lots and five live houses.

## Checks

```sh
cargo test --locked --release --manifest-path voxel-jolt/Cargo.toml
godot --headless --path demo --script res://tools/town_check.gd
python3 scripts/physics/check_rooms.py "$fixture"
```

The loopback check advances the last cut to 582 to put the periodic
save at 600 in mid-air. It kills and reloads at 564 and 600, compares
both first restored packets byte for byte and joins late at 573 and 630.
The room held until the last release and fell 0.463 m by the second
save. Unit tests vary the final bearing on two- and three-storey
houses and compare masses. The Godot test checks rotated selection,
the remaining wall mask, mesh bounds and rollback.

For the comparison export both Android clients with `android_client.py`,
`--town rooms --trio --auto-cut` and the matching peer. Use
`measure_frames.py` with `--variant drift --town rooms`, `--device` and
`--ultra`. Add `--loose` for the control. For video add `--record` at
export and measurement. Run
`python3 scripts/physics/repeat_movie.py --rooms loose rooms comparison.mp4`.
The film aligns the runs at the first Mac frame reporting the last
release, preserving each phone's capture delay. The fall plays at
quarter speed. Store footage and logs locally.
