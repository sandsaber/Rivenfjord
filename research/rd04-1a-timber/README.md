# R&D 4.1a · Timber under a central load

The [mine pack](../../rust/demo/mine/timber.json) supplies pine and oak
to the same [Rust solver](../../rust/voxel-core/src/destruction/timber.rs).
A project can add a third species through JSON. The names describe
illustrative game presets. No laboratory calibration or structural
design claim accompanies these numbers.

## Failure sequence

Each simply supported beam spans 4 m. Its 250 mm square section and
125 mm pitch give 32 × 2 × 2 occupied cells. The press increases the
external point load by 100 N per physics tick. Each beam also carries
its own distributed weight. The table gives the calculated threshold
followed by the first failing step, in kN.

| Condition | Pine | Oak |
| --- | ---: | ---: |
| Dry, grain along the span | 7.224 → 7.3 | 12.138 → 12.2 |
| Wet, grain along the span | 5.153 → 5.2 | 9.357 → 9.4 |
| Dry, grain across the span | 2.536 → 2.6 | 4.325 → 4.4 |
| Dry, 30% damage at midspan | 4.880 → 4.9 | 8.232 → 8.3 |

Pine weighs 120 kg dry and 144 kg wet. Oak weighs 180 and 216 kg.
Their dry longitudinal bending limits are 3 and 5 MPa. Wet timber
retains 75% and 80% of these limits respectively. The wet flag describes
one preset condition. It does not resolve a moisture gradient. Rotating
the local grain changes the bending limit and the impact pattern while
keeping mass constant. The turquoise finish marks change neither.

## Model and checks

Use the [point-load model](../rd04-method/models.md#4-wood-damage-and-load-paths)
with section modulus Z, span L, width b, depth h, mass m and gravity g.
The threshold includes the moment from self-weight.

```text
Z = b h² / 6
strength = directional_limit × wet_multiplier × (1 − damage_pct / 100)
failure_N = max(0, 4 Z strength / L − m g / 2)
```

The [Rust tests](../../rust/voxel-core/tests/destruction_timber.rs)
also check the [2 m control](../rd04-method/protocol.md#controls-for-materials-and-grains)
with self-weight disabled. At 1 kN, increasing depth from 0.2 to 0.4 m
changes stress from 0.75 to 0.1875 MPa. A second fixture compares the
cells removed by an identical impact before splitting, on a crop and
after reloading. The saved grain points along Y even when the longest
side changes from X to Z. Altering the material manifest or corrupting
the checkpoint must fail.

The [Godot replay](../../rust/demo/tools/timber_lab.gd) compares the
unpainted and painted beam and loads its checkpoint into a different
initial state. It repeats the round trip after failure, rejects a second
split and checks both halves have 64 cells. The two visible halves
start frozen. At failure they receive their share of the mass and a
small scripted separation velocity, then Jolt simulates their fall.
The press illustrates the input force. The force comes from the ramp.
We check that both centres drop by more than 200 mm. Their trajectories
may differ between devices.

The [measurements](measurements.csv) come from a separate uncaptured run
per device. Each split timer covers one call into Rust including voxel
extraction. It excludes disk, checkpoint verification and rigid motion.
The Mac M5 Pro, Galaxy A16 and Galaxy S26 Ultra agreed on every failing
step. Median split calls took 21, 157.5 and 117.5 µs respectively.
The first split on A16 took 1,045 µs and the first on S26 Ultra took
3,196 µs. We retained both observations. Eight calls in a fixed order
cannot isolate startup effects or rank devices. The Mac used Godot 4.8
and both phones used the same Godot 4.7.1 APK. Capture runs repeat the
load and ownership checks independently.

The [pack and API guide](../../rust/docs/MATERIALS.md#timber-packs-for-rectangular-beams)
describes the separate checkpoint. The playable mine still uses its
original supports. Joints, partial wetting, progressive cracks, charring
of individual species and a falling deck interacting with water remain
open. The [adaptive switching formula](../adaptive-cost-model.md) belongs
to the next experiments.

## Reproduce

From `rust/`, follow the [desktop and Android setup](../rd01-support/README.md#reproduce).
Use the same APK on both phones. Unlock them first and keep raw frames
and logs outside Git. The local film uses Pillow and FFmpeg.

```bash
set -e
cargo test --locked -p voxel-core --test destruction_timber
python3 -m unittest discover -s scripts/tests -p test_timber_report.py
out=$(mktemp -d)
lab=scripts/physics/timber_lab.py
capture_beams() (
    local name="$1"
    shift
    python3 "$lab" "$out/${name}Timing" "$@"
    python3 "$lab" "$out/$name" "$@" --film
)
capture_beams Mac
python3 "$lab" "$out/timber.apk" --export --godot "$GODOT_ANDROID"
device_beams() (
    local device="$2" pkg=org.rivenfjord.timber
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/timber.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    capture_beams "$1" --device "$device"
)
device_beams A16 "$A16_DEVICE"
device_beams S26 "$S26_DEVICE"
python3 scripts/physics/timber_report.py "$out" --save "$out/measurements.csv" --movie "$out/comparison.mp4"
```
