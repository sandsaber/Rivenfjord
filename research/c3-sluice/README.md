# C3 · Wet sand and gravel at a constriction

The gates advanced the start of erosion by 32 ticks. Raising the gates
later changed discharge but left the same final grain counts as holding
them down. Dense and active granular schedules agreed at every tick.
Keep dense stepping for this channel. The active queue reduced visits
but usually took longer.

## Experiment

The [replay](../../rust/demo/tools/sluice_lab.gd) uses the [wet deck](../rd04-4-deck/README.md)
and two prescribed upstream baffles. Four runs start with the same
wet pine, 1,344 sand cells, 1,344 gravel cells and fixed reservoir heads.
Timber failure at tick 122 releases the grains. The visual planks hinge
away. The two baffles each occupy 2 × 1.5 m, leaving a 1 m central lane.
Lowering them by tick 168 creates two submerged 35 cm sills. They displace
water through 96 immersion samples. They can overtop and do not block
grain motion. The rig prescribes their positions, so no feedback from
a free rigid body enters the schedule comparison.

In the lift and braced runs the gates rise over ticks 350–390. Every
run excavates the same 1 m side strip through the deposit on tick 420.
Bracing disables erosion while permitting seepage. Signed flow below
uses the middle section and includes the pore contribution.

| Control | Erosion starts | Ticks 301–348 | Ticks 391–419 | Final second | Sand / gravel in sump |
| --- | ---: | ---: | ---: | ---: | ---: |
| No gates | 223 | 0.269 | 0.821 | 1.420 | 841 / 815 |
| Gates held | 191 | 0.233 | 0.723 | 0.848 | 860 / 828 |
| Gates lifted | 191 | 0.233 | 0.570 | 1.819 | 860 / 828 |
| Lifted, braced | none | 0.320 | 0.278 | 1.270 | 0 / 0 |

Rates are mean m³/s rounded to three decimals. The last second includes
a surge. The channel starts wet. The [arrival test](arrival.csv) measures
the first three consecutive downstream readings differing by at least
5 mm between the paired runs. The first such tick was 198 for lowering
versus no gate and 423 for lifting versus holding. Excavation had already
started by 423. This measures a response in that sequence, not an
isolated propagation speed.

## Verification and limits

- All 540 steps balance each mineral across the channel, excavation and
  sump. Water storage changes by the two signed reservoir exchanges.
  [Inventory samples](inventory.csv) retain selected ticks. The validator
  checks every tick in the local traces.
- Active scheduling and reversed baffle traversal each match the dense
  field on their own device. At ticks 348, 419 and 420 an unbraced dense
  run loads its [saved field](recovery.csv) into a fresh deck, then checks
  every subsequent tick until the next reload. The gate trajectory comes
  from the fixed input schedule. Braced and active saves remain outside
  the durable wet-pine format.
- Both phones agree. The [Mac comparison](drift.csv) shows a real
  difference in water storage from tick 279, up to 22 ml held and 13 ml
  lifted. The largest downstream level difference was 1 mm. Snapshot
  hashes differ. The discrepancy does not change erosion timing or grain
  inventory here. Its source remains open. Compare input float bits and
  the first differing exchange before claiming cross-platform determinism.
- [Run totals](runs.csv) use the solver's internal timer. Dense and active
  calls alternate order and exclude the reverse-order and restore checks.
  In the lift run, visits fell from 343,192 to 120,682. Over 540 ticks
  dense and active took 9.55 and 10.35 ms on Mac, 37.87 and 39.67 ms on
  A16, 16.61 and 17.32 ms on S26 Ultra. These are single runs.

## Reproduce

From `rust/`, follow the [device setup](../rd01-support/README.md#reproduce).
Use the Mac release extension and Android arm64 build. These runs used
Godot 4.8 and Android 4.7.1. Supply selectors locally and use fresh output
directories and disposable installs. The local movie uses Pillow and FFmpeg.
It slows the fall and reopening and labels discharge from the Mac traces.

```bash
set -e
cargo test --locked -p voxel-core --test wet_deck
out=$(mktemp -d)
lab=scripts/physics/sluice_lab.py
capture_pair() (
    name="$1"
    shift
    python3 "$lab" "$out/${name}Timing" "$@"
    python3 "$lab" "$out/$name" "$@" --film
)
capture_pair Mac
python3 "$lab" "$out/app.apk" --export --godot "$GODOT_ANDROID"
device_pair() (
    pkg=org.rivenfjord.sluicetrial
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
python3 scripts/physics/sluice_report.py "$out" --save "$out/tables" --movie "$out/comparison.mp4"
python3 -m unittest discover -s scripts/tests -p test_sluice_lab.py
```
