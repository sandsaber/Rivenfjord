# Ore extraction and roof collapse

[AU 07](../../rust/demo/README.md#mining-gold) extends the upper mine
past the broken rails. The same seven pick strikes removed 277 cells,
including 206 gold cells, in all nine timed runs. A recount of the
remaining vein found 1,322 of the original 1,528 gold cells. Each
out-of-reach swing and immediate repeat left the inventory unchanged.

## What held the roof

The [vein](../../rust/demo/mine/vein.gd) uses a padded 28 × 15 × 13
colour volume at 20 cm per cell. A camera ray finds the first collision
within 6.5 m. The pick removes cells within a squared grid distance of
six from the struck cell. It rebuilds the visible mesh and collision
surface together. Gold goes directly into the expedition counter.

The [timber set](../../rust/demo/mine/stope.gd) uses the engine's directed
support graph. The marked posts carry a crossbeam, which carries six
boards under 18 rocks. Either surviving post provides a load path.
The vein itself carries no roof load. The graph models connectivity
only. A single surviving post has no compressive strength limit here.

The intact control kept all stones fixed. In both strike orders the
first broken post left the roof standing. On tick 612 the second post
broke and the graph released 25 bodies. Godot's local Jolt simulation
then handled gravity and contact. All 18 rocks fell over a metre and
rubble intercepted the probe ray aimed at the floor in front of the
vein. That ray tests one approach. It cannot prove a passage is sealed.
The mean vertical drop across the rocks ranged from 3.01 to 3.18 m.
Individual resting poses varied even between separate takes on one
device. The experiment has no server replication or persistent edits.

## Timing

These are the initial results. The [ore update comparison](../ore-updates/README.md)
measures the original and revised implementations with the same strikes.
For the original script and baseline use revision `44b479cb6`.

[All runs](results.csv) include a control (`held`), left then right
(`ore`) and right then left (`reverse`). Each launched a fresh scene.
The table reports the left-first sequence. Strike times include the
synchronous mesh and collision update and the start of the particle effects.

| Device | Profile | Frames/s | p95 frame ms | Worst frame ms | Median mining strike ms |
| --- | --- | ---: | ---: | ---: | ---: |
| Mac M5 Pro | High | 120.15 | 8.63 | 19.70 | 15.10 |
| Galaxy A16 | Low | 58.56 | 23.85 | 92.50 | 30.39 |
| Galaxy S26 Ultra | High | 116.07 | 8.86 | 58.21 | 16.13 |

The [probe](../../rust/demo/tools/ore_lab.gd) uses a 1280 × 720 viewport.
A16 renders 3D at 75% per axis. The other devices use full scale.
Each of 840 frames advances physics by one fixed 60 Hz step. Frames/s
measures wall-clock throughput of that replay. Playback in the comparison
uses one image every three ticks at 20 fps, then a half-speed replay with
the Mac control. All timings exclude those separate image captures.
The runs cover a single chamber and one pass per order. A16 also had a
107.51 ms frame with intact supports, so the worst hitch does not require
a roof collapse. Profile collision generation and frame pacing before
increasing the working volume.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-11-endurance/README.md#reproduce).
Use a current release extension for both platforms. Keep the two
devices awake, use a fresh install and leave the raw output outside Git.
Run the phones in sequence if they share the same host port.

```bash
set -e
out=$(mktemp -d)
lab=scripts/physics/ore_lab.py
caffeinate -di python3 "$lab" "$out/MacTiming"
caffeinate -di python3 "$lab" "$out/Mac" --trial ore --film
caffeinate -di python3 "$lab" "$out/Control" --trial held --film
python3 "$lab" "$out/ore.apk" --export --godot "$GODOT_ANDROID"
run_ore() (
    set -e
    local device="$2" pkg=org.rivenfjord.ore
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/ore.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    python3 "$lab" "$out/${1}Timing" --device "$device"
    python3 "$lab" "$out/$1" --device "$device" --trial ore --film
)
run_ore A16 "$A16_DEVICE"
run_ore S26 "$S26_DEVICE"
python3 scripts/physics/ore_report.py "$out" --save "$out/results.csv" --movie "$out/comparison.mp4"
python3 -m unittest discover -s scripts/tests -p test_ore_lab.py
```
