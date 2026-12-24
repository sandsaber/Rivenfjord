# Active particle uploads in the lower mine

The [mine](../../rust/demo/README.md#opening-the-spillway) sends one 64-byte
record per live parcel to the MultiMesh buffer. A dry frame hides the batch
and skips the write. This reduced the requested bytes by 54–56% over a
12-second route. The frame rate changed by less than one FPS in each pair.

## Results

The [timing data](results.csv) include a complete route and the two
intervals with open gates. The table shows full then active updates.
Savings in the two gate columns apply only while those gates were open.

| Device | Route (MiB) | One fall saved | Three falls saved | Peak / capacity | Route FPS |
| --- | ---: | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 90 → 39.89 | 57.7% | 32.7% | 1,696 / 2,048 | 120.68 → 120.84 |
| Galaxy A16 | 45 → 20.86 | 57.2% | 30.6% | 878 / 1,024 | 49.05 → 49.68 |
| Galaxy S26 Ultra | 90 → 39.89 | 57.7% | 32.7% | 1,696 / 2,048 | 115.12 → 114.61 |

The [uploader](../../rust/demo/mine/parcel_upload.gd) runs on the render
thread. Both modes use the same [MultiMesh buffer](https://docs.godotengine.org/en/stable/classes/class_renderingserver.html#class-renderingserver-method-multimesh-get-buffer-rd-rid)
and [buffer update call](https://docs.godotengine.org/en/stable/classes/class_renderingdevice.html#class-renderingdevice-method-buffer-update).
The control pads the array to capacity. The active path stops after the
last live instance. If direct access fails the renderer gets a full array.
No fallback occurred in these runs.

The byte counts sum successful API writes. Driver staging, physical bus
traffic, water surface textures and foam textures are outside that count.
CPU water timings include submission. They do not measure GPU execution.
Each device ran one timing pair and a separate recording pair at 1280 × 720.
A16 renders at 75% scale. These runs give no evidence of a sustained FPS gain.

## Checks

The [lab](../../rust/demo/tools/transfer_lab.gd) first marks every slot on
the GPU. It shrinks the live range to one, hides all particles and then
writes nine. Readback checks the entire buffer at each step. The hidden
tail keeps the original marker in active mode and clears in full mode.
Readback is outside the timing window.

The test isolates the [adaptive water solver](../adaptive-water/README.md)
from moving timber. The centre gate opens on ticks 0–224 and all three
open on ticks 336–609. Each step advances the solver by 1/60 s. All
three draw from one finite lake. The launch order rotates, with four
samples per gate on A16 and eight elsewhere during the triple discharge.
No emission hit the budget. The lake supplied 47,430,022 ml on each
device and all of it reached the grid. The maximum balance error was 0 ml.

The [report](../../rust/scripts/physics/transfer_report.py) checks particle
counts, airborne and discharged volume, and hashes of the particle and
water arrays on all 720 steps. It also compares 240 pairs of captured
frames per device before encoding the movie. The largest mean absolute
RGB error of any frame pair was 0.00535 on Mac, 0.00250 on A16 and
0.00323 on S26 Ultra, on a scale from 0 to 255. The images came from
independent JPEG captures. Every recorded simulation sample matched.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-11-endurance/README.md#reproduce).
Use a current release extension for both platforms. Keep the two
devices awake, use a fresh install and leave the raw output outside Git.
Run the phones in sequence if they share the same host port.

```bash
set -e
out=$(mktemp -d)
lab=scripts/physics/transfer_lab.py
capture_transfer() (
    set -e
    local name="$1"
    shift
    for mode in full active; do
        python3 "$lab" "$out/${name}Timing" "$@" --trial "$mode"
    done
    for mode in full active; do
        python3 "$lab" "$out/$name" "$@" --trial "$mode" --film
    done
)
capture_transfer Mac
python3 "$lab" "$out/transfer.apk" --export --godot "$GODOT_ANDROID"
run_transfer() (
    set -e
    local device="$2" pkg=org.rivenfjord.transfers
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/transfer.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    capture_transfer "$1" --device "$device"
)
run_transfer A16 "$A16_DEVICE"
run_transfer S26 "$S26_DEVICE"
python3 scripts/physics/transfer_report.py "$out" --save "$out/results.csv" --movie "$out/comparison.mp4"
python3 -m unittest discover -s scripts/tests -p test_transfer_lab.py
```
