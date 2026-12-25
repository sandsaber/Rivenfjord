# Castle collapse motion review

20 December 2026 · `73b3a9b14` · Godot 4.8 stable · Apple M5 Pro · macOS arm64

## Why a fast frame can still show a jump

The north wall moved several metres between physics updates. In the
recorded collapse the centre of mass of `NorthWall1Sill` rose from 28.905 m
to 30.882 m between samples 46 and 47. Its reported vertical velocity at
sample 47 was **−0.254 m/s**. One tick later it fell 1.255 m. The camera
was fixed. The displacement is present in physics state before considering
the renderer, camera smoothing or decoration.

This is consistent with the physics solver separating overlapping shapes.
Several experiments support that diagnosis. The relative contribution of
each individual contact in the full collapse remains unknown.

- In an isolated `RavenBase` cut, the first centre-of-mass step was 1.153 m.
  The first contacts included the courtyard, north foundation and cave
  gate. Ignoring just the courtyard brought that step down to 0.260 m.
  Excluding the neighbouring north footings, cave gate and last bridge
  pier as well reduced it to 0.003 m. These exclusions are diagnostic only.
- With all collision response disabled the first step of every piece was
  2.7 mm downward, consistent with one 60 Hz gravity step. Keeping static
  contacts and removing interactions between moving pieces still left eight
  of 34 first steps above 10 cm. A bridge-only cut had none.
- Opening all 256 collision-box slots instead of 32 still left 16 of 34
  first steps above 10 cm in one run. A Jolt trial reduced that count to
  five, but one piece still rose about 3 m over the run.
- Lowering the box solver bias alone spread the correction over time.
  In that recording `NorthFoot1` still climbed 3.005 m. Smoothing a bad
  separation can conceal the initial jump while the wall floats upwards.

## Where the overlap comes from

The [citadel](../demo/fortress/citadel.gd) places deep foundations according
to low points in the terrain. The [collapse fixture](../demo/fortress/district.gd)
cuts a horizontal band at 23% of each foundation's height. For `NorthFoot1`
the top of that band is at 14.255 m. A 33 × 33 sample of the generator over
its footprint reached 17.421 m. A newly released section can therefore start
well inside the hillside. Raising the test cut above the highest sampled
point largely removed this wall's lift but left jumps in the towers.

Some masonry overlaps even without terrain. The nearest corner of
`Court0_0` is 2.12 m from the centre of the Raven tower. The tower's base
extends at least 3.5 m from the centre. The gallery also projects into
neighbouring walls. [Box decomposition](../voxel-core/src/destruction/debris.rs)
adds half a sample on each side of an occupied cell and can bridge gaps
when the shape budget is exhausted. An intact piece may still display its
[original mesh](../demo/fortress/attachments.gd) while using those boxes.

The [support graph](../demo/fortress/structure.gd) releases one wave at a
time. The district starts up to three releases per pass. The [debris pool](../demo/addons/rivenfjord/debris.gd)
can activate a piece while adjacent pieces are still static. In the recorded
run the base of Raven was published at frame 33 and its spire at frame 59.
Contact order changes between runs as worker results arrive.

## Same-cut experiment

The experiment ran in a separate copy of the demo. None of these settings
are enabled by this review. The cuts, visual assets, masses, gravity,
physics rate and Godot Physics backend stayed the same.

1. For the six axis-aligned foundations, trim the bottom of each collision
   box to the highest terrain sample in its footprint plus 6 cm. Use an
   11 × 11 grid per box. Omit a box if less than 1 cm remains.
2. For intact convex Raven and Beacon parts, use a convex shape from the
   original mesh with a 1 mm margin.
3. Set `custom_solver_bias` to 0.025 on the moving shapes. The project
   default on this build was 0.8.

The fixture follows [the capture route](../demo/tools/coast_capture.gd).
Break RavenBase, BeaconBase, NorthFoot0, NorthFoot1, Pier1 and Pier2 at
frame 30. Run at a fixed 60 steps per second, smooth meshes, medium
profile, interpolation off. Sample `body.to_global(body.center_of_mass)`
and velocity at each physics tick. The first step is the distance between
the first two samples of a body. The upward step is the largest positive
change in Y during its first 30 intervals. Total rise is the highest Y
above its first sample over the full observation.

Three headless trials per configuration used 240 frames and disabled
secondary damage to isolate the same 34 structural pieces. Physics and
collisions remained active. Ranges are the smallest and largest trial
results. These fixed-step traces measure motion, not frame throughput.

| Per trial | Original | Experiment |
| --- | ---: | ---: |
| Pieces moving over 10 cm on the first step | 14–19 of 34 | 0 of 34 |
| Largest first step | 1.154–1.330 m | 0.034–0.036 m |
| Largest upward step | 1.215–2.888 m | 0.013–0.014 m |
| Largest total rise | 0.527–3.443 m | 0.007–0.023 m |

The separate 270-frame Metal recordings at 1280 × 720 kept secondary damage
enabled. Of the 34 initial pieces, 21 moved over 10 cm on their first step
in the original and zero in the experiment. Later impacts produced three
additional bodies in the original and six in the experiment. The altered
contacts changed which walls fell and when. A smoother trace alone does
not establish a physically correct collapse.

Some headless probes reported four audio objects at shutdown. A verbose
repeat identified two WAV streams and two playback objects. The rendered
recordings closed cleanly. The effect of the fixed-step probe on audio
teardown needs a separate check.

## Recommended work, in order

1. **Measure motion at handoff.** Add a permanent fixed-step test for the
   six cuts, a single tower, a bridge, an arbitrary brush cut and the
   ten-support benchmark. Track first-step displacement, vertical drift,
   one-tick displacement relative to velocity, rotation, contacts,
   missing bodies and time to settle. Separate pieces released by gravity
   from deliberate impact impulses. The [existing benchmark](COAST_BENCH.md#product-goals)
   checks frame times and workload completion. Its 100 ms body sampling
   cannot catch every one-tick jump.
2. **Remove initial overlap at the source.** Keep buried material anchored
   where it actually meets the live terrain. Split at the exposed boundary
   and remove intersecting volumes from adjacent structural solids. Check
   original and edited terrain, tunnels, overhangs and restored saves.
   The experiment's height-only clipping can remove valid collision
   surfaces and leave the visible mass unsupported. Avoid shipping that
   shortcut or changing the cut height to pass the test.
3. **Coordinate handoff.** Prepare the relevant support group together.
   Replace its old static shapes and activate its new bodies at one physics
   boundary. Bound the group cost and preserve rollback, momentum, contacts
   and material accounting. Use source hulls only for verified convex
   pieces. Give concave pieces a decomposition that preserves openings.
4. **Protect active debris.** The ten-support run produced 65 pieces against
   a 64-body pool and recorded an eviction. Prefer sleeping, distant pieces
   for consolidation. Measure visible removals, secondary damage and
   persistence before raising the budget.
5. **Then evaluate presentation.** Compare 60 and 120 Hz rendering against
   the same 60 Hz physics trace. Reset interpolation on activation, reuse
   and teleport. Check the camera and attached trim separately. A smoother
   render cannot correct an upward jump in the simulation.
