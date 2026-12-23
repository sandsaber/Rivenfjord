# Character animation on the harbour square

In this 126-house district, the Galaxy A16 averaged 59.3 FPS with the
camera alone and 53.3 FPS with 100 animated walkers. Holding the joints
still on the same 100 moving figures gave 55.7 FPS. The Mac and S26 Ultra
stayed near the observed 120 FPS ceiling across all crowd sizes.

## Measurements

Each cell gives average FPS and p95 frame time in milliseconds. Both
statistics pool the two four-second passes. FPS divides total draws by
total elapsed time. The percentile uses the nearest rank across all
intervals. [Per-pass results](results.csv) keep both orders separate.

| View | Mac M5 Pro | Galaxy A16 | Galaxy S26 Ultra |
| --- | ---: | ---: | ---: |
| Fixed camera, empty square | 120.0 / 8.98 | 57.2 / 22.83 | 119.6 / 8.63 |
| Moving camera, empty square | 120.0 / 9.08 | 59.3 / 22.94 | 120.0 / 8.63 |
| 1 walker | 120.0 / 9.08 | 61.7 / 22.94 | 120.0 / 8.59 |
| 10 walkers | 120.0 / 8.98 | 60.4 / 22.86 | 120.0 / 8.62 |
| 50 walkers | 120.0 / 9.02 | 57.5 / 22.72 | 120.0 / 8.58 |
| 100 walkers | 120.0 / 8.98 | 53.3 / 22.86 | 120.0 / 8.58 |
| 100 moving figures with held poses | 120.0 / 8.94 | 55.7 / 22.70 | 120.0 / 8.57 |

A16 frame times clustered around 11 and 22 ms. More frames occupied
the slower band with 100 walkers, so the mean rate fell even though
p95 barely moved. The empty moving camera also varied from 61.1 to
57.4 FPS. Two passes give a useful range but cannot resolve small
differences or establish thermal stability. The 100-walker passes
delivered 53.6 and 53.0 FPS. The measured CPU work to move those
walkers and submit the animation clock stayed under 0.50 ms at p95
on A16. This timer excludes GPU work.

## Workload

The [scene](../../rust/demo/tools/walk_lab.gd) loads Shattered Coast,
the harbour district and a [market square](../../rust/demo/tools/market_square.gd)
next to the merchant quay. It holds the terrain viewer on the loaded
district. The camera follows the first route and pulls back to reveal
the whole square. The same camera path runs with zero people. The
fixed control stays at the wide view.

[Six instanced models](../../rust/demo/tools/harbour_walk.gd) follow
five circular lanes at different speeds in both directions. Each
count uses the first N routes from the same population. The
[vertex shader](../../rust/demo/tools/harbour_walk.gdshader) uses
stride phase, leg length and foot position to bend the knees, counter
swings the arms and turns the head. All models cast shadows. The held
pose control updates the same root transforms with joint motion disabled.
These are local visual actors. The test excludes pathfinding, avoidance,
physics bodies, network replication and concurrent destruction.

The viewport captures are 1280 × 720. The Mac and S26 Ultra use the
high profile at full scale. A16 uses the low profile at 75% linear
3D scale. The runner waits for 30 quiet terrain updates, warms up the
crowd, runs the table top to bottom and repeats in reverse order.
The camera and walk cycle use elapsed microseconds in the timing runs.
A separate replay samples the route at 80 positions over four seconds.
The comparison movie aligns those samples across devices. Its 20 FPS
playback does not reproduce the measured frame cadence.

## Validation

* All 100 submitted roots moved more than one metre from their initial
  positions and lay within the final camera frustum on all devices.
  This check allows one person to occlude another.
* Holding the camera and one root still, two identical poses changed zero
  samples. Advancing the joint clock by 240 ms changed 2,268 samples on
  Mac, 2,311 on A16 and 2,291 on S26 Ultra in the central image region.
* The terrain reported zero new meshes and zero mesh uploads over the
  42 timing passes. Streaming across new terrain is a separate workload.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-11-endurance/README.md#reproduce).
Use a current release extension for both platforms. Keep the two
devices awake, use a fresh install and leave the raw output outside Git.
Run the phones in sequence if they share the same host port.

```bash
set -e
out=$(mktemp -d)
lab=scripts/physics/walk_lab.py
caffeinate -di python3 "$lab" "$out/Mac" --film
python3 "$lab" "$out/walk.apk" --export --godot "$GODOT_ANDROID"
run_walk() (
    set -e
    local device="$2" pkg=org.rivenfjord.walk
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/walk.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    python3 "$lab" "$out/$1" --device "$device" --film
)
run_walk A16 "$A16_DEVICE"
run_walk S26 "$S26_DEVICE"
python3 scripts/physics/walk_report.py "$out" --save "$out/results.csv" --movie "$out/comparison.mp4"
python3 -m unittest discover -s scripts/tests -p test_walk_lab.py
```
