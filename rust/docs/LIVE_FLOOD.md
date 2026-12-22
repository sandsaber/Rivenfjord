# Stage 10 · Castle breach and cellar flooding

[Inspect the logs, timestamps and receipts](benchmarks/flood-10/session.zip).

A Mac and a Galaxy A16 played the same castle on 22 December 2026.
One Rust server ran Jolt at 60 Hz. The east wall and its footing started
on one body. Separating them broke the cellar seal. A hit on the tower
alone left the cellar dry. Both cameras can switch between the exterior
and the cellar without changing worlds.

For three independent targets and a falling waterline, see
[stage 10.1](LIVE_BREACHES.md).

## Recorded session

The recording uses scripted inputs through the same command path as
manual play. The A16 ran Godot 4.7.1 on Vulkan over USB reverse forwarding.
The M5 Pro ran Godot 4.8 on Metal and hosted the server.

| Server tick | Accepted action or observation |
|---:|---|
| 0 | A16 started the collapse with 60 parts on 25 bodies. |
| 108 | A16 detached the Salt gallery. |
| 210 | Mac detached the spire. The cellar was still dry. |
| 414 | Mac detached the east wall from its footing. |
| 415 | The first step with separate owners admitted water. |
| 417 | Both clients acknowledged the first wet snapshot, 389,601 ml. |
| 780 | Both saw 28 bodies, 30.602134 m³ in the cellar and 50.997866 m³ upstream. |

Each client acknowledged all 261 snapshots at 20 Hz, including tick zero.
Each received 452,208 bytes of snapshot messages. Neither rejected a frame.
The final state CRC-32C was `72552fa4`. Water reached 1.275 m and the
crate centre reached 1.483 m above the floor.

The recorder logged 429 Mac and 184 A16 viewport images against the
same host monotonic clock. For each of 392 samples at 30 Hz, the film
uses the latest image received from each device. It holds the final pair
for another 1.5 seconds. The panels show each client's last accepted tick.
Rigid poses can interpolate behind that tick. Compare hashes at equal ticks.

The absolute gap between captured ticks was 6 at the median and 9 at
both p95 and maximum (100 and 150 ms). This includes rendering, capture,
encoding and USB transport. Measuring network latency or uncapped frame
rate requires a separate run without recording.

## Authority and limits

The [server](../voxel-jolt/src/bin/castle_server/cellar.rs) checks the
source identities of EastFoot0 and EastWall0. It precomputes one seeded
voxel cut through a 4.25 × 3.5 m pane, checks the solid sample count
and compares the open area of the 68 × 56 mask to the hydraulic strips.
Once the joint breaks, the server advances the [two basins](SLUICE.md)
every physics tick. They share 81,600,000 ml over areas of 32 and 24 m².
A 425 kg crate moves vertically under buoyancy, drag and gravity.

The [castle](CASTLE_EDITS.md) starts with ten prepared support cuts.
Players can break existing joints. Only this one joint opens the pane.
The static foundation collides with rubble as an outer shell. Water
does not route around rubble or push other bodies. The crate has one
degree of freedom. Clients draw the cut, surfaces and spray from server
state. Individual glass fragments are outside the replicated state.

The opt-in `packed3` codec extends [packed2](CASTLE_EDITS.md). The
base64 cellar field starts with seven little-endian u32 values in order.
They hold tick, opening tick (zero when dry), reservoir ml, cellar ml,
last transfer in ml, crate centre height in µm and mask CRC-32C.
Wet keyframes append the 476-byte aperture mask. Deltas reuse it.
The state checksum covers the ownership prefix, reconstructed cellar
including the mask, then all rigid records in slot order.
The [replica](../demo/tools/castle_replica.gd) validates the whole
candidate before replacing any part of the baseline.

Format 3 saves include the opening tick, water state, crate motion and
geometry checksum. Recovery checks ownership and replays the water steps
before accepting a slot. In a separate loopback test a third client joined
at tick 90. We killed the server during flow at 180 and recovered from
150. The next 11 snapshots including both endpoints matched the original
water headers and aperture, reaching 15,266,504 ml again. Rigid contacts
after restart can still vary. Earlier world modes retain their own format.

## Play from rust/

Use the [desktop setup](LIVE_CASTLE.md#reproduce-from-rust) and
[Android prerequisites](LIVE_CASTLE.md#android-and-capture). Build the
arm64 extension, set `GODOT_ANDROID` and export `ANDROID_SERIAL`.
Keep the unauthenticated server on loopback. Reserve ports 42821–42823
and use a test device without the flood package installed.

```sh
out=$(mktemp -d)
tar -xf docs/benchmarks/live-castle/castle.tar.xz -C "$out"
cargo build --locked --release --manifest-path voxel-jolt/Cargo.toml --bin castle_server
server=voxel-jolt/target/release/castle_server
python3 scripts/physics/android_client.py "$out/restart.visual.json" "$out/play.apk" \
    --godot "$GODOT_ANDROID" --flood
adb install "$out/play.apk"
adb reverse --no-rebind tcp:42821 tcp:42821
"$server" play-flood "$out/ready.json" "$out/restart.visual.json" "$out/world" 42821 &
adb shell am start -W -n org.rivenfjord.castle.flood10/com.godot.game.GodotAppLauncher
bash demo/start.sh --resolution 1280x720 --max-fps 60 res://tools/castle_client.tscn \
    -- --visual="$out/restart.visual.json" --peer=Mac --flood
```

Once both players join, tap or press Space to start. Tap a moving part
or use **Hit Salt tower** and **Breach east wall**. Switch views with
Tab or the right button. Space hits the tower outside or the wall inside.
Escape leaves the client. The server runs up to 6½ minutes. To resume an
interrupted session use `"$server" recover-world "$out/world" 42821`.
After play, stop any remaining test processes, remove the 42821 reverse
mapping and uninstall `org.rivenfjord.castle.flood10`.

## Verify and record

With the same fixture, fresh ports and package, run these checks and the
13-second capture. The desktop extension must be current in `demo/bin`.
Use Python 3.14, Pillow and FFmpeg. Set `RV_FONT` and `RV_BOLD` to font
paths if macOS Arial is unavailable.

```sh
cargo test --locked --release --manifest-path voxel-jolt/Cargo.toml
python3 scripts/physics/check_flood.py "$out"
godot --headless --path demo --script res://tools/castle_replica_check.gd
python3 -m unittest discover -s scripts/tests -p test_flood_session.py
python3 scripts/physics/android_client.py "$out/restart.visual.json" "$out/film.apk" \
    --godot "$GODOT_ANDROID" --flood --auto-cut --record
adb install "$out/film.apk"
adb reverse --no-rebind tcp:42821 tcp:42821
adb reverse --no-rebind tcp:42822 tcp:42822
python3 scripts/physics/measure_frames.py "$out" "$out/session" \
    --device "$ANDROID_SERIAL" --variant flood --record
python3 scripts/physics/flood_movie.py "$out/session" "$out/live.mp4"
adb reverse --remove tcp:42821
adb reverse --remove tcp:42822
adb uninstall org.rivenfjord.castle.flood10
```
