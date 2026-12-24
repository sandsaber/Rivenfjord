# A lake breach below the mine

Does a cave-in seal the lower tracks or redirect the water? In the
[playable mine](../../rust/demo/README.md#breaching-the-lake), both routes
flooded. Rubble held more water upstream and sent more down the bypass.

## Matched trials

The [probe](../../rust/demo/tools/flood_lab.gd) follows the same camera
path and uses the player's pick ray for every strike. In the clear run
both posts stand. In the other run four blows break both posts and
release the crossbeam, six boards and 18 rocks to Jolt. The eight rock
strikes then cut the same wall in both runs. The first removes 51 cells
and leaves the tunnel dry. The second opens 21 full columns through
the wall at tick 373. The final opening spans 71 columns (2.84 m²).

The arrival clock starts at the first through-cut and stops when a
gauge 21 m from the wall exceeds 5 cm. The table gives net transfer
through each arm at 12.5 m, before the streams rejoin. The last sample
is 19.77 simulation seconds after the breach.

| Device | Route | Arrival s | Main m³ | Bypass m³ | Upstream depth m | Downstream depth m |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| All three | Clear | 11.83 | 63.48 | 20.63 | 1.17 | 0.72 |
| Mac M5 Pro | Rubble | 17.23 | 24.73 | 31.06 | 1.50 | 0.19 |
| Galaxy A16 | Rubble | 18.25 | 19.77 | 32.71 | 1.55 | 0.13 |
| Galaxy S26 Ultra | Rubble | 18.35 | 19.71 | 32.15 | 1.56 | 0.12 |

[Results](results.csv) include separate counts for flow below and above
the local rubble crest, plus any open lanes. On A16 the main route
carried 16.68 m³ through rubble and 3.09 m³ over it. All six timed runs
balanced to the millilitre at every sample. The clear runs agreed across
devices. The Jolt piles differed, including between timing and capture
runs. For that reason the video uses the recorded run for live volumes
and the independent timing run for the final numbers.

## Model and limits

* The [seal](../../rust/demo/mine/lake_seal.gd) uses the ore brush and
  rebuilds its collision shape on each cut. Only columns cleared
  through five 20 cm layers contribute to the wet opening profile.
* The lake starts at 1.22 m above sea level, 4.22 m above the lower
  tracks. Its effective area is 500 m². The existing discharge law
  uses the measured opening, lake level and tailwater. The
  [drain](../../rust/demo/mine/drain.gd) debits the finite lake once,
  then distributes exactly that many millilitres by pressure and wet
  opening height. The inlet only feeds the lower level.
* The [Rust solver](../../rust/voxel-core/src/destruction/flood.rs)
  advances a 32 × 48 grid of 50 cm water columns at 60 Hz. Adjacent
  columns exchange water under a level difference with inertia and
  drag. A cell can donate at most a quarter of its starting water per
  face. The gallery mask follows the two excavated routes. Its outer
  boundaries are closed. The shader samples the resulting depths and
  velocities.
* Every 12 steps after release, downward Jolt queries sample the
  pile. Below a local crest the model admits flow through 8% of the
  wet section. Above the crest it uses full width. This is an assumed
  permeability. The grid does not resolve individual cracks or subtract
  the displaced solid volume. Water affects the player's movement.
  It does not carry away the rigid debris. There is no network or save
  state in this local experiment.
* The [isolated test](../../rust/voxel-core/tests/mine_flow.rs) closes
  both paths, then opens the bypass alone and checks for zero main-line
  transfer. With the bypass closed it checks a tall porous bank and a
  low bank that overtops. The probe checks the sum of signed transfers
  against downstream storage and the lake debit against total storage.

## Performance

| Device | Clear frames/s | Rubble frames/s | Rubble frame p95 ms | Median wet update ms |
| --- | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 120.62 | 120.43 | 8.61 | 0.15 |
| Galaxy A16 | 51.98 | 53.32 | 23.24 | 0.61 |
| Galaxy S26 Ultra | 117.29 | 116.85 | 8.85 | 0.32 |

Each timing pass advances 1,560 fixed steps with one render per step.
Frames/s measures replay throughput. Water update time includes flow,
pile sampling and submitting the surface texture. GPU drawing happens
separately. The 1280 × 720 viewport uses 75% 3D scale on A16 and full
scale elsewhere. Each device ran each route once for timing and again
for recording. The movie shows every third frame at 20 fps.

The first stream draw stalled the original A16 rubble run for 664 ms.
Preparing the jet and spray during loading reduced the longest frame
from the breach through the next three frames to 26.23 ms. The full
run still had an 86.45 ms frame during the opening view. These short
tests do not establish sustained frame rates.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-11-endurance/README.md#reproduce).
Use a current release extension for both platforms. Keep the two
devices awake, use a fresh install and leave the raw output outside Git.
Run the phones in sequence if they share the same host port.

```bash
set -e
out=$(mktemp -d)
lab=scripts/physics/flood_lab.py
capture_flood() (
    set -e
    local name="$1"
    shift
    for mode in clear rubble; do
        python3 "$lab" "$out/${name}Timing" "$@" --trial "$mode"
    done
    for mode in clear rubble; do
        python3 "$lab" "$out/$name" "$@" --trial "$mode" --film
    done
)
capture_flood Mac
python3 "$lab" "$out/flood.apk" --export --godot "$GODOT_ANDROID"
run_flood() (
    set -e
    local device="$2" pkg=org.rivenfjord.flood
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/flood.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    capture_flood "$1" --device "$device"
)
run_flood A16 "$A16_DEVICE"
run_flood S26 "$S26_DEVICE"
python3 scripts/physics/flood_report.py "$out" --save "$out/results.csv" --movie "$out/comparison.mp4"
python3 -m unittest discover -s scripts/tests -p test_flood_lab.py
```
