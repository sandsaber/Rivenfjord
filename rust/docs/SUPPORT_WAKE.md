# Stage 11.1 · Removing the quay under a pile

The [10.9 district](LIVE_DISTRICT.md) turns sleeping panels into static
boxes. The [stack test](AFTER_THE_HARBOUR.md) showed why those boxes stay
suspended after an edit. The new route runs the same collapse twice.
At tick 720 the Jolt server removes the 11 × 8 m deck on lot 113. Both
clients hide that bay when their playback clocks reach the update.

## What moved

The control keeps the resting panels fixed. In the wake run the server
recreates panels 0, 2 and 3 as dynamic bodies at their saved poses with
no added impulse. Their centres dropped 4.897 m in the next 60 steps.
The three tracked panels on lot 110 retained their transforms. The quay
water is visual. The cellar buoyancy model does not run in the harbour.

The district hashes in both recordings agreed through tick 720
(`a652a00b`). They first differed at 723. Within each recording the Mac
and Galaxy A16 agreed on all 261 states. The simulation peaked at six
hot lots and four live houses. In a separate loopback test the server
was killed after committing 720. Its first restored town packet matched
byte for byte. The late client joined at 735 and the edit ran only once.

| Separate timing run | Mac FPS | A16 FPS | A16 p95 / p99 ms | Server physics p99 ms | Frame bytes per peer |
|---|---:|---:|---:|---:|---:|
| Fixed | 60.0 | 55.1 | 22.91 / 29.52 | 1.288 | 734,019 |
| Wake | 60.0 | 53.6 | 25.68 / 32.64 | 2.239 | 736,823 |

One timing run per mode cannot isolate the cause of the FPS difference.
The wake tick took 11.33 ms including 10.64 ms for the required save.
The server physics percentiles exclude writes. Extra poses cost 2,804
frame bytes per peer across the full run.

## Scope

The [Rust implementation](../voxel-jolt/src/town/support.rs) finds
resting panels touching the deck plane and follows neighbouring world
bounds across lots. The 6 cm tolerance and axis-aligned bounds are
conservative. A rotated panel can wake unnecessarily. This bounded trial
schedules one removal. Ordinary district play keeps its previous rules.

A cold lot needs no live handle for the search. Hot lots keep static
collision even when all panels sleep. The server defers the entire cut
if the group would exceed 24 hot lots or eight live houses. A group
larger than the budget would remain pending. Tests include a cold stack
from two lots, a full budget and a reload before the first falling step.
Format 10 saves the scheduled edit and its completion. Packed10 uses
bit 6 of the bearing byte for the missing deck. The peer still receives
a complete state on join. The old district uses packed9.

## Reproduce from `rust/`

Use the [district setup](LIVE_DISTRICT.md) with the extracted castle fixture.
Build the server and run the local checks.

```sh
cargo build --locked --release --manifest-path voxel-jolt/Cargo.toml --bin castle_server
cargo test --locked --release --manifest-path voxel-jolt/Cargo.toml
godot --headless --path demo --script res://tools/town_check.gd
python3 scripts/physics/check_wake.py "$fixture"
python3 scripts/physics/check_district.py "$fixture"
```

Export the Android client with `--town wake --auto-cut`. Use
`measure_frames.py` with `--variant drift --town wake`. Add
`--fixed-support` on the control run to select `serve-fixed` instead of
`serve-wake`. For the two recordings add `--record` at export and
measurement. Keep captures local. Run
`python3 scripts/physics/wake_movie.py fixed wake comparison.mp4`.
The film aligns the runs at the first Mac frame reporting the cut and
preserves the A16 arrival times within each run. Playback slows to
quarter speed during the drop.
