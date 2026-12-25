# What Rivenfjord can borrow from Voxel and VoxelPhase

**Keep the Rust terrain core, Godot client and authoritative Jolt server.**
Try Voxel's repeatability tests and VoxelPhase's contact measurements on
the three open [stage 8.8 cases](RELEASE_88.md#motion-checks-that-still-fail).
For gameplay, start with a gallery that survives one missing support and
fails when the last load path is cut.

## Scope and evidence

This review compares [Rivenfjord cc46e718f](https://github.com/sandsaber/Rivenfjord/tree/cc46e718f4a1cc9b3ec669887cadb941e1f61f91),
[Joakim Carlsson's Voxel 8500a96e](https://github.com/JoakimCarlsson/voxel/tree/8500a96e016086ecbcad718634e0a88721506d93) and
[Migael Strydom's VoxelPhase 833d9a66](https://github.com/migaelstrydom/VoxelPhase/tree/833d9a66bcf52e034a410596d367cc519d2972df). External code links pin
the inspected revisions. Only Rivenfjord ran here. The other engines'
source, tests and documentation support architectural comparisons.
Neither FPS, memory use nor physical accuracy has been ranked across
engines. The three projects use different scenes, resolutions, time steps
and collision representations.

| Question | Strongest evidence | Implication for the castle |
|---|---|---|
| Can an opening redirect a load through the masonry? | Voxel models capacity across a grid and separately checks tipping. | Try it inside a wall or projecting gallery. Keep Rivenfjord's measured bearings between objects. |
| Can a failed test explain a suspicious launch? | VoxelPhase tracks contact work across groups. Voxel checks repeatability across thread counts. | Find the first divergent event before tuning impulses. |
| Can terrain cuts free a large rock, move water and break glass? | VoxelPhase has separate systems for these interactions. | Start with rock separation or one window. Water adds persistent state. |
| Can two real devices resume an edited collapse after a server crash? | Rivenfjord records this on Mac and Galaxy A16. | Preserve world identity, member ownership and rollback throughout experiments. |
| Can we ship a Godot add-on and stream a smooth or blocky landscape? | Rivenfjord already packages and tests this combination. | Keep terrain paging and the Godot editor workflow. |

## Voxel

**Load paths.** Its [dense palette grid](https://github.com/JoakimCarlsson/voxel/blob/8500a96e016086ecbcad718634e0a88721506d93/crates/voxel_grid/src/grid.rs#L1-L20)
uses 10 cm cells with a 512-cell axis limit per grid. A single structure
is divided into coarser blocks with an occupied-block target of 12,000.
Adjacent faces carry different amounts under compression, tension and
shear. An [integer maximum-flow calculation](https://github.com/JoakimCarlsson/voxel/blob/8500a96e016086ecbcad718634e0a88721506d93/crates/voxel_grid/src/flow.rs)
finds whether the weight can reach anchors. Saturated bonds identify a
possible break. The [caller also checks the lever arm](https://github.com/JoakimCarlsson/voxel/blob/8500a96e016086ecbcad718634e0a88721506d93/crates/voxel_grid/src/structure.rs#L1101-L1136)
of a projecting part on a fixed structure. The flow calculation alone
would miss a long shelf tipping. The [shelf test](https://github.com/JoakimCarlsson/voxel/blob/8500a96e016086ecbcad718634e0a88721506d93/crates/voxel_grid/src/structure.rs#L1809-L1833)
changes its depth while keeping the projection.

The [intact model calibration](https://github.com/JoakimCarlsson/voxel/blob/8500a96e016086ecbcad718634e0a88721506d93/crates/voxel_grid/src/structure.rs#L31-L60)
can strengthen weak bonds toward twice the original load. That is useful
for an artist building a playable set. Running it after a player cuts a
wall could erase intended weaknesses. Use it as an authoring warning.
Our [bearing reactions](../voxel-core/src/destruction/stress.rs) and
[section moments](../voxel-core/src/destruction/load.rs) already capture
eccentric loading. In the [Salt foundation test](STRESS.md) the axial
ratio was 0.645 and the ratio including bending was 3.111.
Keep that distinction when comparing failure models.

**Reproducibility.** Voxel's [pile test](https://github.com/JoakimCarlsson/voxel/blob/8500a96e016086ecbcad718634e0a88721506d93/crates/voxel_physics/tests/voxel_shapes/bodies.rs#L298-L352)
compares the poses of 60 bodies after 240 steps with one and four workers.
The [solver merges work in block order](https://github.com/JoakimCarlsson/voxel/blob/8500a96e016086ecbcad718634e0a88721506d93/crates/voxel_physics/src/lib.rs#L11-L20).
The [scene schedules structural decisions](https://github.com/JoakimCarlsson/voxel/blob/8500a96e016086ecbcad718634e0a88721506d93/crates/voxel_scene/src/bodies/structure.rs#L1-L42)
six steps ahead with three outstanding analyses. The [collector](https://github.com/JoakimCarlsson/voxel/blob/8500a96e016086ecbcad718634e0a88721506d93/crates/voxel_stage/src/structure.rs#L98-L130)
can block if a result is late. Copy the controlled test first. Six steps
would cost 100 ms at 60 Hz and waiting can stall the A16. Our
[handoff test](../demo/tools/handoff_check.gd#L188-L215) already checks
that related parts publish together and unrelated releases can proceed
separately. Compare event order within each dependency group.

**Impact and editing.** Voxel can [test a beam on landing](https://github.com/JoakimCarlsson/voxel/blob/8500a96e016086ecbcad718634e0a88721506d93/crates/voxel_grid/src/structure.rs#L1704-L1729)
and [crush material on both sides of a collision](https://github.com/JoakimCarlsson/voxel/blob/8500a96e016086ecbcad718634e0a88721506d93/crates/voxel_scene/src/bodies/destruction.rs).
A falling gallery could break across its two landing points. Track the
samples that remain, detach or are consumed. Voxel [pulverises some cells](https://github.com/JoakimCarlsson/voxel/blob/8500a96e016086ecbcad718634e0a88721506d93/crates/voxel_grid/src/fracture.rs#L1-L16).
Rivenfjord's impact tests require explicit material accounting.
Both engines already group occupied runs for connectivity, along X there
and [Y here](../voxel-core/src/destruction/support.rs#L95-L115).

**Renderer and authoring.** Its [wgpu renderer](https://github.com/JoakimCarlsson/voxel/blob/8500a96e016086ecbcad718634e0a88721506d93/docs/rendering.md)
traces rays through grids with occupancy data and stores visibility
history. The [CLI](https://github.com/JoakimCarlsson/voxel/blob/8500a96e016086ecbcad718634e0a88721506d93/docs/cli.md) and editor issue the same validated
commands. A shared, replayable edit description would help our Godot tests,
server and editor. Replacing the renderer would also replace the material
and viewport integration behind the current Android measurements.

## VoxelPhase

**Contact diagnosis.** Its [recorder](https://github.com/migaelstrydom/VoxelPhase/blob/833d9a66bcf52e034a410596d367cc519d2972df/src/physics/hit/recorder.rs#L114-L204)
groups manifold points by body and collider pair. It records impulse and
selects a fast closing contact. Its [fracture pass](https://github.com/migaelstrydom/VoxelPhase/blob/833d9a66bcf52e034a410596d367cc519d2972df/src/fracture/contact_blow.rs)
separates impact from resting load. Our [Jolt ledger](../voxel-jolt/src/impacts.rs)
already identifies contact episodes across a restart and estimates the
strongest impulse. The [rockfall script](../scripts/capture-rockfall.gd#L24-L39)
instead chooses contact zero. Record all candidates, their relative
point velocities including rotation and their impulses. Compare those
with the selected member. A hit on an already loose spire is resolved
by Jolt. Changing the static fracture formula cannot explain that response.

**Why a body went up.** The [energy audit](https://github.com/migaelstrydom/VoxelPhase/blob/833d9a66bcf52e034a410596d367cc519d2972df/src/physics/energy_audit.rs)
groups touching objects and subtracts work from outside the group.
It includes height, translation and spin. [Seeded scenarios](https://github.com/migaelstrydom/VoxelPhase/blob/833d9a66bcf52e034a410596d367cc519d2972df/src/physics_fuzz/mod.rs)
look for energy gains, bodies through the floor and non-finite states.
A gallery can rise while the rest loses height. Its rise alone does not
prove that the solver added energy. Start with passive drops, then record
every external impulse and split. With incomplete contact information
report an unknown balance. The [substep ledger](https://github.com/migaelstrydom/VoxelPhase/blob/833d9a66bcf52e034a410596d367cc519d2972df/src/physics/contact_work.rs)
uses solver data that a Godot callback may lack.

**Terrain.** VoxelPhase uses [sparse chunks](https://github.com/migaelstrydom/VoxelPhase/blob/833d9a66bcf52e034a410596d367cc519d2972df/src/terrain/chunk.rs)
in local [segment frames](https://github.com/migaelstrydom/VoxelPhase/blob/833d9a66bcf52e034a410596d367cc519d2972df/src/terrain/segment.rs) and regenerates
[marching-cubes meshes in parallel](https://github.com/migaelstrydom/VoxelPhase/blob/833d9a66bcf52e034a410596d367cc519d2972df/src/terrain/chunk_rebuild.rs).
After a cut, [competing searches](https://github.com/migaelstrydom/VoxelPhase/blob/833d9a66bcf52e034a410596d367cc519d2972df/src/terrain/split_race.rs) merge
when they meet and stop on anchors. They bound the region for a
[before/after connectivity check](https://github.com/migaelstrydom/VoxelPhase/blob/833d9a66bcf52e034a410596d367cc519d2972df/src/terrain/fragment.rs) that preserves
deliberately floating land. An exhausted budget leaves uncertainty.
Rivenfjord's [playable route](../demo/world.gd#L292-L306) settles enclosed
islands in a 15 × 21 × 15 window. Its [core operation](../voxel-core/src/edition/floating_chunks.rs#L249-L269)
keeps border components and requires a known landing. Try a tall cut
pillar across a loaded chunk boundary. Defer on missing data, then
recheck the terrain revision before applying a result.

**Debris and environmental effects.** [Grading](https://github.com/migaelstrydom/VoxelPhase/blob/833d9a66bcf52e034a410596d367cc519d2972df/src/rubble/grade.rs)
selects dust, cheap flying chips or rigid rocks. [Separate budgets](https://github.com/migaelstrydom/VoxelPhase/blob/833d9a66bcf52e034a410596d367cc519d2972df/src/rubble/budget.rs)
stop a landslide from consuming the glass budget. Rivenfjord already
has [cosmetic debris](../demo/addons/rivenfjord/fracture_effects.gd).
On the A16, change only how distant, noninteractive fragments are
presented. Keep gameplay collisions, ownership and saves authoritative.
In the stage 8.7 scene the server owns all moving bodies, so the phone
cannot save a local rigid-body solve it never performed.
Measure the change against [45.7 FPS, p99 44.32 ms](FRAMES_AND_SAVES.md)
on the same route without recording.

[Fracturing panes](https://github.com/migaelstrydom/VoxelPhase/blob/833d9a66bcf52e034a410596d367cc519d2972df/src/glass/mod.rs) would fit the furnished hall.
[Shallow water](https://github.com/migaelstrydom/VoxelPhase/blob/833d9a66bcf52e034a410596d367cc519d2972df/src/water/field/solver.rs) and [remapping after a cut](https://github.com/migaelstrydom/VoxelPhase/blob/833d9a66bcf52e034a410596d367cc519d2972df/src/water/field/remap.rs)
would make a breached sea gate flood a cellar. Water needs a volume
ledger, saved state and a network owner. The [GPU fire volume](https://github.com/migaelstrydom/VoxelPhase/blob/833d9a66bcf52e034a410596d367cc519d2972df/src/fire/volume.rs)
uses several 3D textures per source. Keep our [persistent timber fire](../demo/fortress/combustion.gd)
in charge of damage even if a desktop renderer adds smoke.

## Where Rivenfjord has the strongest evidence

The [terrain core](HEADLESS.md) works without Godot. Godot integrates
the streamed landscape, reusable destructible actors and local physics.
The standalone [castle server](../voxel-jolt/src/bin/castle_server/live.rs)
owns the physics tick, [lossless snapshots](../voxel-jolt/src/bin/castle_server/packed.rs)
and [two recoverable slots](../voxel-jolt/src/bin/castle_server/world.rs).
In the [8.8 rehearsal](RELEASE_88.md) both devices survived 20 disconnects
each. In a separate process-kill trial they rejoined at tick 300 and
agreed through tick 780. I found no comparable two-device crash test in
either inspected tree. Voxel's [session server](https://github.com/JoakimCarlsson/voxel/blob/8500a96e016086ecbcad718634e0a88721506d93/crates/voxel_authoring/src/session/server.rs)
connects editing tools. VoxelPhase's [level loader](https://github.com/migaelstrydom/VoxelPhase/blob/833d9a66bcf52e034a410596d367cc519d2972df/src/level/loader.rs)
builds levels from authored data.

The [live split path](../voxel-jolt/src/fracture.rs) works on authored
members of a prepared castle. Local freeform edits have broader scope.
The main functional gap is taking an arbitrary player cut through
authoritative fracture, new geometry, reconnect and reload. All three
engines would need evidence on the same scene before a speed comparison.

## A test on our castle

In [capture-rockfall.gd](../scripts/capture-rockfall.gd#L258-L309), the
fifth rock hits a loose spire. The existing check compares its final
centre of mass with the centre recorded at contact, after any pending
jobs finish. It requires a displacement of at least one metre.
Peak excursion and final separation answer different questions.

**First ten runs.** On macOS arm64 with Godot 4.8 and the stage 8.8 Jolt
ZIP, every fifth contact selected `RavenSpire` at frame 361. At the end
of the recording loop the physics clock had advanced 516 steps. Draining
added zero steps in every run. Two runs failed. In those two the spire
reached 2.126 and 1.863 m from contact, then ended at 0.855 and 0.666 m.
The drain hypothesis did not explain these failures. See the
[observations](benchmarks/spire-88/observation.csv).

**Separate control.** Ten further fresh processes alternated the original
five shots and the first four only. The control tracks the same named
member from frame 360, before the usual contact. Distances below are
Euclidean offsets from that frame's centre of mass, in metres.

| Condition | Runs | Range at frame 391 | Peak through frame 515, min / median / max |
|---|---:|---:|---:|
| Fifth shot omitted | 5 | 0.001–0.004 | 0.005 / 0.015 / 0.137 |
| Fifth shot fired | 5 | 1.273–1.431 | 1.661 / 1.826 / 9.343 |

[Control readings](benchmarks/spire-88/control.csv) show a visible response
half a second after impact even in the two further five-shot runs that
ended below one metre. Across both series, 4 of 15 five-shot runs failed
the current check. All four crossed one metre earlier. This small sample
does not establish the correct impulse or the cause of the variation.
The runs were independent, with no attempt to replay identical contact
states. Frame 391 is an exploratory observation. Keep the existing gate.
If the design requires a lasting separation, returning toward the original
position is still a failure.

### Reproduce the observation

From the repository root, use the [tested archive and digest](benchmarks/release-88.json)
and a new temporary directory for each series. The patches apply only
to the extracted copy. Both leave the original assertions in place.

```sh
work=$(mktemp -d)
unzip -q rust/target/packages/Rivenfjord-macos-arm64.zip -d "$work"
patch -d "$work/Rivenfjord" -p0 < rust/docs/benchmarks/spire-88/observe.patch
home=$(mktemp -d)
HOME="$home" XDG_DATA_HOME="$home" bash "$work/Rivenfjord/start.sh" \
  --headless --resolution 1280x720 --fixed-fps 60 \
  --script res://tools/rockfall.gd -- --cascade
```

Record the `PROBE` line and exit status for ten launches with separate
homes. Start again from a fresh ZIP for `control.patch`. Alternate ten
launches with `--omit-last` appended on even runs. Read the `CONTROL`
lines. The four-shot runs intentionally fail the original five-hit
assertion. Their pass field is empty. The peak in the observation file
ends at frame 515. The endpoint is sampled after the loop.

## Proposed order of work

1. **Instrument the fifth hit.** Keep launch parameters fixed. Compare
   one and four workers. Log the first differing release tick, membership,
   all contact candidates, normal speed, impulse and centre-of-mass
   trajectory. Test a miss, a glancing blow and a direct hit. A miss must
   fail the contact check even if gravity carries the spire a long way.
2. **Trace the two remaining jumps.** Replay `SaltStave0` around tick 733
   and `RavenGallery` around tick 497. Check changing ownership, missing
   ground coverage, contact work and the sum of group energy. Require an
   explanation before relaxing either threshold. Keep the server authoritative.
3. **Try the same gallery with three support layouts.** Check a second
   load path, a thin cantilever and a deep one. Compare the failing section,
   latency to first motion and material totals with the existing model.
   Add a gentle and hard landing on two supports. Run the new calculation
   as a diagnostic alongside the current one before letting it break a wall.
4. **Give the A16 a separate visual budget.** Compare distant chips with
   the current rendering on the same recorded inputs. Measure p99 and
   frames over 25 ms, with identical server receipts and post-load ownership.
   Then consider larger terrain cuts, glass and a flooded cellar.

The references are [Voxel's MIT license](https://github.com/JoakimCarlsson/voxel/blob/8500a96e016086ecbcad718634e0a88721506d93/LICENSE) and VoxelPhase's
[MIT](https://github.com/migaelstrydom/VoxelPhase/blob/833d9a66bcf52e034a410596d367cc519d2972df/LICENSE-MIT) or [Apache 2.0](https://github.com/migaelstrydom/VoxelPhase/blob/833d9a66bcf52e034a410596d367cc519d2972df/LICENSE-APACHE) options. No source
or assets from either engine were imported. Check notices for any future
code reuse separately from art, fonts and other assets.
