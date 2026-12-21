# Live castle splits · stage 8.4

Inspect the [session and client logs](benchmarks/edits-84.json).
Both foreground Godot clients rendered one Rust Jolt session on 21 December
2026. The Mac used Godot 4.8 and Metal. The Galaxy A16 used Godot 4.7.1,
Vulkan and USB port forwarding. The clients sent scripted hit requests.
The server computed the motion at 60 Hz and published at 20 Hz.

| Server tick | Action | First shared update | Bodies |
|---:|---|---:|---:|
| 0 | A16 starts the prepared ten-support release | 0 | 25 |
| 60 | Mac breaks the east wall from its footing | 63 | 26 |
| 220 | A16 separates the gallery and upper tower from the shaft | 222 | 27 |
| 330 | Mac knocks the spire off the newly detached body 154 | 333 | 28 |

All 60 visual members retained exactly one owner. The Mac left after
tick 528, held its last view for about 700 ms and returned as a fresh
peer at tick 571. Its first full snapshot restored all 28 bodies at
revision 3. The A16 received 261 updates. The Mac received 177 before
disconnecting and 71 after returning. All 247 shared timestamps matched,
with zero rejected frames and a final CRC-32C of `150651f6`. Tick 571
was specific to the joining peer. The video samples both capture streams
by arrival time, including the pause. The median, p95 and largest
displayed gaps were 6, 11 and 38 ticks. They include viewport readback,
JPEG encoding and transfer.

The A16 received 389,968 snapshot bytes in 13 seconds. Full editable
keyframes carry the ownership table and this run created more moving
bodies. The [fixed-roster trial](CASTLE_NETWORK.md) used 185,217 bytes.
Neither figure counts lobby messages, receipts or the capture stream.

## How a hit works

- The [client](../demo/tools/castle_client.gd) picks a moving mesh tile
  using its local bounding box. It requests a split by sequence number,
  host ID, host generation and member ID. The server requires a running
  session, a current compound and a member of that compound. Only one
  request per host can enter a physics step.
- [Jolt](../voxel-jolt/src/fracture.rs) splits the compound just below
  the selected member's collision centre along the host's local vertical.
  If nothing is lower, the selected member separates alone. The remainder
  keeps its ID with a new generation. The detached piece receives a fresh
  ID. Member IDs stay fixed and their generations advance.
- The two bodies start at their parent's world transform. They inherit
  angular velocity and the linear velocity at each new centre of mass.
  The server adds 5 m/s towards the sea on the detached piece. Total mass
  is preserved. Relative mass uses solid samples and material density.
  Centres and diagonal inertia use the collision geometry as an estimate.
  The damage ledger follows each member to its new generation.
- `serve-edit` requires `packed2`. Each full snapshot includes the ordered
  owner table and every rigid record. Delta bases must match both the tick
  and ownership revision. On a change the client validates the new map
  and all poses together before clearing previous interpolation samples.
  The receipt covers the little-endian u32 revision and u32 CRC-32C of
  the original owner array, then all reconstructed [records](CASTLE_NETWORK.md#wire-format-and-recovery).
  The previous JSON and `packed1` modes remain available on `serve`.

This fixture breaks authored joints. The initial geometry already has
the ten support cuts. Individual members cannot be carved into new voxel
shapes. Local picking is approximate and the server does not validate
player position or line of sight. Rejoining creates a fresh connection
to the same running world. Keep this unauthenticated test on loopback.

## Reproduce from rust/

Use the [desktop prerequisites](LIVE_CASTLE.md#reproduce-from-rust)
and the [Android build instructions](LIVE_CASTLE.md#android-and-capture).

```sh
out=$(mktemp -d)
tar -xf docs/benchmarks/live-castle/castle.tar.xz -C "$out"
cargo build --locked --release --manifest-path voxel-jolt/Cargo.toml --bins
cargo test --locked --release --manifest-path voxel-jolt/Cargo.toml
python3 scripts/physics/check_edits.py "$out"
python3 scripts/physics/check_live.py "$out"
godot --headless --path demo --script res://tools/castle_replica_check.gd
```

For manual play start the server below and two clients with different
peer names. Omit the film ports, `--auto-cut` and `--rejoin`. Press Space
or tap once both clients have joined. During the fall click or tap a
compound part, or press Space with the pointer over it. The scene
ends at tick 780. The [loopback test](../scripts/physics/check_edits.py)
also checks rejected commands, physical separation and a late join.

For a recording, use a test device with the package absent and free
ports 42821–42823. Set `ANDROID_SERIAL` and `GODOT_ANDROID` as in the
[network guide](CASTLE_NETWORK.md#reproduce-from-rust). Wait for the
server and both recorder listeners before starting the clients.

```sh
python3 scripts/physics/android_client.py "$out/restart.visual.json" "$out/edit.apk" \
    --godot "$GODOT_ANDROID" --record --auto-cut --edit
adb install "$out/edit.apk"
adb reverse --no-rebind tcp:42821 tcp:42821
adb reverse --no-rebind tcp:42822 tcp:42822
mkdir "$out/session"
voxel-jolt/target/release/castle_server serve-edit "$out/ready.json" \
    "$out/restart.visual.json" 42821 > "$out/session/server.log" &
python3 scripts/physics/record_live.py "$out/session" &
adb shell am start -W -n org.rivenfjord.castle.live82/com.godot.game.GodotAppLauncher
godot --path demo --resolution 1280x720 --max-fps 60 res://tools/castle_client.tscn \
    -- --visual="$out/restart.visual.json" --peer=Mac --edit --auto-cut --rejoin --film-port=42823
wait
python3 scripts/physics/record_live.py "$out/session" --encode "$out/edits.mp4"
adb reverse --remove tcp:42821
adb reverse --remove tcp:42822
adb uninstall org.rivenfjord.castle.live82
```
