# R&D 4.6 · Restarting a collapse in the mine

A fresh Godot process recovered the [wet pine deck](../rd04-4-deck/README.md)
with all 12 pieces in flight. On each device the remaining 408 ticks matched
an uninterrupted run on that device. A read-only subscriber started at
tick 241 with no prior view. All 300 reconstructed views matched the
uninterrupted reference, including the excavation at tick 420.

## What survived the stop

The [scene](../../rust/demo/tools/recovery_lab.gd) runs the direct CPU
path from [4.5](../rd04-5-dispatch/README.md) at a fixed 60 Hz. Each device
hosts its own Godot Jolt world. We ran five processes per device without
capture, then repeated the five for the movie.

1. Run 540 ticks continuously. Six identical loaded beams split at tick
   122. The fixture assigns each half a stable slot and 72 kg of mass.
2. Start again. Keep the dense field at tick 126 and record six sets of
   96 point samples from the moving bodies. After integrating tick 132,
   save the journal, field, checksum of the replay target, rigid poses,
   masses, linear and angular velocities, and 64 actual contact heights.
   The contact proxies ignore changes up to 1 cm, so reconstructing them
   from the latest grain heights alone can change collisions.
3. Flush and close the temporary file, rename it and leave 77 bytes of
   another generation beside it. The [runner](../../rust/scripts/physics/gallery.py)
   kills the waiting process with SIGKILL on Mac or Android force-stop
   and verifies the stop. This tests process loss after publication.
   Power failure and filesystem durability remain untested.
4. In a fresh process, load the published generation and replay field
   inputs 127 through 132. Verify the resulting field before restoring the
   bodies. Sample tick 133 immediately. The forces from tick 132 already
   took effect. Reapplying them would add an impulse.
5. Repeat recovery with the first piece's linear velocity set to zero.
   On all devices the probes and bodies diverged at tick 133. The forces
   and field first diverged at tick 143, when water began pushing the
   timber. This negative control ends at tick 180.
6. In the fifth process, play the subscriber's reconstructed stream.
   Keep the display bodies frozen and step the camera from the received tick.

The [audit](audit.csv) uses 1 for equality and 0 for a difference. Blank
cells fall outside the negative control. We compare digests of the entire
serialized field, the 96 point samples, force vectors, post-step body
records and contact heights. We also compare material counts, reservoir
exchange, discharge, mean positions and aggregate forces at each tick.
The [report generator](../../rust/scripts/physics/recovery_report.py)
checks filmed runs against uncaptured runs. The movie aligns every third
simulation tick at half speed and pauses at the restart. It omits process
startup and shutdown time.

## Checkpoint size and time

The [field archive](../../rust/voxel-core/src/destruction/wet_deck/recovery.rs)
stores the timber partition, water and flow bits, free surface, erosion,
grain masks and schedule, inventory and counters. It reconstructs the
pore fractions before publishing the state. The [binding](../../rust/voxel-gdext/src/wet_deck.rs)
accepts a freshly configured dense wet pine deck. This experiment assumes
the same template, material catalogue and build at both ends.

| Device | Publish, ms | Restore, ms | Of which replay, ms | Final water, ml | Erosion tick |
| --- | ---: | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 1.353 | 1.921 | 0.240 | 13,329,683 | 229 |
| Galaxy A16 | 5.412 | 5.933 | 0.947 | 13,326,780 | 230 |
| Galaxy S26 Ultra | 2.715 | 2.815 | 0.466 | 13,326,780 | 230 |

Each [timing](summary.csv) is a single uncaptured observation. Publish
starts with prepared inputs and includes envelope encoding, compression,
checksum, file write, flush and rename. Restore starts after scene setup.
It includes reading and checking the file, restoring the field, replay,
verification and installing the bodies. These timings exclude app launch.
They do not rank devices or estimate tail latency.

The published checkpoint occupied **17,487 bytes** on all devices.
Encoding the full field at tick 132 with the same bodies, contacts,
compression and outer checksum required **12,018 bytes**. The second
figure measures size only. For this small field, prefer a full checkpoint
when storing one generation. A reusable base shared across several
checkpoints could change the trade-off.

## Observer and route

The [subscriber](../../rust/scripts/physics/recovery_lab.py) receives the
first complete view on the existing local TCP connection, then replaces
changed 512-byte ranges. Each update identifies its base revision, new
revision, byte length and digest. The subscriber checks those values,
the 12 masses, finite poses and surface, unique grain positions and
material counts before replacing the previous view. The Godot viewer
receives the verified views from the relay in a later process. This tests
late subscription and playback. It does not measure internet latency,
player input or migration between devices.

The six bits for broken joints remain constant across all 300 views.
They suffice for the shared fracture pattern. They cannot recover moving
cover, sediment transport, or the new channel. The [view records](subscriber.csv)
compare patch payloads including offsets and checksums with raw full
views. Both exclude transport framing and the separate viewer playback.

| Device | Patch bytes | Full view bytes | Reduction |
| --- | ---: | ---: | ---: |
| Mac M5 Pro | 4,867,720 | 7,968,016 | 38.91% |
| Galaxy A16 | 4,882,316 | 7,992,688 | 38.92% |
| Galaxy S26 Ultra | 4,882,316 | 7,992,688 | 38.92% |

A check that expected a completely empty bypass failed. The excavation
removed 500 grains on Mac and 501 on the phones. The same tick also moved
24 grains back into the lane on Mac and 22 on the phones. The subscriber
therefore counts straight rows free of sediment across the entire reach.
Zero of eight rows were clear at tick 419, six at 420 and five at 540.
At least five stayed clear after excavation. This measures sediment
clearance. It does not establish a navigable path for a character.

## Limits and checks

The experiment stops before the first water force. It does not serialize
Jolt contact caches or prove exact recovery during an active collision.
The different erosion ticks also rule out a cross-device lockstep claim.
Keep the codec local to the fixture. The [Rust tests](../../rust/voxel-core/tests/wet_deck.rs)
exercise field recovery at ticks 132, 300 and 420 and reject damaged,
truncated, repeated or incompatible loads. The [subscriber tests](../../rust/scripts/tests/test_recovery_lab.py)
cover invalid bases, duplicate, missing and corrupt data, repeated grains
and truncation after removal.

Two early Mac runs exposed an empty force buffer at release and a
compression mode that could not decode a variable length envelope.
The final runner handles the empty digest and uses bounded DEFLATE
decoding. Only the final matched runs contribute to the tables.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-support/README.md#reproduce).
Build both release extensions first. The captures use Godot 4.8 on Mac
and one Godot 4.7.1 Android APK. We ran the two phones concurrently via
different local ports. These commands reuse a single port sequentially.
Use disposable installs, Pillow and FFmpeg on PATH. Keep the movie, logs, ADB
selectors and raw traces local.

```bash
set -e
cargo test --locked -p voxel-core --lib --test wet_deck
python3 -m unittest discover -s scripts/tests -p test_recovery_lab.py
out=$(mktemp -d)
lab=scripts/physics/recovery_lab.py
capture_recovery() (
    local name="$1"
    shift
    python3 "$lab" "$out/${name}Timing" "$@"
    python3 "$lab" "$out/$name" "$@" --film
)
capture_recovery Mac
python3 "$lab" "$out/recovery.apk" --export --godot "$GODOT_ANDROID"
device_recovery() (
    local device="$2" pkg=org.rivenfjord.deckrecovery
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/recovery.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    capture_recovery "$1" --device "$device"
)
device_recovery A16 "$A16_DEVICE"
device_recovery S26 "$S26_DEVICE"
python3 scripts/physics/recovery_report.py "$out" --save "$out/tables" --movie "$out/comparison.mp4"
```
