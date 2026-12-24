# Assigned exits after two collapses

The crossing study uses [riven-crowd](../../rust/riven-crowd/), a Rust
crate with no external dependencies. The voxel core has no pedestrian
planner dependency. Godot retains the `RivenCrowdGrid` adapter. The
[demo](../../rust/demo/tools/repeat_lab.gd) owns the destination choices,
street directions and closure times.

## Outcomes

Each resident has one assigned market zone, marked by coat colour.
Three destinations share the same reservation table. The two policies
use the same starts, four-step forecast, decision intervals and closures.
In both policies lateral aisles alternate east and west. **Two-way**
permits forward or backward travel between rows. **Outbound** keeps
only the forward direction between rows. This works here because every
occupied cell retains a forward route to the assigned zone.

| Residents | Last arrival, two-way | Last arrival, outbound | Immediate reversals, two-way / outbound |
| ---: | ---: | ---: | ---: |
| 1 | 22 s | 22 s | 0 / 0 |
| 10 | 22 s | 23 s | 1 / 0 |
| 50 | 26 s | 29 s | 4 / 0 |
| 100 | 32.5 s | 35 s | 7 / 0 |
| 1,000 | 91 s | 88.5 s | 77 / 0 |

An immediate reversal returns to the previous distinct cell, even after
a wait. Outbound lanes rule out that move by construction. The comparison
cannot tell which individual turns would have been avoidable on a
different street map. Restricting direction delayed the last arrival by
up to three seconds for groups of 10 to 100. Keep two-way travel available
where a closure may force a retreat.

At 1,000 residents the three zones received 336, 332 and 332 people.
Median arrival improved from 29 to 28.5 seconds and peak waiting
fell from 428 to 410. Total waiting rose from 25,106 to 25,531
half-second intervals. Use clearance time and individual delays together
when deciding whether to direct traffic.

## Scenario and limits

* The plaza has 45 columns and 54 rows on a 1.1 m grid. A fixed
  permutation spreads the residents over the approach. Destination
  choice depends on the starting column and a deterministic offset.
  A zone accepts arrivals anywhere along its 15-cell frontage.
* Two gatehouses replay the same recorded [Jolt room fall](../harbour-routes/README.md)
  at different positions. Passages close at 0.5 and 5.5 seconds. At
  each release the scene rebuilds the directed map before issuing
  the next half-second move. Clients have no advance knowledge of a
  later change. The known gate footprints stay closed after the fall.
* Each device makes its own decisions. The [audit](../../rust/scripts/physics/repeat_lab.py)
  checks starts, personal labels, closures, jumps, duplicate cells,
  turns through occupied corners and arrivals. The [report](../../rust/scripts/physics/repeat_report.py)
  compares every cell in every route between devices. The first
  empty batch, unreachable goal or remaining queue fails the test.
  Limb contacts and physical impacts on pedestrians are outside this
  grid model.
* An unrestricted prototype produced deadlocks when residents with
  different destinations met head-on. Alternating lateral aisles
  address that layout. General deadlock avoidance, an occupied collapse
  cell and arbitrary geometry updates remain open. The crate tests
  include a closure that requires reopening a reverse edge.

## Measurement

Each device draws the first eight seconds of every trip with live
navigation and animation. Every resident is still present in this
window. After both buildings fall the client finishes the route
decisions without drawing each step. The reported last arrival is
simulation time at 0.5 s per decision. Full-trip real-time rendering
has not been measured. Each pair runs once, alternating policy order
with group size. GPU shader time is not isolated.

The [timing summary](results.csv) reports frame intervals, CPU
pose submission per frame and planning per half-second decision.
Planning includes updates to the map and transfer across the Godot
binding. Video capture runs separately, playing the recorded decisions
and both drops on a common clock. The map uses the same route samples.

The output viewport is 1280 × 720. A16 renders 3D at 75% linear scale
on the low profile. Mac and S26 Ultra use the high profile at full
scale. The Mac also built the Android extension during the run.
The planner runs twice per simulated second. The pose timer measures
CPU transform and material updates on every live frame. It excludes
the GPU vertex shader.

## Device results

The table shows 1,000 residents with outbound lanes. Frame and pose
statistics cover the live eight-second window. Planning p95 covers
the full simulated trip, including the two map updates.

| Device | FPS | Frame p95 | Pose submission p95 | Planning p95 | Closure 1 / 2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 120.63 | 8.57 ms | 0.67 ms | 0.39 ms | 0.42 / 0.45 ms |
| Galaxy A16 | 36.70 | 33.73 ms | 8.10 ms | 3.39 ms | 5.13 / 4.05 ms |
| Galaxy S26 Ultra | 119.76 | 8.51 ms | 3.33 ms | 1.98 ms | 2.21 / 2.29 ms |

Every route reached its assigned exit. The audit found no conflicting
reservations or blocked cells on any device. All 30 routes matched
the corresponding traces from before the planner moved out of the
voxel core, including every stationary interval. The table and video
use the final standalone crate through the Godot adapter. Small timing
differences between builds cannot establish a speed change.

## Reproduce

From `rust/`, follow the [harbour setup](../harbour-routes/README.md#reproduce).
Generate one room trace for all devices and set `RIVEN_NAV_TRACE` as
shown there. Use `scripts/physics/repeat_lab.py` as the lab and
`org.rivenfjord.crossing` as the temporary package. Keep the same APK
filename and `--film` option. Replace the final reporting command with
the following checks.

```bash
cargo test --locked -p riven-crowd
python3 -m unittest discover -s scripts/tests -p test_repeat_lab.py
python3 scripts/physics/repeat_report.py "$out" --save "$out/results.csv" --movie "$out/comparison.mp4"
```
