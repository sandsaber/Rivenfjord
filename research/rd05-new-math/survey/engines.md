# Engines elsewhere: five web studies and what they suggest for R&D 5

Branch `poc_new_math_formula`, 2026-12-25. Five parallel, read-only web
studies of what other engines, games, libraries and papers do, made after
the owner suggested looking at other engines. They continue
[prior-art](prior-art.md) (T1–T21) and do not repeat it. Nothing was
built, run or measured for them; every number in them is quoted from a
source the author opened, read from this repository, derived by shown
arithmetic, or marked *unverified*. Two search-engine summaries that
invented a conference talk and a voxel size were found and dropped.

| Note | Lens | Headline |
| --- | --- | --- |
| [engines-games](engines-games.md) | Commercial destructible voxel games | Teardown never meshes: it traces voxels in fragment shaders, which moves the cost to a GPU a weak machine does not have. The others fake or defer the far field, price connectivity once and keep authored matter out of the object count. |
| [engines-opensource](engines-opensource.md) | Open-source engines and libraries | Upstream's cost story is publication — colliders and the freeing of mesh buffers — not meshing; Goxel owns its borders and has no gather; NanoVDB's layout alone gave a 12.8× render gain. |
| [engines-compression](engines-compression.md) | Cheaper representations of a field | Residual LOD coding, min/max octrees, local Lipschitz bounds, an editable hashed DAG, and Minecraft's sparse lattice with interpolation. |
| [engines-cpu](engines-cpu.md) | Fast voxel kernels on a CPU | Factorio's compile-time folding; skip before you sample; binary greedy meshing; Cortex-A55 facts; the auto-vectorisation pitfalls of Rust. |
| [engines-streaming](engines-streaming.md) | Work organised across frames | Priority lanes and inline completion are shipped practice; frame structure alone took one studio's frame from 25 to 15.5 ms; geomorphing can replace transition geometry. |

The costs they map onto are those of the [opening record](../README.md):
a 16³ data block of the Fjord in 30 µs (16.8 on lanes), the regular kernel
at 26 µs a mesh block, the six transition passes at 14 µs with no surface
in the block, 21 µs crossed, 8.7 µs typical; on K an arrival of 1 104
loads and 432 meshes over 6 frames with the worker inside tasks 43–60 %
of the time and loads about 75 % of the worker's task time; a worst
publication update of 7.9–9.4 ms; a stroke seen in 2 frames.

## Where the lenses agree

1. **Skip before you sample.** The min/max octree appears in the
   compression note (marching cubes 2.13 s → 0.58 s on 128³) and in the
   CPU note; the open-source note finds the same gate shipped as NanoVDB's
   per-node metadata and upstream's `sdf_clip_threshold`. A per-gather
   minimum and maximum would return before the regular scan, and before
   the transition passes, on a block whose interval misses zero. The bar
   is the identity of the output arrays.
2. **Carry the verdict "uniform" to the end.** The games note would never
   materialize the constant band of the Fjord; the open-source note counts
   375 of an arrival's 1 104 loads as uniform; the compression note adds a
   local Lipschitz bound that clears more. This is the repo's own
   [field-separable-column-memo](../hypotheses/field-separable-column-memo.md)
   with a wider reach: skip the gather, the mesher and the publication too.
3. **Frame structure is a lever of its own.** The streaming note finds
   priority lanes without work stealing and inline completion of an
   awaited job as shipped practice, and one studio's frame cut from 25 to
   15.5 ms by stages alone. It corroborates
   [paging-inline-remesh-slice](../hypotheses/paging-inline-remesh-slice.md)
   and [paging-plan-same-tick](../hypotheses/paging-plan-same-tick.md).
4. **The main thread's dear part is colliders and frees.** The open-source
   note quotes upstream: a collider 20 times slower than its mesh, and the
   freeing of mesh buffers the expensive half on Godot 4. The streaming
   note finds cooking moved off the critical path. The port's worst update
   lumps both into "publication" and measures neither.
5. **Layout and compile-time work before micro-work.** Factorio's folding
   (18.35 → 2.83 ms a chunk region) stands behind the graph generator at
   112.9 µs; bounds-proven rows and NanoVDB's linear layout behind the
   gather at 15.7 µs.
6. **Seams without transition geometry.** Two notes meet on it — a
   neighbour-aware mesher and geomorphing — and both say it changes the
   output. It is worth its cost only if the transition passes stay dear
   after the bit-exact fixes of round 2.

## Rejected, or found empty

- Teardown's no-mesh rendering: right for a desktop GPU, wrong for K and
  the Galaxy A16.
- No published timing of transvoxel or of OpenSimplex2 was found anywhere;
  Cubyz, Chunk Stories and Terasology publish no usable numbers.
- Claims of unlimited detail, of 12 000 FPS and of a conference talk on
  Teardown's destruction scheduling: unverified or absent.

## Candidates for the next round

Not decided here: each goes through a skeptic in the run. Ordered by what
it would cut against what it costs to decide.

1. Two counters in the task runner — time parked, time in the dispatch
   loop — on the PROBE line: the cheapest answer to what the worker does
   outside its tasks on K.
2. The per-gather minimum and maximum as a gate on the kernel and the
   transition passes.
3. The uniform verdict end to end: constant fill, then the skipped gather,
   mesh and publication, then the Lipschitz skip.
4. The collider share and the mesh-buffer frees of the worst publication,
   measured first, then capped or deferred.
5. A two-lane runner and inline completion of the meshes an edit asked
   for.
6. Brick masks from the sign words; a report of what the graph would
   fold; bounds-proven gather rows; one fusion test.
7. Longer shots: blocks that own their border and need no gather; seams by
   geomorphing; coarse blocks derived from fine ones.
