# Recovering an edited castle after a server crash · stage 8.6

Inspect the [server events and client receipts](benchmarks/crash-86.json).
The Mac is on the left and the Galaxy A16 on the right. Each view shows
the server process ID, the simulation tick and the current body count.

This page describes the synchronous 8.6 format. [Stage 8.7](FRAMES_AND_SAVES.md)
reads these saves, stores static data separately for each slot and moves
periodic writes off the simulation thread. Preserve the entire directory.
New [F2 worlds](LIVE_CASTLE.md#compact-saves-and-replay) also replay
commands to reconstruct live contacts before clients reconnect.

## Recorded run on 22 December 2026

A standalone Jolt server on the Mac accepted a wall hit from the Mac
and a tower hit from the A16. The [driver](../scripts/physics/crash_world.py)
sent SIGKILL to its own server process after the Mac acknowledged tick 312.
Both clients reported losing the connection at that tick. The last A16
acknowledgement to reach the dying process was 309.

| Event | Observed result |
|---|---|
| Last durable checkpoint | Tick 300, revision 2, 27 bodies, 60 members |
| Crash | PID 53652, exit status −9 |
| Replacement | PID 53739, new network epoch, same world |
| Time to listen again | 1,246 ms including an intentional 850 ms supervisor delay |
| Time to load and validate both slots | 372 ms |
| Simulation rollback | 12 ticks, 200 ms |
| First accepted state on both clients | Tick 300, CRC-32C `6d587954` |
| Next edit | Mac hit the detached spire assembly at tick 330, creating body 28 |
| Final state | Tick 780, revision 3, CRC-32C `71808670` |

Both clients acknowledged all 161 updates from the restored tick through
the end. They rejected no snapshots. At tick 300 the checksums of the
poses and velocities, member assignments, damage records, 700 terrain
collision meshes and district art matched across processes. The damage
ledger contained 24 strikes. The cold solver rebuilds contacts, so the
motion after tick 300 can differ from the discarded part of the old run.

The two Godot windows ran throughout the crash. The Mac used Godot 4.8
with Metal, the A16 used Godot 4.7.1 with Vulkan and USB forwarding.
The recorder displays the latest JPEG received at a common host time,
including the connection gap. There is one backwards tick transition
per device. Around six seconds the old process disappears. Around eight
seconds the recovered tower loses its spire. The driver restarts the
process externally. The game clients reconnect automatically.

## Persistence contract

The [world store](../voxel-jolt/src/bin/castle_server/world.rs) alternates
between two complete RVJOLT01 files. The [checkpoint writer](../voxel-jolt/src/checkpoint.rs)
writes a temporary sibling, syncs its contents, replaces one slot
atomically and syncs the directory on Unix. Keep a single writer per
directory. Use a fresh directory name for each new world.

- The first save follows tick 1. Later saves follow a split before its
  new ownership map goes out, every 150 ticks and at the end of the run.
  A crash before the first publication leaves no recoverable world.
  A failed save stops the session. A directory sync error leaves the
  durability of the last rename uncertain.
- Each file contains the original district bytes, the current host and
  member generations, the wire layout, motion, shape data, damage and
  contact history, and the bounded terrain collider revisions and faces.
  The original district supplies model geometry. The live records decide
  which pieces move together. No second district file is needed to boot.
- Recovery validates file integrity, format, clock, materials, art, terrain
  and membership. It selects the highest valid tick, ignores leftover
  staging files and refuses conflicting world identities or two bad slots.
  A damaged newest slot can roll back more than one save interval.
- The world identity survives a restart. The network epoch changes.
  The client accepts a new epoch only for its saved world with matching
  art and a recovery tick, clears interpolation and requests no replay of
  old commands. A split must carry the current epoch and host generation.
  Both peers get a full snapshot before the clock resumes if they return
  within one second of each other. A lone peer can continue after that
  grace period. Client retries remain bounded to four seconds.
- Saves are synchronous. Each file was about 28 MiB and the measured
  writes paused the simulation for 121–126 ms. The server's simulation
  elapsed time excludes these pauses. The video retains them. The world
  directory holds two files plus transient staging space.

This test covers the editable castle fixture. The terrain is a bounded
collision snapshot. Arbitrary streamed voxel edits, queued jobs, whole
machine power loss, multiple simultaneous writers and unattended service
supervision remain outside the test. Keep the server on loopback and
load trusted local files only.

## Reproduce from rust/

Use the [desktop and Android prerequisites](CASTLE_EDITS.md#reproduce-from-rust).
The Rust boundary test kills a child before rename and after directory
sync on Unix. It changes the terrain mesh revision, district and rigid
group together. The [live process test](../scripts/physics/check_world.py)
kills a server in flight and checks fallback on truncation and a mismatched
district revision with a recomputed file checksum. It also checks refusal
of stale commands and reopens the final state after another split.

```sh
out=$(mktemp -d)
tar -xf docs/benchmarks/live-castle/castle.tar.xz -C "$out"
cargo build --locked --release --manifest-path voxel-jolt/Cargo.toml --bin castle_server
cargo test --locked --release --manifest-path voxel-jolt/Cargo.toml
python3 scripts/physics/check_world.py "$out"
```

For manual operation start the first command and connect two
[editable clients](CASTLE_EDITS.md#reproduce-from-rust). After the
process exits, inspect the world or restart it from its directory.

```sh
server=voxel-jolt/target/release/castle_server
"$server" serve-world "$out/ready.json" "$out/restart.visual.json" "$out/world" 42821
"$server" inspect-world "$out/world"
"$server" recover-world "$out/world" 42821
```

To record a separate crash run, use Bash with the package absent, ports
42821–42823 free and an unlocked device selected by `ANDROID_SERIAL`.
Set `GODOT_ANDROID` to match the release template.

```sh
python3 scripts/physics/android_client.py "$out/restart.visual.json" "$out/crash.apk" \
    --godot "$GODOT_ANDROID" --record --edit --auto-cut
(
    set -e
    adb install "$out/crash.apk"
    ports=()
    cleanup() {
        for port in "${ports[@]}"; do adb reverse --remove "tcp:$port"; done
        adb uninstall org.rivenfjord.castle.live82
    }
    trap cleanup EXIT
    for port in 42821 42822; do
        adb reverse --no-rebind "tcp:$port" "tcp:$port"
        ports+=("$port")
    done
    python3 scripts/physics/crash_world.py "$out/live" --scene "$out" \
        --device "$ANDROID_SERIAL" --movie "$out/crash.mp4"
)
```
