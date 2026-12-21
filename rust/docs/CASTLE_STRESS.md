# Castle load and interrupted connections · stage 8.5

Inspect [individual trials and long sessions](benchmarks/stress-85.json).
The top row uses a local connection with no artificial delay. The lower
row shows a congested link, a missed update, a delivery pause and a TCP
disconnect. The Mac is on the left and the Galaxy A16 on the right.

## Results on 21 December 2026

**One Mac server, eight simulated clients, 611 seconds.** All 47 rounds
finished in the same process, with 36,660 ticks, 141 splits and 47
reconnections. The server validated 72,292 receipts. Four continuously
acknowledging clients each verified all 12,221 snapshots. The gap client
recovered in 27 ticks (450 ms) every time.

| Server measurement | Median | p95 | Maximum |
|---|---:|---:|---:|
| Tick work (ms) | 0.5 | 1.4 | 9.3 |
| Completion lag (ms) | 2.0 | 3.4 | 46.0 |

Work stayed within the 16.67 ms interval. Ticks 11,418 and 11,419
finished more than one interval behind schedule. The first took 0.67 ms
of measured work. This trace cannot attribute the scheduling delay.
Other client and build work ran concurrently on the same Mac.

The stalled socket superseded 11,714 unsent snapshots. No other peer
superseded any. Peak per-peer pending output was 28,804 bytes. The silent
reader expired 12,093 receipt records, retaining 128. Server RSS peaked
at 96,960 KiB. Median RSS moved from 81,728 KiB after warm-up to 81,872
KiB at the end. The uninterrupted observer received 20,392,738 bytes
of snapshot data (32.6 KiB/s).

**Mac and A16, 156 seconds without recording.** In one session the six
local peers confirmed all 3,121 regular updates, including 36 splits.
Each device recovered from twelve dropped deltas and twelve socket
breaks. The Mac acknowledged 2,810 updates and the A16 acknowledged
2,739. Shared checksums agreed, including the final tick 9,360
(`375379de`). The Mac and A16 discarded 96 and 168 dependent deltas
respectively while waiting for complete snapshots.

**Six recorded runs.** Each row gives the median of three run medians,
the median of three p95 values and the worst sample, in milliseconds.
All six reference streams had identical checksums at all 261 regular
ticks. Each device confirmed the final state (`c071509a`) in every
completed recording. The 17 keyframes accounted for 217,378 of 386,749
snapshot bytes (56.2%) per stable client.

| Link | Device | Receipt time | Frame age | Median recovery |
|---|---|---:|---:|---:|
| Stable | Mac | 10.5 / 14.1 / 29.1 | 65.9 / 68.6 / 78.5 | — |
| Stable | A16 | 52.8 / 99.5 / 132.9 | 136.7 / 164.3 / 189.2 | — |
| Interrupted | Mac | 222.9 / 441.3 / 877.2 | 189.8 / 626.8 / 898.6 | 979.4 |
| Interrupted | A16 | 287.1 / 481.7 / 977.3 | 266.5 / 795.8 / 1,116.1 | 1,263.8 |

A separate interrupted take failed after tick 714 on Android. Both ADB
forwards disappeared during a concurrent APK export. The client timed
out while the transport was unavailable. The exact cause is unconfirmed.
The table includes the replacement take after restoring the forwards.
Keep the four-second recovery limit in mind for prolonged outages.

## What the tests exercise

The [server](../voxel-jolt/src/bin/castle_server/live.rs) runs Jolt at
60 Hz and sends a snapshot every third tick. The eight slots are the
current connection limit. Each round lasts 13 seconds. The wall,
gallery and spire split in sequence using the [8.4 commands](CASTLE_EDITS.md).
For repeated rounds, the server replaces the bodies in one operation
with fresh generations and advances the ownership revision. It retains
the Jolt world, terrain, simulation clock, epoch and connected peers.
This exercises a bounded castle with 60 parts and 25–28 active hosts.
It does not measure arbitrary geometry growth or a production player limit.

### Eight simulated clients

The [continuous test](../scripts/physics/soak_castle.py) runs on the Mac.
Three peers request splits and one observes. Another skips a delta at
tick 153 of each round and recovers at tick 180. A sixth disconnects at
495 and rejoins about 700 ms later. A seventh reads and verifies the
stream without acknowledging any updates. The last stops reading after
the welcome. Each reading peer reconstructs the body data, verifies the
ownership checksum and compares shared ticks against the other readers.

The server now retains at most 128 outstanding receipt records per
connection. Expired acknowledgements cannot validate a later tick.
This limit is separate from the 256 KiB output queue. Packed snapshots
that have yet to start writing can be replaced by a current keyframe.
The reported peak counts application bytes awaiting writes and excludes
kernel buffers. The log counts complete frames and superseded updates
for each peer.

Step work measures the time to apply edits, step Jolt and queue any
broadcast, including district replacements. Completion lag runs from
the scheduled tick deadline to the end of that work. It also reflects
socket polling and OS scheduling. The runner samples server RSS with
`ps` about every two seconds. The two comparison windows cover samples
31–60 and the last 30. A short RSS trace cannot rule out slow growth.
The server retains generation history for retired IDs.

### Two Godot clients plus six simulated peers

Godot 4.8 on the M5 Pro uses Metal. The Galaxy A16 runs Godot 4.7.1
with Vulkan over USB and ADB reverse. Six additional local peers
verify each full stream and issue the three hits at ticks 60, 216 and
330. This isolates delivery to the two rendered views from command
timing. The [relay](../scripts/physics/condition_link.py) acts only on
the game sockets of the two Godot clients. In the unstable profile each
direction has 1 Mbit/s of application bandwidth and 85 ± 65 ms of
deterministic delay, preserving order.

| Fault per round | Mac tick | A16 tick |
|---|---:|---:|
| Remove one complete application delta | 93 | 135 |
| Hold delivery for 800 ms, then drain in order | 231 | 255 |
| Close the game TCP connection | 312 | 393 |

The missing message simulates an application gap. TCP retransmission
and radio loss are outside this model. A client with a broken delta
chain holds the last good pose until a full snapshot arrives. During
the Mac outage the spire separates. The returning client must recover
the new generation. A running editable client retries after 600 ms
with a four-second recovery window, checks the server epoch and accepts
a fresh ownership map before rendering. It also retries after 2.5 seconds
without a valid snapshot. It never replays an unconfirmed strike.

The video uses the first clean and interrupted runs. It aligns the two
sessions at their first tick-zero arrival on the relay and samples the
latest available view at 30 Hz. The [timing definitions](CASTLE_NETWORK.md#timing-in-milliseconds)
include readback, encoding and USB return time in frame age. Recovery
time runs from the relay receiving the cutoff snapshot to the first
returned JPEG showing the rejoined state. Frames sent during an outage
can go unacknowledged. Receipt percentiles cover accepted updates only.

## Reproduce from rust/

Use the [live prerequisites](CASTLE_EDITS.md#reproduce-from-rust),
a test device with the package absent, and the [Android environment](CASTLE_NETWORK.md#reproduce-from-rust).
Run in Bash. Keep ADB active during measurements. Build the APKs
before starting any recorded trial.

```sh
out=$(mktemp -d)
tar -xf docs/benchmarks/live-castle/castle.tar.xz -C "$out"
cargo build --locked --release --manifest-path voxel-jolt/Cargo.toml --bin castle_server
python3 scripts/physics/soak_castle.py "$out" "$out/long" --rounds 47
for kind in endurance film; do
    flags=()
    if [ "$kind" = film ]; then flags+=(--record); fi
    python3 scripts/physics/android_client.py "$out/restart.visual.json" "$out/$kind.apk" \
        --godot "$GODOT_ANDROID" --edit "${flags[@]}"
done
(
    set -e
    adb install "$out/endurance.apk"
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
    trial=(python3 scripts/physics/measure_link.py "$out" --device "$ANDROID_SERIAL" --codec packed2)
    "${trial[@]}" "$out/devices" --profile storm --rounds 12
    adb install -r "$out/film.apk"
    i=0
    for profile in clean storm storm clean clean storm; do
        i=$((i+1))
        "${trial[@]}" "$out/run$i" --profile "$profile"
    done
)
python3 scripts/physics/stress_report.py "$out"/run{1..6} --soak "$out/long" \
    --devices "$out/devices" --report "$out/report.json" --movie "$out/comparison.mp4"
```
