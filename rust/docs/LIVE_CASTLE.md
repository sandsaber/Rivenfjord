# Authoritative Jolt multiplayer · stage 8.2

The [recorded results](benchmarks/live-castle/results.json) include the
scene hashes, process summaries, receipts and observed tick gaps.

## What ran on 21 December 2026

One standalone Rust process on an Apple M5 Pro ran Jolt at 60 Hz. A
Godot 4.8 client on the same Mac and a Galaxy A16 SM-A166B over USB
received complete snapshots at 20 Hz. Android initiated the first
collapse. Each client checked the session, tick, host generations and
CRC-32C of the actual state array before acknowledging a frame.

| Session | Mac join | A16 join | Mac receipts | A16 receipts | Matching shared ticks | Displayed tick gap, median / p95 / max |
|---|---:|---:|---:|---:|---:|---:|
| Ten supports | 0 | 0 | 261 | 261 | 261/261 | 1 / 6 / 10 |
| Reload at tick 300 | 300 | 422 | 161 | 121 | 120/120 | 1 / 3 / 7 |

On the second run the A16 received an immediate snapshot for tick 422.
The next regular broadcast was 423. Both clients reached 780. The first
session took 13.002 seconds of wall time for 13 seconds of physics.
The restored session took 8.001 seconds for the remaining eight seconds.

The phone was locked. The regular Android APK exported successfully but
its Activity stayed paused. The phone footage comes from the
[standalone Android viewer](../scripts/physics/egl/Castle.java) running
on the device's Mali-G68, using an 800 × 900 EGL pbuffer. It renders all
60 moving 3D parts from network poses over four fixed views of the
static scenery baked by [Godot](../scripts/physics/egl/geometry.gd).
It uses simplified lighting, vertex colors and water tint, with no depth
buffer for the static backdrops. The art contains no motion samples.
The Mac uses the [Godot client](../demo/tools/castle_client.gd) with
moving cameras and pose interpolation. Both clients keep local debris
simulation off during play.

[Capture](../scripts/physics/record_live.py) samples the latest JPEG
received from each device at the same host monotonic time, at 30 Hz.
The host displays the Mac alone until both images arrive. The silent
clips end with a short hold. There is no retiming by tick. The reported
gaps cover the common recording interval and include render time, readback,
JPEG encoding, transfer and sampling. One server tick is 16.67 ms.
These numbers cannot isolate network latency or predict foreground Android
gameplay speed. All transfers used loopback and ADB reverse.

## Compact saves and replay

Keep the entire save directory. New persistent sessions pair `a.rvj`
with `a.static.rvj` and `b.rvj` with `b.static.rvj`. Each static file
stores the initial bodies, terrain, art and game settings. Each dynamic
file stores a complete snapshot and an ordered command journal.
The first save follows tick 1. A split, pane hit, wall request or deck
request forces a commit on the next step before publishing its result.
A request can still be lost before that commit.

The [loader](../voxel-jolt/src/bin/castle_server/world.rs) checks each
slot with the [E5 verifier](../voxel-jolt/src/checkpoint.rs).
[F4](../../research/f4-rejoin/README.md) orders the slots by tick. If
their origins and common command history match, it verifies the older
checkpoint and continues with the same solver through the newer one.
Both checks include the full game state and pending commands.
The loader rejects an impossible owner count before loading terrain.

If one slot fails to load, the server verifies the other from its origin.
If verification fails after advancing past the older tick, the server
rebuilds that earlier solver before listening. Two valid conflicting
histories or two bad slots stop startup. Older worlds without a replay base or
journal retain direct recovery. Use the same build for replay and keep
a backup before switching versions. Older readers reject the new fields.

Run `voxel-jolt/target/release/castle_server inspect-world DIRECTORY`
from `rust/` to check a save without starting a listener. Look for
`VERIFIED` per replayed slot and `RESTORE` for the selected tick. The
second `from` value equals the older tick on a shared replay.
Use `recover-world DIRECTORY PORT` to resume. The
[crash comparison](../../research/f2-castle/README.md) includes setup,
rollbacks and the limits of the command journal.

For [long-session timings](../../research/f3-recovery/README.md), read
`read_us` (including origin comparison) and `setup_us` from each
`VERIFIED` line and `step_us` and
`verify_us` from the corresponding `REPLAY` line. The `RESTORE` line
reports the total loader time in milliseconds. Use `probe-replay DIRECTORY
shared` to check both slots in one pass or `probe-replay DIRECTORY cold`
to try starting from the older snapshot. These diagnostics need both slots
and never publish results. A failed trial exits with a nonzero status.

## Protocol and limits

The [server](../voxel-jolt/src/bin/castle_server/live.rs) accepts up to
eight local TCP connections. Messages are newline-delimited JSON.
Commands are bounded to 1 KiB. Each peer has a bounded nonblocking output
queue. There is no authentication or encryption. Keep this test local.

1. A client joins with a short name. The server sends its session epoch,
   peer ID, current tick, district checksum, initial poses and an ownership
   table mapping 25 hosts to 60 members with local transforms. Clients
   need the same art file. The epoch and CRC identify the session and
   detect mismatched data. They do not authenticate a peer.
2. With two peers ready either can request the predefined ten-support
   release once. Each client sends increasing command sequence numbers.
   During the fall one optional push can target a current host generation.
   The server chooses the impulse. Invalid commands, duplicates, stale
   generations and client-supplied poses or impulse vectors are rejected.
3. Jolt owns movement, collision and impact damage. Every third tick
   the server publishes positions, rotations, velocities, sleep flags
   and the damaged-member count. A late peer gets ownership and a full
   current frame immediately. A restored session starts on first join.
4. The Godot client rejects old or incomplete snapshots atomically and
   blends adjacent poses without extrapolation. Each device acknowledges
   accepted snapshots by tick and state checksum. The server validates
   each receipt once. A receipt proves state agreement at that tick.
   It does not imply simultaneous presentation.

This is a fixed castle session with two gameplay commands. The server
loads the prepared post-cut geometry before the release. Ownership stays
fixed during the fall. [Stage 8.4](CASTLE_EDITS.md) adds a separate mode for
changing ownership within a fixed set of parts. General player movement,
arbitrary voxel edits, WAN transport, prediction and load qualification
remain open. The existing LOD0 terrain replicator is independent.

## Reproduce from rust/

Use the pinned Rust toolchain, CMake, a C++ compiler, Python 3.9+ and
Godot 4.8. Build the [demo extension](INTEGRATION.md) in `demo/bin`.
The [fixture](benchmarks/live-castle/castle.tar.xz) contains the same
two inputs as the [restart run](CASTLE_RESTART.md).

```sh
out=$(mktemp -d)
tar -xf docs/benchmarks/live-castle/castle.tar.xz -C "$out"
cargo build --release --locked --manifest-path voxel-jolt/Cargo.toml --bins
cargo test --release --locked --manifest-path voxel-jolt/Cargo.toml
python3 scripts/physics/check_live.py "$out"
godot --headless --path demo --script res://tools/castle_replica_check.gd
server=voxel-jolt/target/release/castle_server
"$server" serve "$out/ready.json" "$out/restart.visual.json" 42821
```

Launch two copies of the following command using the same absolute
`out` path. Give each a different peer name. Press Space or tap to cut.
A second press requests a push on Salt. The session ends at tick 780.

```sh
godot --path demo res://tools/castle_client.tscn -- --visual="$out/restart.visual.json" --peer=Mac
```

For a late join, use the following server commands instead of `serve`.
Connect one client, then another before the remaining eight seconds elapse.

```sh
"$server" start "$out/ready.json" "$out/restart.visual.json" 300 "$out/world.rvj" "$out/before.json"
"$server" serve-save "$out/world.rvj" "$out/restart.visual.json" 42821
```

## Android and capture

For an interactive APK build the arm64 extension with
`ANDROID_API=24 bash scripts/android-build.sh --strip`. Use a matching
Android release template and debug signing key with the same environment
variables as [the Android runner](COAST_BENCH.md#android).
`python3 scripts/physics/android_client.py "$out/restart.visual.json" "$out/live.apk"`
exports the separate package `org.rivenfjord.castle.live82`. It connects on
42821. Add `--auto-cut` for the automatic trigger and `--record` for the
viewport stream on 42822. [Stage 8.3](CASTLE_NETWORK.md)
verified the foreground APK on A16. The current client requests packed
updates. Use `--legacy` to reproduce this page's full JSON wire format.

For the offscreen run, use JDK 21, Android SDK 36, build tools 35.0.0,
FFmpeg and an authorized device selected by `ANDROID_SERIAL`. Set
`ANDROID_HOME` to the SDK root. The viewer needs only the supplied
scene data, loopback and an EGL surface. It never reads the device screen.

```sh
godot --path demo --resolution 1920x1080 --fixed-fps 60 \
    --script "$PWD/scripts/physics/egl/geometry.gd" -- "$out" "$out/scene.bin"
bash scripts/physics/egl/build.sh "$out/live.jar"
dir=$(adb shell mktemp -d /data/local/tmp/riven82.XXXXXXXX) || exit 1
adb push "$out/live.jar" "$out/scene.bin" "$dir/"
adb reverse --no-rebind tcp:42821 tcp:42821
adb reverse --no-rebind tcp:42822 tcp:42822
mkdir "$out/session"
python3 scripts/physics/record_live.py "$out/session" &
"$server" serve "$out/ready.json" "$out/restart.visual.json" 42821 > "$out/session/server.log" &
godot --path demo --resolution 1280x720 --max-fps 60 res://tools/castle_client.tscn \
    -- --visual="$out/restart.visual.json" --peer=Mac --legacy --film-port=42823 &
adb shell "cd $dir && chmod 444 live.jar && CLASSPATH=$dir/live.jar app_process /system/bin Castle scene.bin"
wait
python3 scripts/physics/record_live.py "$out/session" --encode "$out/castle.mp4"
adb reverse --remove tcp:42821
adb reverse --remove tcp:42822
adb shell "rm -f $dir/live.jar $dir/scene.bin && rmdir $dir"
```

Start the recorder before the clients. Use a fresh session folder for each
take. To record the restored run substitute `serve-save` and start the
phone after the first Mac acknowledgements. The recorder expects the
names `Mac` and `A16`.
