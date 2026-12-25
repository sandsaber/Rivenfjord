# destruction-subshape-tile-collider — re-cook only the sub-shapes of a tile that the edit reached

Branch `poc_new_math_formula` at `97a074e5`, written on 2026-12-25.

Nothing was built or run for this note: no cargo, no Godot, no script of
the repository. Numbers are of four kinds, each labelled:

- **read** — from the code, with `path:line`;
- **quoted** — from a committed record, with its line, or from an engine
  source fetched on 2026-12-25 from the `master` branch (not the engine the
  demo runs);
- **counted** — by a `python3 -I` script on quoted numbers (in the appendix);
- *estimate* — arithmetic on the above with a stated price.

Of the three notes of this lens this one has the least certain gain and the
widest change in behaviour: its first experiment is a timing that decides
whether there is a gain at all, and its last gate is a physics one. It is
written because the collider is the largest main-thread item of an edit on
the weak phone, and no cheaper form of it that I could find keeps the
surface unchanged.

Paths are from the root of the repository unless they start with `rust/`.

## Claim

Every re-published tile installs a new `ConcavePolygonShape3D` cooked from
all of its triangles (`rust/demo/addons/rivenfjord/fracture_tiles.gd:224`,
`:240-243`, `:254-266`; the faces are the slots' triangles expanded by
index, `rust/voxel-gdext/src/destruction/geometry.rs:121-139`, `:181-183`).
A terrain block does the same with its regular prefix
(`rust/voxel-gdext/src/terrain.rs:392-403`, `:5408-5438`). A stroke that
touches eight tiles at their common corner cooks eight whole tiles although
each of them changed along a sliver.

**Claim.** Partition a tile's collision triangles by their mesher cell into
k sub-shapes over regions of `s³` cells (`s = 8`, k = 8; or `s = 4`,
k = 64), each its own `ConcavePolygonShape3D` on the tile's body. After an
edit whose changed samples in that tile lie in the box
`E = [first, last]`, re-cook exactly the sub-shapes whose region meets
`C ⊕ 1`, where `C = [first − 2, last + 1]` is the set of cells whose triangle
can change, and keep the shape objects of all the others.

```
cook(edit) = Σ_dirty tiles  Σ_{j : R_j ∩ (C ⊕ 1) ≠ ∅}  κ · f(T_j)  +  (#re-cooked) · γ
today      = Σ_dirty tiles  κ · f(T_tile)
```

with `T_j` the triangles whose cell lies in region `R_j` now, `κ` a price
per unit of work, `f` the cook's work as a function of the triangle count,
`γ` the price of creating and adding one shape.

Invariant: the union of the sub-shapes' triangles is the tile's triangle
set, triangle for triangle, in every revision. What changes is how they are
grouped into shapes, and therefore into collision pairs.

## Derivation

1. **A triangle belongs to one cell.** A regular cell's vertices lie on its
   edges and face diagonals (`rust/voxel-core/src/meshers/transvoxel/regular.rs:201-244`),
   so the triangle is inside the cell; in a tile its points are grid
   coordinates plus the tile offset
   (`rust/voxel-core/src/destruction/mesh.rs:299-315`). Assign a triangle to
   the cell `floor(min)` of its three points; when it is flat on a lattice
   plane either adjacent cell is a legal owner. (Read; the assignment is not
   in the code.)
2. **Which cells can change.** As in the companion note
   `destruction-projection-memo.md`, a cell's triangle is a function of the
   samples in `[c − 1, c + 2]³`; a changed sample `s` changes cells
   `[s − 2, s + 1]` only.
3. **Why `⊕ 1` is enough.** A triangle that changed lies in `C`, and its
   owner — the old one and the new — is a cell of `C` or one step outside it
   (step 1's slack), so every sub-shape that holds or will hold it meets
   `C ⊕ 1` and is re-cooked. A triangle outside `C` is the same bits as
   before and sits in the same sub-shape or in one that is re-cooked from
   the same input.
4. **What one cook costs.** Under Jolt (the demo's backend,
   `rust/demo/project.godot:30`) a concave shape is built when it is
   assigned: `_build` calls `MeshShapeSettings::Create`
   (`src/shapes/jolt_concave_polygon_shape_impl_3d.cpp:35-104`, master),
   which finds the active edges, then builds a tree whose every node bins and
   partitions its whole range (`Jolt/Physics/Collision/Shape/MeshShape.cpp:194-231`,
   `Jolt/TriangleSplitter/TriangleSplitterBinning.cpp:20-139`) down to leaves
   of 8 triangles (`MeshShape.h:54-56`). The tree has `L(T) = log₂(T / 8)`
   levels and each level costs a pass over all triangles, so

   ```
   f(T) = T · (β + α · L(T)),     Σ_{j=1..k} f(T / k) = T · β + α · T · L(T / k)
   ```

   The level-proportional share of the cook is `φ = α·L(T) / (β + α·L(T))`;
   `β` covers the edge pass, the indexing and the conversion to the buffer.
   Under Godot Physics every node also sorts its range, which is dearer
   still (`modules/godot_physics_3d/godot_shape_3d.cpp:1519-1567`, master);
   the demo does not run it.
5. **Locality.** A stroke small against the tile changes `C` over a fraction
   `1 − h` of the dirty tiles' triangles (`h` is the hit rate of the
   companion note: 0.82 by the wall-plane model, 0.72 taken there); with
   `s` at or below the halo's reach only the sub-shapes under `C ⊕ 1` are
   re-cooked, and the sum above is about `(1 − h)` of the whole.

## Cost model

### Today (quoted)

| Where | Collider | Other items of the same edit |
|---|---:|---|
| A16, `edit` workload, a sphere of 1.68 m on a wall (`rust/docs/benchmarks/android-1/README.md:130-137`) | **p50 10.9 ms** | mesh job 17.3, apply 8.3; 36 ms of jobs in frames of 44 ms |
| Desktop, a cut on the wall (`rust/docs/benchmarks/teardown-3/README.md:63-65`) | 2.1–2.2 ms | install 0.9, mesh 3.8 |
| Desktop, the colliders of one model (`rust/docs/benchmarks/teardown-4/README.md:103-104`) | 6.8 ms median, 8.4–8.5 p95 | installation of one model 2.3–2.5 (`:152`) |
| K, one upload with its collider (`rust/docs/RELEASE_GATE.md:288-289`) | up to 1.86 ms | average upload 62 µs (`:253`) |
| K, worst update's publication with strokes in flight (`rust/docs/RELEASE_GATE.md:246`) | 8,664–9,158 µs | of a 16.67 ms frame |

Triangles per publication are in no record. *Estimate* from the vein's
price (`destruction-cubic-box-collider.md`: 3.29 µs a triangle on the A16,
0.94 on the Mac): the A16's 10.9 ms is about 3,300 triangles, the desktop's
2.1–2.2 ms about 2,300. Take T = 2,300 per publication.

### Prediction (counted, script 5)

`L(2300) = 8.17`; `L(2300/8) = 5.17` (ratio 0.63); `L(2300/64) = 2.17`
(ratio 0.27). For the A16's `Collider p50 ms`, 10.9 today:

| φ | k = 8 | k = 64 |
|---|---:|---:|
| 0.5 | 8.9 ms (1.22×) | 6.9 ms (1.58×) |
| 0.8 | 7.7 ms (1.42×) | 4.5 ms (2.43×) |
| 1.0 | 6.9 ms (1.58×) | 2.9 ms (3.77×) |

for the workload's cut, which is as large as the tile and has no locality to
gain. For a stroke small against the tile (`h = 0.72`): the same rows times
0.28 — 2.5 → 1.9 ms at k = 8, 1.9 → 0.8 ms at k = 64 — plus `γ` per
re-cooked sub-shape. Each row assumes all k sub-shapes exist: add
`k · γ · (tiles)` per publication against the gain.

For K's terrain stroke (radius 3 voxels, `rust/demo/tools/stream_probe.gd:55`):
the halo is about ten cells wide, a 16-cell block holds one or two sub-shapes
along each axis, so there is little locality and only the first term:
*estimate* 8.7–9.2 ms → about 5.1–7.5 ms if colliders are some 6 ms of it
(the split of that figure is in no record).

**What would make it worth little.** A `φ` under 0.4 (the cook is mostly
linear passes), a `γ` of tens of microseconds (k = 64 would cost 6 ms a tile
on the A16 before any triangle), or a Jolt that rebuilds the compound once
per shape added ("Enabling them one by one at commit makes Jolt rebuild the
compound every time", `fracture_tiles.gd:207-208`).

## Experiment

**0. The timing alone, before any change to the repository.** A throwaway
headless script in a scratch project, fed one real `tile.faces` array (dump
it from the wall cut through `take_tiles(1, true)`) — k = 1 against k = 8
and 64 chunks of equal size in cell order, each a `ConcavePolygonShape3D`
assigned to a `CollisionShape3D` under one `StaticBody3D` in the tree; and a
12-triangle shape timed alone for `γ`:

```sh
godot --headless --path "$scratch" --script cook_probe.gd -- faces.dump
```

It prints `cook(1)`, `cook(8)`, `cook(64)`, `γ`, and `φ` from
`cook(k) = a + b · L(T/k)`. **Confirms** the CPU half: with `k = 8`,
`cook(8) + 8 · γ ≤ 0.6 · cook(1)`; then `φ ≥ 0.6` by the model. **Refutes**
it: the ratio is above 0.85 at both k, or `γ` above 40 µs on a desktop
core. Nothing else should be built if this fails.

**1. The change, if 0 passes.** The core buckets a `PublishedTile`'s faces by
cell and carries the chunk offsets; `upload` returns `faces_chunks` and the
tile's edit box `E` (the volume already knows it: `rust/voxel-core/src/destruction/volume.rs:634-678`);
`fracture_tiles.gd` keeps a list of shapes per tile and re-cooks those whose
region meets `E ⊕ 3`. Then the two records the claim is anchored to: the
A16 `edit` workload (`rust/docs/COAST_BENCH.md:28-30`, the Android runner
`rust/docs/COAST_BENCH.md#android`) and the stream probe on K
(`rust/docs/RELEASE_GATE.md:229-235`):

```sh
d=$(mktemp -d)
timeout 240 env XDG_DATA_HOME="$d" systemd-run --user --scope --quiet \
    -p CPUQuota=100% -p MemoryMax=2G taskset -c 0-1 \
    godot --headless --max-fps 60 --path rust/demo \
    --script tools/stream_probe.gd -- --budget-msec=0 --edit
rm -rf "$d"
```

**Confirms:** the A16 `Collider p50 ms` is at most 7.0 (a cut as large as
the tile) and K's `publish_usec_max` with strokes at most 7,000 µs, with
`over25 = 0` kept. **Refutes:** either figure above 0.85 of today's.

**2. The physics, which decides whether it may ship.** (a) A seam test: a
sphere rolled across a sub-shape boundary on a flat tile, against the same
roll on today's single shape — lateral speed change at the seam within the
run-to-run noise of the single shape. (b) The motion matrix of the Jolt
backend (`rust/docs/GOAL_2_1.md:258-274`): 30 of 30 within 0.10, 0.10 and
0.25 m.

## Correctness

**Geometry: the same triangles.** A core test: for the fixtures' edit
sequences, the concatenation of the chunk face arrays equals today's
`faces` of the tile as a multiset of triangles, bit for bit, after every
edit — including tiles re-cooked one sub-shape at a time. Nothing is
re-triangulated; this is what separates it from the planar reduction that
failed a rise gate (`rust/docs/GOAL_2_1.md:283-286`).

**Physics: a tolerance, with two named differences.**

1. *Pairs.* Godot and godot-jolt collide body shapes pair by pair: the
   broad phase hands each (shape index, shape index) its own pair
   (`modules/godot_physics_3d/godot_space_3d.cpp:1019-1055`, master; queries
   solve each shape separately, `:404-406`). A body resting on three
   sub-shapes yields three manifolds where it yielded one. More contact
   points on the same surface: usually steadier, never bit-identical.
2. *Seams.* An edge on the boundary of a mesh is an active edge in Jolt
   (`MeshShape.h:58-62`); a flat surface cut into sub-shapes gains a seam
   every `s` cells where today it has one every tile. godot-jolt removes
   internal edges between a body's shapes when
   `physics/jolt_physics_extension_3d/collisions/use_enhanced_internal_edge_removal`
   is on, and that is its default on `master`
   (`src/servers/jolt_project_settings.cpp:17`, `:237`); the demo sets
   nothing under `jolt_physics_3d` (`rust/demo/project.godot:27-36`) and the
   default of its engine build was not read. The seam test above is where
   this is decided.

The repository's rule for this area — "Keep mesh queries, connectivity,
material projection and object codecs in `rust/voxel-core/src/destruction/`"
and "Keep accepted mesh revisions immutable when collision demand changes"
(`AGENTS.md:375`, `:406`, Shattered Coast) — is kept: mesh revisions do not change, only
which shapes are rebuilt.

## Prior art

- **In-place collider updates elsewhere.** PhysX supports "deformable
  meshes, i.e. meshes whose vertices move over time (while the topology,
  i.e. the triangle indices, remains fixed)" through
  `getVerticesForModification()` and `refitBVH()`, and height fields that
  "can be modified at runtime in rectangular blocks" through `modifySamples`
  ([PhysX 5.4.1, Geometry](https://nvidia-omniverse.github.io/PhysX/physx/5.4.1/docs/Geometry.html),
  read as text). Neither Godot Physics nor godot-jolt exposes a refit or a
  partial update of a concave shape: `set_faces` rebuilds
  (`scene/resources/3d/concave_polygon_shape_3d.cpp:100-104`;
  `jolt_concave_polygon_shape_impl_3d.cpp:12-26`, `:35-104`). Without such
  an API the only way to leave most of a tile's cooked data alone is to
  store it in several shapes — the step this note takes.
- **Build-time switches that exist but are not exposed.** Jolt's
  `MeshShapeSettings::EBuildQuality` offers `FavorBuildSpeed`, "build the
  tree faster but the MeshShape will be slower", against the default
  `FavorRuntimePerformance`, and a negative active-edge threshold that
  "speeds up the build process"
  (`Jolt/Physics/Collision/Shape/MeshShape.h:58-78`, master). godot-jolt
  sets neither (`jolt_concave_polygon_shape_impl_3d.cpp:85-89`). A cheaper
  tree per tile would need a change in the module, outside this repository.
- **The engine's guidance** to use several convex shapes where one concave
  shape is slow ([ConcavePolygonShape3D, stable](https://docs.godotengine.org/en/stable/classes/class_concavepolygonshape3d.html),
  read through a summarizing fetch) decomposes the *surface*; this note
  only groups the same triangles.
- **In the repository.** The plan asks for "Reusable outputs — Share
  immutable collision descriptors, mass moments and template hulls. Generate
  expensive derivatives on workers" (`rust/docs/DESTRUCTION_PLAN.md:731`),
  and the seeds for the publication suggest building the shape's list on the
  pool (`research/rd05-new-math/survey/destruction.md:470-471`) — which
  moves the work off the main thread, where `set_faces`'s caller builds the
  tree. The existing deferral is by time: a stroke "shows a tile at once and
  builds its colliders in the time left and in the steps after"
  (`rust/demo/addons/rivenfjord/fracture.gd:102-106`,
  `fracture_tiles.gd:254-266`). Neither makes one cook smaller; this note
  does.
- Not found: a published account of a static voxel collider kept as
  per-region sub-shapes with incremental re-cooking on a game engine's
  stock concave shape.

## Not verified

- Nothing was built or run. `φ`, `γ`, the triangles per publication and the
   collider's share of K's worst update are estimates.
- Whether the engine the demo runs removes edges between shapes of one
   static body by default; the godot-jolt source read is `master`.
- How Jolt charges a static compound as shapes are added one by one in one
   frame.
- That every triangle of a terrain block's collision prefix lies in one
   mesher cell was read for regular cells only; transition cells were not
   followed.
- The terrain side needs the edit's box carried into the render event, a
   plumbing this note did not size.

## Appendix — the script

Run with `python3 -I`; it needs no file of the repository.

```python
import math
# Jolt's mesh tree: AABBTreeBuilder with a splitter that bins and partitions each node's range
# (Jolt/TriangleSplitter/TriangleSplitterBinning.cpp:20-139), leaves of 8 triangles
# (Jolt/Physics/Collision/Shape/MeshShape.h:56). Work ~ T * (beta + alpha * L(T)), L(T) = log2(T / 8).
ell = 8
L = lambda t: math.log2(max(t, ell + 1) / ell)
for T in (1300, 2300, 5200):
    print(f"T={T}: L={L(T):.2f}; " + "; ".join(f"k={k}: L'={L(T / k):.2f}, ratio {L(T / k) / L(T):.2f}" for k in (8, 64)))
# cook_k / cook_1 = (1 - phi) + phi * L(T/k)/L(T) + (sub-shapes re-cooked) * gamma / cook_1,
# phi = share of the cook that is proportional to the levels. A16 edit workload: Collider p50 = 10.9 ms
# (rust/docs/benchmarks/android-1/README.md:132) for a cut as large as the tile (no locality to gain).
T = 2300
for phi in (0.5, 0.8, 1.0):
    for k in (8, 64):
        r = (1 - phi) + phi * L(T / k) / L(T)
        print(f"phi={phi} k={k}: big cut {10.9:.1f} -> {10.9 * r:.1f} ms ({1 / r:.2f}x); "
              f"stroke with h=0.72 of its triangles kept: {10.9 * r * 0.28:.1f} ms")
```

## Screening

Skeptic's review on 2026-12-25. Nothing was built or run: no cargo, no Godot, no
script of the repository. The engine was read at the `4.8-stable` tag
(`6b1d9928d`, which the A16 record names, `rust/docs/benchmarks/android-1/README.md:19`,
and the desktop record, `rust/docs/benchmarks/godot-4.8/README.md:18`), not at
`master` as the note above reads it; there the files are
`modules/jolt_physics/…` and `thirdparty/jolt_physics/…`, not godot-jolt's
`*_impl_*` names. Every number below is quoted from a record or printed by the
`python3 -I` script at the end of this section, which needs no file of the
repository. *Estimate* marks what nobody measured.

### Objections

1. **The body is the actor's, not the tile's, and every shape operation
   rebuilds it.** `fracture_tiles.gd:119-124` makes one `StaticBody3D`
   ("Tiles") per actor and `:202-217` puts every tile's `MeshInstance3D` and
   `CollisionShape3D` under it; the claim's "on the tile's body" is not in the
   code. In Godot 4.8 `CollisionShape3D::set_shape` clears the owner's shapes
   and adds the new one (`scene/3d/physics/collision_shape_3d.cpp:224-227`),
   and each of those two server calls ends in
   `JoltShapedObject3D::_shapes_changed()` → `commit_shapes(false)`
   (`modules/jolt_physics/objects/jolt_shaped_object_3d.cpp:164-166`): it
   walks all the body's shapes and cooks the unbuilt ones (`:47-55`,
   `shapes/jolt_shape_3d.cpp:94-104`), builds a `MutableCompoundShapeSettings`
   over all of them (`:107-138`) and calls `SetShape` (`:311`); `_pre_step`
   builds it once more as a static compound
   (`spaces/jolt_space_3d.cpp:69-73`). `fracture_tiles.gd:207-208` already
   says so. With k sub-shapes a tile and N tiles on the body, re-cooking one
   tile is 2k commits of O(N·k), that is O(N·k²), against 2 commits of O(N)
   today. The note names this cost and sizes nothing; stage 0 cannot see it
   (one fresh body, and γ timed on a shape alone, which takes the
   single-shape path of `:61` and builds no compound). *Estimate* — `c₁`, the
   price of one sub-shape in one commit, 0.3 µs on a desktop core, 0.5 on an
   A78, 1.5 on an A55, from the loops named above; N = 9–18 for NorthWall1,
   from `fortress/citadel.gd:348,398-412` (a 17 m curtain in two panels of
   8.5 × 6 × 3 m) at pitch 0.25 and margin 2
   (`fortress/district.gd:15-16`); neither measured — the commits cost per
   edited tile 0.35–3.5 ms at k = 8 and 22–220 ms at k = 64, against 5–54 µs
   today. Keeping the resource and calling `set_faces` on it
   (`shapes/jolt_concave_polygon_shape_3d.cpp:104-121`: `destroy()` → one
   commit) halves the figure and is the least any version pays.

2. **The K anchor is wrong three times, and stage 1 does not touch K's path.**
   (a) The 8,664–9,158 µs is the row with the demo's 8000 µs budget
   (`rust/docs/RELEASE_GATE.md:246`); the experiment's command passes
   `--budget-msec=0`, whose row is `:247`: 9,026–10,512 µs over arrival,
   teleport and flight. (b) Without strokes the worst publication is
   9,112–10,607 µs (`:245`): it is the stream's, and strokes do not move it.
   (c) An upload with its collider costs up to 1.86 ms on K (`:288-289`), so
   the colliders are at most 20–21 % of the figure, not "about 6 ms"; at
   φ = 1 and k = 64 one upload loses at most 1.37 ms, where the pass figure
   of 7,000 µs needs 1.7–2.2 ms from the note's row and 2.0–3.5 ms from the
   row of its own command. (d) K's strokes are `tool.do_sphere` on a
   `VoxelToolLodTerrain` (`tools/stream_probe.gd:78,305`), whose colliders
   come from `set_block_collision` (`terrain.rs:5408-5464`); stage 1 changes
   `PublishedTile`, `upload` and `fracture_tiles.gd` only (the note's own
   "Not verified": the terrain plumbing is unsized). The K criterion cannot
   be met by the stage that is supposed to meet it.

3. **No stroke of the demo has locality once the halo is counted.** A cut
   changes samples up to two cells outside the brush
   (`rust/voxel-core/src/destruction/volume.rs:629-630`, `:651`), and the
   note's own `C = [first − 2, last + 1]` with `⊕ 1` makes the dirty box five
   cells wider than `E`: `r + 7` to `2r + 9` cells. The share of a tile's
   regions that is dirty (script): the bench stroke of 1.68 m
   (`tools/coast_bench.gd:261`) 100 % at both s; the player's default brush of
   1.3 m (`world.gd:378`) 100 % at s = 8 and 86–100 % at s = 4; the smallest
   brush of 0.35 m 89–100 % and 36–79 %; K's stroke of radius 3
   (`tools/stream_probe.gd:55`) 100 % and 54–100 %. Of the note's model only
   the logarithm is left: `φ·(1 − L(T/k)/L(T))`, 0.37 at k = 8 and 0.73 at
   k = 64 at T = 2,300.

4. **φ is probably under the note's own break-even of 0.4.** Jolt 4.8's cook
   is `Indexify`, a recursive vertex weld
   (`thirdparty/jolt_physics/Jolt/Geometry/Indexify.cpp:83-139`, called at
   `Physics/Collision/Shape/MeshShape.cpp:82`); `Sanitize`, a hash set of all
   triangles (`MeshShape.cpp:95-114`); a validation pass (`:133-154`);
   `sFindActiveEdges`, a hash map of 3T edges and a walk (`:249-380`); the
   conversion to the buffer (`:228-230`); and only then the tree, where each
   node makes a bounds pass over its triangles
   (`TriangleSplitter/TriangleSplitterBinning.cpp:25-28`), initialises and
   sweeps its bins (`:43-60`, `:84-130`) and bins each triangle once
   (`:62-82`). Everything before the tree is linear in T, except the weld's
   own log₂(3T/8) levels, which the count below credits to the hypothesis;
   none of it shrinks by the tree's log₂ k. The bin sweeps are proportional
   to the number of nodes, which is linear too; only the passes a triangle
   meets once a level shrink. Static count (*estimate*, ns a triangle on a
   fast desktop core): about 500 linear against 213–242 level-proportional
   at T = 2,300–5,140, so φ ≈ 0.30–0.32.
   The total, 720–750 ns, is of the order of the measured price (990 ns a
   triangle on the Mac M5 Pro, `destruction-cubic-box-collider.md:99-123`), so
   the count is not missing a large tree term. Not measured: stage 0 is the
   measurement.

5. **Stage 0's criteria contradict its model, and its hardware is not the
   anchor's.** By the note's own model `cook(8)/cook(1) = 1 − 0.367·φ +
   8γ/cook(1)`: at φ = 1 and γ = 0 it is 0.633, so "cook(8) + 8·γ ≤ 0.6·cook(1)"
   cannot be met, and "then φ ≥ 0.6" is false — 0.60 would mean φ = 1.09 and
   φ = 0.6 gives 0.778. "Above 0.85 at both k" refutes only φ under 0.20 (by
   the k = 64 arm); from 0.78 to 0.85 at k = 8 the result decides nothing.
   A desktop core is not an A78 or an A55, where a memory-bound weld and an
   arithmetic tree weigh differently (the A16's cook is 3.5 times the Mac's,
   `destruction-cubic-box-collider.md:120-123`). And the probe's own k = 64
   arm carries Σ c₁·i ≈ 0.6 ms of commit work on its fresh body (*estimate*)
   against a cook of about 2.2 ms: it would read "refuted" for a reason that
   is not φ.

6. **The A16 figure is not what the player waits for.** The collider of a
   stroke is deferred: one tile at least a call and more only for what the
   frame has to spare (`fracture.gd:1015-1032`,
   `fracture_tiles.gd:254-266`), and a frame that ran past its length leaves
   nothing (`fracture.gd:1102-1120`; frames of 44 ms against the display's
   11.1, `android-1/README.md:80-85`). `To collider` is 460–577 ms at the half
   after a next frame at 221 ms (`:132`): about five frames of one tile each
   for 10.9 ms of work (the tiles a stroke re-cooks are in no record). A
   cheaper cook leaves the number of frames where it is. Nor does it move
   the frame: at `medium` the frames are bound by the GPU, and at `low` the
   record says only that the frame "is the work of the main thread between
   the frames, which this record does not break down" (`:177-185`); spread
   over about five frames, even all of the 10.9 ms is under 5 % of a frame
   of 44 ms, inside the display's step of 11.1 ms. The hypothesis can move
   one CPU figure of a record, not what the player sees.

7. **The seams cut both ways.** The note fears seams and leans on the engine's
   edge removal. In 4.8 that removal runs for a pair of bodies over their
   whole shapes (`thirdparty/jolt_physics/Jolt/Physics/PhysicsSystem.cpp:1032-1037`,
   `InternalEdgeRemovingCollector::sCollideShapeVsShape(inBody1.GetShape(),
   inBody2.GetShape(), …)`; every Godot body sets the flag,
   `modules/jolt_physics/objects/jolt_body_3d.cpp:113-114`), so sub-shapes of
   one body are welded by it, as today's tiles are: the fear is smaller than
   stated for the design as written. It becomes real the moment objection 1 is
   answered by giving each tile its own body. godot-jolt's maintainer, on
   bodies: "The problem is that this only works on a per-body basis (hence
   "internal")", and his advice: "divide it into separate `CollisionShape3D`
   instead and use a single (or at least fewer) `StaticBody3D`"
   ([godot-jolt #952](https://github.com/godot-jolt/godot-jolt/issues/952),
   open since 2024-08-21). Objections 1 and 7 leave k = 8 on the shared body
   as the only arrangement without a known defect, and that is the one with
   the smallest gain.

8. **The gates miss where this design can fail.** Which sub-shapes are
   re-cooked is decided in GDScript from a box the core sends
   (`fracture_tiles.gd` after the change), over cells that reach one beyond
   the tile on a side (`rust/voxel-core/src/destruction/mesh.rs:262-263`); an
   off-by-one there leaves a stale shape that nothing in the proposed gates
   sees until a body falls through it. The core test compares chunks with
   faces, not retained-plus-recooked with from-scratch through the add-on's
   own path. Reload and the first publication of a tile (k shapes and k
   commits each) are not in the experiment list, nor are the checks the
   repository requires of a change to publication — the district regression
   (`AGENTS.md:378-380`) and checkpoint recovery, viewer reentry and the
   quality check (`AGENTS.md:385-388`). A collider change has failed a gate
   before (`rust/docs/GOAL_2_1.md:283-286`).

9. **The terrain half has no experiment.** "And a terrain block" is in the
   claim; its plumbing is unsized, its path is not in stage 1, and its only
   record, the upload of K, is 1.86 ms with its mesh.

### Gain estimate

Recounted, not taken over. The note's own table is arithmetically right under
its model (script: 8.9 / 7.7 / 6.9 ms at k = 8 and 6.9 / 4.5 / 2.9 ms at
k = 64 for φ = 0.5 / 0.8 / 1.0), but the model has three faults: no locality
(objection 3), φ under its break-even (objection 4), and the commit cost
(objection 1).

`gain = 10.9·φ·(1 − L(T/k)/L(T)) − (edited tiles)·(commits)` on the A16 edit
workload, with two commits a sub-shape, `c₁` = 0.5 µs and N = 9 (N = 18 in
brackets); all but the 10.9 are *estimates*:

| φ | k = 8: log gain; net at 1 tile; at 5 tiles | k = 64: log gain; net at 1 tile; at 5 tiles |
|---|---|---|
| 0.33 | 1.3 ms; +0.8 (+0.2); −1.6 (−4.4) | 2.6 ms; −34 (−71); −182 (−366) |
| 0.5 | 2.0 ms; +1.4 (+0.9); −0.9 (−3.8) | 4.0 ms; −33 (−70); −180 (−365) |
| 1.0 | 4.0 ms; +3.4 (+2.9); +1.1 (−1.8) | 8.0 ms; −29 (−66); −176 (−361) |

One commit a sub-shape adds half the commit cost back. So: at k = 8 the
Collider figure goes from 10.9 to 10.2–10.7 ms in the likely case (φ ≈ 0.33),
a change of 2–6 %, where the record's two profiles differ by 19 % (10.9 and
8.8 ms, `android-1/README.md:132-133`); to 7.5–8.0 ms only if φ is near 1 and
a stroke edits one tile; nothing of it reaches a frame (objection 6). At
k = 64 every case is a loss. K: 0 (objection 2). Desktop: 2.1–2.2 ms to about
2.0–2.2 ms (`rust/docs/benchmarks/teardown-3/README.md:63-65`). T = 2,300 is
itself the note's division of a record by a vein's price.

### Prior art

Checked against `research/rd05-new-math/survey/prior-art.md`, which has
nothing on collider chunking (its gap 9, `:181-184`, is "a CPU voxel collider
cheaper than a triangle mesh"), and by search.

- The nearest published method for what the note wants is Bullet's
  `refitTree` / `partialRefitTree`, "for a fast incremental refit of parts of
  the tree" — vertex deformation with an unchanged topology
  ([btBvhTriangleMeshShape.h](https://raw.githubusercontent.com/bulletphysics/bullet3/master/src/BulletCollision/CollisionShapes/btBvhTriangleMeshShape.h),
  lines 31, 68–71). Jolt 4.8 has no such call on `MeshShape`; a cut changes
  the topology anyway, so refit would not serve it. Not found: a Jolt issue
  asking for one (the search surfaced jrouwe/JoltPhysics #137; not opened).
- Many shapes under one body, with the seam limit stated by its maintainer:
  [godot-jolt #952](https://github.com/godot-jolt/godot-jolt/issues/952)
  (read: body and all 15 comments). This is the arrangement the note would
  build and the one objection 1 prices.
- Cooking that dominates meshing in another engine: "For the MeshCollider
  alone … a 16x16x16 chunk with a moderately complex mesh shape takes 6ms on
  my machine" ([Unity Discussions 556813](https://discussions.unity.com/t/meshcollider-creation-is-too-slow-help-me-explore-alternatives/556813),
  2014; the abstract was read, the thread's body was not — the site refused).
- The survey's T13 stands: Voxel Tools prices a collider at 3 to 5 times its
  mesh and offers boxes for blocky terrain only (`survey/prior-art.md:80`).

The novelty claim — no published account of a static voxel collider kept as
per-region sub-shapes with incremental re-cooking on a stock engine shape —
was not contradicted, and is worth little: re-cooking only the changed chunk
is what every voxel engine does, this add-on included (`fracture_tiles.gd:184-237`
re-cooks the tiles a stroke touched); the note takes the chunk one level
down and meets the costs that keep chunks where they are.

### Decisive experiment

What would overturn this screening, in one probe, on the phone (an exported
project through the ore runner, `research/ore-updates/README.md:80-110`,
since an exported game takes no `--script`, `android-1/README.md:198-199`):

1. `cook(T)` for one shape on a one-shape body at four real tile faces of
   300–5,000 triangles: two sizes fix β and α, four show whether `f` holds
   at all. Pass: φ ≥ 0.6 on an A78 core.
2. The body as the add-on has it: one `StaticBody3D` holding N·k sub-shapes
   of real faces (N = the wall's tiles), one tile's sub-shapes re-cooked in
   place by `set_faces`, k = 8 only. This is `c₁`; pass: the commits of a
   tile under 20 % of its log gain.
3. `edit_to_collider` in frames of the `edit` workload with the change:
   pass: at least one frame fewer than today's, on the device.

All three, or nothing: (1) alone repeats stage 0's blind spot, (2) alone
prices a gain that may not exist.

### Verdict

**Drop.** As written it cannot pass its own first gate (objection 5), its
second anchor is another path's number (objection 2), and in the one
arrangement without a known defect its likely result, 10.2–10.7 ms, is in
the refuted zone of its own stage 1 (above 0.85 of 10.9 ms) — and its
unlikely best, 7.5 ms, still reaches no frame (objections 1, 3, 4, 6).
Confidence that an experiment shows a real gain: 0.1.

### Script

```python
import math
L = lambda t: math.log2(max(t, 9) / 8)
T, C = 2300, 10.9          # triangles a publication (the note's estimate), A16 Collider p50 ms (android-1/README.md:132)
r8, r64 = L(T / 8) / L(T), L(T / 64) / L(T)
print(f"ratios {r8:.3f} {r64:.3f}; cook(8)/cook(1) at phi=1, gamma=0: {r8:.3f} (the note's stage-0 pass line is 0.60)")
print(f"phi for ratio(8) = 0.60 / 0.778 / 0.85: {(1 - .60) / (1 - r8):.2f} / {(1 - .778) / (1 - r8):.2f} / {(1 - .85) / (1 - r8):.2f}; phi for ratio(64) = 0.85: {(1 - .85) / (1 - r64):.2f}")
print(f"K: colliders at most {1860} us of {8664}-{9158} = {1860 / 9158 * 100:.0f}-{1860 / 8664 * 100:.0f}%; max saving of one upload at phi=1, k=64: {1860 * (1 - r64):.0f} us")
print("dirty share (C(+)1 = r+7 .. 2r+9 cells wide; regions of s cells in a 16-cell axis)")
share = lambda w, s: (min(16 // s, 1 + max(0, w - 1) / s) / (16 // s)) ** 3
for name, r in (("bench 1.68 m", 6.7), ("default 1.3 m", 5.2), ("smallest 0.35 m", 1.4), ("K r=3 vox", 3.0)):
    print(f"  {name}: s=8 {share(r + 7, 8) * 100:.0f}-{share(2 * r + 9, 8) * 100:.0f}%  s=4 {share(r + 7, 4) * 100:.0f}-{share(2 * r + 9, 4) * 100:.0f}%")
print("commit cost an edited tile, ms = commits x k x (N x k) x c1: k sub-shapes, each committed over all N*k shapes of the body (c1 us a sub-shape a commit: 0.3 desktop, 0.5 A78, 1.5 A55)")
for k in (8, 64):
    for commits in (2, 1):
        print(f"  k={k} commits={commits}: " + ", ".join(f"N={N}: {commits * k * N * k * c1 / 1000:.2f}" for N in (9, 18) for c1 in (0.3, 0.5, 1.5)))
commit = lambda commits, N, k, c1: commits * k * N * k * c1 / 1000
print("net on the A16 edit workload, ms = C*phi*(1-ratio) - edited_tiles*commit (2 commits, A78 c1=0.5)")
for phi in (0.33, 0.5, 1.0):
    for k, ratio in ((8, r8), (64, r64)):
        g = C * phi * (1 - ratio)
        print(f"  phi={phi} k={k}: log gain {g:.2f}; net at 1 tile N=9 {g - commit(2, 9, k, 0.5):+.2f} (N=18 {g - commit(2, 18, k, 0.5):+.2f}); at 5 tiles N=9 {g - 5 * commit(2, 9, k, 0.5):+.2f} (N=18 {g - 5 * commit(2, 18, k, 0.5):+.2f})")
print("the note's own table under its model (ms)")
for phi in (0.5, 0.8, 1.0):
    print(f"  phi={phi}: " + ", ".join(f"k={k}: {C * (1 - phi + phi * r):.1f}" for k, r in ((8, r8), (64, r64))))
print("static count of phi (objection 4): linear ns a triangle 506; level-proportional 22*L(T) a binning pass and 3.4*log2(3T/8) the weld")
for t in (2300, 5140):
    lvl = 22 * L(t) + 3.4 * math.log2(3 * t / 8)
    print(f"  T={t}: level-proportional {lvl:.0f} ns, total {506 + lvl:.0f} ns, phi {lvl / (506 + lvl):.2f}")
```
