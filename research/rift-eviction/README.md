# B2 · Recovering a Jolt region after the last viewer leaves

The [native server](../../rust/voxel-jolt/src/bin/rift_server/main.rs)
ran the [Rift cave](../cave-water/README.md) twice with one controller
and two observers. The resident run kept simulating while nobody could
see the shaft. In the restart run the server released the whole region,
died twice and reconstructed the missing steps before showing the shaft
again. All **361 authoritative states** matched byte for byte, including
the 44 off-screen ticks. All three commands took effect exactly once.

## What happened

| Server tick | Observed event |
| --- | --- |
| 0 | Mac and Galaxy A16 join. Four timber beams lie below an intact rock shelf. |
| 48 | Mac requests the first cut. The shaft opens across pages 1 and 2. Eight loose stones start falling. |
| 72 | Both viewers request departure on the next stone-on-beam impact. |
| 112 | Stone 6 strikes beam 1 with an estimated 430.21 N·s impulse. Both viewers leave. The server commits the region and releases its Jolt world and hydraulic graph. The supervisor kills it before it can acknowledge the cut. |
| 112–123 | A16 receives heartbeats from the replacement. Mac retains its last view from tick 111. |
| 124 | Mac reconnects with command 1 pending. The server recognizes the committed sequence and sends its acknowledgement. |
| 156 | The viewers return and Galaxy S26 Ultra joins from a full snapshot. The lower pool now holds 31,449.539 L, up from 19,971.730 L at impact. |
| 210–211 | Mac requests a plug. The server publishes the new checkpoint and dies before sending tick 211. All three clients resume at 211. The second retry leaves the shaft closed. |
| 264–265 | Command 3 opens the shaft again. Eight additional stones bring the total to 20 bodies. |
| 360 | The final state contains 34 recorded strikes. Water totals 168,125 L. The isolated pool still holds 32,500 L. |

The [ledger](ledger.csv) lists the authoritative bodies and water even
when they reside in the archive. During the gap those values come from
verified catch-up. The viewer mask uses bits 0, 1 and 2 for Mac, A16
and S26 Ultra. A mask of zero is the period without viewers.

## Recovery boundary

The [region](../../rust/voxel-jolt/src/bin/rift_server/region.rs)
builds Jolt terrain from the same two padded voxel pages and cube mesher
as the client. A single checkpoint owns the command prefix, contact
event, cave snapshot, terrain, body generations, velocities, damage
and active pairs. While the region is dormant, the host keeps the
command journal and clock. It sends no body or water arrays. The client
removes both edited terrain pages and fragment nodes while displaying
the side gallery.

The replacement checks the world and expected commit, rebuilds from the
fixed initial layout and replays the accepted inputs. It compares the
entire reconstructed checkpoint before publication. At the first
restart it releases the verified solver while the region remains
absent. When the viewers return, it opens the archive again, checks
the journal and advances ticks 112 through 155. The resulting live
solver retains its native contact history. On the second restart the
region already has viewers, so the server keeps the recovered solver.

The [audit](../../rust/scripts/physics/eviction_report.py) compares full
server logs, heartbeat and snapshot bytes, command order, active owners,
contact pairs, damage, shaft connectivity and per-pool volumes. It
checks every received SHA-256 digest and acknowledgement against the
resident run. It separately compares capture and timing runs. Rust
tests reject a missing or damaged file, a stale commit, another world,
an invalid retry and motion that the input history cannot reproduce.

## Timing without capture

| Client | Accepted packets | First loss → first packet | Second loss → first packet |
| --- | ---: | --- | --- |
| Mac M5 Pro | 349 | 111 → 124 in 1,055.9 ms | 210 → 211 in 481.8 ms |
| Galaxy A16 | 361 | 111 → 112 in 577.4 ms | 210 → 211 in 477.0 ms |
| Galaxy S26 Ultra | 205 | First connection at 156 | 210 → 211 in 481.0 ms |

The [client timers](clients.csv) include a deliberate 400 ms delay before
each launch. They stop when the full packet arrives, before scene
application. Mac intentionally misses 12 off-screen packets after the
first failure. The [server timers](server.csv) measured 9.166 and
8.757 ms to save and drop the region. Validation after process startup
took 7.634 and 12.248 ms. The return took 34.937 ms including a second
reconstruction and serializing all missing audit states. These are
individual observations on one Mac.

## Limits

This is a trusted loopback test with USB forwarding and a single-threaded
Jolt authority. Every connected peer acknowledges each step. The three
sequence numbers identify fixed edits. The route check tests a connected
voxel passage, without testing character clearance through moving rubble.
Jolt and water share the opening. The stones do not displace water.
The cutaway hides foreground water to show the impact. The movie aligns
captures by simulation tick and holds actual disconnect views.

The driver kills each process **after** a durable write. It does not test
power loss during publication. The pilot has one evictable region and
replays from its initial layout. Crossing between independently active
regions, long command logs, arbitrary inputs and WAN delivery need
separate experiments. Keep the existing castle server and local Rift
saves independent. Public release remains on hold.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-support/README.md#reproduce).
Build both release extensions and install the Mac library in `demo/bin`.
The comparison used Godot 4.8 on Mac and 4.7.1 on Android. Use fresh
output directories and disposable phone installs. Ports 42910, 42918,
42920, 42922 and 42924–42928 must be free. Keep device selectors,
raw packets, logs, checkpoints and video local.

```bash
set -e
cargo test --locked --release --manifest-path voxel-jolt/Cargo.toml
cargo build --locked --release --manifest-path voxel-jolt/Cargo.toml --bin rift_server
python3 -m unittest discover -s scripts/tests -p test_eviction_lab.py
out=$(mktemp -d)
lab=scripts/physics/eviction_lab.py
python3 "$lab" "$out/single"
python3 "$lab" "$out/rift.apk" --export --godot "$GODOT_ANDROID"
pkg=org.rivenfjord.riftreplay
phones=()
links=()
clean_rift() {
    for pair in "${links[@]}"; do
        adb -s "${pair%:*}" reverse --remove "tcp:${pair##*:}" || true
    done
    for phone in "${phones[@]}"; do adb -s "$phone" uninstall "$pkg" || true; done
}
trap clean_rift EXIT
setup_rift() {
    test -z "$(adb -s "$1" shell pm path "$pkg")"
    adb -s "$1" install --no-streaming "$out/rift.apk"
    phones+=("$1")
    for p in 42910 42924 42925 42926 42927 42928; do
        target=$p
        if [ "$p" = 42910 ]; then target=$2; fi
        adb -s "$1" reverse --no-rebind "tcp:$p" "tcp:$target"
        links+=("$1:$p")
    done
}
setup_rift "$A16_DEVICE" 42920
setup_rift "$S26_DEVICE" 42922
python3 "$lab" "$out/movie" --a16 "$A16_DEVICE" --s26 "$S26_DEVICE" --film
python3 "$lab" "$out/timing" --a16 "$A16_DEVICE" --s26 "$S26_DEVICE"
python3 scripts/physics/eviction_report.py "$out" --save "$out/tables" --movie "$out/comparison.mp4"
```

The optional movie requires Pillow and FFmpeg. Omit `--movie` from the
last command to audit both sets of traces and write only the CSVs.
