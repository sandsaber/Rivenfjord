# Secondary contacts and small debris · stage 9.1c

All three contact policies use the [9.1b piece budget](SPLIT_DEBRIS.md). Each castle runs
its own local Jolt simulation. The standalone server, network format and
save schema are unchanged. Public release remains on hold.

## Two independent switches

From `rust/`, run `bash demo/start.sh -- --split-debris --control-contacts --filter-chips`.
Configure the [pool](../demo/addons/rivenfjord/debris.gd) before activation.
Use the same switches on reload. Both default to off.

- **Ranked hits** (`--control-contacts`). The pool keeps up to eight
  static targets. Larger mass times squared closing speed wins. Stable
  target and source names, generation, point, direction, mass and local
  centre break ties. The same comparison selects the strongest hit per
  target, replaces the weakest at capacity and picks the next request.
  This orders the candidates that reached the queue. It cannot make two
  solvers generate identical contacts.
- **Small chip filter** (`--filter-chips`). Two independent impact hulls
  from the same nonempty source ID can pass through each other. Each must
  have at most 0.5 m³ of occupied samples and mass at most 800 kg. At 25 cm
  pitch that is at most 32 samples. This includes separate hits on the same
  source. Compound shapes, intact releases and joined bodies stay outside
  the filter. Pair exceptions leave picking layers intact. Editing, freeing
  or recycling a piece removes its exceptions. Restore rebuilds them.

The baseline spends a wall strike as soon as the queue takes it. In
ranked mode a rejected, displaced or busy request leaves the piece armed.
Acceptance spends it before the moving-body and terrain queue runs, even
if the accepted edit later fails to publish. A pooled node receives a
new serial on each use. A waiting wall request checks the serial and
volume, allowing an assembly to split while the hit waits.

## What the counters mean

The optional [contact log](../demo/addons/rivenfjord/contact_log.gd)
records the physics tick, stage, source, target, chain depth and score.
It holds up to 4,096 entries and counts overflow. It starts at the queues
after speed, material and source checks. A wall candidate is the best
qualifying point for one piece. A pair candidate can be one of several
reports for the same manifold. Scores use different scales in each queue.

The [report](../scripts/physics/secondary_contacts.py) matches each
candidate to one outcome. Wall hits count published cuts. Other hits count
accepted strikes on terrain or moving debris, including work still subject
to a later build. On A16 the ranked film recorded a request from
`CaveGatePost-1` to `Court0_0` that ended without publication at tick 379.
The log does not distinguish an empty cut from cancellation at that point.

## Recorded runs on 22 December 2026

The Mac used Godot 4.8 and Metal. The SM-A166B used Godot 4.7.1 and Vulkan.
Both used four voxel workers, low quality, 60 Hz simulation and the
[per-impact schedule](PUBLICATION_REPLAY.md). Filmed runs recorded 258
viewport images each at 1280 × 720. Repeats skipped image transfer.
Mac repeats were headless. These runs measure behavior, not uncaptured FPS.

| Recording | Wall cuts / candidates | Other accepted hits | Pairs excluded | Peak debris bodies | Spire displacement |
|---|---:|---:|---:|---:|---:|
| Mac baseline | 7 / 8 | 0 | 0 | 55 | 0.565 m |
| Mac ranked | 3 / 4 | 1 | 0 | 50 | 2.401 m |
| Mac ranked and filtered | 4 / 4 | 0 | 4 | 51 | 2.636 m |
| A16 baseline | 5 / 6 | 3 | 0 | 62 | 4.311 m |
| A16 ranked | 3 / 4 | 2 | 0 | 54 | 3.556 m |
| A16 ranked and filtered | 6 / 6 | 1 | 5 | 59 | 4.152 m |

A pair excluded at activation might never touch. The counts measure
exceptions installed, not contacts avoided. Neither film establishes a
speedup. Keep the filter experimental until a pile test measures solver
cost and checks whether a player can pass through the same gate after
reload.

Across the [twelve traces](benchmarks/contacts-91c/traces.zip) all 99
candidate reports had a matching outcome. Of 59 wall offers, 54 published,
four were replaced and one ended without publication. Of 40 pair reports,
12 were accepted, 15 were weaker than a previous report, 11 were replaced
and two were stale. No trace overflowed. All runs preserved the initial
four contact records, 20 direct pieces, source sample counts and ordered
structural transfers. The native revision was `5c1301f7b`.

**The motion and timing check still exits nonzero.** The Mac baseline
film and its repeat ended at 0.565 and 0.989 m. The Mac filtered repeat
ended at 0.618 m. The threshold is 1 m. The A16 ranked repeat activated
Raven at tick 317 instead of 312. The [full report](benchmarks/contacts-91c/results.json)
includes these cases. No timing miss occurred in the six films.

## Independent checks

The [lane fixture](../demo/tools/chip_probe.gd) restores six copies of
a real 203.125 kg crop and sends them towards one another in three pairs.
With filtering on, only the matching pair of impact hulls crossed. The
different-source pair and the pair with a compound body collided.
All six ray picks succeeded and clearing the pool removed the exceptions.
The probe ran before every recorded castle on both devices.

The [queue test](../demo/tools/contact_check.gd) submits nine targets in
opposite orders, checks the same eight win in order, and exercises busy
targets, refusal, competition with a ground hit and pooled node reuse.
Run it from `rust/` with the current extension.

```sh
bash demo/start.sh --headless --fixed-fps 60 --script res://tools/contact_check.gd
bash demo/start.sh --headless --fixed-fps 60 --script res://tools/damage_check.gd -- --control-contacts --filter-chips
```

## Repeat the comparison

Follow the [9.1 device setup](PHYSICS_REPLAY.md#reproduce-from-rust).
Export a fresh probe and launch one trial at a time. Use a new directory
for each recording.

```sh
flags=(--film --split-debris --offsets 8 14 34 22)
python3 scripts/physics/rockfall.py "$out/Mac-base" "${flags[@]}"
python3 scripts/physics/rockfall.py "$out/Mac-rank" "${flags[@]}" --control-contacts
python3 scripts/physics/rockfall.py "$out/Mac-filter" "${flags[@]}" --control-contacts --filter-chips
```

Replace Mac with A16 and append `--device "$ANDROID_SERIAL"` for Android.
Stop the probe before each device run. Repeat in reverse order without
`--film` in directories prefixed with `repeat-`. The analyzer writes its
report and optional film before returning motion or timing failures.

```sh
python3 scripts/physics/secondary_contacts.py "$out" --out "$out/results.json" --movie "$out/comparison.mp4"
work=$(mktemp -d)
unzip -q docs/benchmarks/contacts-91c/traces.zip -d "$work"
python3 scripts/physics/secondary_contacts.py "$work" --out "$work/results.json"
```

## Follow-up · surface detail

The [engine study](CPP_ENGINE_STUDY.md#castle-experiments-after-91b)
suggested three experiments. The queue log adapts Maul3D's explicit
overflow reporting. The filter narrows DVE's debris class to independent
impact hulls of one source. The separate `--surface-chips` option takes
Cubiquity's idea of spending visual detail on exposed faces.

The [emitter](../demo/addons/rivenfjord/fracture_effects.gd) reads the
unreduced triangles that the worker already supplied for collision.
It uses the interior material slot and samples up to 24 triangles per
tile, 96 per hit. Up to 12 triangle centres within one pitch of the
hit capsule become local emission points. This can include older
interior faces near a new cut. When no point qualifies, the usual burst
remains available. Beyond 24 impact radii or 12 metres, whichever is
farther, the actor skips sampling and caps the burst at six chips.

The [wall test](../demo/tools/impact_check.gd) ran on Mac with Metal and
headless. At 5 m it emitted 15 chips from 12 sample points. At 80 m it
emitted six chips without sampling. At both distances, the saved parent
and all five fragment deltas matched the run without surface sampling.
This optional visual follow-up came after the film and device trials.
