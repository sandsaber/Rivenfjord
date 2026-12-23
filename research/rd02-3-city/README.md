# R&D 2.3 · Local GPU debris in a shared city

Three clients watched the same Jolt room collapse with three different
fragment counts. Each accepted all 261 snapshots in each of three
sessions. The two timing runs with and without local debris had matching
world checksums, town damage, breach masks and water volume at every
broadcast. The effect remains opt-in.

## Timing

[Results](results.csv) cover one uncaptured run per mode. The window
starts when house 117 loses its last bearing and covers the next 90
server ticks (1.5 s). The client measures intervals between presentation
updates in that window. Full-session FPS and draw intervals come from
the existing frame probe. Setup precedes the network connection.

| Client | Local pieces | Setup | Window p95 off | Window p95 on | Session FPS on |
| --- | ---: | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 32,000 | 78 ms | 19.23 ms | 19.16 ms | 60.0 |
| Galaxy A16 | 6,912 | 3,120 ms | 28.33 ms | 29.16 ms | 51.5 |
| Galaxy S26 Ultra | 16,384 | 1,009 ms | 15.72 ms | 15.86 ms | 95.3 |

The A16 intermediate tier stayed below 33.33 ms at p95 during this
collapse. A single pair of runs cannot establish the cost of a
sub-millisecond difference. The Android setup delay is much larger.
Measure pipeline creation and buffer preparation separately before
using this effect during play. The Mac client has a 60 FPS cap.

## Checks and boundaries

* The [client](../../rust/demo/tools/city_debris.gd) follows the bearing
  mask of house 117. It spawns one local effect on the transition to zero
  at tick 582. The effect uses the house transform and the
  [group solver](../rd02-2-groups/README.md) with two waves. Each
  client uses a fixed experimental budget. These pieces approximate
  loose rubble and never enter Jolt, wall queries, water or saves.
* At every accepted snapshot the client casts four rays from inside
  the house through the usual wall selection code. All three clients
  saw intact wall masks 15, 11, 9, 8 and 0 at ticks 0, 450, 504, 564
  and 582. This tests standing walls. It does not test cover behind
  fallen furniture or player navigation.
* The [audit](../../rust/scripts/physics/city_debris_report.py)
  compares every change in the local breach mask checksum against the
  server. Five houses broke and the cellar held 28,510,527 ml at the
  end of both timing runs. All clients completed 180 GPU steps with
  consistent group counts and no truncated contact searches.
* The separate recording shows live viewports by host arrival time.
  The median spread was six server ticks and the maximum was twelve
  (100 and 200 ms). This includes capture and transfer. On A16 the
  last GPU step finished at tick 715 during capture and 674 without it.
  The second breach appeared at tick 327 in the recording and 324 in
  the timing pair. The recorded session ended with 28,461,805 ml on all
  clients. Compare water states within a shared session or across runs
  with matching input ticks.

## Reproduce

Use the [city setup and run function](../rd01-12-city/README.md#reproduce)
from `rust/`. Keep the fresh installs, reverse ports and cleanup.
Add `--city-effects "$effects"` to both `android_client.py` and
`measure_frames.py` in the function. For `record` keep `--record`
and leave the restart array empty. Run the following in place of
the original study's calls.

```bash
effects=on
run_city on cached
effects=off
run_city off cached
effects=on
run_city record cached
python3 scripts/physics/city_debris_report.py "$out" --save "$out/results.csv" --movie "$out/comparison.mp4"
python3 -m unittest discover -s scripts/tests -p 'test_city*.py'
```

The timing comparison requires identical server states. If a scheduled
glass strike arrives at a different tick, retain both traces and check
the request timing before drawing conclusions. Store raw captures,
logs and builds outside Git.
