# R&D 4.5 · Where the wet deck spends its time

Keep direct CPU execution for one [wet pine deck](../rd04-4-deck/README.md).
The original loops finished first in all 36 comparisons against the
two-thread path and all 36 against blocking GPU compute. Independent
batches reduced the cost per GPU job. The live solver needs the result
before the next step can begin.

## Replay time

Median milliseconds for 540 ticks on each device. Lower is better.
Each process records the 96 Jolt point samples per active tick in
memory and replays those inputs under all four schedules. Empty ticks
before release have no point samples. Replay excludes camera, Jolt
integration, rendering and recording. It includes staging, calls,
scheduling, result checks, waits and the return to CPU ownership.

| Device | Direct CPU | Serial packets | Two threads | GPU + readback |
| --- | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 10.52 | 11.67 | 18.71 | 252.64 |
| Galaxy A16 | 37.66 | 41.28 | 75.84 | 1,327.10 |
| Galaxy S26 Ultra | 13.06 | 20.75 | 47.88 | 478.28 |

The [12 groups per device](groups.csv) span three processes. Each
process warms all paths in an untimed audit, then runs four groups
with a new deck for each path. The main orders are balanced and the
packet diagnostic rotates through the four slots. The [summary](summary.csv)
uses within-group savings and gives the range and win count. The
protocol excludes construction and helper startup, reported separately.
A helper persists for the full replay. The thread count describes
the selected simulation work only. Godot, Jolt and the driver can
run their own threads.

## Which calculations moved

The [core dispatcher](../../rust/voxel-core/src/destruction/deck_dispatch.rs)
owns the packet format and reference evaluator. The direct path keeps
the original loops. The serial packet path isolates the cost of changing
the data layout. The two-thread path shares an immutable input, evaluates
half on a persistent helper and half on the owner, and combines the
ranges in order. The [compute path](../../rust/demo/tools/deck_compute.gd)
uses a local RenderingDevice and a [64-lane shader](../../rust/scripts/physics/deck_dispatch.comp).
All three routed paths consume the same integer payloads.

| Job | Work per invocation | Calls per replay | Input → output bytes per call |
| --- | --- | ---: | ---: |
| [Timber fracture](../../rust/voxel-core/src/destruction/timber.rs) | Label each of 2,432 stock samples as air, left or right at the midspan cut. Only 128 are occupied. | 1 | 9,740 → 9,728 |
| [Deposit](../../rust/voxel-core/src/destruction/grains.rs) | Count bottom-connected sand and gravel from four pairs of 64-bit column masks per water cell. Pack two counts per result. | 419 | 32,768 → 2,048 |
| [Water](../../rust/voxel-core/src/destruction/flood.rs) | Gather signed incoming and outgoing face transfers to update all 512 integer volumes. | 540 | 6,144 → 2,048 |

Total logical payload per replay is 17,057,292 bytes toward the job
and 1,973,760 bytes back. GPU calls also send 16 bytes of push constants
and read a four-byte submission ticket each. These counts do not measure
physical memory bus traffic. Two reusable storage buffers reserve
2,228,228 bytes in total, sized for the largest batch. The CPU holds
the authoritative state throughout. The original signed millilitre
solver remains available for other sizes and larger volumes.

The CPU still tests failure, extracts the fragments, resolves grain
destinations and conflicts, evaluates erosion, computes floating-point
face fluxes, updates the reservoir ledger and feeds Jolt forces. The
simulation consumes all three outputs. Fracture labels select
the two halves, grain counts set the porous bed and updated water
volumes determine the next surface. The timing cannot predict a fully device-resident
water or destruction solver.

## Where the GPU time went

Milliseconds per 540-tick replay.

| Device | Encode | Upload | Submit | Sync | Read | Decode | Total callback |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 0.80 | 0.63 | 12.54 | 102.97 | 120.00 | 0.46 | 236.20 |
| Galaxy A16 | 12.99 | 15.72 | 134.84 | 475.80 | 481.14 | 13.45 | 1132.84 |
| Galaxy S26 Ultra | 2.32 | 1.80 | 88.61 | 122.90 | 198.06 | 1.45 | 416.77 |

The [per-kernel measurements](gpu.csv) split the callback into byte
encoding, buffer update, command recording and submission, blocking
sync, readback and decoding. The table takes the median of each sum
over one replay. Independent medians need not add up. The sync timer
includes any queued work and driver overhead. It is not a GPU execution
timestamp. The outer replay also pays for Rust packing, crossing the
Godot binding, CPU work and counters. No wall interval is counted twice.

## Independent batches

The [secondary test](batch.csv) collects 64 audited inputs at six-tick
intervals from tick 127 through tick 505. For each size, it packs the inputs
together once and repeats the submission five times. Each result must
equal the concatenated answers from the single-job audit. Numbers are
median microseconds per snapshot across three process means. They
include the buffer round trip and exclude initial batch concatenation
and the post-read comparison.

| Device | Pass | 1 | 8 | 64 |
| --- | --- | ---: | ---: | ---: |
| Mac M5 Pro | bed | 255.80 | 33.55 | 5.88 |
| Mac M5 Pro | water | 252.80 | 32.10 | 4.34 |
| Galaxy A16 | bed | 1063.40 | 204.62 | 102.20 |
| Galaxy A16 | water | 944.20 | 143.65 | 38.16 |
| Galaxy S26 Ultra | bed | 392.40 | 60.23 | 31.60 |
| Galaxy S26 Ultra | water | 422.80 | 48.50 | 7.97 |

These are independent frozen inputs. The experiment does not simulate
64 live decks, measure a speedup over an equivalent CPU batch or permit
lookahead in the live solver. A useful next test would batch independent
regions, retain state on the GPU and read back only events needed by the
authority. Check crossover against a CPU batch before changing defaults.

## Live scene

Frame p95 / maximum in milliseconds.

| Device | Direct CPU | Two threads | GPU + readback |
| --- | ---: | ---: | ---: |
| Mac M5 Pro | 8.69 / 19.97 | 8.65 / 18.28 | 8.63 / 16.53 |
| Galaxy A16 | 33.35 / 62.48 | 33.28 / 34.23 | 33.37 / 36.56 |
| Galaxy S26 Ultra | 8.68 / 17.66 | 8.71 / 9.59 | 8.57 / 9.20 |

The [scene summary](scene.csv) covers one uncaptured visual run per
device and main path. The [per-tick trace](ticks.csv) separates time
spent in the solver, the owner and the visual update. Visual submission
times the Godot stage call that updates the height texture, camera
and grain instances. The owner timer also includes preparing body
samples, copying replay inputs, applying forces and rebuilding the
coarse contact proxies. These are nested intervals. Frame intervals
include pacing. Mac disables VSync and Android retains normal display
pacing. Neither path fences the final display. The camera, bodies
and material payloads are the same in all three modes. One live
take per path is insufficient to infer a frame-rate advantage.

## Correctness and limits

The [lab](../../rust/demo/tools/dispatch_lab.gd) uses the [4.4 scene](../../rust/demo/tools/wet_deck_lab.gd)
and the dense schedule with whole-bed sleep. In each audit it compares
every output word, water and grain state, forces and surface on every
tick with the reference. The [validator](../../rust/scripts/physics/dispatch_lab.py)
rejects a fallback, unbalanced work, timing mismatch, ledger drift or
unexpected release. [Report generation](../../rust/scripts/physics/dispatch_report.py)
checks all nine filmed traces against the corresponding uncaptured
non-timing fields on the same device, including mean timber coordinates
in millimetres and aggregate force in newtons. Every schedule split the
deck at tick 122. Erosion started at tick 229 on Mac and 230 on both
phones. The direct path also matched the [4.4 pine trace](../rd04-4-deck/live.csv)
on each device for all 540 ticks, excluding clocks and the visit
count. The grain schedule changed that count on 164 ticks per device.
These checks do not establish cross-device lockstep.

The [Godot binding](../../rust/voxel-gdext/src/wet_deck.rs) adds
`start_helper()` and `dispatch_step(samples, mode, compute, audit)`.
Mode 0 is direct, 1 requires the helper, 2 requires a trusted synchronous
callable and 3 uses serial packets. Do not retain a borrowed Godot
object while invoking the callback. The first 27 output counters match
`step`. The remaining nine give rejections, three call counts, three
dispatch durations in ns and the two payload byte counts.

The [Rust tests](../../rust/voxel-core/tests/wet_deck.rs) include bad
lengths, unavailable compute and in-range wrong replies. Full word
comparison runs only in audit mode. Timed runs check ticket, shape,
ranges and simulation outcomes. A malformed reply uses the packet
reference and marks the trial failed. The callback is a local lab
interface, unsuitable for untrusted scripts or remote data.

## Failed attempts

The [protocol](protocol.md) records the excluded Mac pilot. The first
shader build used `glslc -O`. A16 rejected creation of the Vulkan
pipeline. The S26 application disconnected before returning a report.
We switched to `-O0` for the shader on all three devices, as in
[1.9](../rd01-9-direct/README.md), and repeated the Mac runs. The
engine extensions use release builds. The results apply to the
portable shader. One S26 launch also lost the ADB connection before
the trial and ran again once the device was available.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-support/README.md#reproduce).
Build both release extensions first. The captures use Godot 4.8 on Mac
and one Godot 4.7.1 Android APK. We ran the two phones concurrently via
different local ports. These commands reuse a single port sequentially.
Use disposable installs, Pillow, FFmpeg and glslc on PATH. Keep the movie, logs, ADB
selectors and raw traces local.

```bash
set -e
cargo test --locked -p voxel-core --lib --test wet_deck
python3 -m unittest discover -s scripts/tests -p test_dispatch_lab.py
out=$(mktemp -d)
lab=scripts/physics/dispatch_lab.py
capture_dispatch() (
    local name="$1"
    shift
    python3 "$lab" "$out/${name}Timing" "$@"
    python3 "$lab" "$out/$name" "$@" --film
)
capture_dispatch Mac
python3 "$lab" "$out/dispatch.apk" --export --godot "$GODOT_ANDROID"
device_dispatch() (
    local device="$2" pkg=org.rivenfjord.deckdispatch
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/dispatch.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    capture_dispatch "$1" --device "$device"
)
device_dispatch A16 "$A16_DEVICE"
device_dispatch S26 "$S26_DEVICE"
python3 scripts/physics/dispatch_report.py "$out" --save "$out/tables" --movie "$out/comparison.mp4"
```
