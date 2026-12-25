# B3 · A loaded cart on a streamed haul road

The [Haul Road scene](../../rust/demo/mine/haul.gd) follows a miner through
a lift gate and under two spans in [Deep Shift](../streamed-mine/README.md).
The cart stopped **3.90 m short** after the second span fell. On all three
devices the miner stayed on the walking boards through all three page
changes. The fixed pose and walking cycle produced the same capsule path
at millimetre resolution.

## What stopped the cart

- The camera follows the same track in every run. On ticks 83, 340 and
  500 the observer replaces two of six resident pages, including walkway
  collision. The final change happens even if the cart has stopped.
- The cart travels at up to 2.4 m/s. Its box includes the front and rear
  buffers. With the moving gate's collision disabled it passes through.
  With collision enabled the sweep hits the gate on ticks 159–250. The
  cart resumes on tick 251 as the gate clears the load.
- The collapse run removes 32 voxels from each of two posts on ticks 350
  and 388. The first cut leaves the span standing. The second brings it
  down. The moving cart hits the span on tick 444 at 30.00 m. On the
  intact route it reaches 33.90 m.
- An independent 6 m sweep of the same box from 28 m measures full
  clearance on tick 342. On tick 470 the collapsed route has 2 m left.
  The intact route still has 6 m.

Godot's Jolt backend checks the character and the kinematic cart.
The miner follows 1.85 m behind the cart centre. Travel distance drives
the walk cycle and headlamp. Ore is part of the cart model. The replay
doesn't simulate cargo inertia, derailment, route choice or network traffic.
The [server recovery study](../rift-eviction/README.md) runs separately.

## Timing

Each cell gives the p95 interval between completed Godot draw callbacks
in milliseconds. The [full results](runs.csv) include medians, maxima and
counts over 25 ms. The [event log](events.csv) separates activation, cuts
and contact. Each row represents one 600-tick timing run per device after
30 warm-up ticks. The four filmed runs use separate launches.

| Scene | Mac M5 Pro | Galaxy A16 | Galaxy S26 Ultra |
| --- | ---: | ---: | ---: |
| Track only | 0.593 | 23.174 | 8.769 |
| Moving capsule, fixed pose | 0.616 | 23.186 | 8.705 |
| Walking cycle | 0.598 | 22.941 | 8.809 |
| Loaded cart | 0.627 | 22.928 | 8.687 |
| Moving gate, collision off | 0.623 | 23.127 | 8.703 |
| Moving gate, collision on | 0.619 | 23.100 | 8.775 |
| Headlamp | 0.656 | 33.509 | 8.744 |
| Headlamp and roof fall | 0.648 | 33.406 | 8.755 |
| Headlamp with shadows, intact roof | 0.705 | 33.545 | 8.593 |

On A16 the gate, lamp and shadow passes had 26, 129 and 153 intervals
over 25 ms respectively. The shadow pass kept the roof intact. Repeat
these three in alternating order before changing the lighting profile.
The gate control also changes where the cart waits and how long it stays
in view. Its timing alone cannot isolate collision cost.

During collapse the p95 motion update took 0.016, 0.430 and 0.218 ms on
Mac, A16 and S26 Ultra respectively. This timer covers obstacle motion,
Jolt movement queries, pose and lamp updates. The full route update
includes streaming and every other tick advances the mine at 30 Hz.
On A16 the two cuts and collider rebuilds took 10.502 and 10.466 ms.
They occur too rarely to show up in the p95 update cost. Attaching the
new page pairs took 0.299, 0.345 and 0.289 ms.

The [interactive check](../../rust/scripts/physics/haul_check.gd) runs
both routes, toggles the second with Space and tests a 12 cm sphere at
the camera against the gate every tick. It also checks that the camera
has passed under the gate by the second cut.

The [probe](../../rust/demo/tools/haul_lab.gd) uses a fixed 60 Hz simulation
clock at 1280 × 720. Mac runs with VSync disabled. Android retains display
waits. Draw callback intervals include scheduling and render waits and
cannot establish physical display cadence. Motion time excludes the
engine's background physics work. The film pairs captures by simulation
tick, first comparing poses and then the two roof outcomes. Playback
slows to half speed during the cuts and impact.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-support/README.md#reproduce).
Place the Mac release extension in `demo/bin` and build Android arm64.
These runs used Godot 4.8 on Mac and 4.7.1 on both phones. Set the device
selectors and Android export executable locally. Use fresh output
directories and disposable installs. The movie requires Pillow and FFmpeg.
Keep raw logs, frames and the movie local.

```bash
set -e
out=$(mktemp -d)
godot --headless --path demo --fixed-fps 60 --script "$PWD/scripts/physics/haul_check.gd"
lab=scripts/physics/haul_lab.py
capture_pair() (
    name="$1"
    shift
    python3 "$lab" "$out/${name}Timing" "$@"
    python3 "$lab" "$out/$name" "$@" --film
)
capture_pair Mac
python3 "$lab" "$out/app.apk" --export --godot "$GODOT_ANDROID"
device_pair() (
    pkg=org.rivenfjord.haul
    device="$2"
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/app.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    capture_pair "$1" --device "$device"
)
device_pair A16 "$A16_DEVICE"
device_pair S26 "$S26_DEVICE"
python3 scripts/physics/haul_report.py "$out" --save "$out/tables" --movie "$out/comparison.mp4"
python3 -m unittest discover -s scripts/tests -p test_haul_lab.py
```
