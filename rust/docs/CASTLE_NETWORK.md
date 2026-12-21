# Castle network performance · stage 8.3

Inspect [all twelve runs](benchmarks/network-83.json).
The top row shows full JSON snapshots. The lower row shows lossless
deltas. The Mac is on the left and the Galaxy A16 on the right. Android
requested the same ten-support release in each session.

## Results on 21 December 2026

Jolt ran at 60 Hz on an Apple M5 Pro, with one snapshot every three
ticks. Each 13-second fall delivered 261 snapshots per peer, including
tick zero. Each client received **1,500,119 bytes with JSON and 185,217
bytes with deltas**, down 87.7% (112.7 to 13.9 KiB/s). These totals
include delimiters, headers inside each message, Base64 and keyframes.
The HUD counts bytes over the last second of simulation, starting with
a partial window. The report also gives all game bytes written in each
direction (`down` and `up`), including setup, lobby and acknowledgements.
Neither count includes TCP, USB or the separate JPEG streams.

All 6,264 receipts matched the transmitted snapshots. An independent
decoder reconstructed the 25 bodies at all 261 ticks and compared the
same float32 fields, sleep flags and damage counts across both clients
and both formats. All twelve runs produced the same digest. The JSON
and packed wire checksums use different representations.

### Timing in milliseconds

Each cell gives the median of three run medians, the median of the
three p95 values and the worst individual sample. Lower is better.

| Link | Device | JSON receipt | Delta receipt | JSON frame age | Delta frame age |
|---|---|---:|---:|---:|---:|
| 1 Mbit/s | Mac | 131.8 / 192.3 / 215.0 | 90.8 / 104.5 / 118.3 | 155.7 / 216.3 / 233.3 | 108.2 / 115.4 / 132.3 |
| 1 Mbit/s | A16 | 181.5 / 239.0 / 291.3 | 130.2 / 175.5 / 209.2 | 230.6 / 280.0 / 312.6 | 180.5 / 210.8 / 219.4 |
| Local | Mac | 11.4 / 17.0 / 32.1 | 9.1 / 14.4 / 29.2 | 76.1 / 78.5 / 83.4 | 62.0 / 75.7 / 82.1 |
| Local | A16 | 51.7 / 98.3 / 116.3 | 47.9 / 91.0 / 110.1 | 137.4 / 167.7 / 174.3 | 134.2 / 162.3 / 172.1 |

- **Receipt time** runs from the server queuing a snapshot until it
  validates the client's acknowledgement. This includes client polling
  and decoding. The average JSON message alone occupies about 46 ms of
  a 50 ms interval at 1 Mbit/s. A packed message averages 5.7 ms.
- **Frame age** uses one host monotonic clock. For each viewport capture
  before the final hold, subtract the first arrival of tick zero at the
  relay and the displayed tick divided by 60 from the JPEG header arrival
  time. The tick is rounded to the nearest integer. This estimate includes
  interpolation, rendering, readback, compression and return transport.
  The phone supplied 158–168 active captures per run. Recording adds
  load and these timings cannot establish display latency or gameplay FPS.
- **Link** is a [local TCP relay](../scripts/physics/condition_link.py).
  The shaped profile serializes whole messages at 125,000 bytes/s per
  peer per direction with 35 ± 12 ms deterministic one-way delay, preserving
  order. The control uses the same relay with shaping off. The phone used
  ADB reverse over USB throughout. No cellular network, packet loss or
  long-running production load was tested.
- **Video** uses the first shaped pair. Both rows start on the same
  elapsed timeline relative to each run's tick-zero arrival. Each panel
  shows the last viewport received at the sample time, with a short hold
  at the end. There is no alignment by displayed tick. The Mac used
  Godot 4.8 with Metal on high. The A16 used the foreground Godot 4.7.1
  APK with Vulkan on low.

## Wire format and recovery

The [8.2 session](LIVE_CASTLE.md) still accepts a plain join. The current
Godot client offers `"codec":"packed1"` and enables it only when the server
echoes it in the welcome. Use `--legacy` with an old server or `serve-json`
to force the baseline for both clients on the new server.

The [encoder](../voxel-jolt/src/bin/castle_server/packed.rs) keeps the
fixed welcome order of host IDs and generations. A packed line carries
the epoch, tick, base tick, peer and damage counts, checksum and Base64
data. Each changed record holds a one-byte slot, 13 little-endian float32
values (position, xyzw rotation, linear velocity and angular velocity)
and a one-byte sleep flag. Slots increase strictly. Unchanged slots
consume no payload. There is no quantization.

A base of −1 replaces all slots on join, every 60 ticks and at the end.
Otherwise the base must match the last accepted tick. The [replica](../demo/tools/castle_replica.gd)
validates a private copy and checks CRC-32C over all reconstructed records
before publishing. A missed delta leaves the last good pose visible until
the next keyframe. The server may discard whole unsent packed updates
for a slow socket and send a fresh keyframe. It finishes partially
written lines and preserves control messages. Bytes already accepted
by TCP remain ordered.

The [loopback test](../scripts/physics/check_live.py) mixes both formats,
skips tick 153 on a late client, checks recovery at 180 and reconnects
a stalled reader with a fresh baseline. The Godot check also rejects
corrupt payloads, stale ticks and invalid slots. In a separate cold restart
check, a packed client acknowledged all 161 updates from tick 300 to 780
after the server loaded the [saved world](CASTLE_RESTART.md). The server still owns
all physics. Dynamic ownership and reconnecting an authenticated player
remain outside this local fixed-scene test.

## Reproduce from rust/

Run the commands below in Bash. Use the [desktop and Android prerequisites](LIVE_CASTLE.md#android-and-capture)
and FFmpeg. Use a fresh test package and free ports 42821–42824. Set
`ANDROID_SERIAL` to an unlocked test device and `GODOT_ANDROID` to the
Godot executable matching the installed Android export template.

```sh
out=$(mktemp -d)
tar -xf docs/benchmarks/live-castle/castle.tar.xz -C "$out"
cargo build --release --locked --manifest-path voxel-jolt/Cargo.toml --bins
python3 scripts/physics/check_live.py "$out"
godot --headless --path demo --script res://tools/castle_replica_check.gd
python3 scripts/physics/android_client.py "$out/restart.visual.json" "$out/live.apk" \
    --godot "$GODOT_ANDROID" --record --auto-cut
(
    set -e
    adb install "$out/live.apk"
    ports=""
    cleanup() {
        for port in $ports; do adb reverse --remove "tcp:$port"; done
        adb uninstall org.rivenfjord.castle.live82
    }
    trap cleanup EXIT
    for port in 42821 42822; do
        adb reverse --no-rebind "tcp:$port" "tcp:$port"
        ports="$ports $port"
    done
    set --
    i=0
    for codec in json packed1 packed1 json json packed1 packed1 json json packed1 packed1 json; do
        i=$((i+1))
        profile=mobile
        if [ "$i" -gt 6 ]; then profile=clean; fi
        python3 scripts/physics/measure_link.py "$out" "$out/run$i" \
            --device "$ANDROID_SERIAL" --codec "$codec" --profile "$profile"
        set -- "$@" "$out/run$i"
    done
    python3 scripts/physics/compare_link.py "$@" --report "$out/report.json" --movie "$out/comparison.mp4"
)
```

The comparison checks each snapshot
against its receipt and serializes tick and damage as two little-endian
u32 values followed by all slot records for the shared SHA-256 digest.
The report lists runs in argument order and uses nearest-rank percentiles.
