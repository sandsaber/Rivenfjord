# World damage

Stage 6 · [Plan](DESTRUCTION_PLAN.md)

## Try it in the demo

| Time | Input | What changes |
| --- | --- | --- |
| 0 s | Left-click a trunk | The tree falls. Its root stays cleared after reloading. The trunk is temporary scenery. |
| 3.4 s | **P**, then middle-click a crate and a loose piece | Both hits use the material at the contact. Remaining samples stay with their owners. |
| 7.6 s | Aim at dry posts with a 1.3 m brush. Press **G** on each and **Y** on one flame. | Water stops the local fire. The dry section chars and burns through. |
| 11.3 s | Left-click the surviving post with a 1.8 m brush | The lintel and cap lose support. Gravity carries them down. |
| 14.2 s | Left- and right-click the ground | Dig into the signed distance field and fill the hole. |

The playable world adds ten named pieces beside the cabin to the 175
fortress pieces. Both areas share one district, support graph and pool.
The tower shafts are filled stone drums. To build accessible floors,
author hollow walls and openings, revise the layout ID and remeasure
mass, support areas, collision and old-save recovery.

## Ownership and limits

- The closest hit wins. The world checks the owning node before
  dispatch. A deck or an unknown collider blocks the tool. A tree or
  boulder uses an instance transform and a triangle query. The cabin
  keeps its own cut and build tools. A raw imported mesh still needs
  an actor and world registration. The boat, jetty and crystals remain
  scenery.
- A moving strike resolves the actual member under the shape, forks
  its field, reserves up to four slots and checks the sample count
  before replacement. New pieces inherit the rigid velocity field.
  A full pool refuses a strike. A new collision queue keeps the strongest
  eligible approach per physical pair per tick, with eight entries and
  one dispatch per process frame. Changed hosts or volumes invalidate
  queued work. The district limits secondary damage to two generations.
- The demo assigns a quarter of the impacting mass to normal work,
  using reduced mass for two loose pieces. The new path requires at
  least 6 m/s and 250 J for a moving target or 50 kJ for terrain and
  cabin cuts. The solver still supplies the physical impulse. Ordinary
  contact sound and dust confer no damage.
- `VoxelToolLodTerrain.settle_sdf_step(origin, size)` searches a loaded
  homogeneous SDF window with each dimension between 3 and 32. The
  result counts solid samples moved, zero means stable and −1 means
  rejection. The demo rotates up to eight 15 × 21 × 15 windows, one step
  every three physics ticks. Border-connected terrain remains fixed.
  An enclosed island needs a known landing. It descends in the field,
  so it never needs a second rigid owner. Saves wait for queued steps.
  This first pass has no tumbling soil or persistent granular piles.
- Up to eight fixed members can burn. Heat at ignition is followed by
  a slightly wider pulse 0.12 m higher after 72 eligible physics ticks.
  After another 72 ticks, operation 5 consumes char within the original
  patch. Water stops a nearby fire and emits a steam cue. Heat stays
  on the same member. A district snapshot stores the local position,
  radius, phase and remaining ticks under the source ID. Streaming
  pauses the clock. Older snapshots default to an empty fire map.

## Measurements on 20 December 2026

Apple M5 Pro, Godot 4.8, Metal Mobile, high profile, release extension,
fullscreen viewport 3456 × 2104, 60 FPS cap. One short Jolt run per
scenario with two seconds of warm-up and eight seconds requested.
These are desktop spot checks. The fixed-tick recording below is separate.

| Scenario | Frames | Mean FPS | p99 frame | Longest frame |
| --- | ---: | ---: | ---: | ---: |
| Explore | 481 | 60.00 | 18.58 ms | 19.59 ms |
| Edit | 480 | 59.99 | 21.52 ms | 24.03 ms |
| Collapse | 578 | 59.99 | 22.01 ms | 23.52 ms |

The two collapse waves first moved after 218 and 268 ms. The median
edit-to-next-frame interval was 33.3 ms. In the separate mixed route
the cut and repair reached presentation in 22.8 and 22.1 ms on Jolt,
24.7 and 22.9 ms on Godot Physics. Both runs matched 16 saved bodies
and returned all eight interaction rays during concurrent motion and
editing. No A16 measurement was taken for this stage.

The uncapped standalone fracture check exposed a first-cut race
against the 6 ms publication budget. In a slow run 8 of 16 tile shapes
were live on the first visible frame. Initial standalone strokes with a
normal budget now leave the original in place while the last shapes
finish. Three probe runs passed, including one that needed an extra
process step. The capped, short-budget and coordinated paths retain
their existing scheduling. The timing table and video above predate
that standalone fix.

## Reproduce

From `rust/`, launch with the current release extension. The damage
check runs in a fresh save. It covers an unknown collider, capacity,
a repeated strike, tree persistence, a malformed fire clock, a mid-fire
checkpoint, streaming, restart, water, burn-through, terrain settling,
reciprocal contact reports and a physical drop. Both physics backends
preserved 735 samples across the crate hits. The injected pair test
increased the piece count from seven to nine. The separate solver
drop made one terrain cut.

```sh
godot --headless --path demo --script res://tools/world_damage_check.gd
godot --path demo --exclusive-fullscreen --max-fps 60 \
    --script res://tools/world_interaction_check.gd -- --profile=high
work=$(mktemp -d)
godot --path demo --resolution 1920x1080 --write-movie "$work/world.avi" \
    --fixed-fps 60 --script "$PWD/scripts/capture-world.gd" -- \
    "$work/frames" >"$work/capture.log" 2>&1
bash scripts/encode-castle.sh "$work/frames" "$work/world.avi" \
    "$work/capture.log" "$work/world.mp4"
```

The camera and target rays are scripted. The recording uses the live
world tools, prepares three fields before the first frame and keeps game
audio aligned with all 1,080 frames. Use the [benchmark protocol](COAST_BENCH.md)
for larger comparisons.
