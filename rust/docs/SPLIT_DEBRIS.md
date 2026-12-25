# Gameplay debris and local chips · stage 9.1b

The four direct impacts created **20 physical pieces instead of 39**.
All 17,708 directly struck solid samples remained in editable bodies.
The actors emitted 105 short-lived local chips instead of 48.

Run `bash demo/start.sh -- --split-debris` from `rust/` to try it in
Shattered Coast. The mode is opt-in. Larger pieces change how secondary
collisions play out. The public release remains on hold.

## Who owns the material?

The district sets [direct_piece_limit](../demo/addons/rivenfjord/fracture.gd)
to five for its actors. On a direct `collide()`, the actor limits the
number of subdivisions before the [Rust partition](../voxel-core/src/destruction/impact.rs)
runs. The hit capsule and material response stay the same. Every displaced
sample still belongs to one physical piece. Gravity releases, overload,
explicit `impact()`, secondary hits, edits to moving pieces and restored
bodies retain their own rules. A hit can still free an entire tower.

At publication the actor requests three extra chips per omitted subdivision
from the existing local emitter. The cap is 64 per burst. The effect
budget can suppress it. The comparison counts chips submitted by those
four actors, excluding dust and the movie's own stone spray. Disabling
chips leaves the physical cut unchanged. These particles have no collider,
damage callback, save record or network ID.

The [isolated wall test](../demo/tools/impact_check.gd) compares the saved
parent, repeats with chips disabled, checks the fragment deltas before and
after restore and exercises an uncapped secondary collision. The district
write/read checks also passed with the option enabled. The accelerated
world damage test reported lingering audio objects at shutdown in both
modes. Running at `--max-fps 60` passed without that warning.

## Recorded runs on 22 December 2026

[Results](benchmarks/debris-91b/results.json) and [raw traces](benchmarks/debris-91b/traces.zip)
cover local Jolt simulations. The Mac used Godot 4.8 and Metal. The Galaxy
A16 SM-A166B used Godot 4.7.1 and Vulkan. Both used the low profile, four
voxel workers, the same native source revision `07efe7792` and the
[9.1a replay clock](PUBLICATION_REPLAY.md). The films show 1280 × 720
captures at matched simulation ticks. Both repeats ran without image
capture. Mac repeats ran headless and A16 repeats still rendered.

| Run | Peak debris bodies, baseline → split | Secondary hits | Spire displacement after hit |
|---|---:|---:|---:|
| Mac film | 98 → 54 | 18 → 4 | 0.717 → 2.859 m |
| A16 film | 75 → 60 | 6 → 7 | 3.094 → 5.431 m |
| Mac repeat | 72 → 45 | 8 → 4 | 2.196 → 0.465 m |
| A16 repeat | 76 → 61 | 6 → 8 | 3.841 → 3.184 m |

The peak counts distinct physical hosts in the debris pool, including
sleeping hosts. Several pieces in one assembly count once. This excludes
projectiles and intact scenery. The change in peak includes downstream
effects. Neither the peaks nor the fixed-step movies measure FPS, network
traffic or server speed. The standalone Jolt server splits authored
members and has no local chip simulation to remove. Its protocol and
checkpoints are unchanged.

All nine comparison traces matched on the first four contact records,
direct sample counts, remaining parent counts, ordered release groups and
structural transfers. The first A16 baseline film had 79 peak hosts and
committed Raven at tick 316 instead of 312. It remains in the report as
`first-A16-base`. Only that recording was repeated for timing. The video
keeps the Mac baseline that missed the one-metre threshold. The split Mac
repeat also missed it. The combined check returns failure for all three
exceptions. The counts do not prove equal passage clearance or identical
secondary damage.

A separate [Mac run without scheduled publication](benchmarks/debris-91b/unscheduled.txt)
used `--cascade --split-debris` in the headless capture script. It also
produced 20 direct pieces with no missing material. It missed the same
endpoint test at 0.823 m. The recording fixture permits 128 debris members.
The playable world uses 64, so the film cannot establish peak capacity
in normal play.

### Choosing the limit

A preliminary headless Mac pair used four pieces per hit. The split run
ended at 0.362 m. Three further trials at each of four caps used temporary
copies of the district script. At four, one trial had no secondary hit
and another ended at 0.409 m. Five was the lowest cap that passed all
three exploratory runs. Six and seven passed those runs too. These
fourteen traces are stored as `check-*` and `probe-<cap>-<index>` and kept
separate from the nine comparison runs. The later Mac repeat shows why
three successes are insufficient to enable a new default.

The [follow-up source review](CPP_ENGINE_STUDY.md#castle-experiments-after-91b)
suggests counting coalesced and rejected hits before trying a new
collision filter or changing the chip renderer.

## Reproduce from rust/

Use the [9.1 setup and cleanup](PHYSICS_REPLAY.md#reproduce-from-rust)
with a fresh export. Run each mode from an intact world. For Android,
stop the test app before each launch.

```sh
python3 scripts/physics/rockfall.py "$out/Mac-base" --film --offsets 8 14 34 22
python3 scripts/physics/rockfall.py "$out/Mac-split" --film --offsets 8 14 34 22 --split-debris
```

For A16 replace `Mac` with `A16` and append `--device "$ANDROID_SERIAL"`.
Repeat without `--film` in directories prefixed with `repeat-`. The
[comparison script](../scripts/physics/debris_comparison.py) accepts
`--movie "$out/comparison.mp4"` with four complete synchronized films,
Pillow and FFmpeg. Use the same font settings as 9.1. To inspect the
saved traces alone, run the following. The report is written before the
motion and deadline failures set the exit status.

```sh
work=$(mktemp -d)
unzip -q docs/benchmarks/debris-91b/traces.zip -d "$work"
python3 scripts/physics/debris_comparison.py "$work" --out "$work/results.json"
```
