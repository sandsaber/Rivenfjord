# destruction-cubic-box-collider — an exact box compound where a cubic collider is cooked as triangles

Branch `poc_new_math_formula` at `97a074e5`, written on 2026-12-25.

Nothing was built or run for this note: no cargo, no Godot, no script of
the repository. Numbers are of four kinds, each labelled:

- **read** — from the code, with `path:line`;
- **quoted** — from a committed record, with its line, or from an engine
  source fetched on 2026-12-25 from the `master` branch (not the engine the
  demo runs);
- **counted** — by a `python3 -I` script on quoted numbers or on a formula
  that reproduces a scene's generator (the scripts are in the appendix);
- *estimate* — arithmetic on the above with a stated price.

Paths are from the root of the repository unless they start with `rust/`.

## Claim

Two places collide a cubic volume with one concave triangle shape: the mine's
vein, which on every pick rebuilds the whole 28 × 15 × 13 volume and makes
`VoxelMesherCubes.build_mesh_with_collision` cook its triangles into one
`ConcavePolygonShape3D` (`rust/demo/mine/vein.gd:52-62`,
`rust/demo/mine/patch.gd:23-27`, `rust/voxel-gdext/src/meshers.rs:1365-1400`),
and the add-on's resident object, which does the same per 24³ tile
(`rust/demo/addons/rivenfjord/destructible.gd:152-171`). The mesher emits one
quad per solid–air adjacency on the integer plane between the two cells
(`rust/voxel-core/src/meshers/cubes/simple.rs:63-73`, `:94-116`). That
surface is the boundary of a union of unit cubes, and a union of unit cubes
has a collider that needs no cooking: boxes.

**Claim.** For a volume whose collision mesh is the output of the cubes
mesher, install the exact greedy box partition of its solid cells —
`destruction::debris::greedy`, already in the core
(`rust/voxel-core/src/destruction/debris.rs:721-755`) — as a compound of
`BoxShape3D`, and stop cooking triangles.

Let `S = ∪ { [v, v + 1]³ : v solid }` in the mesher's coordinates. `greedy`
returns disjoint boxes `B₁ … B_n` with `∪ Bᵢ = S` (`debris.rs:721-755`; `None`
above 1,024 boxes, `rust/voxel-core/src/destruction/support/blocks.rs:13`,
where the triangles stay). Then

```
collider = { Box(bᵢ) · node scale : i = 1..n },   ∂(∪ Bᵢ) = ∂S
```

Invariant: the collision boundary is the same surface as today's triangle
mesh, to the bit, because both are `∂S`. What changes is the form of the
contacts (solid boxes against hollow, one-sided triangles) and the time.

## Derivation

1. **The triangle mesh is `∂S`.** `build_simple_cubes` visits every pair of
   neighbours along each axis and emits a quad "at (fx, fy, d), expressed in
   unpadded block coordinates" when their alpha classes differ
   (`simple.rs:63-73`, `:94-116`): one quad per face of the solid–air
   boundary, two triangles each. The vein's colours are opaque except air
   (`vein.gd:7-9`), so every adjacency is solid–air or air–air.
2. **The boxes are `S`.** `greedy` scans in storage order, grows each seed to
   its Y run, then in X while the next column holds the same run, then in Z
   while the next deck holds the whole rectangle, and clears what it took
   (`debris.rs:721-755`). The boxes are disjoint and cover exactly the
   marked cells.
3. **Boundary.** A face of a box that lies against another box is inside
   `S`; the remaining faces are the solid–air adjacencies of step 1, each as
   one rectangle instead of two triangles.
4. **What the cook costs today.** The shape is built where the property is
   set: `ConcavePolygonShape3D::set_faces` calls `_update_shape`, which calls
   `PhysicsServer3D::shape_set_data`
   (`scene/resources/3d/concave_polygon_shape_3d.cpp:91-104`); the wrapper
   runs it on the calling thread when the server has no thread of its own
   and queues it otherwise (`servers/physics_3d/physics_server_3d_wrap_mt.h:95`,
   `servers/server_wrap_mt_common.h:267-276`). The demo runs Jolt
   (`rust/demo/project.godot:30`; the ore lab: "the same buffer, aim ray,
   effects and Jolt world", `rust/demo/tools/ore_lab.gd:10`). godot-jolt's
   `_build` makes a `JPH::MeshShapeSettings` from the faces and calls
   `Create()` (`src/shapes/jolt_concave_polygon_shape_impl_3d.cpp:35-104`),
   which finds the active edges, builds the tree with a splitter that bins
   and partitions every node's range, and converts it to a buffer
   (`Jolt/Physics/Collision/Shape/MeshShape.cpp:194-226`,
   `Jolt/TriangleSplitter/TriangleSplitterBinning.cpp:20-139`): work that
   grows a little faster than the triangle count. A `BoxShape3D` is a
   primitive: its data is three extents, nothing is built.
5. **Where the mine's time goes.** `rebuild_us` times `_rebuild()`, which is
   the mesher, the `ArrayMesh` and the shape (`ore_lab.gd:12-24`,
   `vein.gd:53-62`). The packed cubes kernel built a 64³ arch in 1.455 ms on
   the A16 (`research/rd04-2b-packed/README.md:18`); the vein is a 30 × 17 × 15
   buffer, so its mesh is a few hundred microseconds at most, and the rest
   of 17 ms is the shape.

## Cost model

### Today (quoted)

`research/ore-updates/results.csv`, trial `ore`, the left-first collapse of
`research/ore-updates/README.md:34-36`; `mesh_shape_ms` is the median of
the seven `rebuild_us` (`rust/scripts/physics/ore_performance.py:25`):

| Device | `pick_ms` | `mesh_shape_ms` | worst frame near a strike, ms |
|---|---:|---:|---:|
| Galaxy A16 | 17.815 | 17.236 | 27.07 |
| Mac M5 Pro | 5.326 | 5.106 | 8.70 |
| Galaxy S26 Ultra | 12.239 | 11.809 | 18.01 |

### What the vein holds (counted)

A stand-in of the generator (`vein.gd:37-46`; its Godot RNG is not
reproducible here, so the ±1 term is a seeded Python one) gives, over five
seeds (appendix, script 3): 4,637–4,679 solid cells, **2,552–2,580 exposed
faces (5,104–5,160 triangles)**, and **183–201 boxes** with the repository's
Y-X-Z order (largest 28 × 15 × 8). Take T = 5,140 and n = 190.

### Model (estimate)

```
today  = κ · T + mesh,                κ = (mesh_shape_ms − 0.3 ms) / T
after  = mesh + greedy + n · γ,       γ = price of one box shape installed
```

| Device | κ, µs per triangle (if mesh = 0.3 ms) |
|---|---:|
| Galaxy A16 | 3.29 |
| Mac M5 Pro | 0.94 |
| Galaxy S26 Ultra | 2.24 |

| γ, µs per box | after, ms | A16 | Mac |
|---:|---:|---:|---:|
| 1 | 0.49 | 35× | 10.4× |
| 5 | 1.25 | 13.8× | 4.1× |
| 10 | 2.20 | 7.8× | 2.3× |
| 16 | 3.34 | 5.2× | 1.5× |
| 30 | 6.00 | 2.9× | 0.9× |

(script 4.) `γ` is the one unknown. The nearest figure in the repository is
R&D 1.4's `collision_us` — the box requests of a whole 17-edit sequence,
moving bodies included: 624.5–867.5 µs on the A16 and 33–193 µs on the Mac
with 28–128 boxes installed at the end
(`research/rd01-4-blocks/measurements.csv`, medians of the `after` rows) —
a few microseconds a box on the phone (*estimate*: the per-box split is not
in the record).

### Voxels a frame affords (counted)

On the A16 a 16.67 ms frame holds the cook of about 5,100 triangles, which
is the whole vein: one pick fills a frame's main thread with one shape
today. With 190 boxes the vein costs about a millisecond, and a frame holds
about 3,300 boxes at γ = 5 µs — 17.5 veins' worth, or a vein of about
seventeen times the cells at the same box density.

### What it does not buy

Smooth surfaces. A transvoxel tile of the castle is not a union of cubes,
and the fortress actors keep their concave shapes; for those see the
companion note `destruction-subshape-tile-collider.md`.

## Experiment

**1. Exactness, no Godot (a new core test).** Give a test the vein's
occupancy — copy the depth rule of `vein.gd:37-46` into the fixture, with
the RNG term as a parameter — then run `greedy` and `build_simple_cubes` on
it and assert: the boxes are disjoint, their cells are the solid ones, and
the multiset of their exposed faces as quads on integer planes equals the
mesher's triangles paired into quads. Print T and n.

```sh
cargo test --locked -p voxel-core --test destruction_cubic_boxes -- --nocapture
```

**2. Time (the change, about 60 lines).** `build_mesh_with_collision`
also returns `boxes` (min and size per box, from `greedy` over the
non-zero voxels, falling back to `shape` when it returns `None`);
`vein.gd:61` and `patch.gd:44` install them on the body with
`PhysicsServer3D.body_add_shape`, replacing the previous list. Then the
ore-updates protocol (`research/ore-updates/README.md:80-110`):

```sh
out=$(mktemp -d)
cargo build --locked --release -p voxel-gdext
python3 scripts/physics/ore_lab.py "$out/MacTiming" --trial ore
run_ore A16 "$A16_DEVICE"          # the README's function: install, five timing trials, two films
python3 scripts/physics/ore_performance.py "$out" --save "$out/results.csv"
python3 -m unittest discover -s scripts/tests -p test_ore_lab.py
```

**Confirms** the hypothesis: on the A16 `mesh_shape_ms` of trial `ore` is at
most 3.4 ms (5× and more, `γ` at most 16 µs), and `mined = 277`,
`gold = 206`, `released = 25`, `fallen = 18` — the ledger of the record (`research/ore-updates/results.csv`, columns
`mined,gold,released,fallen`; `research/ore-updates/README.md:3-4`) that the
probe checks (`rust/scripts/physics/ore_performance.py:15-18`) — are
unchanged on every device.

**Refutes** it: `mesh_shape_ms` above 8.6 ms (less than 2×), or any ledger
count that moves, or more than 1,024 boxes on the intact vein (then the
fallback is taken and nothing changes).

## Correctness

**Geometry: the same surface.** Test 1 is the criterion: the exposed faces
of the boxes and the triangles of the mesher are the same quads, to the
bit, on the vein and on seeded random buffers (air checkerboards included).
The visual mesh is not touched; `build_mesh_from_voxels` still makes it
(`meshers.rs:1379-1390`), so the picture is the same.

**Physics: a tolerance with a named gate.** Two forms differ from a
one-sided triangle mesh (`backface_collision` is left false,
`meshers.rs:1395-1396`): a box is solid, and a convex body meeting two
coplanar boxes gets contacts from each. The surface is the same; the
contact manifolds need not be. The gates that exist: the ore ledger above
(mined, gold, released, fallen) and the motion matrix for the Jolt backend
— "30/30" passed with "tolerances … 0.10, 0.10 and 0.25 m"
(`rust/docs/GOAL_2_1.md:262-274`). A collider change has failed a gate
before: "A planar collision reduction reduced one test mesh from 1368 to 610
triangles. A Godot Physics run exceeded the rise gate"
(`rust/docs/GOAL_2_1.md:283-286`). That change re-triangulated a surface;
this one leaves every face where it is and removes the diagonals.

**Seams.** Where two boxes meet, Jolt sees an edge of each. godot-jolt's
enhanced internal edge removal for bodies is on by default on `master`
(`physics/jolt_physics_extension_3d/collisions/use_enhanced_internal_edge_removal`,
`src/servers/jolt_project_settings.cpp:17`, `:237`); the demo sets nothing
under `jolt_physics_3d` (`rust/demo/project.godot:27-36`) and the default of
its engine build was not read. The experiment's film pair (`--film`) and
the motion matrix are where a seam would show.

## Prior art

- **The engine's own guidance.** The Godot class reference says of
  `ConcavePolygonShape3D` that it "is *hollow* even if the interconnected
  triangles do enclose a volume" and "is the slowest 3D collision shape to
  check collisions against", and points dynamic bodies at a convex
  decomposition ([ConcavePolygonShape3D, stable](https://docs.godotengine.org/en/stable/classes/class_concavepolygonshape3d.html),
  read through a summarizing fetch). This note decomposes the one case
  where the decomposition is exact and needs no hull: unit cubes.
- **Upstream voxel modules.** Voxel Tools offers "Box Physics: a small
  specialized API that only works with axis-aligned boxes on blocky terrain"
  against a mesh collider that costs "about 3 to 5 times" meshing
  (`research/rd05-new-math/survey/prior-art.md:80`, T13). Minecraft's blocks
  collide by a collision box each: "The collision box manages a block's
  collision with entities, blocked movements and other various effects"
  ([Minecraft wiki, Collision](https://minecraft.wiki/w/Collision),
  read through a summarizing fetch). Both are the blocky-terrain special
  case; this note applies it to a destructible volume that is re-installed
  on every strike.
- **PhysX 5.4.1, Geometry.** Primitives "where the geometry object contains
  all of the data" against meshes and height fields that "must be created
  using a _cooking_ process"; height fields can be "modified at runtime in
  rectangular blocks" through `modifySamples`
  ([Geometry](https://nvidia-omniverse.github.io/PhysX/physx/5.4.1/docs/Geometry.html),
  read as text). A height field would not do here: a strike digs a pit a
  column deep but a tunnel or an overhang is not a height field, and the
  vein's lateral and back faces are exposed.
- **In the repository.** R&D 1.4 shares the same greedy boxes between
  support and the *moving* fragments' colliders, 1.55× on the A16 for
  support plus box preparation (`research/rd01-4-blocks/README.md:9-14`),
  and says: "The study keeps the original static triangles when a box set
  would cover air" (`research/rd01-4-blocks/README.md:89`) and "The ordinary
  add-on retains static triangle collision" (`:135-136`;
  `doc/source/fracture.md:1126-1127`).
  This note is that partition applied to the static cubic collider, where the
  triangle cook is the whole cost. The survey lists the move as a seed
  ("give a tile compound boxes … where a doorway does not need triangles",
  `research/rd05-new-math/survey/destruction.md:470-473`).

## Not verified

- Nothing was built or run. T and n are counts from a stand-in of the
  vein's generator, not from the vein.
- `γ` on either device, and whether Jolt rebuilds the static compound once
  per commit or once per `body_add_shape`: the comment in
  `rust/demo/addons/rivenfjord/fracture_tiles.gd:207-208` says enabling
  shapes one by one at commit "makes Jolt rebuild the compound every time";
  the vein would add its boxes in one frame.
- The engine sources are from `master`; the demo runs Godot 4.7/4.8.
- Whether a box list is cheaper than 5,140 triangles *at query time*: the
  vein takes a ray cast per strike and contacts from debris; neither is
  measured here.
- The two wiki and reference quotes came through a summarizing fetch.

## Appendix — the scripts

Both were run with `python3 -I` from the root of the repository.

**Script 3** — the vein's triangles and boxes, a stand-in for the generator of
`rust/demo/mine/vein.gd:37-46` with the greedy order of `debris.rs:721-755`:

```python
import math, random
# Stand-in for rust/demo/mine/vein.gd:37-46 (its RNG is not reproducible here):
# depth(x,y) = clamp(round(11 + sin(x*.58) + cos(y*.71 + x*.41) + U{-1,0,1}), 7, 13);
# solid (x,y,z) for z < depth, at buffer (x+1, y+1, z+1) in a (SIZE + 2) = 30 x 17 x 15 buffer (vein.gd:32).
SX, SY, SZ = 28, 15, 13
N = [SX + 2, SY + 2, SZ + 2]

def idx(p):
    return p[1] + N[1] * (p[0] + N[0] * p[2])

def occupancy(seed):
    random.seed(seed)
    s = [False] * (N[0] * N[1] * N[2])
    for x in range(SX):
        for y in range(SY):
            depth = max(7, min(13, round(11 + math.sin(x * .58) + math.cos(y * .71 + x * .41) + random.randint(-1, 1))))
            for z in range(depth):
                s[idx((x + 1, y + 1, z + 1))] = True
    return s

def full(m, lo, hi):
    return all(m[idx((a, b, d))] for a in range(lo[0], hi[0]) for b in range(lo[1], hi[1]) for d in range(lo[2], hi[2]))

def greedy(s, order):
    m = s[:]
    boxes = []
    for i in range(len(m)):
        if not m[i]:
            continue
        rest, lo = i, [0, 0, 0]
        for ax in (1, 0, 2):          # index = y + ny*(x + nx*z): y inner, x middle, z outer
            lo[ax] = rest % N[ax]
            rest //= N[ax]
        hi = [v + 1 for v in lo]      # half-open [lo, hi), as debris.rs: hi = lo + 1
        for ax in order:              # debris.rs greedy() grows Y, then X, then Z
            while hi[ax] < N[ax]:
                q = hi[:]
                q[ax] += 1
                if not full(m, lo, q):
                    break
                hi = q
        for a in range(lo[0], hi[0]):
            for b in range(lo[1], hi[1]):
                for d in range(lo[2], hi[2]):
                    m[idx((a, b, d))] = False
        boxes.append(tuple(hi[k] - lo[k] for k in range(3)))
    return boxes

D = [(0, 1, 0), (0, -1, 0), (1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1)]
for seed in range(5):
    s = occupancy(seed)
    faces = 0
    for z in range(N[2]):
        for x in range(N[0]):
            for y in range(N[1]):
                if not s[idx((x, y, z))]:
                    continue
                for d in D:
                    q = (x + d[0], y + d[1], z + d[2])
                    inside = 0 <= q[0] < N[0] and 0 <= q[1] < N[1] and 0 <= q[2] < N[2]
                    if not inside or not s[idx(q)]:
                        faces += 1
    a = greedy(s, [1, 0, 2]); b = greedy(s, [2, 0, 1]); c = greedy(s, [2, 1, 0])
    print(f"seed {seed}: solid {sum(s)}, exposed faces {faces} ({2 * faces} triangles); boxes Y-X-Z {len(a)} (largest {max(a)}), Z-X-Y {len(b)}, Z-Y-X {len(c)}")
```

**Script 4** — the prices per triangle, the prediction table and the R&D 1.4
box requests:

```python
import csv, statistics as st, collections
# research/ore-updates/results.csv, trial 'ore' (the left-first collapse of README.md:34-36).
rows = list(csv.DictReader(open('research/ore-updates/results.csv')))
ms = {r['device']: float(r['mesh_shape_ms']) for r in rows if r['trial'] == 'ore'}
print("ore trial: mesh_shape_ms", ms, "| ledger", {k: rows[0][k] for k in ('mined', 'gold', 'released', 'fallen')})
T, n = 5140, 190        # triangles and greedy boxes of the vein, counted by vein_boxes.py
for d, v in ms.items():
    print(f"{d}: {(v - 0.3) * 1000 / T:.2f} us per triangle, if the mesh is 0.3 ms of {v:.3f} ms")
for g in (1, 5, 10, 16, 30):
    after = 0.3 + n * g / 1000.0
    print(f"gamma={g:>2} us/box -> {after:.2f} ms: A16 {ms['A16'] / after:.1f}x, Mac {ms['Mac'] / after:.1f}x")
print(f"A16: triangles whose cook fills a 16.67 ms frame ~ {16670 / 3.29:.0f}; boxes at gamma=5 us: {16670 / 5:.0f}, i.e. {16670 / 5 / n:.1f} veins")
# R&D 1.4: collision_us per 17-edit sequence, build `after` (shared blocks), medians of 12 sequences
rows = list(csv.DictReader(open('research/rd01-4-blocks/measurements.csv')))
by = collections.defaultdict(list)
for r in rows:
    if r['build'] == 'after':
        by[(r['device'], r['fixture'])].append(r)
for k in sorted(by):
    print(k, f"collision_us {st.median(float(a['collision_us']) for a in by[k]):.1f}",
          "moving_boxes", st.median(float(a['moving_boxes']) for a in by[k]))
```

## Screening

Skeptic's review on 2026-12-25, branch `poc_new_math_formula` at `97a074e5`.
Nothing was built or run: no cargo, no Godot, no script of the repository.
Three stand-alone scripts of my own, kept outside the repository in
`/tmp/skeptic_src`, were run with `python3 -I` (`recount.py`,
`tjunctions.py`, `alt_merge.py`; each uses a stand-in of the generator with
Godot's rounding order — round first, then ±1 — and a seeded RNG). The
engine sources were fetched from GitHub: `modules/jolt_physics/` of branches
`4.7` and `4.8` (R&D 1.4 names Godot 4.8 and the 4.7.1 exporter,
   `research/rd01-4-blocks/README.md:118-119`) and `JoltPhysics` master.

### Objections

1. **The install is quadratic in the number of boxes; the model prices it
   as linear.** The proposed route, one `PhysicsServer3D.body_add_shape` per
   box on the vein's body, makes a commit per call when the body is in a
   space: `add_shape` ends in `_shapes_changed()`
   (`modules/jolt_physics/objects/jolt_shaped_object_3d.cpp:324-333`, branch
   `4.8`; `4.7` has the same lines three lower), which is
   `commit_shapes(false)` (`:164-166`), which calls `build_shapes`
   (`:294-322`), which walks every sub-shape, wraps each scaled one in a new
   `ScaledShape` (`:126-129`) and creates a `MutableCompoundShape` of all k
   of them (`:107-138`), then calls `BodyInterface::SetShape` (`:311`); in
   Jolt, `SetShape` locks the body, invalidates its contact cache and
   notifies the broad phase (`Jolt/Physics/Body/BodyInterface.cpp:298-328`,
   master). Only a body outside a space short-circuits (`:295-298`); a body
   entering a space builds its shape once, as an optimized static compound
   (`modules/jolt_physics/objects/jolt_body_3d.cpp:92-93`). The
   repository already says so in `fracture_tiles.gd:207-208`, and the note
   lists it as not verified. So the cost is Σₖ(c₀ + c₁·k) = n·c₀ + c₁·n(n+1)/2:
   18,721 sub-shape visits at n = 193 and 27,966 at n = 236, not 190·γ. The
   vein's `collider.scale` is 0.2 (`vein.gd:30`), so every visit also
   allocates a `ScaledShape` unless the scale is baked into
   `BoxShape3D.size`. c₁ is not measured on any device; my bracket of
   0.1–0.4 µs a visit on the A16 is an estimate and gives 1.9–7.5 ms at
   n = 193 and 2.8–11 ms at n = 236 — the size of the whole gain. The
   confirmation bar (≤ 3.4 ms) leaves 3.1 ms after a 0.3 ms mesh, so it
   holds only if c₁ is at most 0.16 µs at n = 193 and 0.11 µs at n = 236,
   before c₀ and the greedy pass are paid.

2. **T is over-counted by 17 %: the vein does not run the simple mesher.**
   `VoxelMesherCubes` defaults to greedy (`rust/voxel-gdext/src/meshers.rs:1183`,
   `:1186`, `rust/voxel-core/src/meshers/builtin.rs:575`) and `vein.gd:20-33`
   never turns it off, so the collision triangles come from
   `build_greedy_cubes`/`build_packed_cubes` (`builtin.rs:693-713`), which
   merge faces of equal colour and side (`rust/voxel-core/src/meshers/cubes/greedy.rs:285`,
   `:291`). Recounted over five seeds: 4,238–4,350 triangles (median 4,276)
   against 5,096–5,212 for the simple mesher; boxes 185–201 (median 193),
   as the note says, and no grow order among the six does better (185–215).
   With mesh = 0.3 ms, κ is 3.96 / 1.12 / 2.69 µs a triangle on A16 / Mac /
   S26 (the note's 3.29 / 0.94 / 2.24 reproduces for the simple count).

3. **The baseline is neither split nor stable.** `rebuild_us` times the
   whole `_rebuild()` (`rust/demo/tools/ore_lab.gd:16-24`): the mesher, the
   `ArrayMesh`, `cube_faces`, `set_faces` and the collider assignment. That
   the cook is all but 0.3 ms of it is assumed, not measured; the cook
   itself happens lazily at the first commit (`JoltConcavePolygonShape3D::_build`,
   `modules/jolt_physics/shapes/jolt_concave_polygon_shape_3d.cpp:37-78`,
   called from `JoltShapeInstance3D::try_build`), so it is inside the timer,
   but so is everything else. And `mesh_shape_ms` moves far more between
   launches than the 1–3 % of the microbenchmarks: `paired`, `held`, `ore`
   and `reverse` run the same `_rebuild` code (`legacy` is trial 0 only,
   `ore_lab.gd:49`) and read 13.432 / 15.283 / 17.236 / 13.383 ms on the
   A16, 10.88 / 14.292 / 11.809 / 15.902 on S26 and 2.667 / 5.393 / 5.106 /
   5.393 on the Mac (`research/ore-updates/results.csv`) — a spread of
   1.29×, 1.46× and 2.02×. The README says the same
   (`research/ore-updates/README.md:53-56`). A result compared with the
   committed CSV carries that spread; only the absolute bar of 3.4 ms is
   safe against it.

4. **The "nearest figure" is not an install price.** R&D 1.4's
   `collision_us` "covers the separate box requests … including conversion
   to Godot arrays" (`research/rd01-4-blocks/README.md:126-127`), and its
   "timers exclude … shape node creation, physics stepping"
   (`:134-135`). It bounds nothing about γ. The note also leaves out the
   tower: 19,940 µs on the A16 for the same 17 edits
   (`research/rd01-4-blocks/measurements.csv`, median of the `after` rows),
   where 10 of 17 parent requests exceeded the 256-shape budget
   (`README.md:90`).

5. **Test 1 checks a mesher the vein does not use.** With
   `build_simple_cubes` it proves the invariant that matters — the exposed
   unit faces of the boxes are the unit faces of ∂S — but not the sentence
   "the same quads, to the bit": the vein's greedy quads are merged
   rectangles and are not the boxes' faces. The test should compare sets of
   unit faces, or run `build_greedy_cubes` and unpack its rectangles.

6. **The named gates do not gate this change.** The motion matrix
   (`rust/docs/GOAL_2_1.md:262-274`) exercises the castle's concave
   colliders, not the vein, and the experiment's commands do not run it.
   The ore ledger is the only gate that touches the changed collider, and
   it is coarse: its eighteen rocks are frozen `RigidBody3D` boxes until
   tick 612 (`rust/demo/mine/stope.gd:26-36`), so nothing slides along the
   vein before they fall, and the counts checked are released, moved and
   frozen (`rust/scripts/physics/ore_lab.py:35-43`). Seams themselves are
   not the problem I expected: counted on three seeds, coplanar T-vertices
   (where Jolt's enhanced internal edge removal still ghosts, Jolt
   `Docs/Architecture.md` §Ghost Collisions, `:683-701`) are 573–626 on
   today's colour-merged mesh and 303–308 on the boxes, and coplanar seam
   contacts 2,762–2,805 against 486–530. The boxes are in one body and the
   project leaves the removal on (`jolt_project_settings.cpp:39` on `4.7`
   and `4.8`, default true; `rust/demo/project.godot:27-36` sets no
   collision setting). Not verified in the demo's engine.

7. **The add-on is not covered, and is a worse case.** Its tiles are not
   made by `build_mesh_with_collision`: `destructible.gd:152` calls
   `build_mesh` and `:169-171` cooks `geometry.get_faces()` into one
   `ConcavePolygonShape3D`, scaled by `_pitch`. Its cells carry one colour
   (`:37`, `:54-55`), so the greedy mesher has already merged most faces
   there, and every tile's collider hangs on one shared `_body` (`:162-165`),
   so per-add commits would grow with every tile's boxes. The demo's shape
   budget for a volume is 32, raised to 256 at most
   (`research/rd01-4-blocks/README.md:60`, `doc/source/fracture.md:1122-1123`);
   the vein would hold 190–240 on a static body. The experiment changes
   neither this nor the claim that it applies.

8. **Small, and real.** `debris::greedy` is `pub(super)`
   (`rust/voxel-core/src/destruction/debris.rs:721`) and `LIMIT` is private
   to `support::blocks` (`blocks.rs:13`), so `voxel-gdext` needs an exported
   wrapper and its own budget. The boxes come in padded buffer coordinates
   and the mesher's quads in unpadded ones (`simple.rs:98-99`,
   `greedy.rs:312-319`), so each box is shifted by one cell before it is
   scaled by `STEP`.

Not found: a rule of `AGENTS.md` this breaks silently. The partition stays
in `voxel-core`, the binding forwards it, `build_mesh_with_collision` keeps
its signature, and no node is created per box.

### Gain estimate

My figures, from the recount above and the engine sources; the install
terms are estimates, nothing of the install was measured.

- Today, `ore` trial: A16 17.236 ms, Mac 5.106, S26 11.809
  (`research/ore-updates/results.csv`), within the launch spread of
  objection 3. The cook is κ·4,276 with κ = 3.96 / 1.12 / 2.69 µs a
  triangle if the mesh is 0.3 ms.
- **As proposed** (per-add commit): after = mesh + greedy + n·c₀ + c₁·Σk.
  With c₁ = 0.1–0.4 µs a visit on the A16 the last term is 1.9–7.5 ms at
  n = 193 and 2.8–11 ms at n = 236; A16 lands near 3–8 ms (2–5×), the Mac,
  where a visit is cheaper but by a factor I cannot pin, near 1–3.5 ms
  (1.5–5×). That straddles both bars of the experiment: 3.4 ms and 8.6 ms.
- **With one commit** (body out of the space for the adds, scale baked into
  the box): after = mesh + greedy + n·(one GDScript call and one server
  add) + one static compound build. At 1–2 µs a box that is 0.2–0.5 ms
  plus the mesh, so about 0.5–2.5 ms on the A16 (7–30×) if the mesh is
  0.3–2 ms.
- **The cheapest competitor**, which the note does not weigh: keep the one
  concave shape and merge the collision mesh without regard to colour. The
  same surface gives 1,572–1,656 triangles (median 1,616) instead of
  4,276, the collider form is unchanged, and the cook falls to about 6.4 ms
  on the A16, 1.8 on the Mac and 4.35 on S26 (2.4–2.6×) at the κ above. A
  box install that lands above that is not worth its correctness risk.

The premise stands: a concave shape is cooked anew on every pick because
`build_mesh_with_collision` makes a new one each time
(`rust/voxel-gdext/src/meshers.rs:1395-1396`, `vein.gd:59-61`), and
Roblox measured the same ordering of costs in Bullet ("The tree also takes
~3x longer to generate compared to generating the mesh",
[zeux.io, Voxel terrain: physics](https://zeux.io/2017/12/30/voxel-terrain-physics/),
quote through a summarizing fetch).

### Prior art

The note claims no new method, and that holds. Nearest published work:

- **Voxel Tools, "Box Physics"** for blocky terrain — already in the survey
  (`research/rd05-new-math/survey/prior-art.md:80`, T13), as is the
  collider costing "about 3 to 5 times" the meshing.
- **Rapier's voxel shape**, which the survey misses in its gap 9
  (`prior-art.md:181-184`): "Voxel shapes are useful to represent 3D
  volumes made of small uniform cubes … Unlike triangle meshes, voxel-based
  shapes can offer improved collision detection robustness and performance
  due to their regular structure", with per-voxel `r3Collider_SetVoxel`
  ([Rapier, Colliders](https://rapier.rs/docs/user_guides/c/colliders),
  fetched as text). The same repository carries `rust/voxel-rapier/`.
- **Jolt's own guidance** for a body of several boxes: put them in one
  `StaticCompoundShape` so that enhanced internal edge removal can treat the
  shared edges, and expect T-edges to still ghost
  (`JoltPhysics/Docs/Architecture.md`, §Ghost Collisions, `:683-701`;
  Godot's [Using Jolt Physics](https://docs.godotengine.org/en/stable/tutorials/physics/using_jolt_physics.html)
  says the removal covers "edges between any shapes within the same body").
  This is the correctness condition the vein's partition has to meet.
- **Minecraft's per-block collision boxes** (the note's citation, not
  fetched again here) and the forum practice of a 3D greedy merge into boxes
  — common knowledge, no measurement published.

What is new here is only the target: a destructible volume whose collider is
re-installed after every strike, in an engine whose per-shape commit makes
the count of installs matter as much as the count of shapes.

### Decisive experiment

A skeptic would not start with the vein.

1. **Price the install, no core change** (a probe of about thirty lines, on
   all three devices): a live `StaticBody3D`; for n in 16, 64, 128, 190, 256,
   384, 512, time `body_clear_shapes` followed by n × `body_add_shape` of a
   `BoxShape3D`, once with the body in the space and once with
   `PhysicsServer3D.body_set_space(rid, RID())` before the adds and the
   space after them; also with the scale in the transform against baked
   into `size`. A straight line against n for the second route and a curve
   for the first settles objection 1, and gives c₀ and c₁.
2. **Split the baseline** in the existing probe: `TimedVein._rebuild`
   (`rust/demo/tools/ore_lab.gd:16-24`) records `mesh_us` (the mesher call
   and `surface.mesh = …`) and `shape_us` (`collider.shape = …`) apart.
   That turns κ and the 0.3 ms into two measurements.
3. **Then the vein**, option-gated, with the single-commit install and
   unscaled boxes, in the protocol of `research/ore-updates/README.md:80-110`
   run twice in one session, option off then on, three repeats on the A16
   first. It confirms if the median `shape_us` of the `ore` trial is at
   most 1 ms on the A16 and `mesh_shape_ms` at most 3.4 ms, with the ledger
   unchanged; it refutes if either fails. It prints T from
   `build_greedy_cubes` and n per strike.
4. **A control arm that separates the two causes**: the colour-agnostic
   merged collision mesh (about 1,616 triangles, one shape). If it reaches
   what the boxes reach, the boxes have bought only the rest of the cook
   and are not worth a new collider form.

Test 1 stays, comparing sets of unit faces, with `build_greedy_cubes`
alongside `build_simple_cubes`.

### Verdict

**Rework.** The surface argument is right, the seams are no worse than
today's by count, and the premise — a 4,276-triangle cook on the main
thread per pick — is real. What is wrong is the price model's form and the
experiment built on it: the proposed install costs Σk, its constant is
unmeasured and may be the size of the gain, the baseline is assumed rather
than split, and a twenty-line change to the collision mesh would take 2.5×
without touching the collider's form. Try the boxes once the install is
priced and committed once; keep the merged mesh as the bar they must beat.
