# Beneath the castle

Can the streamed coast hold two walkable levels under the castle while
a moving light casts shadows? The [expedition](../../rust/demo/README.md#abandoned-mine)
cuts 107 passages and chambers into the fjord. The same eight curves
guide 183.4 m of track. The two levels cross with 10 m between their
floors. Two timber trestles span a natural cave under the upper line.
The lake surface moves at a fixed level. The hoist is scenery and the
moving trolley follows a prescribed path.

## Results

[Frame intervals by view](results.csv) include two exterior views and
eight underground views. The viewport was 1280 × 720 on all three devices.
The high profile uses full resolution and glow. Low renders 3D at 75%
per axis and retains the shadowed headlamp. The profiles represent the
playable defaults for these models.

| Device | Profile | Mean FPS | Median ms | p95 ms | Worst ms |
| --- | --- | ---: | ---: | ---: | ---: |
| Mac M5 Pro | high | 120.73 | 8.33 | 8.60 | 14.24 |
| Galaxy A16 | low | 58.29 | 17.78 | 23.10 | 85.26 |
| Galaxy S26 Ultra | high | 117.87 | 8.33 | 8.62 | 58.85 |

The A16 averaged 45.0 FPS looking at the castle. Underground, the
haulage drift averaged 50.2 FPS on A16 and 108.0 on S26 Ultra, the
lowest underground averages on both phones. The worst A16 frame occurred
at the switch. The S26 Ultra also had occasional long frames in the
crystal chamber. These runs mix terrain, lighting, props and motion.
Repeat with a fixed view and toggle the trolley and lamp independently
to isolate costs.

## Checks and limits

* The [probe](../../rust/demo/tools/mine_lab.gd) walked the player 9.62 m
  through the portal on each device. It then measured a separate lighting
  response at the fork. Turning on the lamp increased mean central image
  luminance by 0.027–0.028 on a 0–1 scale.
* Across the eight routes, 413 cross sections at intervals up to 48 cm
  each had a floor and a clear 1.8 m capsule at one or more of seven
  lateral positions. Adjacent sections had a connected sequence of
  positions within one lane. This samples static clearance at one
  trolley position. Only the entrance test moves a character.
* Each camera pass warmed up for nine frames before timing 2.5 seconds
  of wall time. The viewer stayed near both decks. No new terrain meshes
  appeared during timing. Startup and long-distance streaming are excluded.
  The summary pools intervals for FPS and nearest-rank p95. Each view
  ran once per device. The shortest intervals depend on display pacing.
* The video uses a separate capture of 70 matching camera positions per
  view per device at 20 fps playback. The labels report the timed passes.
  Raw images and logs stay local.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-11-endurance/README.md#reproduce).
Use a current release extension for both platforms. Keep the two
devices awake, use a fresh install and leave the raw output outside Git.
Run the phones in sequence if they share the same host port.

```bash
set -e
out=$(mktemp -d)
lab=scripts/physics/mine_lab.py
caffeinate -di python3 "$lab" "$out/Mac" --film
python3 "$lab" "$out/mine.apk" --export --godot "$GODOT_ANDROID"
run_mine() (
    set -e
    local device="$2" pkg=org.rivenfjord.mine
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/mine.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    python3 "$lab" "$out/$1" --device "$device" --film
)
run_mine A16 "$A16_DEVICE"
run_mine S26 "$S26_DEVICE"
python3 scripts/physics/mine_report.py "$out" --save "$out/results.csv" --movie "$out/comparison.mp4"
python3 -m unittest discover -s scripts/tests -p test_mine_lab.py
```
