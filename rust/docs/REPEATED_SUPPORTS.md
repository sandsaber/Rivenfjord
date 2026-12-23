# Stage 11.2 · Repeated cuts under harbour debris

The three long quays have eleven house bays. Each bay has two removable
5.5 × 8 m sections. The market, piles, bridges and intact houses stay
outside this experiment. Once a house breaks, a player can tap either
half beneath the rubble. Both halves can go in either order. The server
owns the cut and the resulting motion.

## Try it

From `rust/`, follow the [castle setup](LIVE_CASTLE.md) and build
`castle_server` in release mode. Use a fresh directory for each world.

```sh
voxel-jolt/target/release/castle_server play-repeat "$fixture/ready.json" "$fixture/restart.visual.json" "$world" 42821
```

Connect two clients with `--town=repeat` and omit `--auto-cut`. Start the
collapse and hit the Salt tower. Drag the top bar to view a damaged bay,
then tap its west or east half. The pick uses a ray against the deck
plane so the player can select a support underneath a wall. Debris can
remain balanced on the surviving half.

## Authority and recovery

The [cut queue](../voxel-jolt/src/town/support.rs) accepts one command per
physical section. A command names the lot and side and carries the current
server epoch and a per-peer sequence. Normal input runs on the next step.
The comparison clients also request specific future ticks. At equal ticks
the server applies cuts in lot and side order. The 24 hot and eight live
lot limits still apply. The server retries a blocked cut as a unit.
It never recreates a removed half when a lot returns.

The server searches the resting panels across all ruins, including cold
lots. World bounds reject distant candidates. A separating-axis test
checks the oriented boxes before following a connection, with 6 cm contact
tolerance. This approximates a support network. Moving panels continue
under Jolt. Water in the open harbour remains visual.

Format 11 persists queued and applied cuts. A save barrier covers both
acceptance and application. Packed11 adds a two-bit mask to the existing
bearing byte. The previous wake route retains its original packet format.
A live client rejects a mask that rolls back. Recovery starts from the new
snapshot and can restore either half.

## Three-client recording

| Tick | Requesting client | Section | Sleeping panels reactivated |
|---|---|---|---:|
| 624 | Galaxy A16 | West of 110 | 3 |
| 681 | Galaxy S26 Ultra | East of 113 | 1 |
| 720 | Mac | West of 113 | 0 |

All three clients acknowledged the same 261 states in each run, including
the control with fixed debris. Town hashes matched across the two recordings
through the first cut. The final town hashes were `06bede4e` and `af0d972d`.
The last cut removed support under moving debris. In a separate Jolt test,
the same wall woke on the first cut, settled on the surviving half, left
the active set, then woke and fell on the second cut.

## Timing without capture

| Device | Fixed FPS | Wake FPS | Wake p95 / p99 ms | Wake frames over 25 ms |
|---|---:|---:|---:|---:|
| Mac, capped at 60 | 60.0 | 60.0 | 16.93 / 17.37 | 0 of 790 |
| Galaxy A16, low | 53.4 | 52.9 | 22.91 / 32.14 | 21 of 696 |
| Galaxy S26 Ultra, high | 119.5 | 117.2 | 9.05 / 15.40 | 0 of 1,544 |

Each setting had one timing run. The differences include run-to-run
variation. Server physics p99 was 2.888 ms in the control and 1.949 ms
with wake enabled. Required saves took 10.46–10.59 ms on the three cut
ticks with wake enabled. Both trials reached six hot lots and four live
houses. Frame traffic grew from 735,899 to 740,131 bytes per client.

## Checks

```sh
cargo test --locked --release --manifest-path voxel-jolt/Cargo.toml
godot --headless --path demo --script res://tools/town_check.gd
python3 scripts/physics/check_repeat.py "$fixture"
python3 scripts/physics/check_wake.py "$fixture"
python3 scripts/physics/check_district.py "$fixture"
```

The loopback test stops the server after the first cut at 648, compares
the recovered packet byte for byte, applies two queued cuts at 714 and
then sends an immediate cut. A late peer joins at 750. It also checks
duplicates, a stale epoch, a replayed sequence and invalid targets.

For the comparison export both Android clients with `android_client.py`,
`--town repeat --trio --auto-cut` and the matching peer. Run
`measure_frames.py` with `--variant drift --town repeat`, `--device` and
`--ultra`. Add `--fixed-support` for the control. For video add `--record`
at export and measurement. Run
`python3 scripts/physics/repeat_movie.py control repeat comparison.mp4`.
The film aligns the runs at the first cut on the Mac and retains each
phone's arrival delay. Playback slows to quarter speed for the cuts.
Keep raw logs, builds and footage local.
