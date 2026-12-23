# R&D 2.2 · Shared motion and local break-up

Keep grouping experimental. With 16,384 visible wedges, sharing motion
until impact cut the number of body updates from 2.65 million to
1.71 million per flight (36%). Frame times showed no repeatable gain.
Every wedge still occupies storage and gets a draw transform.

## Results

Each cell gives the p95 draw interval in milliseconds for the forward
and reverse passes. [All 24 runs](results.csv) include setup, timing,
contact counts and energy. Each flight ran for 180 steps at 120 Hz.
Capture ran separately. These short runs include display pacing.

| Device | Independent | Split on impact | Distant dust | Split, 6,912 wedges |
| --- | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 8.44 / 8.63 | 8.43 / 8.67 | 8.45 / 8.70 | 8.47 / 14.10 |
| Galaxy A16 | 56.34 / 33.32 | 33.71 / 33.47 | 23.57 / 22.92 | 22.62 / 22.59 |
| Galaxy S26 Ultra | 8.83 / 8.74 | 8.71 / 8.72 | 8.62 / 8.70 | 8.68 / 8.74 |

The first A16 control took 605 ms to prepare and had a 123 ms draw.
The last control slightly beat the grouped run. Keep both. The second
Mac run at 6,912 pieces included a 653 ms draw of unknown origin.
Two passes cannot establish the cause of these outliers.

The middle tier is worth testing on A16 in a game scene. Its 85 mm
pitch gives 510 mm across a pillar versus 512 mm at 64 mm pitch.
It changes visible detail. Dust omits pair contacts and retains more
energy. Neither treatment establishes an equal-quality speedup.

## Workload and checks

The [scene](../../rust/demo/tools/group_lab.gd) launches alternating
pillars at steps 0 and 36. Four triangular prisms in each square share
an initial velocity across all three full-detail runs. The second wave
stays visible and still until launch. The controls use the same shader,
so comparison with earlier randomised launches would be misleading.

* Independent mode resolves each wedge as a sphere.
* Grouped mode combines four siblings at launch. One sphere at their
  centre has four times the mass but the same radius. This approximation
  misses some contacts at the edges. A closing speed above 2 m/s, a
  floor impact above 1 m/s or a wall crossing releases the four children
  with their offsets and common velocity intact. Spin is visual.
* Dust retains each group and only hits the floor and perimeter.
  The camera is identical in every treatment. Dust models a possible
  distant effect, with no camera-driven switch in this experiment.

The [audit](../../rust/scripts/physics/group_lab.py) checks the contact
oracle, the clock and ownership on every step. Active bodies plus three
times intact groups must equal the released count. The two waves start
with matching translational and potential energy at full detail.
No step showed a positive aggregate energy change at the precision of
[the earlier diagnostic](../rd02-1-realtime/README.md). Final energy
differs between modes. The test only merges at launch. It does not
measure regrouping after separation or server-authoritative collisions.

## Reproduce

From `rust/`, follow [the real-time run](../rd02-1-realtime/README.md#reproduce).
Use `scripts/physics/group_lab.py` as the lab and
`org.rivenfjord.group22` as the temporary Android package. Keep
`--film` for the separate viewport passes. Replace the final reporting
command with the following commands.

```sh
python3 scripts/physics/group_lab.py --report "$out" > "$out/results.csv"
python3 scripts/physics/group_movie.py "$out" "$out/comparison.mp4"
python3 -m unittest discover -s scripts/tests -p test_group_lab.py
```
