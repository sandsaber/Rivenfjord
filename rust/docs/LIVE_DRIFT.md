# Stage 10.2 · Floating cargo and falling masonry

[Inspect both runs](benchmarks/drift-102/runs.zip). The archive contains
client logs, server receipts, frame statistics and capture timestamps.

## What moved

On 22 December 2026 three clients shared one Jolt server on an M5 Pro.
The A16 started the collapse and detached the Salt gallery. The Mac
broke the upper pane and the A16 opened the middle breach. The S26 Ultra
split the east wall from its footing. That released a timber beam and
two masonry blocks into a room holding a crate, a chest and a loose board.

In the recorded run the wall separated on step 440. All three clients
acknowledged all 261 snapshots, including the final checksum `61b32a4b`.
Each received 506,169 bytes of snapshot messages. The measurements below
use the centres of the server bodies. Horizontal distance is the straight
line between the first and last positions, ignoring height.

| Item | Horizontal displacement | Final height above floor |
|---|---:|---:|
| Crate | 1.677 m | 1.395 m |
| Chest | 1.509 m | 1.234 m |
| Board | 2.626 m | 1.215 m |
| Beam | 3.963 m | 1.206 m |
| Stone | 1.019 m | 0.220 m |
| Brick | 0.827 m | 0.180 m |

At tick 780 the cellar held 28.458835 m³ of water. The objects displaced
another 1.020230 m³. Over the 24 m² floor, displacement raised the surface
by 4.25 cm to 1.228 m. The two basins still held 81.6 m³ of liquid.

The video pairs 427 Mac, 180 A16 and 372 S26 Ultra viewport images by
arrival time on the Mac. Each panel shows the last accepted server tick.
The chart follows the latest tick common to the three panels. Across
394 samples at 30 Hz the spread between the earliest and latest ticks
was 6 at the median, 9 at p95 and 12 at maximum. This includes rendering,
JPEG encoding and USB transfer. Compare checksums at equal ticks.

[Stage 10.3](LIVE_GRAPHICS.md) changes the live graphics defaults. To use
the original rendering settings with the current Android exporter, add
`--profile low --reference-room` to both APK builds.

## Rendering without capture

A separate 13-second run measured intervals between completed draws.
Both Android clients used Godot 4.7.1, Vulkan, the same low profile and
the same viewport configuration. Both reported a 2340 × 1080 display.
The Mac ran Godot 4.8 on Metal at 1280 × 720, high profile, capped at
60 FPS. Both runs used automated input. Command arrival varied slightly
between runs. All 783 receipts matched within each run.

| Client | Mean FPS | Median frame | p95 | Longest frame |
|---|---:|---:|---:|---:|
| Mac M5 Pro | 60.0 | 16.67 ms | 17.13 ms | 18.51 ms |
| Galaxy A16 · Mali-G68 | 41.0 | 22.34 ms | 33.67 ms | 42.56 ms |
| Galaxy S26 Ultra · Adreno 840 | 119.5 | 8.33 ms | 8.57 ms | 15.62 ms |

This short test measures client rendering with the server running on
the Mac. It does not measure sustained thermal performance or the cost
of hosting physics on a phone. Network snapshots still arrive at 20 Hz.

## Authority and limits

The [room solver](../voxel-jolt/src/bin/castle_server/drift.rs) runs
a small single-threaded Jolt world at the same 60 Hz as the castle. The
foundation separates the two collision spaces. Only the three authored
pieces fall into the room when the wall breaks. The other three objects
start on the floor. All six can translate, rotate and collide.

The server applies Jolt buoyancy and drag to each submerged box. The
current spreads out from the sill in proportion to total inflow and
weakens toward the front wall. It is an approximation. Debris cannot
plug a hole or redirect individual jets. Clients draw the splashes and
ripples. The [three breaches](LIVE_BREACHES.md) still control inflow.

A 4 × 4 grid of columns along each box's most vertical axis estimates
submerged volume. Three passes update the waterline from liquid plus
displaced volume. The next step uses that level for back pressure.
Inflow stops at equal pressure. Water cannot return to the reservoir.

The opt-in `packed5` codec extends the 36-byte pane header with a
little-endian u32 displacement in ml and six poses in the table order.
Each pose has three f32 coordinates in room metres and an XYZW quaternion.
The 208-byte header, reconstructed mask and exterior body records share
one checksum. A rejected snapshot leaves the previous baseline intact.

Format 5 saves include the six poses and displacement. The server
replays the isolated room from the opening ticks to recover velocity
and contact state. A mismatch rejects that slot. This depends on the
same physics build and has been verified locally. In the crash check
a third peer joined at 90. We stopped the process at 180 and restored
from 150. All 11 sampled cellar records matched through 180. The
exterior castle can still diverge after a restart.

## Play and reproduce from rust/

Use the [stage 10 setup](LIVE_FLOOD.md#play-from-rust) with fresh world
and output directories. For manual play replace `play-flood` with
`play-drift`, `--flood` with `--drift` and the package with
`org.rivenfjord.castle.drift102`. Two clients suffice. The
[glass and wall controls](LIVE_BREACHES.md#play-and-reproduce-from-rust)
are unchanged. Keep this unauthenticated fixture on loopback.

For the three-device run, build both extensions, import the desktop demo
and unpack the fixture as in stage 10. Set `A16` and `S26` to the two
ADB serials. Use unlocked test phones without the drift package, a
matching Android export template and free ports 42821–42824. Use Python
3.14, Pillow and FFmpeg. Set `RV_FONT` and `RV_BOLD` outside macOS.

```sh
cargo build --locked --release --manifest-path voxel-jolt/Cargo.toml --bin castle_server
cargo test --locked --release --manifest-path voxel-jolt/Cargo.toml
python3 scripts/physics/check_flood.py "$out"
godot --headless --path demo --script res://tools/castle_replica_check.gd

for phone in "$A16" "$S26"; do
    adb -s "$phone" reverse --no-rebind tcp:42821 tcp:42821
done
adb -s "$A16" reverse --no-rebind tcp:42822 tcp:42822
adb -s "$S26" reverse --no-rebind tcp:42824 tcp:42824

run_drift_session() {
    local run="$1"
    shift
    for peer in A16 S26; do
        python3 scripts/physics/android_client.py "$out/restart.visual.json" "$out/$run-$peer.apk" \
            --godot "$GODOT_ANDROID" --drift --trio --peer "$peer" --auto-cut "$@" || return 1
    done
    adb -s "$A16" install -r "$out/$run-A16.apk" || return 1
    adb -s "$S26" install -r "$out/$run-S26.apk" || return 1
    python3 scripts/physics/measure_frames.py "$out" "$out/$run" \
        --device "$A16" --ultra "$S26" --variant drift "$@"
}
run_drift_session bench
run_drift_session session --record
python3 scripts/physics/drift_movie.py "$out/session" "$out/drift.mp4"

adb -s "$A16" reverse --remove tcp:42822
adb -s "$S26" reverse --remove tcp:42824
for phone in "$A16" "$S26"; do
    adb -s "$phone" reverse --remove tcp:42821
    adb -s "$phone" uninstall org.rivenfjord.castle.drift102
done
```

To audit the saved runs without a phone or image libraries, run
`python3 -m unittest discover -s scripts/tests -p test_drift_session.py`.
