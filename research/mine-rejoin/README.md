# Underflow · Recovering a live Jolt contact

A standalone [Rust server](../../rust/voxel-jolt/src/bin/mine_server.rs)
on the Mac ran the [three-level mine](../mine-levels/README.md).
Three Godot clients stayed open through a server kill. The Mac issued
two scripted cuts. Galaxy A16 and S26 Ultra subscribed to the same
authority over USB-forwarded TCP.

All three clients held tick 229, then accepted tick 230 from the
replacement process. Each received the exact 481 world payloads of
the uninterrupted reference. The scripted controller retried its first
cut without spawning another set of stones. The second cut after rejoin
increased the body count from 16 to 28.

## What failed in the control

The [ordinary checkpoint](../../rust/voxel-jolt/src/checkpoint.rs)
restored the visible state at tick 230 exactly. Rebuilding the world
from those poses and velocities lost the solver's contact history.
At tick 231 the largest position difference from the reference was
19.78 mm. It reached 293.05 mm later in the run.

The [replay](../../rust/voxel-jolt/src/bin/mine_server/session.rs)
starts at a contact-free checkpoint at tick 120. It reconstructs the
same gallery and four timber pieces, then replays 110 fixed steps
with the first cut at tick 180. The server compares its reconstructed
checkpoint with the complete committed checkpoint, including ownership,
generations, collision geometry, active contact pairs, damage and the
water snapshot. A mismatch prevents publication. On success it keeps
the live solver that produced the match. The [per-tick audit](contacts.csv)
found no difference in any subsequent authoritative payload through
tick 600. This result applies to this fixture, one server binary and
a single-threaded Jolt world.

## Crash and rejoin

1. The server advances rigid bodies at 60 Hz and the mine water at
   30 Hz. The controller opens the upper floor. Twelve stones fall
   onto four beams on the middle floor. The server waits for a new
   stone-on-beam damage event with a positive normal impulse above
   20 N·s and a matching active contact pair.
2. On the first qualifying step, stone 7 struck beam 1 at tick 230.
   Jolt estimated an impulse of 516.16 N·s. The pair remained in the
   contact report on the next step. The server published the impact
   checkpoint and parked before sending this tick or acknowledging
   the command. The [driver](../../rust/scripts/physics/rejoin_lab.py)
   killed that child with SIGKILL and verified exit status −9.
3. The [clients](../../rust/demo/tools/rejoin_lab.gd) kept the last
   complete view and retried on the replacement port. The new server
   checked the world, previous epoch, role, last accepted tick and
   pending command. The controller's retry went through the command
   gate using the saved sequence. The two observers had no write role.
4. The replacement sent a complete snapshot under epoch 2. At tick 360
   the next command cut the middle floor. Each client verified the
   water snapshot, body IDs and generations, applied the poses and
   recorded a SHA-256 digest of the packet. The [auditor](../../rust/scripts/physics/rejoin_report.py)
   checks every receipt against the reference, including damage records
   and velocities. It checks epochs and command acknowledgements
   separately.

| Client | Last → next tick | Accepted states | Disconnect to applied state |
| --- | ---: | ---: | ---: |
| Mac M5 Pro | 229 → 230 | 481 | 501.0 ms |
| Galaxy A16 | 229 → 230 | 481 | 506.9 ms |
| Galaxy S26 Ultra | 229 → 230 | 481 | 513.6 ms |

[Client measurements](clients.csv) include a deliberate 400 ms pause
before launching the replacement. The [server measurements](server.csv)
record 9.088 ms to save and 2.159 ms to read, replay and validate after
process startup. The base occupied 761 bytes and the impact checkpoint
19,482 bytes. Retain both files. The base depends on the fixture's
fixed layout and spawn rules. These are individual observations from
the run without capture. The film repeats the crash, aligns images
by simulation tick at half speed and holds the last and first views
for inspection.

## Scope

This is a bounded multiplayer experiment. All clients must join and
acknowledge every tick. The two input IDs encode fixed brush operations.
The first cut is confirmed at impact. The later cut tests continued
control. The driver does not inject a second crash. A full stream
consumed about 11.5 MB per client before protocol overhead. The clients
display the authoritative poses and the server's water snapshots. No
client runs a competing rigid solver. Gravity and collisions move the
stones. The water simulation uses the same openings but does not apply
buoyancy or move around individual stones.

The test covers a process stop after a successful durable write.
Variable inputs, eviction during contact, untrusted connections, WAN
latency, power loss and long-running failover remain open. The ordinary
castle server and the interactive Underflow save are unchanged.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-support/README.md#reproduce).
Use the same native server binary for both processes. Build the Mac
and Android release extensions as well. This run used Godot 4.8 on
Mac and the same Godot 4.7.1 Android APK on both phones. Keep the
ports free and the test package absent. The driver deliberately kills
its own child server. Keep raw traffic, recordings and logs local.

```bash
set -e
cargo test --locked --release --manifest-path voxel-jolt/Cargo.toml
cargo build --locked --release --manifest-path voxel-jolt/Cargo.toml --bin mine_server
python3 -m unittest discover -s scripts/tests -p test_rejoin_lab.py
out=$(mktemp -d)
lab=scripts/physics/rejoin_lab.py
python3 "$lab" "$out/mine.apk" --export --godot "$GODOT_ANDROID"
(
    pkg=org.rivenfjord.rejoin
    installed=()
    links=()
    cleanup_rejoin() {
        set +e
        for link in "${links[@]}"; do
            adb -s "${link%:*}" reverse --remove "tcp:${link##*:}"
        done
        for device in "${installed[@]}"; do
            adb -s "$device" uninstall "$pkg"
        done
    }
    trap cleanup_rejoin EXIT
    for device in "$A16_DEVICE" "$S26_DEVICE"; do
        test -z "$(adb -s "$device" shell pm path "$pkg")"
        adb -s "$device" install --no-streaming "$out/mine.apk"
        installed+=("$device")
        for port in 42910 42924 42925; do
            dest=$port
            if test "$port" = 42910; then
                dest=42920
                if test "$device" = "$S26_DEVICE"; then dest=42922; fi
            fi
            adb -s "$device" reverse --no-rebind "tcp:$port" "tcp:$dest"
            links+=("$device:$port")
        done
    done
    python3 "$lab" "$out/movie" --a16 "$A16_DEVICE" --s26 "$S26_DEVICE" --film
    python3 "$lab" "$out/timing" --a16 "$A16_DEVICE" --s26 "$S26_DEVICE"
)
python3 scripts/physics/rejoin_report.py "$out" --save "$out/tables" --movie "$out/comparison.mp4"
```

Omit both device arguments to run a single Mac client. The comparison
report expects all three clients. The movie requires Pillow and FFmpeg.
