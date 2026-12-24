# R&D 4.4 · The flooded deck

A load of 1,344 sand and 1,344 gravel cells broke a timber deck over
a mine channel. The deposit reduced discharge. Water moved part of
the deposit into a downstream collector before a separate excavation
opened a side route. The release developed gradually. None of the
runs returned to the original mean flow by the final window.

Keep the [coupled model](../../rust/voxel-core/src/destruction/wet_deck.rs)
experimental. The playable mine, server and saved world formats keep
their existing behaviour. The [next test](../rd04-plan.md#stages)
compares CPU and GPU scheduling at equal quality.

## What reached the other side

Mean signed discharge in m³/s at the midsection, measured without
recording. The two phones agreed to the precision shown. The pinned
arm uses the same wet pine, Jolt bodies and water as the free pine
arm. It disables erosion of the deposit. All arms excavate at tick
420. See [protocol](protocol.md), [summary](summary.csv) and
[per-tick measurements](live.csv).

| Device | Deposit | Before failure | Jam | Before digging | After digging |
| --- | --- | ---: | ---: | ---: | ---: |
| Mac M5 Pro | Pinned pine | 1.569 | 0.634 | 0.376 | 0.636 |
| Mac M5 Pro | Pine | 1.569 | 0.634 | 0.554 | 0.904 |
| Mac M5 Pro | Oak | 1.569 | 0.723 | 0.283 | 0.705 |
| Galaxy A16 and S26 Ultra | Pinned pine | 1.569 | 0.634 | 0.374 | 0.627 |
| Galaxy A16 and S26 Ultra | Pine | 1.569 | 0.634 | 0.562 | 0.992 |
| Galaxy A16 and S26 Ultra | Oak | 1.569 | 0.729 | 0.308 | 0.767 |

Just before excavation the pine arm passed 47% more water on Mac
and 50% more on the phones than its pinned control. This is a
comparison at the same time and reservoir heads. The flow first fell
in both arms. Erosion did not immediately increase it. Oak changed
both the failure tick and the mass of floating timber. It has no
matching pinned oak run, so the pine comparison cannot establish the
isolated effect of erosion on oak.

The first sustained head release occurred at ticks 229 and 254
for pine and oak on Mac and 230 and 249 on both phones. By tick 419
the collector held 4,397.5 kg of the original 9,240 kg for pine on
Mac and 4,369.375 kg on each phone. Pinned pine exported zero.
The open pine arm on A16 finished with 5,685 kg in the collector,
1,723.75 kg excavated and 1,831.25 kg still in the channel.
Every tick balanced both grain types and water to the millilitre.
All nine films matched their corresponding timing runs on every
recorded non-timing field across 540 ticks, including mean timber
position and aggregate force at the reported precision. The rigid
trials differ across platforms. A matching balance does not imply
identical motion.

## Failure and ownership

The [scene](../../rust/demo/tools/wet_deck_lab.gd) uses the mine's
[timber catalogue](../../rust/demo/mine/timber.json) and a 4 m beam
with a 25 cm square section. Six identical spans share the load. A
single [beam](../../rust/voxel-core/src/destruction/timber.rs) represents
their common failure and split pattern. The rig takes the initial
load, then transfers up to 200 N more per beam each tick after tick 96.
The applied load is capped by the weight of the pile divided by six.
The beam calculation includes its own weight.

| Profile | Intact beam mass | Limit | First failing load per beam | Tick | Seconds |
| --- | ---: | ---: | ---: | ---: | ---: |
| Dry pine | 120 kg | 7,224 N | 7,400 N | 133 | 2.217 |
| Wet pine | 144 kg | 5,153 N | 5,200 N | 122 | 2.033 |
| Dry oak | 180 kg | 12,138 N | 12,200 N | 157 | 2.617 |
| Wet oak | 216 kg | 9,357 N | 9,400 N | 143 | 2.383 |

The [controls](controls.csv) include full shoring and a support
restored at tick 110. Both divert the load before failure. The
repair control unloads the beam. It does not repair broken material.
After a split each 128-cell beam has two 64-cell owners. Twelve Jolt
half-beams take over once, with a prescribed separation velocity.
Wood remains rigid. No timber mass enters the grain ledger.

Each point sample receives buoyancy, damping and drag. The [water
solver](../../rust/voxel-core/src/destruction/flood.rs) applies the
opposite horizontal impulse to the sampled water. The [signed-current
test](../../rust/voxel-core/tests/wet_deck.rs) reverses the current,
checks drag direction and balances the paired impulse. Eight samples
per half-beam estimate displacement from the previous free surface.
Projected wood raises the effective floor, capped at 35 cm per cell.
A coarse 16 × 4 box surface supports timber on the deposit. Airborne
grains do not resolve individual contacts with moving planks. The
initial drop and subsequent settling use discrete moves. The coupled
model has no validation against physical observations.

## Water and sediment

The channel measures 8 × 4 m. The 32 × 16 finite-volume grid stores
one integer water volume per column. A 360-step warm-up establishes
flow. The end columns reset to 0.64 and 0.22 m of water-equivalent
depth after each update. Both signed exchanges enter the ledger.
The measurement face lies at x = 3.75 m. Positive discharge points
downstream. Pore flux is a subset of that discharge.

With water-equivalent depth $d=V/A$, bed height $b$ and void fraction
$φ$, the height above the effective floor is

$$
h=d+(1-φ)\min(b,d/φ).
$$

Four bottom-connected grain columns supply one mean bed height.
An empty pore stores no water. A submerged stack raises the free
surface by its solid volume per area. Lowering the bed changes
capacity without creating or deleting water. The deck uses $φ=0.4$.
A separate fraction of the submerged face transmits flow, from
0.035 for sand to 0.16 for gravel, interpolated by cell count.
Water above the crest uses the open width. The original mine grid
keeps its existing storage rule and 0.08 transmission.

The [grain field](../../rust/voxel-core/src/destruction/grains.rs)
uses 12.5 cm cells. Sand weighs 3.125 kg per cell and gravel weighs
3.75 kg. After twelve falling ticks the rig schedules gravity every
other tick. Once more than half the load has deposited, integrate
the head difference between water columns 9 and 19 minus 0.18 m,
with a floor of zero. Above 0.175 m·s and with excess head still
positive, unlock surface transport on the next step. This models
a weakened bed. It does not solve transient pore pressure.

Transport uses disjoint horizontal pairs, alternating parity each
tick. Signed local velocity plus a signed head speed sets the direction.
A wet surface grain can move one cell and climb one cell over an equal
bed. Each move damps the local face velocity by 1%. Gravity and
transport run as distinct substeps. The central 14 fine lanes can
erode. The collector removes up to one surface grain per lane at
fine column 45. Tick 420 separately excavates the front eight lanes
across the reach. The scour band, collection and thresholds are
game parameters. They do not predict a natural breach time.

## Separate gate controls

The [gate example](../../rust/voxel-core/examples/wet_gate.rs) closes
the ends and starts the wet arms at 2.5 m head on one side of a gate.
Each stocked case uses 3,072 grains. The loose and dense beds start
at 2.0 and 1.6 m with identical solid volume and water volume.
The dry comparison has no water. Both wet beds replay the same dry
collapse to isolate the storage and transmission rules. Column
averages represent a single 25 cm wide strip. The [profiles](gate.csv)
record the last column with at least 5 cm of water-equivalent depth
and the last occupied sediment column. At tick 30 the sediment front
was at cell 18. The clear, loose and dense water fronts reached cells
19, 17 and 18. At tick 180 the loose bed passed 538,209 ml through
its pores and the dense bed passed 109,667 ml. These controls do not
establish wet grain dynamics or real permeability.

## Cost and recovery

The [12 paired groups](pairs.csv) per device omit Jolt and rendering.
Each run creates a fresh grid and takes 540 steps through the binding.
The active queue visited 118,920 sources against 333,554 for dense
stepping with whole-bed sleep. Both produced the same per-tick state
in the audit. Queue maintenance still lost [all 36 pairs](schedule.csv).

| Device | Dense → active, median ms | Paired time increase | Pine frame p50 / p95 / max, ms |
| --- | ---: | ---: | ---: |
| Mac M5 Pro | 9.49 → 10.21 | 7.8% | 8.33 / 8.55 / 14.40 |
| Galaxy A16 | 33.36 → 34.85 | 4.3% | 22.26 / 32.90 / 33.99 |
| Galaxy S26 Ultra | 10.78 → 11.69 | 8.5% | 8.33 / 8.69 / 9.97 |

Frame intervals come from one separate uncaptured visual run per
device and configuration, including Jolt, the active queue and the
[renderer](../../rust/demo/tools/wet_deck_stage.gd). The 60 Hz simulation
clock is fixed. Mac disables VSync. The phones retain display pacing.
The pine run spent 2.50, 12.71 and 5.90 ms respectively regrouping
grains into water columns across 540 steps. These timers are inside
the solver. Do not add them to elapsed time. The report has no GPU
fence timings, temperature trace or power comparison.

Tick 132 captures a local mid-fall checkpoint in the no-body pine
control. It contains the beam archive and an in-memory copy of grid,
queue, hydraulic state and counters. Restoring it and completing
the run matched the continuous state. A Rust test compares every
subsequent tick. The live Jolt poses, disk restart and late join
remain for 4.6. For 4.5, keep dense stepping with sleep as a baseline
and measure the cost of moving active data between processors.

The first Mac scene attempt rejected a packed array constant. It
ran after replacing that constant with an instance variable. One
timing launch found its local port busy and produced no samples.
The recorded Mac groups used a free port. Both failures preceded
their measured trials.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-support/README.md#reproduce).
Build both release extensions first. The captures use Godot 4.8 on Mac
and one Godot 4.7.1 Android APK. We ran the two phones concurrently via
different local ports. These commands reuse a single port sequentially.
Use disposable installs, Pillow and FFmpeg. Keep the movie, logs, ADB
selectors and raw traces local.

```bash
set -e
cargo test --locked -p voxel-core --lib --test wet_deck
python3 -m unittest discover -s scripts/tests -p test_wet_deck.py
out=$(mktemp -d)
cargo run --locked -p voxel-core --example wet_gate > "$out/gate.csv"
lab=scripts/physics/wet_deck_lab.py
capture_wet_deck() (
    local name="$1"
    shift
    python3 "$lab" "$out/${name}Timing" "$@"
    python3 "$lab" "$out/$name" "$@" --film
)
capture_wet_deck Mac
python3 "$lab" "$out/wet_deck.apk" --export --godot "$GODOT_ANDROID"
device_wet_deck() (
    local device="$2" pkg=org.rivenfjord.wetdeck
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/wet_deck.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    capture_wet_deck "$1" --device "$device"
)
device_wet_deck A16 "$A16_DEVICE"
device_wet_deck S26 "$S26_DEVICE"
python3 scripts/physics/wet_deck_report.py "$out" --save "$out/tables" --movie "$out/comparison.mp4"
```
