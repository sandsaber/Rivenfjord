# Stage 10.1 · Three breaches in the cellar window

[Download the logs and capture times](benchmarks/breaches-101/session.zip).

The Mac broke the glass near the waterline. The Galaxy A16 opened a
second hole lower down. The Mac then broke the joint between the east
wall and its footing, opening the lowest hole. As the reservoir drained,
the upper jet disappeared while the other two kept flowing.

For free-moving objects and a waterline that responds to displacement,
see [the three-client session](LIVE_DRIFT.md).

## Shared session · 22 December 2026

One Jolt server on an M5 Pro ran at 60 Hz. Godot 4.8 on Metal and Godot
4.7.1 on the Galaxy A16 SM-A166B over USB each acknowledged 261 snapshots
at 20 Hz. Both received 446,863 bytes of snapshots. No snapshot was
rejected or superseded. The recording uses scripted player commands.
The two clients also agreed on the changes in visible jets.

| First displayed server update | Visible jets | Inflow at that tick | Cellar volume |
|---:|---|---:|---:|
| 267 | Upper | 0.236 m³/s | 0.012 m³ |
| 375 | Upper and middle | 2.492 m³/s | 0.537 m³ |
| 477 | All three | 6.274 m³/s | 4.572 m³ |
| 555 | Middle and lower | 5.187 m³/s | 11.983 m³ |
| 780 | Middle and lower | 2.850 m³/s | 26.834 m³ |

The server applied the hits at ticks 265, 373 and 476. Inflow is the
last physics step's transfer multiplied by 60. The two basins held
81,600,000 ml in total at every sampled tick. The cellar ended at
26,833,916 ml and 1.118 m deep. The crate centre rose from 0.560 to
1.324 m. The final state checksum was `311f782c`.

The recorder paired 428 Mac and 177 A16 viewport images by arrival
time on the Mac. Across 393 samples at 30 Hz, the gap between the latest
accepted ticks had a median of 6 ticks, p95 of 9 and maximum of 12
(100, 150 and 200 ms). This includes capture, encoding and USB transfer.
Compare checksums at equal ticks. The film holds the last pair for 1.5 s.

## Water and damage

The [server](../voxel-jolt/src/bin/castle_server/cellar.rs) precomputes
the eight combinations of three seeded voxel cuts. The centres are
2.60, 1.87 and 1.05 m above the floor. The cuts have different radii.
Each combination has one through-mask and one set of horizontal strips.
The server checks the area against the mask and accounts for every
solid sample removed. Multiple holes on the same row contribute their
combined open width.

Each step the [basin solver](../voxel-core/src/destruction/flood.rs)
uses the wetted height and pressure difference across each strip.
It transfers one integer amount between the 32 m² reservoir and 24 m²
cellar. Water on the cellar side reduces the pressure difference across
submerged strips. The transfer cannot overshoot equilibrium or drain
the source below the lowest open sill.

The [renderer](../demo/tools/cellar_view.gd) measures the three rims
from the received mask. The exposed part of each opening sets the
width and trajectory of a jet. A visible jet needs more than 2 mm of
exposed water. Submerged strips can still pass water. Splash positions,
ripples and the first thin sheet spreading over the floor are visual
effects. Each basin has one physical level. Rubble does not obstruct
flow, the crate moves vertically and each target can break once.

## Replication and recovery

The opt-in `packed4` codec appends the upper and middle opening ticks
to the [stage 10 header](LIVE_FLOOD.md#authority-and-limits). The original
opening field tracks the wall joint. Zero means intact for each target.
A `pierce` command supplies the session epoch, sequence and upper or
middle target. The server rejects stale, duplicate and out-of-range hits.
The wall still uses a generation-checked body split.

A new aperture requires a committed save and a full snapshot even when
the body map stays unchanged. Deltas carry the 36-byte header and reuse
the 476-byte mask. The state checksum covers both. Format 4 saves store
the two extra hit times. Recovery reconstructs the aperture sequence and
checks the water and crate state. The original single-hole mode still
uses format 3 and `packed3`.

In a separate loopback test a third client joined at tick 90. We killed
the server at 180 and restored tick 150. All 11 water records including
the aperture matched through tick 180, ending at 13,792,736 ml. The
single-hole control also passed. The [checks](../scripts/physics/check_flood.py)
compare water after recovery independently of rigid contact ordering.

## Play and reproduce from rust/

Use the [stage 10 setup](LIVE_FLOOD.md#play-from-rust) with a fresh world
directory. Replace `play-flood` with `play-breaches` and `--flood` with
`--breaches` on both the Android export and the desktop client. For
two desktop clients, use distinct peer names and the same visual file.

Tap or press Space once both players join. Select **View cellar** or
press Tab. Use **Hit upper**, **Hit middle** and **Break wall** in any
order, or tap the corresponding height on the glass. The lowest target
requests the east wall split. Both players can act.

For a new [recording](LIVE_FLOOD.md#verify-and-record), change the APK
export flag to `--breaches` and use `--variant breaches --record` with
`measure_frames.py`. The same movie tool checks the paired receipts,
hit order, jet transitions and water balance. To check the archived
session without a phone or Pillow, run the last command alone.

```sh
cargo test --locked --release --manifest-path voxel-jolt/Cargo.toml
cargo build --locked --release --manifest-path voxel-jolt/Cargo.toml --bin castle_server
python3 scripts/physics/check_flood.py "$out"
godot --headless --path demo --script res://tools/castle_replica_check.gd
python3 -m unittest discover -s scripts/tests -p test_flood_session.py
```
