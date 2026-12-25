# Internal load paths · stage 9.2

Inspect the [twelve traces](benchmarks/gallery-92/traces.zip).
The 1 m timber member survived the loss of the inner post. After both
posts withdrew, the timber fractured at the wall and the crate fell
3.51 m. A 2 m member carried the same crate without either post.

This is the first horizontal member in the [adoption plan](DESTRUCTION_PLAN.md#staged-adoption-from-other-engines).
The [gallery](../demo/tools/gallery.gd) uses the add-on and local Jolt.
The rest of the castle still uses the [existing structural model](STRESS.md).
The server and save format are unchanged. Public release remains on hold.

## What moved the load

The beam spans 8 m, is 2 m wide and carries a 400 kg crate 6.25 m from
the wall. Its left end is fixed. The posts start 3.25 and 7.5 m from the
wall. The first descends at tick 60, the second at 150. Once a post
leaves the underside its reaction falls to zero. The crate is a Jolt
body. Its settled horizontal position supplies a fixed point load until
failure. The fixture supplies the prop positions from the scene.

| 1 m member | Wall | Inner post | Outer post | Wall moment | Peak bending stress / limit |
|---|---:|---:|---:|---:|---:|
| Both posts | 15.1 kN | 59.7 kN | 31.1 kN | 5.2 kN·m | 10.0% |
| Outer post only | 60.4 kN | 0 | 45.5 kN | 91.3 kN·m | 39.1% |
| Wall only | 105.9 kN | 0 | 0 | 432.6 kN·m | 185.4% |

The largest ratio first occurred just above the inner support. It moved
to the fixed end after the first withdrawal. The 2 m member weighs twice
as much, but its rectangular section modulus is four times larger. Its
peak ratios were 4.8%, 19.3% and 90.1%. The vertical control checks the
original uncut field for weakened horizontal layers. Its ratio stayed at
zero. It cannot detect this longitudinal bending failure. The comparison
runs both queries on the same build and selects which one can trigger a cut.

## Model and limits

The [Rust solver](../voxel-core/src/destruction/beam.rs) checks connectivity
and samples the live field in planes perpendicular to local X. Each
12.5 cm slice in this fixture contributes its own weight and second moment
of area about the local neutral axis. The calculation includes each square
cell's own inertia. It uses the material catalogue density and reuses the
gameplay section capacity as a bending limit, 0.7 MPa for this timber.

A sweep from the free end accumulates moments from distributed weight
and up to 32 point loads. A two-by-two flexibility calculation uses midpoint
integration of the products of lever arms divided by section inertia. A
uniform elastic modulus cancels. The solver tries the possible sets of
active props. Each active reaction must be nonnegative and an inactive
prop must clear the beam. The fixed wall may pull down. At each slice the
larger absolute face moment times extreme fibre distance divided by
inertia gives the bending demand.

The [controller](../demo/addons/rivenfjord/beam.gd) caches the result
until the field, revision, material, loads or supports change. A new
assessment resets accumulated strain. A sustained overload uses the
existing 0.18–1.2 s delay curve. The controller checks available pool
space, submits one transverse capsule at the peak and requests zero
launch momentum. The ordinary impact and detachment path transfers the
samples and Jolt takes over. The capsule is a fracture approximation.
The controller is for a single break on one rectangular member.

Only use this model for a connected upright beam with a fixed left face,
a single load path along its length and homogeneous material. The query
rejects painted fields, active element states, detached volumes, gaps,
a missing clamp and grids above 262,144 cells including padding.
It cannot distinguish every branched section. It assumes small elastic
deflection, rigid props and no torsion. It computes stress without bending
the rendered mesh. Arches, sliding bearings, dynamic impacts and general
frames require other models. The calibration is for gameplay.

## Device checks on 22 December 2026

The Mac used Godot 4.8 with Metal. The Galaxy A16 SM-A166B used Godot
4.7.1 with Vulkan. The local builds started from `d3662f5cf` with the
stage 9.2 changes. Each trial ran 360 simulation steps at 60 Hz. The six
films each contain 180 real 1280 × 720 images. Repeats skipped frame
transfer. Mac repeats ran headless. Frame capture affects wall time.

| 1 m beam | Break request | Physical release | Final crate drop |
|---|---:|---:|---:|
| Mac film | 192 | 193 | 3.512 m |
| Mac repeat | 192 | 193 | 3.512 m |
| A16 film | 192 | 196 | 3.511 m |
| A16 repeat | 192 | 197 | 3.511 m |

The 64 ratios and prop forces agreed across devices and repeats at
each stage for each variant. Each break produced four bodies and
accounted for 8,192 solid samples. The controls stayed still. The
calculation agrees before release. Timing still depends on preparation
and publication. These recordings do not establish multiplayer sync
or an FPS improvement.

The [analytical tests](../voxel-core/tests/destruction_beam.rs) check
the uniform propped cantilever, loss of contact, a negative clamp force,
reversed support order, a weakened section, repair and invalid inputs.
The [handoff test](../demo/tools/beam_check.gd) restores a prop before
failure, fills the pool, resumes the cut and reloads the four bodies.
The [archive checks](../scripts/tests/test_gallery.py) verify vertical
forces and moments independently and reject early cargo movement.

## Reproduce from rust/

```sh
cargo test --locked -p voxel-core --test destruction_beam
bash demo/start.sh --headless --fixed-fps 60 --script res://tools/beam_check.gd
bash demo/start.sh --fixed-fps 60 res://tools/gallery.tscn
```

Append `-- --legacy` or `-- --deep` for the controls. Use the
[Android setup](PHYSICS_REPLAY.md#reproduce-from-rust) with fresh release
libraries, a free port and a test device without `org.rivenfjord.probe92`.
The gallery uses its own APK and the same capture dependencies.

```sh
out=$(mktemp -d)
python3 scripts/physics/gallery.py "$out/Mac" --film
python3 scripts/physics/gallery.py "$out/repeat-Mac"
python3 scripts/physics/gallery.py "$out/gallery.apk" --export --godot "$GODOT_ANDROID"
adb -s "$ANDROID_SERIAL" install "$out/gallery.apk"
adb -s "$ANDROID_SERIAL" reverse --no-rebind tcp:42910 tcp:42910
python3 scripts/physics/gallery.py "$out/A16" --device "$ANDROID_SERIAL" --film
python3 scripts/physics/gallery.py "$out/repeat-A16" --device "$ANDROID_SERIAL"
adb -s "$ANDROID_SERIAL" reverse --remove tcp:42910
adb -s "$ANDROID_SERIAL" uninstall org.rivenfjord.probe92
python3 scripts/physics/gallery_movie.py "$out" "$out/comparison.mp4"
python3 -m unittest discover -s scripts/tests -p test_gallery.py
```
