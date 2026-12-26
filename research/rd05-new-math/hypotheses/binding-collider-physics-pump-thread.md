# binding-collider-physics-pump-thread — with the physics server on its own thread, Godot queues the publication's shape calls and a pump task builds the Jolt mesh shape; the main thread keeps the copies

Hypothesis note, R&D 5, round 4. Lens: the main thread. Area: binding. Branch
`poc_new_math_formula` at `d85f647`, written 2026-12-26 after the first half of
round 4. Read-only on the repository: nothing was built or run from it — no
`cargo`, no Godot, no script of it. Run here: reading the code at the lines
given; the file of facts [`facts/round-4.md`](../facts/round-4.md); `python3 -I`
over it (the recount is in
[binding-publish-budget-tail](binding-publish-budget-tail.md#checks-run-for-this-note));
`gh api` for files of Godot at `4.8-stable` and of upstream at `44ef4bf1`
(`$GODOT_VOXEL` is empty on this machine). Every number is **facts**,
**code**, **godot** (Godot's source at `4.8-stable`, paths from the root of
that repository), **upstream** (`Zylann/godot_voxel` at `44ef4bf1`), **doc** or
**derived**. Paths are from the root of this repository unless marked
**godot** or **upstream**.

## Claim

The collider part of an upload — 77–81 % of the publication of every step —
is spent in the physics server's own calls, which without a server thread run
at once on the main thread. With the project setting
`physics/3d/run_on_separate_thread` on, Godot queues every such call of the
main thread and a pump task of its `WorkerThreadPool` runs it: Jolt builds the
mesh shape there, not in the update. The main thread keeps the copies, the
nodes and the signals of an upload and loses the server's part of its
collider: 19–23 % of today's publication stays, as an upper bound on what
remains. The same faces, the same bodies, the same signals. **It is a
setting of the project, not of the extension, and it costs the player three
things**, under *Cost model*.

## Derivation

**Where the time goes today** is in
[binding-collider-build-on-need](binding-collider-build-on-need.md#derivation):
`set_block_collision` (`rust/voxel-gdext/src/terrain.rs:5665-5730`) calls
`ConcavePolygonShape3D::set_faces`, `CollisionShape3D::set_shape` and
`add_child`, and each reaches `PhysicsServer3D` at once on the main thread;
Jolt builds its mesh shape in `MeshShapeSettings … Create()` on the calling
thread (**godot** `modules/jolt_physics/shapes/jolt_concave_polygon_shape_3d.cpp:71-75`).
The demo has Jolt as its engine and no setting for a separate thread
(`rust/demo/project.godot:27-36`); the probe runs on the demo's project.

**What the setting changes (godot).** The server scripts reach is
`PhysicsServer3DWrapMT`. Its `init` has two branches
(`servers/physics_3d/physics_server_3d_wrap_mt.cpp:89-100`): without a thread
`server_thread = Thread::MAIN_ID` (`:97`); with one, a task named "Physics
server 3D pump task" is added to the `WorkerThreadPool` (`:91`) and made the
queue's pump (`:92`). The pump's loop yields and flushes the command queue
while the main thread is not in its sync (`_thread_loop`, `:44-52`). Every
server function of the wrapper is a macro: when `ASYNC_COND_PUSH` holds — the
caller is not the server thread, and it is not the main thread during a sync
(`servers/physics_3d/physics_server_3d_wrap_mt.h:38`) — the call is pushed to
the queue, otherwise it runs at once (`servers/server_wrap_mt_common.h:267-276`,
the `FUNC2` of `shape_set_data`, `physics_server_3d_wrap_mt.h:95`; `body_add_shape`
and `body_set_shape`, `:188-189`). So:

- today, in `process`, the main thread is the server thread: every call runs
  where it is made;
- with the setting, the main thread in `process` is not: `shape_set_data`,
  `shape_set_margin`, `body_set_shape`, `body_add_shape` and the freeing of
  the old shape are queued, and the pump runs them — Jolt's build among them
  — on a thread of the engine's pool;
- a call from a worker of the port is queued in both cases and run by the
  main thread at its next flush: the port cannot move the build by itself.

At a physics tick the main thread's `sync` pushes a command and waits for it
(`push_and_sync(this, &_thread_sync)`, `physics_server_3d_wrap_mt.cpp:68-75`):
it returns only after the pump has run everything queued before, the builds
included. `step` is pushed and not waited for (`:60-66`); `end_sync` lets the
pump flush again (`:81-87`).

**The setting.** `physics/3d/run_on_separate_thread` defaults to false
(**godot** `core/config/project_settings.cpp:1833`) and is read once, when the
server is made (`modules/jolt_physics/register_types.cpp:43-51`). Godot's class
reference says of it: "Running the physics server on a separate thread can
increase performance, but restricts API access to only physics process."
(`doc/classes/ProjectSettings.xml:2679-2681`). With Jolt the restriction is
enforced: the space state is refused outside a sync
(`modules/jolt_physics/jolt_physics_server_3d.cpp:234`), the body state too
(`:969`).

## Cost model

K, the ladder of round 4 (facts, medians of three runs; derived).

| Step | An upload today, µs | of it the collider part | Arrays and rest that stay | Last batch, ms: today → without the collider | Pump's load a frame, ms |
|---|---|---|---|---|---|
| 1 | 319 | 246 | 73 | 9.12 → 2.08 | 0.8 |
| 2 | 314 | 247 | 67 | 3.73 → 0.80 | 1.6 |
| 2.5 | 303 | 239 | 64 | 9.12 → 1.93 | 2.0 |
| 3 | 289 | 229 | 60 | 18.65 → 3.89 | 2.3 |
| 4 | 269 | 214 | 55 | 10.65 → 2.18 | 2.7 |
| 5 | 230 | 181 | 49 | 19.76 → 4.20 | 2.7 |
| 6 | 207 | 164 | 43 | 14.71 → 3.02 | 3.0 |
| 8 | 204 | 165 | 39 | 30.92 → 5.91 | 4.2 |
| 10 | 188 | 151 | 38 | 24.87 → 4.97 | 4.4 |
| 12 | 177 | 137 | 40 | 30.83 → 7.04 | 4.4 |

- **The column "arrays and rest" is an upper bound on what stays.** Part of
  the collider part is the port's own work — the copy of the collision
  surface (`terrain.rs:1374-1380`), the expansion of the indices
  (`:5689-5694`), the resource and the nodes (`:5687`, `:5705-5722`), the
  layers (`:5732-5754`) — and stays on the main thread. How much of the 246 µs
  is the server's call is on no line; **the experiment reads it.**
- **The tail.** Without the collider part the last batch of every step is
  under 8 ms, so no update of the gate spills at any step: the tail is the
  chain's hand-overs alone. At steps 1, 2.5 and 4 that is three frames,
  49.4–50.3 ms by the tails' frame lengths today — which the rule's "no
  longer than 50 ms" passes in about half of the tails
  ([binding-publish-budget-tail](binding-publish-budget-tail.md#derivation)).
  By the rule's letter the capacity goes from `n/a` to at least 6 in the runs
  whose tails read at most 50.0 ms, if the frames hold (the next point).
- **The worst update** at steps 1–5 falls from 9.1–9.5 ms — the budget plus
  one event — to a few milliseconds: 25 uploads at 73 µs are 1.8 ms.
- **The frames at steps 8–12.** The worst updates there are 27–46 ms, which
  the gate cannot make ([there](binding-publish-budget-tail.md#experiment));
  whether they are builds, a stall of K's quota or the meter is not known. If
  they are builds, they move to the pump and `sync` waits for them at the next
  tick: the frame is long all the same, one tick later.
- **CPU is moved, not removed.** The pump's load is the last column: under
  4.4 ms a frame at the highest step. Today the worker's tasks and the
  publication together are 11 % of the step's time at step 1 and 59–75 % at
  steps 8–12 (facts, derived: the three sums of the pool and
  `publish_usec_sum` over the window); on K's one CPU the pump shares that
  with the worker and the main thread.

**What it costs the player.**

1. **Queries outside the physics tick are refused.** Godot restricts the API
   to the physics process (**godot** `doc/classes/ProjectSettings.xml:2680`)
   and Jolt enforces it (`jolt_physics_server_3d.cpp:234`, `:969`). The demo
   casts rays from its scripts: `rust/demo/explorer.gd:88-89`,
   `rust/demo/mine/stope.gd:161-162`, and `rust/demo/addons/rivenfjord/debris_body.gd:172`
   from the state of a body. Each must run in a physics tick or in a sync, or
   it returns nothing and prints an error. Which callback each is in was not
   read.
2. **Every tick waits for the pump.** A burst queued beyond what the pump
   clears before the next tick is waited for in `sync`: the frame grows by
   the excess, one tick later than today. The gate's budget no longer sees the
   price of a collider — the enqueue is microseconds — so bounding a burst
   needs a budget in uploads or in faces, which the probe has
   (`--budget=N`, `rust/demo/tools/stream_probe.gd:59-60`, `:261`).
3. **It is the project's.** The extension cannot set it for a game; Godot
   notes that with Jolt the server then reports nodes as `<unknown>` in its
   errors (**godot** `ProjectSettings.xml:2681`).

## Experiment

**Smallest and decisive: no code of the port.** One line in the demo's
project — `3d/run_on_separate_thread=true` under `[physics]`
(`rust/demo/project.godot:27-36`), uncommitted and restored after — and the
ladder of round 4, the base command of the facts, three runs. The library is
not rebuilt.

- **confirms:** on every `PROBE sweep` line `publish_collider_usec_sum` falls
  by 60 % or more against the same step's 238–1333 ms, and
  `publish_collider_usec_max` at steps 1–5 is under 3 ms against 8.2–8.7;
  read beside: the tails of steps 1, 2.5 and 4 at 49–51 ms, `over25` at steps
  1–6 still 0, `worst_ms` at steps 8–12;
- **refutes:** the collider part stays within 20 % of today's — the server's
  call is not what it is, and this note and
  [binding-collider-build-on-need](binding-collider-build-on-need.md) have
  their mechanism wrong; or the worst frame grows at steps 1–6 — the wait in
  `sync` costs more than the build gave.

The same run splits the collider part for the other notes: today's collider
µs of a step less the run's are the server's call; what stays is the port's.

**Not run here:** the above.

## Correctness

- **Nothing of the port changes.** The same calls reach the server in the
  same order, on its thread; Jolt builds the same mesh shape from the same
  faces (`jolt_concave_polygon_shape_3d.cpp:71-75`); the nodes, their names,
  the signals and the statistics keys are those of today. The three parts of
  the publication keep their meaning (`terrain.rs:718-744`): the collider
  part counts less because the main thread does less.
- **A collider is live from the same physics tick.** Today a body made in
  `process` takes part in the next step; queued, the pump adds it before that
  step's `sync` returns. Not traced in Jolt's broadphase.
- **The gate** (`rust/voxel-core/src/terrain/publication_gate.rs`) is not
  touched; that its budget stops bounding colliders is the cost under *Cost
  model*, stated for the owner.
- **Tests:** `cargo test --workspace` is untouched (no Godot). The smoke
  driver, `rust/voxel-gdext/smoke_test/run_smoke_test.sh --script-callbacks`,
  once on a copy of the smoke project with the setting on: the scenes that
  query the physics — `voxel_tool.tscn` (rays against collision boxes),
  `lod_terrain_api.tscn`, `instancer_collision.tscn` — are the ones to watch
  for the refusal of the state outside a tick.

## Prior art

- **Upstream at the pinned revision** `44ef4bf1`
  (`rust/voxel-gdext/api/port_status.json:5`): `apply_mesh_update` says of
  itself, "The following is done on the main thread because Godot doesn't
  really support everything done here… Building collision shapes in threads
  efficiently is not supported." (upstream
  `terrain/variable_lod/voxel_lod_terrain.cpp:1807-1810`), and sets every
  collision shape in that function (`:2095-2115`). Upstream does not set the
  physics server on a thread for it; whether the comment was written with the
  setting in view is not said.
- **Godot:** the setting, its documentation and the wrapper's two branches —
  the lines under *Derivation*. Jolt's own stepping already runs on Godot's
  worker pool: its jobs are native tasks of the pool
  (`modules/jolt_physics/spaces/jolt_job_system.cpp:106`, the class
  `spaces/jolt_job_system.h:43`). The step is spread; the building of a shape
  is not.
- **A forum thread on Godot 4.6.1**, "Stutters Generating Terrain Collision on
  Separate Thread"
  ([forum.godotengine.org](https://forum.godotengine.org/t/stutters-generating-terrain-collision-on-separate-thread/137983),
  read 2026-12-26): its users give `set_faces` the vertices they generated
  instead of `create_trimesh_shape()` (which reads a mesh back from video
  memory), build the shapes on a `Thread` of their own, and still hiccup when
  the chunk with its large collider is added to the scene — "the physics
  server really doesn't like adding a big collider all at once" (post 5); the
  remedies are smaller chunks and a collider's triangles added over several
  frames. The setting is not mentioned and no number is given. This port
  already gives `set_faces` its own arrays (`terrain.rs:5689-5695`).
- **Another kind of collider** is out of this note's contract — the faces
  would not be the same — and is named for the owner: "HeightMapShape3D is
  faster to check collisions against than ConcavePolygonShape3D, but it is
  significantly slower than primitive shapes like BoxShape3D."
  ([Godot's class reference](https://docs.godotengine.org/en/stable/classes/class_heightmapshape3d.html),
  Description, read 2026-12-26).
- **Not found in two searches** on the web (2026-12-26; the queries: a
  `ConcavePolygonShape3D` slow on the main thread with Jolt, and collision
  shape building in upstream): a voxel terrain, or a Godot project with one,
  that puts the build of its colliders on the physics server's thread and
  measures it.

## Checks run for this note

Read-only.

```sh
git rev-parse --short HEAD; git branch --show-current     # d85f647 / poc_new_math_formula
# read: rust/voxel-gdext/src/terrain.rs (694-790, 1338-1427, 5080-5218, 5660-5760),
#   rust/demo/project.godot, rust/demo/tools/stream_probe.gd (54-66, 150-170, 234-300),
#   rust/docs/COAST_BENCH.md (756-830)
# grep: get_direct_space_state|intersect_ray|PhysicsRayQueryParameters3D in rust/demo
python3 -I   # the table under Cost model, from publish_usec_sum, publish_collider_usec_sum and render_uploads of facts/round-4.md
gh api "repos/godotengine/godot/git/trees/4.8-stable?recursive=1"
gh api "repos/godotengine/godot/contents/<path>?ref=4.8-stable"   # the Godot files cited under Derivation, Cost model and Prior art
gh api "repos/Zylann/godot_voxel/contents/terrain/variable_lod/voxel_lod_terrain.cpp?ref=44ef4bf1e9914fed7c02b5577c494ff11342d2d2"
```

`godot --version` on this machine: `4.8.stable.arch_linux.6b1d9928d`; the
facts' lines carry no `PROBE build=` line, so which Godot ran K is not on them
([5.6](../5.6-capacity.md#what-is-not-verified)).

Derived here: an upload's collider part is the step's
`publish_collider_usec_sum` over its `render_uploads` — 246 µs at step 1,
137 at step 12; what stays is the difference (73 … 40); the last batch without
it is the table of
[binding-publish-budget-tail](binding-publish-budget-tail.md#cost-model) times
that difference; the pump's load a frame is the uploads of a step over 300
times the collider part.

## Not verified

- **How much of the collider part is the server's call.** 19–23 % staying is
  the bound of a whole part moved; the split is what the experiment reads.
- **Whether the pump keeps up on K** — two cores under a quota of one CPU,
  the worker, the main thread and the pump on them — and how long `sync`
  waits in the frames of a burst. No run has the setting on.
- **Which callback the demo's raycasts are in.** The lines are named under
  *Cost model*; whether each is inside a physics tick was not read.
- **The frames at steps 8–12.** Whether the worst updates of 27–46 ms are
  builds the pump would take, or a stall of the quota, is not known; on the
  second reading the setting changes nothing there.
- **Godot's version on K** is not on the lines of the facts; the source read
  is `4.8-stable`.
