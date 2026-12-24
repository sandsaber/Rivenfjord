# Predicting queues at a harbour crossing

**Keep the forecast optional.** With 100 residents and a fallen building,
the last resident arrived 11 seconds sooner. The busiest crossing lane
carried 18 people instead of 39. The crowd walked farther, 12 people
arrived later and some reversed direction. Small groups on this square
followed the original routes.

## Results

The control and forecast use the same [harbour layout and recorded
Jolt collapse](../harbour-routes/README.md). Each pair below gives the
direct result first. A wait is one person stationary for a half-second
decision interval. Peak waiting counts everyone waiting at once across
the square.

| People | Passage | Last arrival, s | Total waiting, person-s | Peak waiting | Cell moves |
| ---: | --- | ---: | ---: | ---: | ---: |
| 1 | Open | 6.5 / 6.5 | 0 / 0 | 0 / 0 | 13 / 13 |
| 1 | Closed | 10 / 10 | 0 / 0 | 0 / 0 | 20 / 20 |
| 10 | Open | 7.5 / 7.5 | 0 / 0 | 0 / 0 | 136 / 136 |
| 10 | Closed | 10 / 10 | 0 / 0 | 0 / 0 | 155 / 155 |
| 50 | Open | 12 / 11 | 47.5 / 30 | 20 / 17 | 729 / 740 |
| 50 | Closed | 18.5 / 14 | 134.5 / 40.5 | 26 / 19 | 804 / 870 |
| 100 | Open | 17 / 14 | 203.5 / 130 | 44 / 39 | 1,575 / 1,620 |
| 100 | Closed | 29 / 18 | 562 / 195.5 | 56 / 46 | 1,724 / 1,855 |

In the 100-person collapse the median arrival fell from 12.75 to
11 seconds. At 18 seconds the direct policy had delivered 68 residents.
The forecast had delivered all 100. Comparing the same individual
starting positions, 51 arrived earlier, 37 at the same time and 12 up
to one second later. The forecast produced 13 immediate reversals
after removing stationary steps. When the passage stayed open,
the median actually rose from 8.5 to 9.25 seconds. Finishing the whole
group earlier need not help the typical pedestrian.

## Decision rule

The [planner](../../rust/voxel-core/src/terrain/crowd_grid.rs) keeps
`advance` as the direct policy. `advance_balanced` predicts the next
four rounds by running the same reservation rules on copies of the
current positions. Each prediction removes arrivals before the next
round. A forecast without waiting keeps the original first step.

When a queue is likely, a reverse Dijkstra search adds the predicted
cost of entering each cell to its base cost of 10. A moving arrival
adds one unit. A stationary occupant adds three. The new field
prioritises nearer exits by estimated cost and admits straight following
while preserving corner clearance. Only the next step takes effect.
If the sum of unweighted distances would fail to decrease, the group
uses its original step. This limits oscillation at the group level.
It cannot prevent every individual turn.

The horizon covers two seconds at this experiment's walking speed.
It predicts local movement under the current obstacle mask. The
forecast cannot see the scripted collapse in advance. Both policies
receive the same closure after the first step. The forecast still uses
a flat grid, shared destinations and fixed decision intervals.

## Other layouts

The harbour helped select the weights. To check how they transfer,
the [Rust example](../../rust/voxel-core/examples/crowd_routes.rs)
uses a different 25 × 21 grid. A three-cell-thick wall has two
doorways, each one to four cells wide. A fixed permutation fills the
same five starting rows for all 16 combinations. These [64 control
pairs](doors.csv) run without rendering. They cover static doors.

| People | Earlier finish | Tie | Later finish |
| ---: | ---: | ---: | ---: |
| 1 | 0 | 16 | 0 |
| 10 | 16 | 0 | 0 |
| 50 | 13 | 0 | 3 |
| 100 | 13 | 2 | 1 |

Every loss was one step. With 100 people, a one-cell left door and
two-cell right door, the forecast took 91 steps instead of 90 and
increased stationary intervals from 2,117 to 2,233. Test a cost for
immediate reversals and the effect on individual delays before changing
the default.

## Device measurements

[All runs](results.csv) include both the first five seconds and the full
trip. The initial window ends before any exit so that each policy still
draws the full crowd. Full-trip FPS includes a thinning crowd. Planning
time includes collecting active positions, the Rust call and unpacking
the result. The first step and closure also build the obstacle field.
There is one run per device, policy, count and passage state. The order
within each adjacent pair alternates. The Mac also built the Android
extension while measuring. The comparison movie uses separate replays.

All 48 runs finished. The three devices produced identical sequences of
cells for each case. The direct traces also matched the earlier harbour
study. The audit found no shared destinations, turning conflicts or
entries into the water or debris. No terrain rebuilds or uploads were
reported. The check covers grid centres. It excludes physical contact
between animated limbs.

For 100 residents after collapse, the columns show direct / forecast.
Closure includes the field update and the first movement batch after
support loss. Planning p95 covers every half-second decision, including
setup and closure.

| Device | Initial five seconds, FPS | Frame p95, ms | Closure, ms | Planning p95, ms |
| --- | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 120.0 / 120.6 | 8.41 / 8.53 | 0.035 / 0.051 | 0.036 / 0.099 |
| Galaxy A16 | 44.5 / 44.6 | 22.87 / 23.05 | 0.240 / 0.411 | 0.240 / 0.430 |
| Galaxy S26 Ultra | 120.0 / 120.0 | 8.62 / 8.66 | 0.136 / 0.407 | 0.166 / 0.421 |

All output frames measure 1280 × 720. A16 used low detail at 75% linear
3D scale. Mac and S26 Ultra used high detail at full scale. These runs
show the extra planning work but cannot resolve a small FPS difference.

## Reproduce

From `rust/`, follow the [harbour route setup](../harbour-routes/README.md#reproduce).
Generate one room trace for all devices and export `RIVEN_NAV_TRACE`.
In the run function use `scripts/physics/flow_lab.py` as the lab and
`org.rivenfjord.flow` as the temporary package. Keep the same APK filename
and `--film` option. Replace the final reporting command with these steps.

```bash
cargo test --locked -p voxel-core --lib terrain::crowd_grid
cargo run --locked -p voxel-core --example crowd_routes > "$out/doors.csv"
python3 -m unittest discover -s scripts/tests -p test_flow_lab.py
python3 scripts/physics/flow_report.py "$out" --save "$out/results.csv" --movie "$out/comparison.mp4"
```

The [report](../../rust/scripts/physics/flow_report.py) checks the
order of each pair, the route audit, the common starting positions and
every step across the devices. The movie shows both policies after
closure on a shared clock, followed by a map of the 100-person case.
Only the text summaries belong in Git.
