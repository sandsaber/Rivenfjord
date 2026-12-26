# binding-collider-build-on-need — a block's Jolt mesh shape is built when its collision is first active, and again only when its faces changed

Hypothesis note, R&D 5, round 4. Lens: the main thread. Area: binding. Branch
`poc_new_math_formula` at `d85f647`, written 2026-12-26 after the first half of
round 4. Read-only on the repository: nothing was built or run from it — no
`cargo`, no Godot, no script of it. Run here: reading the code at the lines
given; the file of facts [`facts/round-4.md`](../facts/round-4.md) and the
three traces under [`facts/round-4/`](../facts/round-4/); `python3 -I` over
both (the recount is in
[binding-publish-budget-tail](binding-publish-budget-tail.md#checks-run-for-this-note),
and its output is quoted here); `gh api` for files of Godot at `4.8-stable`
and of upstream at `44ef4bf1` (`$GODOT_VOXEL` is empty on this machine).
Every number is **facts**, **trace**, **code** (read at the lines given),
**godot** (Godot's source at `4.8-stable`, paths from the root of that
repository), **upstream** (`Zylann/godot_voxel` at `44ef4bf1`), **doc** or
**derived**. Paths are from the root of this repository unless marked
**godot** or **upstream**.

## Claim

Every upload of a block at a LOD that has collision builds a new
`ConcavePolygonShape3D` on the main thread and hands it to the physics server,
which builds Jolt's mesh shape there and then — whether or not the block's
collision is active, and whether or not the faces are those the block already
shows. Build the shape when the block's collision is first active — at the
upload if it is active already, otherwise at the update that activates it,
never if the block leaves first — and build it again only when the faces
differ from the ones shown. The same faces, the same bodies and holders, the
same signals.

## Derivation

**What the collider part of an upload is.** The meters of round 3 book three
parts of the publication (`rust/voxel-gdext/src/terrain.rs:718-744`). For an
upload the collider part is:

1. *In the reduction* (`reduce_render_events_timed`, `terrain.rs:1338-1427`):
   `PendingCollisionGeometry::from_output` copies the collision surface's
   positions and indices, or the regular prefix of the first surface
   (`:1374-1380`, `:418-445`).
2. *In the application* (`apply_pending_render_op`, `terrain.rs:5084-5218`):
   `set_block_collision` (`:5183-5188`, body `:5665-5730`) — the body looked
   for among the children of the instance (`:5671-5677`), a new
   `ConcavePolygonShape3D` (`:5687`), the indices expanded into triangle
   corners (`:5689-5694`, `write_faces` `:399-410`), `set_faces` and the margin
   (`:5695-5696`), a new `CollisionShape3D` and `StaticBody3D` under the
   instance or the holder's shape replaced (`:5697-5722`), the body's name,
   layer and mask (`:5724-5729`). Timed at `:5167-5193`. Then
   `collision_policy.apply_activity` (`:5196`) → `apply_render_activity`
   (`:5512-5529`) → `apply_collision_settings_to_instance`
   (`:5732-5754`): the layers and the margin of every body under the instance.

**What `set_faces` does with Jolt (godot).** `ConcavePolygonShape3D::set_faces`
keeps the faces and calls `_update_shape`, which calls
`PhysicsServer3D::shape_set_data` at once
(`scene/resources/3d/concave_polygon_shape_3d.cpp:91-103`). The server the
scripts reach is a wrapper: without a thread of its own it sets
`server_thread = Thread::MAIN_ID` (`servers/physics_3d/physics_server_3d_wrap_mt.cpp:89-99`),
and a call of the main thread runs at once — `flush_if_pending()`, then the
server's function (`servers/server_wrap_mt_common.h:267-276`, the `FUNC2`
that `shape_set_data` is, `physics_server_3d_wrap_mt.h:95`). From any other
thread the call is queued by `ASYNC_COND_PUSH` (`physics_server_3d_wrap_mt.h:38`)
and runs on the main thread at its next flush: **a worker of the port cannot
build the shape.** In Jolt, `shape_set_data` is `shape->set_data`
(`modules/jolt_physics/jolt_physics_server_3d.cpp:134-139`);
`JoltConcavePolygonShape3D::set_data` keeps the faces, computes their AABB and
calls `destroy()` (`modules/jolt_physics/shapes/jolt_concave_polygon_shape_3d.cpp:118-120`);
`destroy` tells every body that holds the shape
(`modules/jolt_physics/shapes/jolt_shape_3d.cpp:106-114`); the body commits
its shapes (`modules/jolt_physics/objects/jolt_shaped_object_3d.cpp:164`,
`:294-311`), `try_build` builds on the calling thread (`jolt_shape_3d.cpp:94-104`),
and `_build` makes the triangle list and calls `MeshShapeSettings … Create()`
with no job system (`jolt_concave_polygon_shape_3d.cpp:71-75`). Then the body
interface's `SetShape` (`jolt_shaped_object_3d.cpp:311`).

So the hierarchy Jolt keeps over the triangles of a block is built inside the
publication, on the main thread, between the taking in of a mesh and the next
event. The demo has Jolt as its 3D engine and no setting for a separate
thread (`rust/demo/project.godot:27-36`, `:30`); the probe runs on the demo's
project (`stream_probe.gd:245-266`). **No counter splits this build from the
copies and the nodes around it.**

**What is built that need not be.**

- *A block whose collision is not active.* `wanted` asks only whether the
  payload has collision and whether the LOD has it
  (`terrain.rs:5168`; `wanted_at`, `:5327-5329`; the demo's `low` profile
  gives collision to LOD 0 alone, `rust/demo/quality.gd:37-45`, `:181`). It
  has no word of `rendered.activity.collisions`. The shape is built
  (`:5183-5188`), and then the body's layer and mask are set to 0 because the
  collision is not active (`:5742-5743`). A block begins with neither feature
  active (`:73-77`, `:1403`) and is activated by a topology batch
  (`:131-145`, `:1439-1471`), whose comment says: "A payload can be ready well
  before it is active. Keep inactive parents/children resident for later
  split/join, and switch visuals and physics separately." (`:1442-1444`).
  The demo and the probe set the update delay to 0
  (`rust/demo/world.gd:144`, `stream_probe.gd:260`), so the deferral of
  `:5169-5178` is never taken.
- *Faces that did not change.* The collision surface is the regular cells'
  prefix of the mesh, taken before the transition faces are appended
  (`rust/voxel-core/src/meshers/builtin.rs:475-485`, `:551-554`), and the
  regular mesh is built before and apart from the transition passes
  (`:457-498`). A block meshed again on the same data gives the same collision
  faces; the core emits `MeshBlockUpdated` whenever the block had a built
  payload (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:7461-7470`,
  `:7779-7780`); and the binding builds a new shape for each, comparing
  nothing (`terrain.rs:5165-5193`).

**What the part is worth.** The collider part is 77.2–80.9 % of the
publication of every step of the ladder, the meshes 15.2–19.2 %, the rest
2.8–7.2 % (facts, medians of three runs). An upload costs 319 µs at step 1
and 177 at step 12; per flight frame the publication is 1.03 and 5.76 ms
(facts, derived). The update that crosses the budget is 66 % colliders at step
1 and 79–91 % from step 5 on (trace: the traced flight frames whose last
update published at least 7 ms, the collider share of that update, medians).
The calm frame of a standing phase takes in most of its meshes without a
collider: the arrivals of runs 2 and 3 — 254–272 meshes, 3523–3962 µs of
arrays and 80–98 µs of colliders, 13–16 µs of arrays a mesh; the teleports of
the three runs — 187–192 meshes, 3703–3729 µs of arrays (19–20 µs a mesh)
beside 3274–3333 µs of colliders; run 1 arrival f=10 — 79 meshes, 5576 µs of
arrays and 138 of colliders (trace) — against 177–319 µs for the average
upload of a step (facts). **A block without a collider is cheap; with one it
is about five times dearer than its mesh.** Upstream's author measured the
same ratio: "collision meshes still take 5x more time than building ALL
rendering meshes" (upstream
`terrain/variable_lod/voxel_lod_terrain.cpp:2072-2073`).

## Cost model

Let *a* be the share of the collider builds whose block has its collision
inactive at the upload, *l* the share of those whose block leaves before its
collision is ever active, and *i* the share of the uploads whose faces equal
the ones the block shows. **None of the three is on any line.**

- **Removed from the main thread:** 246 µs × (*a*·*l* + *i*) of the 319 µs of
  an upload at step 1 (derived: 238069 ÷ 967, 308330 ÷ 967); at step 12
  137 × (*a*·*l* + *i*) of 177.
- **Moved, not removed:** 246 × *a*·(1 − *l*) µs, from the upload to the
  update that activates the block. The update of a split activates up to
  eight children at once: eight builds in one update, as today.
- **The tail.** The last batch of a step fits one update at 8 ms when
  *a*·*l* + *i* is at least 0.16 at steps 1 and 2.5, 0.31 at step 4, 0.72 at
  step 3 and 0.76 at step 5 (derived from the table of
  [binding-publish-budget-tail](binding-publish-budget-tail.md#cost-model):
  the batch of 9.12, 9.12, 10.65, 18.64 and 19.76 ms times (1 − the step's
  collider share × s) under 8). Then the tails of steps 1, 2.5 and 4 take
  three frames from four and, by the rule's letter, the capacity goes from
  `n/a` to 2.5 — in the runs whose three-frame tails read at most 50 ms: by
  the tails' frame lengths today, about half of them
  ([there](binding-publish-budget-tail.md#derivation)).
- **Edits.** The thirty strokes of the instruments' runs are `frames=2`,
  32.3–33.7 ms (facts). A stroke remeshes the 27 blocks around it
  (`stream_probe.gd:454-464`); the blocks away from the brush keep their
  collision faces and would keep their shapes. Whether a stroke then shows in
  one frame is the chain's to answer; this note claims nothing for the edits.
- **Memory.** The geometry of an inactive block is kept until it is active or
  gone: the regular prefix of a LOD-0 mesh, for as many blocks as wait. Today
  the core keeps the arrays of a resident mesh while `retain_mesh_geometry` is
  on (`rust/voxel-gdext/src/lod_terrain.rs:2247-2262`); the binding can take
  the prefix back from the accepted upload instead of keeping a copy
  (`voxel_terrain_core.rs:7445-7446`).

## Experiment

**1. Count, changing nothing.** Four keys in `statistics_dictionary`
(`terrain.rs:541-612`), grown only while the statistics are read:

- `collider_builds`: each call of `set_block_collision` given a shape
  (`terrain.rs:5183-5188`, `:5354`);
- `collider_builds_inactive`: those at which `!rendered.activity.collisions`
  at `:5168`;
- `collider_never_active`: at `Remove` (`:5198-5205`), a block that had a
  body (`has_collision_body`, `:5303-5308`) and never had its collision
  active (one bool kept in `RenderedMeshBlock`, `:180-191`);
- `collider_identical_uploads`: those at which the expanded faces
  (`write_faces`, `:399-410`) equal the faces of the holder's shape —
  `get_faces()` of `ConcavePolygonShape3D`, which on the main thread without a
  server thread is a direct call (**godot** `servers/server_wrap_mt_common.h:153-165`).

The ladder of round 4, three runs, the base command of the facts.

- **decides to go on:** (`collider_never_active` + `collider_identical_uploads`)
  ÷ `collider_builds` is at least 0.16 on the lines of steps 1 and 2.5;
- **decides against:** it is under 0.16 at every step — the hypothesis is void
  for a flight, and stays for the edits alone.

**2. The change, if the count goes on.** A property of the terrain, 0 = today.

- Faces equal to the shown ones: `set_block_collision` is not called; the
  revision, the activity and the layers are applied as today (`:5194-5196`).
- Collision inactive: `set_block_collision` is not called; the geometry waits
  in `RenderedMeshBlock` — the place `deferred_collision` has today
  (`:186-187`) — and is built in the `SetActivity` operation that turns
  `collisions` true (`:5206-5211`), before `apply_activity`; it is dropped in
  `Remove`.

K, the ladder, three runs at 0 and three at 1:

- **confirms:** `publish_collider_usec_sum` of steps 1 and 2.5 falls by at
  least 12 % and that of step 4 by at least 25 %, the tails of steps 1, 2.5
  and 4 read 49–52 ms against 66.3–66.9, `over25` is 0 at every step, and the
  `PROBE edit` lines keep `frames=2`;
- **refutes:** the collider time does not fall by the counted share (the
  build is not what the collider part is), or a tail stays at four frames
  with the collider time fallen (the fourth frame is the chain's), or
  `over25` rises.

**Not run here:** all of the above.

## Correctness

- **Faces.** A kept shape is one built from equal faces: the comparison is of
  the expanded triangle corners themselves, element by element, not of a
  digest or a count. One differing corner, or a different count, builds as
  today. Jolt's mesh shape is a function of the faces it was given
  (**godot** `jolt_concave_polygon_shape_3d.cpp:71-75`), so the faces the
  player collides with are the same triangles.
- **Nodes.** The body, the holder and their names are those of today
  (`terrain.rs:5705-5727`); the mesh instance and its mesh are replaced as
  today; no node is created later than the collision becomes live.
- **Signals.** None of this is on the path of `mesh_block_entered` or
  `mesh_block_exited` (`lod_terrain.rs:1026-1036`).
- **What the player sees.** For a block whose collision is inactive, nothing
  changes: today its body has layer 0 and mask 0 (`terrain.rs:5742-5743`),
  and the shape becomes live in the update that sets the layers. Whether Jolt
  keeps a body of layer 0 and mask 0 out of every query was read from this
  binding only, not traced in Jolt.
- **Readiness.** `ground_collision_ready` (`lod_terrain.rs:1092-1140`) asks
  `entry.collision_active` first and then `deferred_collision.is_none()` and
  `has_collision_body`: a block waiting for its activation answers false, as
  a block without active collision does today.
- **The update delay** (`:5169-5178`, `:5457-5462`) and the lift of the meshes
  of edits in the gate (`rust/voxel-core/src/terrain/publication_gate.rs:193-253`)
  are not touched. A mesh revision accepted by the core is not changed
  (`AGENTS.md`, *Shattered Coast*: keep accepted mesh revisions immutable).
- **Tests by name to keep green:** `collision_faces_preserve_winding_and_skip_invalid_indices`
  (`terrain.rs:2608`), `fixed_viewer_demand_tracks_the_collision_setting`
  (`:2153`), `review_collision_only_payload_must_reach_godot` (`:6335`);
  `cargo test --workspace`; the smoke driver's `lod_terrain_api.tscn`
  (collision by level), `runtime_correctness.tscn`, `voxel_tool.tscn`,
  `instancer_collision.tscn` and `reentrancy.tscn`. A test of the two new
  paths is to be added: an upload whose faces repeat keeps its shape
  (`holder.get_shape()` the same instance), and an inactive upload has no body
  until its `SetActivity`.

## Prior art

- **Upstream at the pinned revision** `44ef4bf1`
  (`rust/voxel-gdext/api/port_status.json:5`), read through `gh api`:
  `apply_mesh_update` makes a shape for every mesh update that has collision
  and sets it at once (upstream `terrain/variable_lod/voxel_lod_terrain.cpp:2095-2115`),
  the re-updates of a block that came too soon after its last collider being
  held for the delay (`:2103-2113`, `:2329-2360`); `set_collision_enabled(collision_active)`
  switches the body after the shape was built (`:2108`).
  `make_collision_shape_from_mesher_output` takes the regular prefix
  (`terrain/voxel_mesh_block.cpp:218-227`) and `VoxelMeshBlock::set_collision_shape`
  creates the body in the server and replaces its shape 0 (`:147-168`). No
  comparison with the shape shown, no build on activation. The comment above
  it: "The following is done on the main thread because Godot doesn't really
  support everything done here… Building collision shapes in threads
  efficiently is not supported." (`voxel_lod_terrain.cpp:1807-1810`).
- **Godot and Jolt** rebuild a `ConcavePolygonShape3D` on every `set_faces`
  and Jolt's `MeshShape` has no incremental update: the lines under
  *Derivation*. Godot offers no batch of shapes and no build on a caller's
  thread.
- **In the repository:** the port's `collision_update_delay`
  (`lod_terrain.rs:2843-2854`, `terrain.rs:5310-5377`) is upstream's deferral
  for the re-meshes of a block; [5.4](../5.4-counters.md#2-the-publication-of-the-worst-update)
  could not split the worst update and says so.
- **Not found in two searches** on the web (2026-12-26; the queries: a
  `ConcavePolygonShape3D` slow on the main thread with Jolt, and collision
  shape building in upstream): a voxel terrain that keeps a collider across an
  equal re-mesh or builds it on activation. What the searches turned up is in
  [binding-collider-physics-pump-thread](binding-collider-physics-pump-thread.md#prior-art).

## Checks run for this note

Read-only.

```sh
git rev-parse --short HEAD; git branch --show-current     # d85f647 / poc_new_math_formula
# read: rust/voxel-gdext/src/terrain.rs (180-480, 694-790, 1300-1480, 5080-5760),
#   rust/voxel-gdext/src/lod_terrain.rs (712-765, 813-1073, 1092-1140, 2205-2275, 2770-2960),
#   rust/voxel-core/src/meshers/builtin.rs (370-570), rust/voxel-core/src/meshers/voxel_mesher.rs (25-47),
#   rust/voxel-core/src/terrain/voxel_terrain_core.rs (120-275, 7215-7247, 7440-7500, 7762-7800),
#   rust/demo/quality.gd, rust/demo/project.godot, rust/demo/world.gd (140-150), rust/demo/tools/stream_probe.gd
python3 -I   # the recount in binding-publish-budget-tail.md; and 238069/967, 308330/967, (308330-238069-47250-749)/967
gh api "repos/godotengine/godot/contents/<path>?ref=4.8-stable"   # the eight files cited under Derivation
gh api "repos/Zylann/godot_voxel/contents/terrain/variable_lod/voxel_lod_terrain.cpp?ref=44ef4bf1e9914fed7c02b5577c494ff11342d2d2"
gh api "repos/Zylann/godot_voxel/contents/terrain/voxel_mesh_block.cpp?ref=44ef4bf1e9914fed7c02b5577c494ff11342d2d2"
```

Derived here: 319 = 308330 ÷ 967; 246 = 238069 ÷ 967; 49 = 47250 ÷ 967; 23 =
22262 ÷ 967 µs at step 1; 177, 137, 34 and 6 at step 12 (1727155, 1332970,
332026 and 54227 over 9736). The collider part against the array part:
77.2/15.3 = 5.0 at step 1, 79.6/15.8 = 5.0 at step 4, 77.2/19.2 = 4.0 at
step 12.

## Not verified

- **The three shares.** How many uploads of a flight have their collision
  inactive, how many of those never become active, how many repeat the faces
  shown: on no line, and the experiment's first step is there to count them.
- **What meshes an active block again in a flight.** The revisions are asked
  again when the features a block must carry are not in its accepted upload
  (`voxel_terrain_core.rs:12089-12097`, `:6598-6618`), on an edit
  (`:15729-15794`) and where its demanded features change after an acceptance
  (`:7476-7497`, `:7784-7803`); which of these a flight meets, and whether the
  regular prefix is then the same, was not traced to the end.
- **The split of the collider part** between Jolt's build, the copies and the
  nodes: no counter has it. [binding-collider-physics-pump-thread](binding-collider-physics-pump-thread.md)
  reads it with one setting.
- **Whether a body of layer 0 and mask 0 is out of every query in Jolt**: read
  from the binding, not from Jolt.
- **A stroke in one frame** is not claimed and not estimated.
