# Shattered Coast · Destructible meshes

Use `fracture.gd` to break masonry into [moving pieces](#knock-material-loose),
cut an opening, add material or restore a static mesh. A single actor
owns one mesh and its static collision. It works in a plain Godot 4.7+ scene without a
terrain, viewer or editor plugin.

Install the [desktop add-on](setup/loading_in_godot.md) with its
`addons/rivenfjord/` directory. Check `ClassDB.class_exists("RivenVolume")`
if setup fails after an upgrade. For a small, single-tint colour grid or
an existing save with a `cells` array, keep using the
[original destructible component](destructible.md). The two save formats
are independent.

## Choose the object model

| Starting point | First example |
| --- | --- |
| Static coloured wall with a small local grid | [Cabin component](destructible.md) |
| Imported mesh that can split and move | [First-hit conversion](#cut-a-wall-on-the-first-hit) |
| Repeated cuts with a known foundation | [Anchor paths](#reuse-anchor-paths-across-edits) |
| Authored room members and arbitrary local cuts | [Baked room](#use-a-baked-room) |
| Wet, charred or repaired wood | [Material demo](demos/materials.md) |

## Cut a wall on the first hit

Attach this script to an empty `Node3D`. Add a camera facing the wall from
positive Z and a light to see the opening. The example uses a world-space
hit computed from the front face. In a game, pass the position and unit
normal from a ray query whose collision mask includes bit value `8`.

```gdscript
extends Node3D

const Fracture = preload("res://addons/rivenfjord/fracture.gd")
var source := MeshInstance3D.new()
var wall := Fracture.new()

func _ready() -> void:
    var panel := BoxMesh.new()
    panel.size = Vector3(4, 3, 0.5)
    source.mesh = panel
    source.position = Vector3(0, 1.5, 0)
    source.rotation.y = 0.3
    add_child(source)

    wall.pitch = 0.125
    wall.margin = 3
    wall.support_faces = -1
    wall.failed.connect(_failed)
    wall.changed.connect(_published)
    add_child(wall)
    if not wall.setup(source):
        return
    var point := source.to_global(Vector3(0, 0, 0.25))
    if not wall.sculpt(point, source.global_basis.z.normalized(), 0.8, false):
        push_error("Could not queue the cut")

func _published() -> void:
    print("Solid samples remaining ", wall.solid_count(), " of ", wall.initial_solid_count)

func _failed(reason: String) -> void:
    push_error(reason)
```

The actor installs an intact triangle collider at setup. The first accepted
stroke starts preparation and waits in a queue. The original mesh remains
visible until the first set of replacement tiles is shown. The collision
shapes of those tiles follow in the same frame as far as its budget pays,
and in the steps after. The actor then sets the source's render layers to
zero, leaving its children in place. Subsequent brush edits can replace
tiles individually.
When a pool stages falling pieces, the actor holds the affected tiles until
the corresponding bodies are ready.
Allow physics to synchronize before casting another ray through a new hole.

### Choose when to prepare

| Inspector setting | Behaviour |
|---|---|
| First hit (default) | Keep the original and postpone voxelization until the first stroke. |
| Eager | Start preparation at setup. Keep drawing the original until an edit changes the field. |
| Manual | Call `wall.prepare()` before editing. A stroke on an unprepared actor fails. |

A nonempty saved delta passed to `setup` starts reconstruction immediately
in all three modes. Call `setup` once per actor. Connect signals **before**
setup because synchronous work can finish inside the call.

| Signal or query | When to use it |
|---|---|
| `prepared` | Read the initial solid count or `wall.volume.actual_pitch()`. The original may still be visible. |
| `changed` | A batch of edits, a mode change or a restored grid has finished updating its mesh. A stroke emits it while the colliders it deferred may still be building. |
| `fragments_ready(parts)` | Inspect the detached volumes. When `debris_pool` is assigned, the actor already handles them. Otherwise forward the parts to your pool. |
| `failed(reason)` | Report a failed preparation, invalid stamp, queue overflow or failed rebuild. Also check boolean return values for rejected input. |
| `is_busy()` | Wait for preparation, queued edits, remeshing, tile installation and the colliders a stroke deferred before saving or unloading. |
| `is_colliding()` | A stroke is published and its colliders are still being built. Serve a stroke made in the meantime before them. |
| `solid_count()` | Returns `-1` before preparation finishes. A fully removed wall can have zero solid samples. |

A successful stroke request can still leave the field unchanged, for
example when the brush misses the object. Wait for idle and check failures
when completion matters. Waiting only for `changed` can hang on a missed cut.

## Knock material loose

Use `impact()` when the material under a contact should become physical
debris. A cut with `stroke(0, ...)` deliberately removes that material.
Both operations can also dislodge sections that lose support.

Attach this script to an empty `Node3D`. The impulse pushes the back of
the plug through the wall and scatters chips on the near side. In a game,
pass the actual contact point and the incoming body's change in momentum.
Defer the request from a physics callback so Godot can finish the step.

```gdscript
extends Node3D

const Fracture = preload("res://addons/rivenfjord/fracture.gd")
const Debris = preload("res://addons/rivenfjord/debris.gd")
var wall := Fracture.new()
var pool := Debris.new()

func _ready() -> void:
    var source := MeshInstance3D.new()
    var box := BoxMesh.new()
    box.size = Vector3(5, 3, 0.75)
    source.mesh = box
    source.position.y = 1.5
    add_child(source)
    add_child(pool)
    wall.pitch = 0.125
    wall.debris_pool = pool
    wall.debris_source_id = "courtyard"
    wall.fragments_ready.connect(_check_first_hit)
    wall.failed.connect(func(reason: String): push_error(reason))
    add_child(wall)
    if not wall.setup(source):
        return
    var contact := source.to_global(Vector3(0, 0, 0.375))
    var inward := -source.global_basis.z
    if not wall.impact(contact, contact + inward, 0.85, 6, inward * 16000.0):
        push_error("Impact rejected")

func _check_first_hit(parts: Array) -> void:
    var total := wall.solid_count()
    for part in parts:
        total += part.solid_count()
    assert(total == wall.initial_solid_count)
    print("Moving pieces ", parts.size())
```

`impact(world_point, world_end, radius, pieces, momentum)` uses a
rough-edged capsule in metres. Pass the same point twice for a local
strike. Choose 1–16 pieces. The split uses deterministic oblique planes,
and `min_samples` limits the number of small pieces. A tiny hit can still
release a single chip. The separate `max_fragments` limit governs
unsupported islands. Set `support_faces = -1` to release only struck
material. The optional world-space impulse is in kg·m/s and defaults to
zero. Gravity and contacts still apply.

The first `wall.stats().impact_pieces` entries of `fragments_ready` hold
the direct hit, totalling `impact_samples` solid samples. Any remaining
entries came from support loss. For later hits, compare the total with
the wall's solid count **immediately before that hit**. Sampling conserves
occupied grid positions at handoff. Smooth interpolation, collision
approximations and the minimum body mass can affect other measurements.

Wait until the actor is idle before issuing a hit. It rejects strokes
during an impact. An accepted request can miss the grid. A miss produces
no fragments. The actor reserves space in the assigned pool once the
worker knows how many pieces it needs. Each update can prepare a few
bodies with collisions disabled. The old wall stays visible and collidable
until the new tiles and bodies can take over together. A hit on an actor
that is still cold starts its preparation, and that publication is a
stroke: its tiles are shown before their colliders are built. If the pool is
full, a hit can return `false` immediately. A later capacity failure or
cancelled batch emits `failed` and keeps the previous wall.

When upgrading, replace the native library and scripts together. Games
that already connect `fragments_ready` to `pool.spawn` can keep that
connection for brush-only workflows. Remove the manual spawn callback
when assigning `debris_pool` to avoid creating duplicate bodies. See the
[five-stone example](shattered-coast.md#record-the-rockfall).

## Use energy and material strength

Use `wall.collide(contact, inward, 900.0, 20.0, 0.85, 6)` in place of
the explicit impact in the example above. The values describe an incoming
mass of 900 kg, normal closing speed of 20 m/s, maximum radius of 0.85 m
and a limit of six direct chips. Supply a unit vector pointing into the
surface. Project the incoming relative velocity onto that vector before
the solver applies the rebound. A glancing hit should carry less energy
than a head-on hit. A separating contact has no closing speed.

For a direct collision, set `wall.direct_piece_limit = 5` to partition the
same cut into at most five editable pieces. Each displaced solid sample stays
in a physical piece. The actor requests three extra local chips per skipped
partition, up to 64 chips per burst. Set `chip_count = 0` to disable those
visuals without changing the cut. The default limit of 16 preserves the
original response. Explicit `impact()` calls, secondary hits, overload and
loss of support keep their own budgets.

Enable `surface_chips` to place local chips on interior triangles near
the impact capsule. The emitter samples at most 96 triangles and keeps
up to 12 points. Without a suitable face it uses the usual burst.
Beyond 24 impact radii or 12 metres, whichever is farther, the actor
skips face sampling and emits at most six chips. The camera only affects
the effect. The saved cut uses the same solid samples at both distances.

Set `structural_material` on the actor to keep the substrate independent
of the construction brush. Zero follows `material_id`. The fortress pins
the original substrate when it instantiates a piece. A metal patch adds
metal samples with their own mass and strength. A strike on an edited
piece uses the local material just inside the hit. An unedited piece
uses the original substrate.

| ID | Material | Onset (J) | Work coefficient (J/m³) | Depth / radius | Section capacity (MPa) |
| ---: | --- | ---: | ---: | ---: | ---: |
| 1 | Stone | 1,400 | 160,000 | 1.65 | 1.60 |
| 2 | Wood | 340 | 65,000 | 2.00 | 0.70 |
| 3 | Brick | 850 | 100,000 | 1.50 | 0.95 |
| 4 | Concrete | 2,500 | 240,000 | 1.40 | 2.50 |
| 5 | Metal | 8,000 | 600,000 | 0.80 | 5.00 |
| 6 | Glass | 35 | 20,000 | 1.00 | 0.22 |
| 7 | Charred wood | 90 | 28,000 | 1.80 | 0.16 |

These values tune gameplay. They have no engineering safety rating.
`RivenVolume.impact_response(material, mass_kg, closing_m_s, limit_m)`
returns an empty dictionary for invalid or sub-threshold inputs. Otherwise
it reports `energy_j`, `momentum`, `radius`, `depth` and `pieces`.
The normal energy is half the mass times the squared speed. The fracture
radius is the cube root of the energy above onset divided by the work
coefficient, capped at the supplied radius. The initial translational
and rotational energy assigned to the struck chips is bounded by the
incident energy. Subsequent contacts and gravity are simulated by Godot.

### Compare six panels

![Jolt sends identical balls into six panels, with a different fracture on each](images/shattered/materials.webp)

Six identical
3.65 × 2.10 × 0.34 m panels use a grid pitch of 0.065 m. Each ball has
a mass of 200 kg and closes at 20 m/s along the normal. The script checks
the actual collider and measured speed at contact. All six panels share
one pool with secondary damage off. This isolates the first contact.
These panels cover the six original materials. For the seventh, see
the [timber comparison](shattered-coast.md#heat-a-timber-wall).

| Panel | Directly struck samples | Moving pieces |
| --- | ---: | ---: |
| Glass | 6,215 | 11 |
| Wood | 2,869 | 6 |
| Brick | 2,085 | 5 |
| Stone | 1,467 | 4 |
| Concrete | 1,059 | 4 |
| Metal | 509 | 3 |

The [comparison script](https://github.com/sandsaber/Rivenfjord/blob/master/rust/scripts/capture-materials.gd)
uses synchronous preparation to align the hits. It checks every panel's
sample balance and counts the actual pieces. From `rust/` on Linux,
run it against the extracted Jolt project.

```sh
python3 scripts/package-fjord.py --jolt
work=$(mktemp -d)
unzip -q target/packages/Rivenfjord-linux-x86_64-jolt.zip -d "$work"
XDG_DATA_HOME="$work/data" bash "$work/Rivenfjord/start.sh" \
    --resolution 1600x900 --fixed-fps 60 --script "$PWD/scripts/capture-materials.gd"
bash scripts/encode-materials.sh "$work/data/godot/app_userdata/Rivenfjord/materials" "$work/video"
```

Add `--headless` to the Godot command and skip encoding to check the
simulation alone. Expect `MATERIALS PASS`. The movie uses the same fixed
time step as the [fortress capture](shattered-coast.md#record-the-rockfall).

## Chain impacts and overload

Give each actor a distinct `debris_source_id` and assign the same
`debris_pool`. Set `pool.chain_depth = 2` before spawning bodies to enable
two generations of secondary impacts. The add-on default is zero.
The fortress enables two generations in normal play. The pool monitors
moving fragments for contact with another static actor in that pool.
It ignores the source, tangential motion, closing speeds at or below
0.75 m/s and contacts below the target's energy threshold.

By default a qualifying contact spends the body's chance on admission.
A quarter of its normal kinetic energy is available for the next fracture,
with up to three direct pieces and a default radius limit of 1.1 m.
The pool keeps at most eight pending targets, retains the strongest
queued hit per target and submits one automatic fracture at a time.
Busy targets and hits that cannot fit the body budget can be skipped.
`secondary_hit(source_id, target_id, generation)` reports a published
fracture on a fixed actor. Ordinary rigid-body contacts continue after the depth limit.

Two optional debris pool settings apply to subsequent contacts.
Configure them before adding or restoring any bodies.

- `control_contacts` ranks up to eight static targets by the incoming
  mass times squared normal speed. The source spends its strike when
  the target accepts the cut. A replaced or rejected request no longer
  consumes that strike. A later failed build still consumes it.
- `filter_chips` lets two independent convex impact pieces pass through
  each other when both have the same nonempty source ID, at most
  0.5 m³ of solid material and at most 800 kg each. This also applies
  to chips from separate hits on the same actor. Their ray layers stay
  intact. The policy can change where rubble settles.

The demo also sets the pool's `surface_hit` callable. This opts into
secondary strikes on other moving members and heavy impacts on the
ground and cabin. A separate queue retains the strongest report for
each pair of physical bodies per physics tick. Moving splits report
their net additional body count through `moving_split`. See the
[world damage limits](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/WORLD_DAMAGE.md).

The fortress projects each member's weight and the loads above it onto
surviving contact patches. For a beam on two supports, moving the load
towards one end increases the reaction there. A missing support carries
no weight. The solver rejects a cyclic load graph. Connectivity still
handles a complete gap.

After an edit the district tests the remaining horizontal sections along
local Y. A cut at the edge shifts the centre of the remaining material.
Weight acting away from that centre creates a bending moment. The same
amount of material removed symmetrically can leave the wall standing.
Heat also reduces local capacity without removing samples.

For axial compression alone use `wall.load_ratio(carried_kg)`. For the
district model use `volume.section_stress(material, density, carried_kg, point)`.
Supply substrate density in kg/m³, imposed mass alone in kg and the
load point in model metres. The field includes its own weight above each
section. The result gives `ratio`, axial `compression`, `moment_nm`,
`above_kg`, section `row`, local `center` and the direction towards the
more heavily loaded side. A ratio above one indicates overload.

Under a steady overload, strain accumulates over 0.18–1.2 seconds of
simulation. Repair or unloading can cancel failure. A custom actor can
set a stable nonzero `pattern_seed` and call
`wall.crush_overload(carried_kg, 0, point)` on an idle actor after the
delay. The worker checks the section again and follows a stepped path
across the surviving material. It transfers up to three chips, then
checks connectivity and embedded terrain before releasing the upper
part. Leaving the point out preserves the axial path.

The [partial-cut capture](shattered-coast.md#leave-a-bearing-intact)
shows the result. This model estimates bending stress in upright
sections. It does not deform meshes or model fatigue, shear or plastic flow.

## Horizontal gallery loads

For a horizontal beam fixed at its negative X face, call
`volume.beam_stress(material, props, loads)` on a prepared field.
Pass up to two prop positions in local metres as a `PackedFloat32Array`.
Each entry in the `PackedVector2Array` of loads gives local X and mass
in kg. The solver includes the member's own weight.

The result gives vertical force at the wall (`root_n`), its bending
moment (`root_nm`), upward reactions in input order (`props_n`) and
one stress ratio per section. The highest ratio has index `peak`.
The corresponding local X is `first_x + peak * pitch`. An empty
dictionary indicates unsupported geometry or invalid inputs.

Use a single connected, unpainted, homogeneous beam with at most
262,144 grid cells including padding. The optional `beam.gd` controller
expects an unscaled rectangular source, `support_faces = 1` and a debris
pool. Supply active bearings and loads on each physics tick. The
[example and assumptions](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/GALLERY_LOADS.md)
cover the limits of this gameplay model.

## Joint failure on landing

A straight span can measure bending when it lands nearly level on two
static posts. After publishing the assembly, attach the observer to its
live rigid body. For four equal timber sections, use the full dimensions
in metres and one remaining strength fraction per joint, ordered along X.

```gdscript
var observer = preload("res://addons/rivenfjord/landing.gd").new()
var strengths := PackedFloat32Array([0.15, 1.0, 1.0])
if not observer.attach(host, [left_post, right_post], Vector3(8, 1, 2), 2, strengths):
    push_error("Unsupported span or bearings")
```

The two named posts use the landing rule exclusively. A single post
cannot trigger it. Other colliders retain the usual impact response.
The observer requests one split at the most overloaded joint. The pool
saves surviving connections. Reattach the observer after restoring an
intact span. See the [model limits](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/LANDING_JOINTS.md).

## Deferred hits on moving debris

Use `res://addons/rivenfjord/deferred_debris.gd` as a dedicated debris
pool. Call `queue_cut(contact, radius, mass_kg, speed, due_tick)` with a
world-space ray hit. It returns a positive command ID on admission.
The pool tracks the point and direction in the struck member’s frame.

Start each accepted command with `prepare_cut(id)`. Call
`advance_cut(tick)` each simulation step. It consumes at most one
command in admission order. Zero means no progress. A negative receipt
identifies a rejected command. Check `moving_split` for actual fractures.

Use `checkpoint(tick)` to capture published bodies and pending commands.
Skip empty results. Save with `save_checkpoint(path, state)`. To recover,
call `read_checkpoint(path)`, then `resume(state, resolver)` on an empty
pool with the same settings. Start preparation again for `pending_ids()`.
The [recovery test](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/DEFERRED_CUTS.md)
shows a restart between cuts.

## Excavation and flooding

For a single embedded rock, use `boulder.gd` in place of `fracture.gd`.
Set `ground` to a weak reference to the terrain and provide a debris pool.
After preparation and each nearby terrain edit, call `check_excavation()`.
Retry a negative result after the terrain or pool advances. The actor
must first observe a positive number of embedded samples. Losing the
last one requests release. An object that started in air stays put.

A thin pane with glass substrate 6 and a nonzero `pattern_seed` can
fracture into radial pieces. For the two-basin experiment, use a vertical
pane with local Y up and thickness along Z. Its two sides must open into
the connected basins. The model cannot detect another wall behind it.

```gdscript
var gate = preload("res://addons/rivenfjord/flood_gate.gd").new()
var water := PackedInt64Array([81600000, 0])
if not gate.setup(Vector2(32, 24), 0.0, water):
    push_error("Invalid basin dimensions or water volumes")
```

The areas are in square metres, the common floor height in metres and the
two volumes in millilitres. Call `gate.advance(pane, delta)` once per
physics step. It returns the signed volume transferred to the second
basin. `levels()` gives both surface heights. Save `gate.snapshot()`
together with the pane and debris. Restore the same configuration and
call `gate.restore(state)` before advancing again.

See the [model limits](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/SLUICE.md).

In the two-player castle the server
opens the pane when the east wall separates from its footing. It advances
both basins and sends the water level and crate motion to both clients.
See the [play instructions](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/LIVE_FLOOD.md).

In the three-breach test,
the upper jet stops as the reservoir drains. The two lower openings
continue to fill the cellar. The [multiplayer guide](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/LIVE_BREACHES.md)
covers the controls, pressure model and recovery checks.

In the three-client test,
the server drops a beam and two masonry blocks into the cellar. Floating
cargo and sunken debris both raise the waterline. The [room physics guide](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/LIVE_DRIFT.md)
explains how the server estimates displacement and restores the room.

The graphics comparison shows
the same session with the Galaxy S26 Ultra on high quality and the
Galaxy A16 drawing a shorter view inside the cellar. See the
[frame measurements](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/LIVE_GRAPHICS.md)
for the runs without capture.

In the harbour town flyover, clients
render the same 126 houses around the live castle. The [load test](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/LIVE_TOWN.md)
measures the cost of the new scenery on the same camera route.

In the harbour impact, the Salt tower
falls onto the houses below. The [server test](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/LIVE_IMPACT.md)
checks which lots wake up and restores moving walls after a crash.

## Adopt a scene or imported model

1. Place an empty `Node3D` beside a `MeshInstance3D`, attach `fracture.gd` to
   the empty node and set **Source Mesh** in the Inspector. At runtime the
   actor calls `setup` automatically. For scripted setup leave the property
   empty until both nodes have entered the tree.
2. Keep the source alive and static. The actor takes its world pose once,
   bakes scale into the vertex positions and works in a rigid coordinate
   frame. Translation, rotation, nonuniform scale and reflection are
   supported. A singular or sheared transform is rejected. Applying scale
   in the modelling tool can remove shear caused by rotated children of a
   nonuniformly scaled parent. The source cannot be a descendant of the actor.
3. If the mesh is a direct child of a `StaticBody3D` with a single active
   `CollisionShape3D` and a single mesh, setup disables that shape while
   the actor owns collision. On shared bodies assign **Source Shapes**
   explicitly. Include only the shapes belonging to this actor. Its
   `layer` is a bitmask, default `8` (layer 4). Freeing the actor restores
   the render layers and re-enables shapes it disabled.
4. For glTF or GLB, instantiate the scene first and select the individual
   static mesh nodes. Use one actor per independently editable mesh. Skin
   deformation, animation and blend shapes are outside this workflow.

An actor that leaves the scene tree without being freed takes a record of
its damage along and readies itself again when it returns. A freed actor
keeps nothing. Wait for `is_busy()` to clear before moving one.

Use a triangle mesh. A solid is closed. Separate
vertices may share a geometric edge across a UV seam or a material boundary.
Preparation discards zero-area triangles and can weld small gaps from
floating-point roundoff. It also splits a face where a neighbour divides the
edge they share, at the vertices the neighbour puts on it, so a seam or a
finer mesh may end on a coarser triangle. Faces wound against their
neighbours are turned: an export that flips a few triangles still gives the
solid, because each connected part of the mesh takes the winding most of
its faces have. What that leaves unpaired is refused: a part that cannot
be wound one way, such as a Möbius strip, or an edge shared by three faces.

An open sheet is accepted as well: a plane, a quad, a tube without caps, a
model with single-sided cards. It becomes a solid 1.25 pitches thick behind
the side its winding shows, so the drawn side stays where it is and a layer
of samples lies behind it at any offset of the grid. Each back corner keeps
the UVs, color and surface of the front corner it moved from, and a rim
closes the boundary. A closed part of the same mesh stays solid, as the
trunk of a tree does beside cards that stand for leaves. A leak turns its
whole part into a sheet around what it enclosed, a walled box rather than a
solid. Where the inside faces of such a sheet meet front to front, as
between blocks that abut, the bake refuses the mesh and names the holes to
close. A sheet used as a stamp takes the thickness of the field it edits.

A closed feature thinner than one pitch, such as a pane, a blade, a wire or
a small glyph, would leave no sample at all and drop out of the field, or
fail the bake when the model has nothing else. A bake keeps it: a sample
whose cell the surface passes through takes material when none lies a
pitch behind that point of the surface. The feature then shows one or two
samples deep wherever the rows of the grid miss it. The rule looks at
the surface point nearest to a sample, and only when it lies in the
sample's own cell, so a feature that merely clips a corner of a cell behind
a nearer surface can still leave that row empty. A solid at least one pitch
deep is sampled as before, and a stamp keeps its thin features the same
way.
Several closed shells in one mesh make one solid: shells that touch or
overlap are their union, and a shell wound inward leaves a cavity. Each face
keeps the material, UVs and colors of its own shell. The closure check
does not detect a single shell that passes through itself. The input limits
are 256 surfaces and 1,048,576 triangles per mesh.

### Compare an imported GLB in both meshers

![Compass wall from Blender in Godot before cutting, after a Smooth cut and after a Blocky cut](images/shattered/import.webp)

From left to right, the original mesh, Smooth and Blocky use the same
Blender panel, scale and rotation. The pattern is an embedded texture.
The upper strip uses a second material. Both edited copies received a
0.91 m sphere at the same local point, with a grid pitch of 0.08 m.
Each retained 10,976 of the original 13,720 solid samples. Godot rendered
this comparison with software Vulkan. It is a visual check only.

To reproduce the shot on a desktop, run from the repository root.

```sh
bash rust/demo/start.sh --resolution 1920x720 --fixed-fps 12 \
    --script "$PWD/rust/scripts/capture-import.gd" -- \
    "$PWD/rust/voxel-gdext/tests/fixtures/panel.glb"
```

The script prints the location of `user://panel-comparison.png`.
The [Blender generator](https://github.com/sandsaber/Rivenfjord/blob/master/rust/scripts/export-fracture-fixture.py)
can also export a `.gltf` with an external texture and buffer. Keep all
three files together when loading that version.

## Set resolution and bake a resource

`pitch` is the requested cell size in metres. Pick a pitch small enough
to put several samples through the thinnest wall. A feature between samples
can disappear. Each axis uses `ceil(span / pitch) + 2 * (3 + margin)`
samples, including padding. `margin` reserves 0–32 extra cells on each
side for construction. Edits are clipped to the allocated field.

The source grid permits up to 512 samples per axis and 4,194,304
in total. With `adaptive` enabled, preparation can increase the pitch for
the entire object to fit the budget. Disable it to reject oversized grids.
If preserving the requested detail matters, split a large building into
smaller closed objects. Identical meshes with matching baked scale, pitch,
margin, adaptive setting and storage mode can share a cached source field. Concurrent
requests for the same cold template share the first bake. Each instance
keeps its own changes. A failed bake leaves the key available for a retry.

Within a template the engine stores identical blocks of eight distances
once when the indices and blocks together save at least 12.5%. Small
fields stay dense. For a control run, pass `false` as the optional final
`compact` argument to `RivenVolume.prepare()`. Archive formats and
sample coordinates stay the same.

`RivenVolume.field_storage(fields)` counts the retained buffers of ready
volumes and snapshots once per allocation. Sum `dense_bytes`,
`block_bytes`, `index_bytes`, `table_bytes` and `edit_bytes`.
`logical_bytes` gives the size of the unique source arrays before
compaction. The totals exclude meshes, physics, allocator overhead and
temporary work.

An intact copy shares the source distances. Local edits allocate pages
of up to 2,048 distances, with extra storage for painted samples. Snapshots
share the unmodified pages. Restoring every distance and material on a
page releases that override. A large cut can still touch most pages.
Support checks examine the whole object so a distant anchor can hold
the other end of a bridge. Existing `RVT1` resources and `RVD1` saves
remain readable. Check [delta compatibility](#heat-water-and-repair)
before opening a world in an older build.

**Bake source grid** prepares the initial voxel field. It leaves the
fracture pattern, supporting contacts and motion to the simulation.
For objects built from several members, see [connected structures](#release-a-connected-structure).

Select the actor in the editor and click **Bake source grid**. Save the
scene to embed **Prepared Resource**, or save the resource separately as
a binary `.res` to reuse it. The source mesh is still needed for materials,
projection and identity checks. Re-bake after changing the mesh or scale.
A different pitch, margin or adaptive setting bypasses the assigned resource.
A matching resource with corrupt or incompatible data reports failure.
New templates and snapshots store the exact signed scale used for baking.
This keeps a rotation from invalidating the source fingerprint when Godot
decomposes the transform with a slightly different rounding. The tolerance
is one part per million on each axis. Open older resources and saves at
their original scale and pose before re-saving or re-baking. A template
that an earlier version baked from overlapping shells ends the material at
the faces where they overlap. Bake it again.

**Compute Bake** is off by default. Turn it on before pressing **Bake
source grid** to try a local GPU compute device. This also applies to an
explicit `bake_resource()` call. First-hit edits continue to use the CPU.
The device path accepts at most 640 triangles, 65,536 samples and
26,127,360 triangle/sample pairs per mesh. It measures the nearest face, so
shells must neither touch nor overlap. The baker retries on the CPU
if the workload exceeds a limit, the device is unavailable or validation
fails. Invalid meshes can still fail on both paths. For several assets,
reuse a single baker to amortize device setup and shader compilation.
See the [batch example and measurements](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/COMPUTE_PROBE.md).

To test a disk round trip, add this function to the first example. Call
`if not use_grid_file():` followed by an indented `return` just before
`wall.setup(source)`. Baking and loading a prepared field are synchronous.
Run them during authoring or loading.

```gdscript
func use_grid_file() -> bool:
    var grid := wall.bake_resource(source)
    if not grid:
        return false
    var path := "user://quay-wall.res"
    if ResourceSaver.save(grid, path) != OK:
        return false
    wall.prepared_resource = ResourceLoader.load(path, "", ResourceLoader.CACHE_MODE_IGNORE)
    return wall.prepared_resource != null
```

## Edit, build and restore

Call `switch_mode(0)` for smooth Transvoxel geometry or `switch_mode(1)`
for cubes. Both meshers read the same signed distances. Switching a
published object remeshes the field and retains its edits.

`sculpt(point, normal, radius, add)` applies a sphere just inside the hit for
a cut, or just outside it for an addition. To control the exact centre use
`stroke(operation, world_point, extent, shape, world_end, stamp)`.
Operation `0` cuts, `1` builds with the selected material and `2` restores
the original samples and clears paint in the brush. Restoration leaves
already detached physics bodies under the control of their pool.
Operations `3` and `4` [heat and wet wood](#heat-water-and-repair).

| Shape | Value | Parameters |
|---|---|---|
| Sphere | 0 | Radius in `extent.x`. This is the default shape. |
| Box | 1 | Half-extents in metres along the actor axes. |
| Capsule | 2 | From `world_point` to `world_end`, with radius `extent.x`. |
| Mesh stamp | 3 | `Mesh` with its origin at `world_point`, closed or an open sheet. Positive `extent` components scale its local axes. |

For example, add this function to the first script and call it from an
input action after the cut. It restores the centre of the original wall,
including the parts where there is no longer a collider to aim at.

```gdscript
func repair_opening() -> bool:
    return wall.stroke(2, wall.global_position, Vector3(1.2, 1.2, 0.7), 1)
```

### Cut a planar profile into pieces

Call `RivenVolume.rebuild_slice` on a prepared, idle volume to transfer
the material inside a polygon into editable fragments. Supply 3–64
coplanar points in model metres. The last point connects to the first
automatically. Use a simple polygon with nonzero area. A concave outline
is valid. Its plane can have any orientation. The extrusion reaches
`half_depth` metres to either side. The cut selects occupied samples
by their centres, so the grid pitch limits the smallest detail.

```gdscript
func cut_panel(volume: RivenVolume) -> bool:
    var contour := PackedVector3Array([
        Vector3(-1, -0.5, 0), Vector3(1, -0.5, 0),
        Vector3(1, 0.5, 0), Vector3(0, 0, 0), Vector3(-1, 0.5, 0)
    ])
    return volume.rebuild_slice(contour, 0.6, 6, true, 4, 8, 4, [], 731)
```

The example requests six cut pieces on a worker, with bottom support,
up to eight extra unsupported fragments, a four-sample minimum and
seed 731. Poll until the result is ready. Drain tiles and fragments
before another rebuild. The first `stats().impact_pieces` fragments
come from the cut. Any remaining pieces lost structural support.
An empty cut can succeed without producing fragments.

Omit the last argument or pass `-1` for the existing oblique partition.
A seed from 0 to 4,294,967,295 selects graph Voronoi cells. Each cell
grows through face-connected cut material. Use a piece budget of 1–16
and a positive minimum. Small cells can reduce the final piece count.
A single small hit can remain one piece. If disconnected regions cannot
fit the budget, the Voronoi request fails before extraction. Check
`error_message()` after a rejected request or a negative poll result.

For an optional second pass, call `volume.set_simplify_cuts(true)`
before cutting. This invalidates existing mesh tiles when the setting
changes. It retriangulates eligible flat rectangles on exposed interiors
and keeps their boundary vertices. The pass is off by default, carries
over to new fragments and must be enabled again after loading a delta.
In the test scenes it reduced triangle count and added CPU work.

### Defer cut surfaces and fit the contact shapes

For a burst of edits, leave inline simplification off. Pass `true` as
the fourth argument of `take_tiles` on each volume whose visual tiles
you want to refine. Install those meshes and colliders as usual and
drain the fragment list. After a quiet period, poll on the main thread.

```gdscript
# views maps coordinates from volume.take_tiles(64, false, false, true)
# to the MeshInstance3D objects displaying that volume's current tiles.
func refine(volume: RivenVolume, views: Dictionary) -> bool:
    var reply := volume.reduce_cuts(4)
    if reply.failed:
        return reply.done  # Keep the existing visuals and retry a refused batch later.
    for tile in reply.tiles:
        var view: MeshInstance3D = views.get(tile.coord)
        if is_instance_valid(view):
            view.mesh = tile.mesh
    return reply.done
```

The first call submits retained tiles to the Rust pool. Each call uploads
at most the requested number of smaller meshes. Keep the existing body,
surface overrides and colliders. Pass a positive limit and wait until the
volume is idle and drained. A busy volume or a queue failure sets
`failed`. A queue refusal leaves `done` false and `bytes` at zero.
Retry on a later frame. The volume retains the same batch until its
revision changes. A new publication drops the old ticket. An in-place revision
change invalidates it. Apply results immediately to the matching views.

Retention is optional and bounded to 32 MiB of logical vertex and UV
data per output. Indexed tiles, small cuts and tiles over that budget
keep their original geometry. Call `reduce_cuts` to drain retained
buffers before keeping a volume around indefinitely. The first call
reports submitted `bytes` and the last reports `worker_us`.

For interlocking cuts use `volume.cut_boxes(512, skin)` on both sides
of the interface. It returns `boxes`, `center` and unit-mass `inertia`
in model coordinates. A skin between zero and 17.5% of the pitch
retracts exposed box faces while preserving joints and mass properties.
Supply a budget of 1–512 boxes. An empty dictionary means no solid,
invalid input or insufficient budget. Keep the old body until you have
a complete replacement. The [punch study](https://github.com/sandsaber/Rivenfjord/blob/master/research/rd01-6-punch/README.md)
measures how often these shapes clear the opening.

### Choose which tiles to simplify

Pass `volume.take_tiles(64, false, false, true, true)` to retain
candidates for adaptive reduction. This policy skips smooth meshes and
only uploads a replacement if it saves at least 48 triangles and 8% of
the original tile across all surfaces. With the fifth argument omitted,
deferred reduction still accepts any improvement.

Use `volume.reduce_cuts(4, 1500)` for a soft limit of 1,500 microseconds
per call. Zero disables the timer. A negative budget sets `failed`.
One upload can exceed the limit. The binding always allows the first
ready tile for progress and reserves the previous upload time before
starting another. The limit covers visual replacements only.

For a shared budget across the wall and fragments, use
[`cut_upload_budget.gd`](https://github.com/sandsaber/Rivenfjord/blob/master/rust/demo/addons/rivenfjord/cut_upload_budget.gd).
Call `begin_frame(1500)` once per frame. Before each volume, get the
remaining tile allowance and microseconds with `allowance(tiles_left)`
and `remaining_us()`. Stop for the frame if either is zero. Pass both
to `reduce_cuts`. After assigning the meshes call `observe(count, elapsed_us)`
with the number of replacements and time since just before the poll.
Keep this object across frames so it can estimate the next upload.
The [GPU study](https://github.com/sandsaber/Rivenfjord/blob/master/research/rd01-7-budget/README.md)
compares both policies with unchanged meshes.

### Inspect exposed faces in a dense cube

`RivenVolume.cube_face_masks(materials, side)` is the CPU reference
for the [compute study](https://github.com/sandsaber/Rivenfjord/blob/master/research/rd01-8-compute/README.md).
Pass a `PackedInt32Array` of exactly `side³` materials with Y varying
fastest, then X, then Z. The side must be between 1 and 128. Invalid
input returns an empty array. Zero is air. The result has one integer
per cell with bits 0–5 for exposed faces in −Y, +Y, −X, +X, −Z, +Z
order. Out-of-bounds neighbours count as air. This helper treats the
cube as an isolated object.

For a CPU-built surface, `RivenVolume.cube_face_instances(materials, side)`
returns a `PackedFloat32Array` for a 3D MultiMesh with custom data,
no instance colours and a unit quad facing +Z. Each exposed face has
three transform rows followed by the cell index, direction index,
material and side. Coordinates are in cell units. Keep material IDs
within ±2²⁴ for exact float conversion. Invalid input, no exposed faces
or more than 524,288 faces returns an empty array. The optional
[direct GPU experiment](https://github.com/sandsaber/Rivenfjord/blob/master/research/rd01-9-direct/README.md)
builds this layout on the rendering device.

### Schedule visual surface rebuilds

Create one `RivenSurfaceScheduler` per surface and grid size. Its
history and device residency belong to that stream. Advance the revision
whenever the input changes. Reusing the same revision promises identical
voxel data. Recreate the scheduler if the backing buffers are replaced.

```gdscript
var router := RivenSurfaceScheduler.new()

func choose(revision: int, available: bool, cpu_wait_us: int,
        gpu_wait_us: int, draw_us: int) -> Dictionary:
    return router.request(revision, available, cpu_wait_us, gpu_wait_us,
        draw_us, 16667)
```

The optional last argument selects automatic routing (0), CPU (1) or
GPU (2). The caller must pass `false` for `available` when the device,
pipeline or buffer capacity cannot serve this request. All policies
then return CPU. An empty dictionary rejects invalid settings or an
older revision. A valid decision contains `ticket`, `path` and `switched`.

- `cpu` builds instances from host materials.
- `upload` sends the new field to the rendering device before dispatch.
- `resident` dispatches on the last successfully uploaded revision.

Check `router.is_current(ticket)` before publishing a queued result.
Call `router.finish(ticket, success, host_us, frame_us)` once per
decision. Report submission time and the full frame interval separately.
A failed GPU submission invalidates residency. Retry that revision with
GPU availability off. A late ticket cannot change the cost history or
claim ownership. The caller still owns buffer lifetime, write ordering
and cancellation of queued work. Keep calls to the wrapper on the main
thread. See the [experiment](https://github.com/sandsaber/Rivenfjord/blob/master/research/rd01-10-scheduler/README.md)
for a measured replay and the limitations of short histories.

### Forecast transitions and respond to sustained load

Policy 3 adds switch-cost prediction. Policy 4 also accepts device
conditions and can retain the displayed mesh. Policies 0–2 keep their
original behaviour.

Call `router.environment(thermal, saver, load_permille)` once per
sensor reading. Thermal levels 0, 1 and 2 mean nominal, elevated and hot.
Pass the low-power request as a boolean. Load is relative to the device's
own idle power reading, with 1,000 for the baseline and zero for missing
data. The method returns pressure from 0 to 2, or −1 on invalid input.
The owner supplies these readings. The scheduler does not poll the OS.

Both new policies return extra fields in the request dictionary.
`baseline_us` estimates normal submission time on the selected path.
`penalty_us` estimates additional host work on a switch. `probe` marks
a trial of the other processor. Only policy 4 applies pressure.
When `keep` is true, leave the displayed mesh alone and call `finish` for
that ticket. Otherwise run the selected path. Keep the revision unchanged
only if **all** inputs affecting that surface are unchanged and the last
published mesh is still present.

Use `pressure` to pace optional work. The [endurance experiment](https://github.com/sandsaber/Rivenfjord/blob/master/research/rd01-11-endurance/README.md)
targets 60 and 30 frames per second for levels 1 and 2. Report frame
time before any intentional pacing delay. Kept frames inform the overload
detector without training the rebuild estimates. Do not use the visual
budget to change authoritative simulation time.

### Control CPU and GPU probes

For policies 3 and 4, call `router.configure_probes(mode)` to control
when the scheduler tries the other processor. The call returns `false`
for an unknown mode and leaves the previous setting in place.

| Mode | When the scheduler forces a trial |
| --- | --- |
| 0 (default) | After 120 consecutive builds on one processor. |
| 1 | Never. Ordinary routing can still switch processors. |
| 2 | After at least nine builds and a cooldown, if the predicted cost fits. |

Mode 2 can probe after four seconds if the two frame estimates differ
by at most 10% of the current estimate and the current path meets the
budget. It waits twelve seconds otherwise. An immediate return after
the last probe also selects the longer wait.
The cooldown starts on the first successful build and restarts on a
switch or a failed probe. A forecast that already favours switching
can act immediately. A queue imbalance of one frame still takes
priority. Policy 4 suppresses probes under pressure.

See the [comparison](https://github.com/sandsaber/Rivenfjord/blob/master/research/rd01-11a-probes/README.md)
for the cost limits and measurements.

### Budget local debris bursts

Use one `RivenDebrisBudget` per stream of sequential visual effects.
Keep gameplay collisions and structural damage on the server.

1. Call `begin(sites, pixel_mm, speed_mm_s, available_bytes, pressure)`
   before allocation. Pass 4 or 16 pillars, the world width of a pixel
   at the burst, camera speed, the byte allowance for the effect and
   pressure from 0 (normal) to 2 (severe or power saving). An empty
   dictionary means invalid input or no tier fits. Otherwise use
   `pitch_mm`, `fragments` and `buffer_bytes` for the whole burst.
2. On each draw, call `advance(elapsed_us)` with absolute microseconds
   since launch. Submit the returned zero to six fixed 1/120 s steps.
   For a 180-step effect, clamp the input to 1,500,000 and keep calling
   until all steps have run. `pending()` counts steps still due at the
   last timestamp.
3. Call `finish(p95_us)` with the 95th percentile of draw intervals
   in microseconds. The result is false without an active burst, any
   issued steps or a positive sample. The next call to `begin` resets
   the clock and applies the updated limit.

See the [harbour measurements](https://github.com/sandsaber/Rivenfjord/blob/master/research/rd02-1-realtime/README.md)
for the allocation limits and the cost of the first burst.

### Route residents around a collapse

Use `RivenCrowdGrid` when many walkers share the same exits on a level
surface. Build a row-major byte mask. A nonzero byte blocks that cell.
Include wall thickness and clearance for the widest pedestrian. Use
`row * width + column` for every exit and starting cell.

1. Call `configure(width, blocked, exits)` after a change to the map.
   The mask must contain complete rows and at most 1,048,576 cells.
   Supply at least one open exit. A failed call leaves the old map
   in place. Check the return value before allowing movement.
2. Call `advance(starts)` with a `PackedInt32Array` of distinct,
   reachable cells in stable actor order. The result gives destinations
   in the same order. An empty result for a nonempty input rejects the
   whole move. A destination equal to the start means wait.
3. Interpolate the centres linearly over the same time interval. Remove
   arrivals at exits and pass the remaining destinations as the next
   starts. Apply map changes at step boundaries. If an obstacle lands
   on an occupied cell, resolve that overlap before requesting a route.

For crowded routes, call `advance_balanced(starts)` in place of
`advance(starts)`. Both methods accept the same cells and return one
step. The forecast runs four trial steps using the original policy.
If it predicts a wait, it adds a cost to busy cells and recalculates
the routes. It keeps the original reservations if the alternative
fails to reduce the sum of remaining grid distances.

With half-second steps this gives two seconds of lookahead. The
forecast cannot anticipate a change in the obstacle mask. Call
`configure` again when a passage closes. A person may take a longer
route or arrive later even when the last person arrives sooner.
See the [comparison](https://github.com/sandsaber/Rivenfjord/blob/master/research/harbour-flow/README.md)
before choosing a policy.

Walkers move one cell along a grid axis. They can follow a departing
neighbour in the same direction. A turn reserves the old cell until
the step ends. Collision checks cover centres on the grid. The grid
covers a single level. Handle stairs and jumps separately.

### Assign destinations and direct traffic

`RivenCrowdGrid` wraps the independent
[planner](https://github.com/sandsaber/Rivenfjord/tree/master/rust/riven-crowd).
Call `configure_routes(width, directions, goals)` with two row-major
`PackedByteArray` values. Set outgoing edges with bits 1 (previous row),
2 (next row), 4 (left) and 8 (right). Zero blocks an ordinary cell.
Positive labels in `goals` mark terminals that accept only the assigned
group. Use consecutive labels starting at 1. The planner supports up
to 16 groups and 1,048,576 cells across their distance fields.

Pass the current cells and the matching byte labels to
`advance_assigned(starts, labels)`. This method uses the four-step
forecast. Keep both arrays in actor order and remove arrivals together.
An empty result for a nonempty input rejects the whole batch. If a
closure makes a destination unreachable, adjust the directions or
resolve the obstruction before retrying.

### Preserve the finish

The actor captures the active material of each source surface, including
instance overrides. It compares each crossing between solid and air with
the original grid, even on a cropped fragment. A painted solid sample
supplies its build material. Newly exposed interior faces use the cut
finish. Smooth triangles that cross material boundaries split at shared
edge midpoints. The new faces stay on the original triangle plane and
leave the volume unchanged. Intact and restored bevels keep their finish.

All three exterior corners project into one source triangle's UV and
optional UV2 charts. Near a sharp edge the mapper prefers a nearby face
whose normal points outwards. Vertex colours can follow a continuous
gradient across the original triangle diagonal. Authored colour splits
and material boundaries remain separate. UVs can extend past a chart edge.
Resolution affects detail close to a seam. The new mesh generates normals
and tangents. Check shaders that depend on the exact original vertex layout,
and rebuild baked lighting if the geometry changes.

Use `interior_material` for newly exposed cuts. Without an override, the
actor uses the structural substrate. When `structural_material` is zero,
it follows the current brush. Set `material_id` before building
and supply optional replacements in the zero-based `build_materials` array.

| Material | ID | Array index | Native surface slot |
|---|---|---|---|
| Stone | 1 | 0 | -2 |
| Wood | 2 | 1 | -3 |
| Brick | 3 | 2 | -4 |
| Concrete | 4 | 3 | -5 |
| Metal | 5 | 4 | -6 |
| Glass | 6 | 5 | -7 |
| Charred wood | 7 | 6 | -8 |

Slot `-1` is the cut finish. Nonnegative slots identify original surfaces.
`material_for(slot)` resolves either kind. The presets control appearance.
The [debris pool](physics_collision.md#rigid-debris) can map source IDs to
substrates for material-dependent mass. Use `dust_count`, `chip_count`,
`max_emitters` and `effect_budget_us` to limit cosmetic impact particles.

### Heat, water and repair

![The dry patch chars on pulse two, the wet patch on pulse three. Repair restores the cedar.](images/shattered/timber-repair.webp)

Pin `structural_material` to the substrate when the brush changes.
For example, set it to `2` for a timber panel. Call
`actor.stroke(3, world_point, Vector3.ONE * radius)` to heat solid wood
or use operation `4` to wet it. Wait until the actor and its district
are idle before the next stroke. Two consecutive heat pulses convert
dry wood to charred wood. Moisture absorbs one pulse. Water removes heat
and preserves existing damage. Restoration clears both. Stone and other
nonreactive materials ignore these pulses.

The low-level `RivenVolume.edit` uses its material argument as the
substrate for operations 3, 4 and 5. Operation 5 consumes only charred
wood in the brush. The demo schedules local pulses and saves the fire
clock per fixed member. A construction override takes
precedence. `material_at(local_point, substrate)` resolves the material
at a hit. `stats().element_samples` counts stored element states.
The add-on reads old `RVD1` deltas and writes `RVD2` with the material
manifest. Older binaries cannot restore these new deltas. Keep an
original save if you need to roll back. The `RVT1` template is unchanged.

## Detach unsupported sections

![The original Blender wall stays intact while the two edited copies lose support, fall and reset](images/shattered/import-collapse.webp)

The [capture script](https://github.com/sandsaber/Rivenfjord/blob/master/rust/scripts/capture-import.gd)
grows an opening in three strokes, repairs both panels, then cuts a band
through their bases. The final cut removes the remaining central support.
The script applies a short impulse above each detached piece's centre of
mass. Jolt handles the fall and collision with the floor. The last step
clears the debris pool and restores the original samples.

To record the sequence, select Jolt Physics in the project, restart Godot,
then run the comparison command above with `--fixed-fps 30` and add
`--movie` after the model path. The output folder `user://panel-frames/`
contains 240 frames. Each edited panel still has a separate source and
editable field. The fixed step is for video capture only.

Solid samples connect through shared faces. An island stays in place if
it touches a selected supporting side or an anchor. Combine bits in
`support_faces` for local −X (1), +X (2), −Y (4), +Y (8), −Z (16) and
+Z (32). The default is the bottom side, `4`. For an arch fixed to two
walls, try `1 | 2`. Set `0` to rely entirely on local `AABB` entries in
`anchors`. An unanchored object can then detach in full. Set `-1` or
`max_fragments = 0` to keep disconnected parts on the static actor.

A side of the piece says little about a beam that lies on two walls: its
bottom also runs over the gap. Set `seat_source` to a `Callable` that
returns the joints as local `AABB` boxes. While there is at least one, it
replaces `support_faces` and `anchors`, and a part that touches none of
them falls. Details that the field is too coarse to join to the wall stay
with it. After a neighbour is gone, call `release_loose()` on the piece to
look for such parts without another cut.

A joint alone does not hold half of a beam. `RivenVolume.parts()` gives the
weight of each connected part and the joints it touches, and
`RivenVolume.overhangs()` tells how far that weight, with all it carries,
lies beside them. The [castle graph](https://github.com/sandsaber/Rivenfjord/blob/master/rust/demo/fortress/structure.gd)
compares this with the intact piece: a stair built out of a wall stays, and
a part more than a cell further out falls. Pass the parts that stand to
`release_loose()` as `hold`. This is balance only. It knows nothing of
bending, so a long beam on two good ends never breaks in its middle.

Assign `debris_pool` or connect `fragments_ready` before enabling
detachment. The add-on groups small or excess islands into compound bodies according to `min_samples`
and `max_fragments`. Use a shared `debris.gd` node under an unscaled
world root. It creates pooled `RigidBody3D` instances. Static tiles use
triangle collision. Detached islands use compound boxes and compact
impact pieces can use a [convex shape](physics_collision.md#rigid-debris).
Small holes may be less precise at a low `shape_budget`. Test contact,
sleeping and ray picking with the physics backend you ship, either
**GodotPhysics3D** or **Jolt Physics**.

Use `pool.owns(hit.collider)` to route a moving-body ray hit to
`pool.sculpt(hit, radius, add)`. This path supports spherical cuts and
additions. The largest connected piece keeps the body when it splits.
Set `lifetime = 0` to disable timed retirement. The `max_bodies` limit
still applies. Set `keeps` to a `Callable` that answers for a body whether
it must not vanish yet: it then does not expire and makes room last. Listen to `retired(source_id, reason)` for eviction,
expiry, destruction, or a body the game freed (`freed`). `spawns_per_frame` and `activation_budget_us` limit
body preparation per frame. Staged members install tiles and shapes in
steps. A single native call can still exceed the budget. A staged batch
enables all its prepared bodies together. A body
the game frees on its own leaves its batch and the pool with it.

### Use a baked room

![A cart enters a stepped arch cut into a house](images/demos/arch.jpg)

The [arch replay](https://github.com/sandsaber/Rivenfjord/blob/master/research/c2-arch/README.md)
compares a cut in one bearing with a full-room partition. A clear
opening can still be blocked by a moving fragment.

After `RivenHybridRoom.bake_bounds` succeeds, call `instance()` for a
hybrid copy (mode 2). Intact members use the baked support graph.
An interior cut expands the affected member. Mode 1 expands the whole
room for comparison. Mode 0 follows authored seams. A regular mesh
lacks this member description and uses the volume path below.

### Reuse anchor paths across edits

A new volume scans the whole field on its first anchored rebuild.
Subsequent anchored passes use adaptive support on grids of up to
524,288 samples, including padding. The first sparse pass builds an
index below one third occupancy. A dense pass delays indexing until
occupancy falls below one quarter. Terrain contact, largest-island
retention, zero fragment budget or removing all anchors resets this
automatic choice. A large grid keeps full scans.

For a fixed policy, call `volume.set_incremental_support(true)` on a
prepared, idle `RivenVolume`. This builds the index on the first
eligible pass regardless of density. Pass `false` to pin full scans
and discard the index. Check the return value. The method fails
while a job is pending or the field is missing.

The index stores one byte per grid sample, including
air, plus page and queue overhead. Later rebuilds follow the paths that
lost support and test new connections. Changed anchor boxes or faces
force a fresh index. Large cuts can cost more than a full scan.
Moving fragments that keep the largest component and objects with
terrain contact use the existing full scan. Saves omit the index.
A newly loaded delta starts with the automatic policy. Reapply
explicit overrides after loading.

After a support pass, `stats().support_ns` includes fragment extraction.
For the incremental path, `support_bytes` gives the logical index size
and `support_cold` identifies an index build. A warm pass reports net
occupancy changes in `support_flips`, the size of the repair region in
`support_affected`, neighbour visits in `support_checks` and unsupported
samples in `support_detached`. Neighbour visits include repeated checks
and cells beyond the repair region.

For a mix of cuts on static structures, call
`volume.set_adaptive_support(true)` instead. It uses the same prepared
field and anchor rules. A dense grid goes straight to the full scan.
If a repair grows too large the engine discards the partial index,
scans the current field and waits four eligible passes before indexing
again. Neither mode changes the save format. Switching policies clears
the previous index. Disabling either policy returns to full scans.

On an adaptive pass `stats().support_fallback` is present when the
policy selected a full scan. Its values are `dense`, `budget` and
`cooldown`. In that case `support_bytes` is zero, `support_affected`
is the grid size and `support_checks` records work spent on the aborted
repair. The full scan does not collect flip or detachment counts.

### Share convex blocks with collision

For an object that needs a fresh compound collider after each edit,
call `volume.set_block_support(true)` on the idle prepared volume.
Check its return value. This selects an experimental alternative to
incremental or adaptive support. After
loading a delta, enable the mode again.

The next support pass partitions occupied cells into disjoint boxes.
Only a face contact with positive area carries support. Detached pieces
inherit the boxes in their own local grid. `stats().shared_blocks`
reports the exact box count while the partition is available.
A change between air and solid invalidates it. A pass requiring more
than 1,024 boxes uses the existing run flood. Terrain contact keeps
its dedicated support rules.

`mass_boxes(budget)` can reuse the same boxes if they fit the request
(256 at most). A tighter budget can still approximate contact, but the
approximation never feeds the support graph. Check the exact count
before substituting boxes for triangle collision near a doorway.
Static triangle collision remains the default in the add-on. The
block study installs static boxes explicitly in its test scene.

### Stage publication work

If a structure already uses `RivenVolume.contact_source(mesh, scale, pitch)`,
keep the returned source while its authored mesh is unchanged. Call
`source.fork_preparation(pitch, margin, adaptive, threaded)` to start a
separate editable field without reading the GPU mesh a second time.
The result is a new `RivenVolume`. Poll it as for `prepare` and handle
a null return if the request could not start. A contact query on the
original source stays available during the bake. The field uses the
requested bake pitch, including when an open sheet needs thickening.

The source is a snapshot. Replace it when the mesh or scale changes.
The district checks resource identity and exact scale and drops the
shortcut on the mesh's `changed` signal. Hosts that update GPU buffers
directly must invalidate their snapshots themselves. Keep using ordinary
`prepare` for mutable sources without a reliable change notification.

The coordinated demo and moving-body brush call
`volume.stage_publication(authored_release, shape_budget, substrate, density, skin)`
before the next rebuild on a drained volume. It prepares the save delta,
source comparison and requested debris mass and contact data on the worker.
The largest island retained on a moving body (support mode 64) gets the
same treatment. A changed field or different body settings force a fresh
calculation. Godot mesh and physics resources still belong to the main thread.

Pass `true` for `authored_release` only if the owner can display the
original mesh of a whole, unchanged detached object. In that case the
worker can omit the fragment upload and leaves the field dirty for the
next brush. A cut, partial release or impact still publishes geometry.
Indexed surfaces share vertices only within a material slot when all
render attributes agree.

Call `delta_base64()` when a JSON checkpoint needs the same text as
`Marshalls.raw_to_base64(volume.delta())`. A staged worker encodes the
binary delta before delivery. Only the owner creates the Godot string.
The first read can release the temporary encoded bytes when the result
is uniquely owned. Further reads and ordinary rebuilds use the current
binary data. While a job is pending or the volume has no field, both
export methods return empty values. The binary archive format is unchanged.

A synchronous moving edit retains consecutive box shapes from the start
of the old list while their bounds and solver bias match exactly. It
removes the remaining shapes from the end before installing the new suffix.
A convex hull, pooled reuse or staged installation starts with no retained
boxes. Queries therefore see the same shape order as a fresh installation.

`take_tiles(limit, true)` retains the full static collision triangles.
`take_tiles(limit, true, true)` optionally retriangulates complete flat
rectangles while preserving their boundary edges. Test it separately.
Changing triangle contacts can change solver motion even on a flat wall.

### Ground a foundation on streaming terrain

For a static foundation in the same world as a `VoxelLodTerrain`, set
`actor.ground = weakref(terrain)` and keep the terrain's collision active
around the object. Leave the local bottom bit set. An island that reaches
that face needs live ground at the contact. Explicit box anchors still
work. When a cut isolates a buried section, the static parent keeps its
embedded samples. Only the exposed parts transfer to the pool. Independent
islands at or above `min_samples` must fit the fragment budget together.
If they do not fit, the rebuild fails before transferring them.

After editing the terrain, call `actor.recheck_ground()` when the actor
is idle. The demo's `district.terrain_edited(area)` schedules this for
each intersected foundation. A restored parent already excludes the
material in its saved bodies. Restoring it remeshes the saved field
without detaching a second copy.

The low-level sequence uses `RivenVolume.stage_ground(terrain, transform)`
with a model-to-terrain transform, then `ground_status(terrain)` before
dispatch and before installing staged tiles and bodies. A value of 1
means the captured field and active collision agree. A value of 0 means
wait for collision. A value of −1 means resample and retry from the
edited field before separation. The actor keeps the previous visible
state during the wait and rolls back after a ten-second timeout. The
worker receives an immutable bounded field. The owner checks revisions
and the actual Godot collision shapes.

### Release a connected structure

The demo district sets `actor.coordinated` on its managed actors. Leave
this flag off for an independently scheduled actor. The district holds
the previous colliders while workers prepare the edited fields, checks
the remaining contacts, and reserves every participating fragment. A
repair invalidates the plan. A full pool can reject a proposed cut while
the original stays in the scene. The district emits a failure reason in
that case. An incomplete save returns an empty dictionary.

The pool can represent several touching sections with one rigid body.
`pool.members()` lists individual volumes, including those in a compound.
`pool.physical_body(member)` identifies the body that owns its active
collision. Use `pool.member_velocity(member)` for the velocity at the
member's centre. `pool.member_at_contact(hit)` resolves the shape index
from a ray hit. Pass the original hit to `pool.sculpt()`. Several members
can belong to one physical body, and each counts against the pool limit.
The district records the actual surviving joints as it builds the
compound. A sufficiently energetic impact parts the joints incident to
the struck member. Repeated contacts on one member in the same step
count once. Two members hitting different supports can both break free.
A successful brush edit also releases the edited member. Other sections
stay together wherever a path of surviving joints still connects them.
This models complete failure of the affected member's joints. It does
not yet distinguish individual fasteners within a contact patch.

The pool rebuilds each connected section from the current world poses,
sample masses and inertia tensors. Each member keeps the rigid velocity
at its own centre and the assembly's angular velocity. A split reuses
the same member slots and voxel fields. If the remaining section takes
another impact, it can split again. A compound supplied without joint
information retains the earlier whole-group release behaviour.

## Save a wall and its falling pieces

The following standalone script cuts through a wall horizontally. It waits
for the upper half to enter the pool, takes a JSON checkpoint, releases the
actor and reloads the wall and its moving piece. The source and its static
pose come from the scene. The stable ID identifies that same mesh on reload.

```gdscript
extends Node3D

const Fracture = preload("res://addons/rivenfjord/fracture.gd")
const Debris = preload("res://addons/rivenfjord/debris.gd")
const ID := "quay-wall-v1"
var source := MeshInstance3D.new()
var wall: Fracture
var pool := Debris.new()
var problem := ""

func _ready() -> void:
    var box := BoxMesh.new()
    box.size = Vector3(4, 3, 0.5)
    source.mesh = box
    source.position.y = 1.5
    add_child(source)
    pool.lifetime = 0
    pool.failed.connect(_failed)
    add_child(pool)
    if not _attach({}):
        return
    if not wall.stroke(0, wall.global_position, Vector3(3, 0.2, 1), 1):
        push_error("Cut rejected")
        return
    if not await _idle():
        return
    var state := wall.snapshot()
    if state.is_empty() or pool.active_count() != 1:
        push_error("Expected a damaged wall and one moving section")
        return
    var text := JSON.stringify({"id": ID, "wall": state, "parts": pool.snapshot()}, "", true, true)

    # Simulate re-entering this scene with the same source geometry.
    wall.free()
    pool.clear()
    await get_tree().process_frame
    var saved: Dictionary = JSON.parse_string(text)
    if saved.id != ID or not _attach(saved.wall):
        return
    if not await _idle():
        return
    if not pool.restore(saved.parts, _resolve):
        push_error("Could not reload moving pieces")
        return
    print("Reloaded moving pieces ", pool.active_count())

func _attach(saved: Dictionary) -> bool:
    wall = Fracture.new()
    wall.pitch = 0.125
    wall.support_faces = 4
    wall.failed.connect(_failed)
    wall.fragments_ready.connect(_spawn)
    add_child(wall)
    return wall.setup(source, saved)

func _spawn(parts: Array) -> void:
    pool.spawn(parts, wall.global_transform, wall.material_for, wall.layer, ID)

func _resolve(id: String) -> Dictionary:
    if id != ID or not wall.volume or not wall.volume.is_ready():
        return {}
    return {"volume": wall.volume, "materials": wall.material_for, "layer": wall.layer}

func _idle() -> bool:
    var deadline := Time.get_ticks_msec() + 20000
    while wall.is_busy() or pool.is_busy():
        if Time.get_ticks_msec() >= deadline:
            push_error("Timed out waiting for destruction jobs")
            return false
        await get_tree().process_frame
    return problem.is_empty()

func _failed(reason: String) -> void:
    problem = reason
    push_error(reason)
```

For persistent worlds, freeze incoming strokes while taking a checkpoint.
Wait for every affected actor and the pool to become idle. A busy actor
returns an empty dictionary from `snapshot()`. A busy pool reports failure
and returns an empty array. Never replace a good save with these results.
An untouched wall also returns `{}` and can be recreated directly from
the source. Keep a record for a completely destroyed wall so that loading
the scene does not bring it back.

The actor snapshot holds a Base64 delta, mesh mode and signed `baked_scale`.
Use `JSON.stringify(state, "", true, true)` to retain full precision.
`RivenVolume.delta_mode(bytes, is_fragment)` checks the native record before
loading a source. It returns 0 for Smooth, 1 for Cubes or −1 on failure.
It checks the checksum, sample bounds and record kind. Restoration also
checks the actual source fingerprint and grid resolution. The pool saves
source IDs, volume deltas, transforms, velocities, sleep state, remaining
lifetime, paint IDs and a collision hint. Older records without `impact_hull`
use compound boxes. The optional `generation` and `spent` fields preserve
the chain limit and prevent a previously consumed contact from firing on
reload. Older bodies start at generation zero with an unused contact.
An assembly with known joints stores a local `joint_slot` on each record
and a `joints` array pointing to higher slots in the same assembly.
These numbers identify separate islands even when they came from the
same source. Restore the complete group together. Reordering the records
is safe. Missing slots, duplicate or invalid edges, and disconnected
groups fail validation before the live pool is replaced. Saves made
before this feature omit both fields and remain readable.
Store scene placement, model revisions, material
resources and preparation settings with your game data. Validate external
JSON before indexing it. Write and verify a new checkpoint before removing
the previous one or unloading its scene. Terrain changes use the separate
[terrain save workflow](streams.md).

For several sources, resolve every saved ID to a prepared volume and a live
material callback. Restore rebuilds the batch synchronously. Passing
`true` as its third argument appends a group during streaming. The default
replaces the pool after validation. Make the body budget large enough for
the restored group. Model edits, reordered triangles, changed primary UVs,
scale or grid resolution can invalidate prior saves. UV2 participates in
template cache selection and leaves the existing save identity unchanged.
Keep compatible assets available for existing worlds.

## Measure and verify

The portable path runs voxelization and meshing on the CPU. With
`threaded = true`, the native worker pool handles preparation and rebuilds.
Reading a Godot mesh, applying a brush, installing meshes and collision,
and saving snapshots still use the calling thread. The actor queues up to
128 strokes. Set `tiles_per_frame` and `apply_budget_us` to spread tile
installation over frames. Each tile finishes as a unit, except in the
publication of a stroke, which shows its tiles before their colliders are
built.

`Fracture.frame_budget_us` bounds what the actors publishing in one frame
together spend on installation. Each takes at least its own
`apply_budget_us`, so one alone may use the whole budget. A stroke is not
held to `tiles_per_frame` and takes what the frame has to spare for it
instead: the publication it asked for keeps `is_eager()` until its
colliders are built or it is aborted, and a scheduler that asks for the
flag serves the actor before the rest of its queue. While those colliders
are pending `is_colliding()` is true. The district can serve strokes on
other actors ahead of that work. A stroke on the same actor reserves its
choice of debris pool immediately and waits for that actor's colliders.
A stroke that changes nothing is not eager, and neither is a collapse.

What a stroke may take of a frame is `Fracture.stroke_budget_us()`. Where
`Engine.max_fps` or a synchronized display says how long a frame is, it is
what the frame leaves beside the work done so far, the overrun of the last
frame with a stroke and `Fracture.frame_margin_us`, and never more than
two budgets. In that time the stroke waits for the job of its volume
(`RivenVolume.poll_wait`) and shows its cut in the frame it was made in:
the preparation takes all that is left, and the meshing twice what the
last mesh took and a millisecond, or all of it when there was no last
mesh. What the publication at least costs is kept out of both. The other
publishers share the smaller of the frame budget and the budget of the
stroke. Where nothing says how long a frame is, a stroke keeps to one
budget and waits for no worker.

The tree of a concave shape is built on the calling thread, so a stroke
shows its tiles first and builds their colliders in what the frame has
left, then in the steps after, the oldest first and behind the strokes
made in the meantime. The actor is eager and `is_busy()` until the last of
them. A stroke made meanwhile is taken at once and waits for them. An
aborted publication leaves none to build later: it builds the colliders of
the tiles it leaves shown.

A collider of the add-on keeps a transparent debug color: in a debug build
of the engine a collider hands its color to a new concave shape, which
answers by building its tree again on the main thread.

A cut compiles the shaders of its tiles the first time the engine draws
them. With a cold cache that is one long frame at the first cut of a
process, 41–46 ms at a cap of 60 in the
[first goal measurement](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/benchmarks/teardown/README.md),
and no budget of a stroke hides it. A game that draws them once while it
loads does not pay it: `FractureTiles.warm_up(camera, materials)` puts a
small mesh in the layout of a tile, with and without a second UV set,
under every distinct material of the array, two units in front of the
camera, and returns the node that holds them. Free that node before the
first frame of play, and pass every material a cut can show. The demo
passes `District.publication_materials()`, including the exterior materials,
stone core, charred cedar and seven default finishes. An earlier build
recorded a longest frame of 17 ms for a wall cut in the
[second measurement](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/benchmarks/teardown-2/README.md).
A material the warm-up leaves out is compiled at the first cut that uses
it.

Inspect `wall.stats()` for `prepare_us`, `mesh_us`, `cache_hit`,
`prepared_resource`, `apply_us`, `collider_us`, `effects_us` and `tiles`.
The native totals include dispatch wait. Subtract `prepare_wait_us`
from `prepare_us` or `mesh_wait_us` from `mesh_us` to estimate worker
execution time. Collider time is part of the apply time, except for a
stroke: its colliders are built after its tiles and counted apart, in the
frame of the publication or in the steps after. The native timers
exclude rendering and frame presentation. The actor uses a full source
grid and local tile rebuilds.

Use `RivenVolume.worker_stats()` to distinguish waiting jobs from work
that has already produced a mesh. Increasing `queued` indicates a backlog
before execution. A nonzero `pending_mesh_bytes` after workers have
finished means the caller still owns unconsumed output. Drain tiles
and fragments, including each child's tiles. See the [benchmark guide](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/COAST_BENCH.md#interpreting-the-worker-counters)
for metrics, units and exclusions.

From the repository root on Linux, run the demo checks against the native
extension. The import check loads an external Blender-exported GLB with
`GLTFDocument`, independently of the editor's import cache.

```sh
bash rust/demo/start.sh --headless --script res://tools/fracture_check.gd
bash rust/demo/start.sh --headless --script res://tools/debris_check.gd
bash rust/demo/start.sh --headless --script res://tools/world_damage_check.gd
bash rust/demo/start.sh --headless --script res://tools/impact_check.gd
bash rust/demo/start.sh --headless --script res://tools/damage_check.gd
bash rust/demo/start.sh --headless --script res://tools/load_check.gd
bash rust/demo/start.sh --headless --script res://tools/workers_check.gd
bash rust/demo/start.sh --headless --script res://tools/import_check.gd -- \
    "$PWD/rust/voxel-gdext/tests/fixtures/panel.glb"
```

Look for `FRACTURE PASS`, `DEBRIS PASS`, `IMPACT PASS` and `IMPORT PASS`.
The impact check stages one body per frame, hits the same wall twice,
checks both holes with physics rays and exercises rollback. `DAMAGE PASS`
covers a real block falling onto another actor and a restored contact.
`LOAD PASS` checks both repair and delayed failure on the same pier.
`WORKERS PASS` verifies the byte totals for uploaded and discarded meshes.
The GLB check exercises two source materials, an embedded texture, UV
coverage, cut collision and reload in both mesh modes. It checks the imported data and
physics. Review the rendered result separately with your own lighting,
materials and export settings. See the [native class reference](api/class_reference.md#rivenvolume)
for lower-level access.
