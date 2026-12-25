# destruction-projection-memo — keep the source projection of unchanged triangles across tile rebuilds

Branch `poc_new_math_formula` at `97a074e5`, written on 2026-12-25.

Nothing was built or run for this note: no cargo, no Godot, no script of
the repository. Numbers are of four kinds, each labelled:

- **read** — from the code, with `path:line`;
- **quoted** — from a committed record, with its build and its line;
- **counted** — by a `python3 -I` script on quoted numbers or on a formula
  that reproduces a scene's generator (the scripts are in the appendix);
- *estimate* — arithmetic on the above with a stated price.

Paths are from the root of the repository unless they start with `rust/`.

## Claim

A dirty tile is rebuilt whole (`rust/voxel-core/src/destruction/mesh.rs:259-367`),
and for every triangle with the `Source` finish the rebuild asks the source
mesh for its attributes again (`mesh.rs:379-386`, `SourceMesh::project_with`,
`rust/voxel-core/src/destruction/source.rs:314-398`). The projector that
caches anything is made per tile (`mesh.rs:339`) and dropped when the tile is
done, so nothing survives to the next rebuild.

`project_with` is a pure function of its inputs: the three point positions,
the outward direction (a function of the same three points, `mesh.rs:349`),
the pitch and the immutable source. A triangle whose cell lies outside the
edit's dependency halo has bit-identical points, so it receives bit-identical
attributes — after paying the whole query again.

**Claim.** Memoize `project_with` per source, across tiles and across
rebuilds, keyed by the 36 bytes of the three points, and consult the table
only for sources with covered faces (`SourceMesh::covered`,
`source.rs:216-218`), which are the ones whose `locate` is a winding test
plus a filtered nearest search (`source.rs:248-273`).

For a source `s`, pitch `p` and a key `k = (bits(p0), bits(p1), bits(p2))`:

```
M_s[k] = project_with(p0, p1, p2, outward(p0, p1, p2), p; s)      if k not in M_s
       = M_s[k]                                                   otherwise
```

Invariant: every `Vertex` of every tile and fragment (position, normal, UV,
colour, tangent, secondary UV) and the slot order are bit-identical to
today's output. Only the time changes.

No dirty-box bookkeeping is needed: equality of keys is equality of inputs,
so a triangle that changed misses and one that did not hits.

## Derivation

### A. What a triangle of a tile depends on

1. **Position.** `crossing` interpolates on the lattice edge through the
   cell's corners `a`, `b` from `self.field[a]` and `self.field[b]`
   (`mesh.rs:157-179`). Depends on the cell's 8 corner samples.
2. **Normal.** The mesher's vertex normal is `cg0 * t0 + cg1 * t1`
   (`rust/voxel-core/src/meshers/transvoxel/regular.rs:393-395`), each `cg`
   a central difference over the six neighbours at distance 1
   (`regular.rs:512-530`). Depends on the samples within distance 1 of the
   cell's corners.
3. **Finish.** `edge_finish` reads the sign of `a`, `b`, their paint and the
   template at the same two samples (`mesh.rs:139-155`).

So the emitted triangle of cell `c` is a function of the samples in the box
`[c − 1, c + 2]³` and of nothing else in the field. The tile's mesher still
runs over all its cells (`regular.rs:201-244`, cells `MIN_PADDING ..
block − MAX_PADDING`, 16 per axis); for a cell whose box holds no changed
sample every intermediate is the same bits as in the previous rebuild, hence
so is `project_with`'s output.

### B. Which tiles are dirty

`Volume::edit` changes samples inside the brush box grown by two cells
(`rust/voxel-core/src/destruction/volume.rs:629-630`; the cut rule itself
writes where `d < 2.0`, `:651`) and calls `mark` with the box of the samples
that changed (`:677-678`). `mark` dirties the tiles from
`(first − 2) / 16` to `(last + 1) / 16` (`:519-530`), which is exactly the set
of tiles holding a cell of some changed sample's `[s − 2, s + 1]`. A
fragment's extraction marks the tiles of its bounds (`:894`). Inside each
dirty tile most cells are outside that range; they are the hits.

### C. Why a hit is the same bits

- `project_with` reads `points`, `outward`, `pitch` and the fields of
  `SourceMesh` (`source.rs:60-76`), all fixed after `SourceMesh::new`
  (`:119-154`). The searches are deterministic: `Bvh::search` visits children
  in a fixed order and resolves ties in source order
  (`rust/voxel-core/src/destruction/source/bvh.rs:165-209`), `crossings`
  walks the column index or the tree in a fixed order (`bvh.rs:219-266`).
- The corner cache inside `TileProjector` returns `source.locate(p)` for a
  given `p` whether or not `p` was cached (`source.rs:102-109`), so the
  cache's state does not enter the result. The memo therefore does not need
  to reproduce the order in which triangles were visited.
- A fragment shares the parent's `Arc<Blueprint>` (`volume.rs:895-899`), so
  the source pointer and the pitch are the same and the key space is shared.

### D. Where the time goes today (read)

For a covered source every `Source` triangle costs: one `winding` at the face
centre (`source.rs:237-245`, one column ray through the mesh), a
`nearest_where` whose `accept` runs `is_covered` — two more windings — for
every candidate face (`source.rs:249-273`, `bvh.rs:149-209`), a second
bounded search when the first face does not face outward (`source.rs:344-361`),
and a `locate_corner` per corner when colours vary (`:373-388`, cached per
tile only). For an uncovered source the centre costs one bounded
`nearest` (`source.rs:329-337`). This is why the per-vertex price differs by
an order of magnitude between fixtures (table below).

## Cost model

### Today (quoted)

`research/rd01-3-surface/measurements.csv`, build `after` = `ba5d020d`, 12
sequences of 17 edits per device and fixture; medians of `edit_us` and
`vertices` (the latter "includes repeated vertices in remeshed tiles and
fragments", `research/rd01-2-projection/README.md:107`). `edit_us` spans
"the brush, support and CPU mesh rebuild" (`research/rd01-3-surface/README.md:124-125`).

| Device | Fixture | vertices per edit | ms per edit | ns per vertex |
|---|---|---:|---:|---:|
| Galaxy A16 | house | 21,653 | 112.08 | 5,176 |
| Galaxy A16 | bridge | 11,685 | 20.32 | 1,739 |
| Galaxy A16 | tower | 15,539 | 5.13 | 330 |
| Galaxy A16 | solid | 8,022 | 1.91 | 238 |
| Mac M5 Pro | house | 21,653 | 27.11 | 1,252 |
| Mac M5 Pro | bridge | 11,685 | 5.72 | 490 |
| Mac M5 Pro | solid | 8,022 | 0.37 | 46 |
| Galaxy S26 Ultra | house | 21,653 | 32.71 | 1,511 |
| Galaxy S26 Ultra | bridge | 11,685 | 9.87 | 845 |
| Galaxy S26 Ultra | solid | 8,022 | 1.10 | 137 |

(appendix, script 1). The same 257,166-vertex full rebuild costs 237 ns a
vertex on the A16 and 38 ns on the M5 Pro (`rust/docs/SURFACE.md:58-61`),
which is the tower/solid order of magnitude, not the house's.

### Model (estimate)

Let `c` be the ns per vertex of a covered fixture, `b` the ns per vertex of
the solid fixture (taken as the price of everything but the projection), `P`
the covered projection's share `c − b`, `h` the hit rate (share of the
remeshed vertices whose triangle is outside the halo) and `m` the price of a
hit (hash of 36 bytes, probe, copy of about 114 bytes of used fields). Then

```
c'(h) = b + m + (1 − h) · P          ms per edit = vertices_per_edit · c' / 1000
```

`m` is taken as 150 ns on the A16, 50 ns on the Mac and 100 ns on the S26
Ultra — above the tower's whole per-vertex price on the Mac (68 ns), so the
table is conservative; the memo is switched off for uncovered sources, where
`P` is below `m` anyway.

### The hit rate `h` (counted, a model)

The house takes twelve spheres of 0.39 m, one of 0.66 m and four box cuts of
half-extents (2.8, 0.4, 0.55) m (`rust/demo/tools/adaptive_case.gd:85-92`;
`Brush::Box` takes half-extents, `volume.rs:106-109`) at a pitch of 0.125 m
(`rust/demo/tools/support_lab.gd:4`). A wall-plane model — the dirty tiles'
wall triangles spread evenly over the wall plane, brush centres uniform over
a 64-cell grid, tiles of 16 cells, the rules of section B — gives (appendix,
script 2):

| Stroke | share of the dirty tiles' wall area inside the halo | `h` |
|---|---:|---:|
| sphere r = 0.39 m (3.12 cells), ×12 | 0.134 | 0.87 |
| sphere r = 0.66 m (5.28 cells), ×1 | 0.209 | 0.79 |
| box, half (22.4, 3.2, 4.4) cells, ×4 | 0.318 | 0.68 |
| **house, 17 edits** | | **0.82** |

The real `h` is lower wherever the triangles are not on the stroked wall and
higher wherever a dirty tile holds other surfaces (all kept). The headline
below uses **h = 0.72**, under the model.

### Prediction (counted, script 1)

| Device, fixture | today, ms/edit | h = 0.3 | h = 0.5 | h = 0.72 | h = 0.9 | `h` needed for 1.5× | for 2× |
|---|---:|---:|---:|---:|---:|---:|---:|
| A16, house | 112.1 | 83.2 (1.35×) | 61.9 (1.81×) | **38.3 (2.92×)** | 19.1 (5.87×) | 0.38 | 0.55 |
| A16, bridge | 20.3 | 16.8 (1.21×) | 13.3 (1.53×) | **9.4 (2.15×)** | 6.3 (3.23×) | 0.49 | 0.68 |
| Mac, house | 27.1 | 20.4 (1.33×) | 15.1 (1.79×) | **9.4 (2.89×)** | 4.7 (5.77×) | 0.39 | 0.56 |
| Mac, bridge | 5.7 | 4.8 (1.20×) | 3.7 (1.54×) | **2.6 (2.22×)** | 1.6 (3.48×) | 0.48 | 0.66 |
| S26 Ultra, house | 32.7 | 26.0 (1.26×) | 20.0 (1.63×) | **13.5 (2.43×)** | 8.1 (4.03×) | 0.44 | 0.62 |

One edit on each of the four fixtures, at h = 0.72: A16 139.4 → 53.4 ms
(2.61×), Mac 34.3 → 13.1 ms (2.62×), S26 Ultra 46.2 → 21.8 ms (2.12×). In
edits per 16.67 ms of one object worker: the A16's house goes from 0.149 to
0.435 a frame.

**What the memo does not buy.** A cut as large as the tile has few kept
triangles: the Teardown `edit` stroke is a sphere of 1.68 m
(`rust/demo/tools/coast_bench.gd:253-259`, 6.7 cells at the fortress pitch of
0.25 m, `rust/demo/fortress/district.gd:15`) on a wall of at most 9 × 6 × 3 m
(`rust/demo/fortress/citadel.gd:396-406`), so its halo covers most of the
dirty tiles. Its mesh job (17.3 ms on the A16, `rust/docs/benchmarks/android-1/README.md:132`)
is not this hypothesis' gain; and that wall is one extruded outline
(`citadel.gd:441-453`), so its source is probably not covered — *not checked*.

### Memory (estimate)

One entry is a 36-byte key and, if only the fields `emit` reads are kept
(`uv`, `uv2`, `color`, `surface`; `mesh.rs:378-386`), about 114 bytes of
value; with hash-map control bytes about 190 B. Entries are bounded by the
number of distinct `Source` triangles ever rebuilt for one source, shared by
every instance, fork and fragment of that source. Cap the table in bytes and
clear it when exceeded, as the corner cache clears at `MAX_CORNERS`
(`source.rs:85`, `:105-107`): 16 MiB holds about 88,000 triangles, more than
the whole eleven-model benchmark emits (257,166 vertices,
`rust/docs/SURFACE.md:54-55`).

## Experiment

**Change (about 40 lines, a throwaway probe outside the repository's
history):**

1. `TileProjector` (`source.rs:80-111`) gets a second table
   `HashMap<[u32; 9], [SurfaceSample; 3]>`, consulted in `project()` before
   `project_with` when `self.source.covered`, filled on a miss.
2. The table outlives the tile: hoist the projector out of `fill_tile`
   (`mesh.rs:339`) into a per-worker table keyed by `Blueprint::identity`
   (`volume.rs:155`) — a `thread_local!` for the probe — with a byte cap.
3. Two counters, `projection_hits` and `projection_misses`, summed into
   `RivenVolume.stats()` (`rust/voxel-gdext/src/destruction.rs:1117-1160`).

**Command.** From `rust/`, the R&D 1.2 protocol on one machine
(`research/rd01-2-projection/README.md:91-131`): two libraries, HEAD and
HEAD with the change, in AB then BA order, six forks of 17 edits per fixture
and process:

```sh
out=$(mktemp -d)
cargo build --locked --release -p voxel-gdext
cp target/release/libvoxel_gdext.dylib "$out/before.dylib"
# apply the change
cargo build --locked --release -p voxel-gdext
cp target/release/libvoxel_gdext.dylib "$out/after.dylib"
for pair in AB/before AB/after BA/after BA/before; do
    b=${pair#*/}
    python3 scripts/physics/projection_lab.py "$out/Mac/$pair" "$b" --library "$out/$b.dylib"
done
python3 scripts/physics/projection_report.py "$out" --csv "$out/measurements.csv"
cargo test --locked -p voxel-core --test destruction_finish --test destruction_unions
```

**Confirms** the hypothesis: the house's and the bridge's median `edit_us`
ratio before/after is at least 1.5, the reporter finds all 68 reference
signatures identical on every timed edit, and the printed hit rate is at
least 0.38 (house) and 0.49 (bridge).

**Refutes** it: the ratio is below 1.2 on both fixtures, or the hit rate is
below 0.3 (most of the dirty tiles' triangles lie in the halos), or one
signature differs. A ratio between 1.2 and 1.5 with a hit rate above 0.6
would say the hit price `m` was underestimated, not that the claim is wrong;
`projection_hits / (projection_hits + projection_misses)` and the ratio
decide between the two.

## Correctness

**The same bits.** The lab hashes "tile counts, coordinates, material slots
and all arrays read back from each Godot mesh surface in order, including
detached pieces … positions, normals, tangents, colours and both UV sets"
(`research/rd01-2-projection/README.md:117-121`); the reporter compared "all
4,896 timed edit states to the corresponding Mac baseline edit"
(`:122`). That audit is the criterion: zero differences with the memo on.
By name: `cargo test --locked -p voxel-core --test destruction_finish` (the
seam test of R&D 1.2) and `--test destruction_unions` must pass unchanged.

A new core test should make the claim local: for each fixture, run the
17-edit sequence twice, with the memo disabled and enabled, and assert
`assert_eq!` on the `Tile`'s `surfaces` and `secondary_uv` after every edit
(the `Vertex` fields are plain floats and arrays; derive `PartialEq` under
`cfg(test)`).

**What it does not touch.** The mesher, the gather, the dirty set, the
publication and the colliders are unchanged; the only state is a cache whose
values are the function's own outputs.

## Prior art

- **Temporal coherence in isosurface extraction.** Sutton and Hansen, before
  presenting the T-BON octree, describe the two time-varying algorithms they
  build on: "They reason that, given one isosurface at a given time step, a
  high probability exists that that isosurface will pass through the same
  neighborhood on the next time step" — and choose to attack the I/O
  bottleneck "rather than by exploiting temporal coherence in the isosurface"
  ([Accelerated Isosurface Extraction in Time-Varying Fields, IEEE TVCG 6(2), 2000, §1–2](https://collections.lib.utah.edu/dl_files/23/88/2388696a0aa59003e12e7ba6bb32097c5108c852.pdf),
  PDF read with `pdftotext`). Their coherence is a *search-structure* reuse to
  find the cells; this note reuses the *attribute evaluation* of cells proven
  unchanged by a dependency argument, not by probability. A transfer of the
  principle, not of the method.
- **Memo functions** in general: D. Michie, "Memo functions and machine
  learning", Nature 218, 19–22 (1968), [doi:10.1038/218019a0](https://doi.org/10.1038/218019a0)
  — cited from memory; the page did not answer in this session (HTTP 503).
- **In the repository.** R&D 1.2 introduced the same idea inside one tile:
  "Repeated corners with identical x, y and z float bits therefore reuse the
  same triangle index and barycentric weights" and "Each triangle computes its
  own UVs … The cache holds up to 1,024 hits and clears on the next lookup"
  (`research/rd01-2-projection/README.md:71-80`), worth 2.36× on the A16
  house (`:24`). R&D 1.3 indexed the winding ray (`research/rd01-3-surface/README.md:70-84`),
  1.77× on the same fixture (`:27`). This note extends the corner cache from
  one rebuild to all rebuilds of a source and from corners to whole
  triangles, where the per-face centre and winding work lives
  (`source.rs:325-361`). The survey's seeds name only the cross-tile variant
  ("Keep the corner cache across the tiles of one rebuild",
  `research/rd05-new-math/survey/destruction.md:449-451`).
- **Teardown** tracks which 8×8×8 chunks changed and remeshes those
  ([year summary 2024](https://blog.voxagon.se/2024/12/29/year-summary.html),
  quoted in `research/rd05-new-math/survey/prior-art.md:97`): dirty-set
  granularity. No post I read caches a mesh-to-source projection across
  remeshes; the survey's own gap list has no entry for it
  (`prior-art.md:173-177`).

## Not verified

- Nothing was built or run; `h`, `m`, `covered` and the triangle counts of
  the fixtures are modelled or inferred, not measured.
- That the house and bridge sources have covered faces is inferred from
  their per-vertex price (5,176 and 1,739 ns against 330 and 238) and from
  their geometry of overlapping boxes (`rust/demo/tools/town_art.gd:193-243`);
  `SourceMesh::has_covered_faces()` was not called.
- The halo model assumes triangles spread evenly over a wall plane; the
  house's real distribution is unknown.
- The hit price is an estimate; the table above is linear in it.
- The experiment's commands are the repository's documented runners; whether
  they run on this machine was not tried. `projection_lab.py` installs a
  desktop library as `libvoxel_gdext.dylib` (`rust/scripts/physics/projection_lab.py:42`),
  a macOS name; on this Linux machine the copy may need the `.so` name.

## Appendix — the scripts

Both were run with `python3 -I` from the root of the repository; their
output is the two tables of the cost model.

**Script 1** — the per-vertex prices and the prediction table, from
`research/rd01-3-surface/measurements.csv`:

```python
import csv, statistics as st, collections
rows = list(csv.DictReader(open('research/rd01-3-surface/measurements.csv')))
by = collections.defaultdict(list)
for r in rows:
    by[(r['device'], r['fixture'], r['build'])].append(r)
C = {}
for k, v in sorted(by.items()):
    if k[2] != 'after':            # build `after` = ba5d020d
        continue
    vv = st.median(float(a['vertices']) for a in v)
    ee = st.median(float(a['edit_us']) for a in v)
    C[(k[0], k[1])] = (ee / vv, ee / 1000.0 / 17, vv / 17.0)      # us/vertex, ms/edit, vertices/edit
print("ns/vertex:", ", ".join(f"{dev}/{fx}={C[(dev, fx)][0] * 1000:.0f}" for dev in ['A16', 'Mac', 'S26']
                               for fx in ['house', 'bridge', 'tower', 'solid']))
m = {'A16': 0.15, 'Mac': 0.05, 'S26': 0.10}             # hit price, us per vertex
for dev in ['A16', 'Mac', 'S26']:
    b = C[(dev, 'solid')][0]
    for fx in ['house', 'bridge']:
        c, ms, vp = C[(dev, fx)]
        P = c - b
        row = []
        for h in [0.3, 0.5, 0.72, 0.9]:
            cp = b + m[dev] + P * (1 - h)              # c'(h) = b + m + (1-h) * P
            row.append(f"h={h}: {vp * cp / 1000:.1f}ms ({ms / (vp * cp / 1000):.2f}x)")
        need = [(c / g - b - m[dev]) / P for g in (1.5, 2.0)]
        print(dev, fx, f"now {ms:.1f} ms/edit |", " | ".join(row),
              "| 1.5x iff h>=%.2f ; 2x iff h>=%.2f" % (1 - need[0], 1 - need[1]))
```

**Script 2** — the wall-plane halo model for the hit rate:

```python
import itertools, random
# Wall-plane halo model for the house strokes of rust/demo/tools/adaptive_case.gd:85-92 at PITCH .125
# (rust/demo/tools/support_lab.gd:4). Tiles of 16 cells. A changed sample s affects cells [s-2, s+1]
# (a cell's triangle reads samples [c-1, c+2]^3); Volume::mark dirties tiles (first-2)//16 .. (last+1)//16
# (rust/voxel-core/src/destruction/volume.rs:519-530). Brush centre uniform in a 64-cell tile grid.
random.seed(1)
def share(half, n=3000):
    hit = dirty = 0.0
    for _ in range(n):
        c = [random.uniform(0, 64) for _ in range(3)]
        first = [c[i] - half[i] for i in range(3)]; last = [c[i] + half[i] for i in range(3)]
        lo = [int((f - 2) // 16) for f in first]; hi = [int((l + 1) // 16) for l in last]
        plane = sorted(range(3), key=lambda i: -half[i])[:2]      # the two widest axes lie in the wall plane
        for t in itertools.product(*[range(lo[i], hi[i] + 1) for i in range(3)]):
            d = 1.0
            for i in plane:
                d *= max(0.0, min(last[i] + 1, t[i] * 16 + 16) - max(first[i] - 2, t[i] * 16))
            hit += d; dirty += 16.0 * 16.0
    return hit / dirty
s1, s2, s3 = share([3.12] * 3), share([5.28] * 3), share([22.4, 3.2, 4.4])
print(f"sphere r=0.39 m: share {s1:.3f} -> h={1-s1:.2f}; sphere r=0.66 m: {s2:.3f} -> h={1-s2:.2f}; box half (2.8,.4,.55) m: {s3:.3f} -> h={1-s3:.2f}")
print(f"house, 17 edits: h = {(12*(1-s1) + (1-s2) + 4*(1-s3))/17:.2f}")
```

## Screening

Skeptic's review, 2026-12-25, same checkout (`97a074e5`). Nothing was built and
no script of the repository was run. The numbers marked *recounted* come from
three probes of my own outside the repository (`python3 -I` scripts in `/tmp`
and one C program); their rules are stated with each. What I could not check is
listed under *Not checked*.

### Recounts

- **Quoted numbers reproduce.** Medians of `research/rd01-3-surface/measurements.csv`,
  build `after`: A16 house 368,106 vertices and 1,905,286 µs for 17 edits →
  21,653 vertices and 112.08 ms an edit, 5,176 ns a vertex; bridge 1,739;
  tower 330; solid 238. Same as the note's table, to the digit.
- **Gain model reproduces with the note's prices.** With `m` = 150/50/100 ns
  and `b` = the solid's price I get the note's table exactly (A16 house at
  h = 0.72: 38.3 ms, 2.92×; bridge 9.4 ms, 2.15×; 1.5× from h ≥ 0.38 and 0.49).
- **Hit rate `h` holds up under a stricter model** (*recounted*). The note's
  script leaves out the two-cell SDF halo of a cut (`volume.rs:651`, write
  where `d < 2.0`) and limits nothing to solid samples. My model applies both:
  a wall 2.4 cells thick, the stroke centre 0.72 cells outside its face,
  changed = solid samples with `d < 2` and `d <` distance to the nearer wall
  face, dirty tiles by `volume.rs:519-530`, a face cell a miss when its
  `[c − 1, c + 2]³` box holds a changed sample, 300 draws a stroke:

  | Stroke | dirty tiles an edit | `h` (note) | `h` (mine) |
  |---|---:|---:|---:|
  | sphere r = 3.12 cells | 3.15 | 0.87 | 0.85 |
  | sphere r = 5.28 cells (a Restore, `adaptive_case.gd:87`; it changes only inside the brush, `volume.rs:662`) | 4.43 | 0.79 | 0.79 |
  | box, half (22.4, 3.2, 4.4) cells | 8.34 | 0.68 | 0.67 |
  | box, half (4.5, 3.2, 23.2) cells | 3.73 | — | 0.80 |

  Weighted over the 17 edits: 0.82. The two counts agree because the wall's
  thickness bounds the halo while the dirty set keeps growing with it. The
  headline 0.72 is therefore fair for wall triangles, and low for the tiles'
  other content. It stays a wall model: the bridge's strokes fall on thin
  beams and the deck, which I did not model.
- **The house and the bridge are covered** — an inference the note lacked.
  The column index of R&D 1.3 is built only when `covered`
  (`source.rs:128-129`) and a projection reads it only through `locate`
  (`:249`) and `is_covered` (`:272`). That change gave the house 1.77× and
  the bridge 1.61× on the A16, the tower and the solid 0.98–1.01×
  (`research/rd01-3-surface/README.md:25-28`). So the first two are covered
  and the gate of the claim lets them through.
- **Hit price on this desktop** (*recounted*; Ryzen AI Max+ 395, 64 MiB L3,
  `cc -O2`): an open-addressed table of 36-byte keys and 114-byte values, a
  multiply hash, one random probe and a 114-byte copy costs 25.2 ns a hit at
  2,000 entries (0.3 MiB), 36.0 at 20,000 (3.3 MiB), 40.8 at 88,000
  (14.6 MiB) and 88.1 at 400,000 (66.3 MiB, past the L3). This machine is not
  a phone and the hash is not SipHash; it is a floor, not an estimate.

### Objections

**O1 · The experiment cannot measure the hit rate it confirms.** Each lab run
starts from `fields.Raven.fork_edit()` (`support_lab.gd:122`), which is
`Output::new(current.volume.clone())` (`rust/voxel-gdext/src/destruction.rs:2255-2264`)
— the same `Arc<Blueprint>`. A table that lives per blueprint is warm from the
second run on: run 0 produced every triangle of every dirty tile in every one
of the 17 states, and run 1 rebuilds the same states. Runs 1–5 therefore hit
on everything, the changed triangles included, and only run 0 behaves like
play (the base itself is meshed once by the actor's `prepare()`,
`tower_storage.gd:86-95` and `fracture.gd:703`, so run 0 starts warm — under
the note's `thread_local!`, only as far as the calling thread's share of it
reaches, O2). The median run is a warm one. By the model the lab will report about
10.6× on the A16 house and 3.6× on the bridge (the `h = 1` ceiling with my
hit price), against the 2.8× and 1.9× a play-like `h` predicts, and a hit
rate near `(h₀ + 5)/6 ≈ 0.96`. "Hit rate below 0.3 refutes" can never fire,
and "at least 0.38" is passed by any working table whatever the real `h`.
The lab's rule is written at `support_lab.gd:119`: "Repeat a warm sequence on
fresh forks". Nothing in today's build carries state across rebuilds, so the
protocol was harmless until now.

**O2 · A `thread_local!` table is the wrong home.** `Helpers::run` spawns its
threads for one call (`parallel.rs:39-49`, `thread::scope` and
`spawn_scoped`) whenever the dirty set holds twelve tiles or more
(`mesh.rs:193-198`). A table local to such a thread is born empty and dies
with it: every fragment rebuilt whole (`child.invalidate_all()`,
`volume.rs:910`) and the first full rebuild get no hits and still pay the
insert. In play the jobs go to a pool of up to four threads
(`destruction.rs:159-164`, `workers.rs:117-124`) woken with `notify_one`
(`workers.rs:183`); with `threaded := true` the default (`fracture.gd:35`),
consecutive strokes of one volume land on whichever thread wakes, so four
tables warm separately. The lab calls `rebuild(false, …)`
(`support_lab.gd:132`), which runs on the calling thread
(`destruction.rs:356-357`) — the one configuration where `thread_local!`
works, and one play does not use. The table has to be shared by the pool and
the helpers (sharded by hash, or behind one mutex), and then it needs a test
under ThreadSanitizer, which the plan does not mention.

**O3 · `Blueprint::identity` is not (source, pitch).** The identity is
`fingerprint`, a hash of surface, positions, UVs and colours
(`archive.rs:26-40`). The template cache adds pitch, margin, adaptive,
compact and the secondary-UV key beside it (`service.rs:166-173`) and passes
`key.hash` as the identity (`:176`). The same mesh at two pitches, or two
meshes differing only in UV2, share an identity; `project_with` reads the
pitch (`source.rs:329`, `:344-354`) and UV2 (`:393`). A table keyed by the
identity alone answers for one with the other's chart. Key it by the
`Arc<SourceMesh>` the table itself holds, plus `pitch.to_bits()` — or by the
template `Key`. A bare pointer is an ABA once `TEMPLATES.clear()` has run at
shutdown (`destruction.rs:38-42`).

**O4 · The commands do not run as written.** On this Linux machine:
`projection_lab.py:42` installs the library as `libvoxel_gdext.dylib` while
Linux loads the `.so` (`rust/demo/voxel.gdextension:6`), and `gallery.py:142-143`
refuses a desktop trace whose platform is not "macOS". Everywhere:
`projection_report.py:55-62` reads `trace.json` for all three devices and for
`film` (`:90-92`), so the Mac-only, no-film matrix of the note fails on a
missing file before printing a number; `:63-64` repeats the platform check.
And nothing prints the hit rate: `_stats_for` copies named keys only
(`support_lab.gd:77-81`) and the reporter knows no such field.

**O5 · The memory cap is compared with the wrong set.** The sixteen MiB are
judged against the eleven castle models, which have uniform vertex colours
(`rust/docs/SURFACE.md:20`) and are not where the memo runs. The house
alone — `upper_room`, four panels, two frame boxes, about 645 m² of exposed
surface by my sum over `town_art.gd:193-243` — is at 0.125 m about 41,000
surface cells and, at two to three triangles a cell, 80,000–120,000
`Source` triangles (*estimate, not counted*). With the experiment's
`[SurfaceSample; 3]` value an entry is 204 bytes and a control byte, 234
bytes at seven eighths load: sixteen MiB hold 71,000, fewer than one full
rebuild, and "clear when exceeded" empties the table during the first
rebuild of a covered house. Kept to the fields `emit` reads (`mesh.rs:378-386`,
114 bytes; 173 bytes an entry with control and load) it holds 97,000. The cap
has to be one byte budget over every source and thread, with an eviction
that keeps most of the table.

**O6 · The hit price is taken low.** A phone has no large L3: a table of
fifteen MiB is in DRAM, and the default hasher is SipHash. The desktop floor
above is 41 ns where a table fits the L3; I put an A16 big core at
200–250 ns and an A55 at more, the S26 Ultra at 130, the Mac at 70. The model
is linear in `m`: at 250 ns the house's ceiling at `h = 1` is 10.6× instead
of 13.3×, and the bridge needs `h ≥ 0.55` for 1.5× instead of 0.49.

**O7 · Where it does not apply.** The gate is `covered`. The district's
curtain walls are one extruded outline each (`citadel.gd:441-453`) and their
trim is a separate child mesh (`joinery.gd:33-45`), so they are probably not
covered — *not checked* — and their strokes gain nothing. The gain belongs
to the multi-shell town art of the house district
(`research/rd01-12-city/README.md:4`). How much of a session's strokes fall
on covered sources is not measured anywhere I found.

**O8 · The gain is worker time.** The main thread still copies five arrays a
slot, builds an `ArrayMesh` and cooks a collider per tile
(`research/rd05-new-math/survey/destruction.md`, hot spot 3: "A16: 11.7 ms an
installation"). A stroke's latency and the frame improve by less than the
rebuild ratio, and the frame's main-thread share is untouched.

**O9 · `outward` is not in the key, and for a split triangle is not a
function of the key.** `face` is computed once from the parent's points
(`mesh.rs:349`) and passed to every piece `split_finishes` emits
(`:355-356`, `:434-474`), whose points are midpoints. Two pieces with equal
points come from one parent, and a piece's vertex set cannot equal a whole
triangle's — the midpoint of two lattice-edge crossings never lies on a
lattice edge — so I found no reachable collision. Twelve key bytes close it
for free.

**O10 · The correctness criterion is right for what it covers, and does not
cover the new risks.** The SHA-256 audit of every timed edit is a strong
check of the seventeen strokes on four models. It does not exercise two
pitches or two UV2 variants of one source (O3), a shared table under helper
threads (O2), or an eviction (O5). The core test the note proposes (memo on
and off, `assert_eq!` after every edit) is not in its command list. A
`HashMap` entry API adds no `unwrap`, `voxel-core` stays without `unsafe`,
and the binding still receives plain data: no rule of `AGENTS.md` is broken
outright; the ThreadSanitizer tests are the one the change should join.

**O11 · A neighbouring idea buys more.** A triangle depends on
`[c − 1, c + 2]³` alone (the note's section A), so a tile could also keep the
emitted triangles of every cell outside the halo and re-emit the rest. That
removes `b` as well (about 238 ns a vertex on the A16, all that is left after
the memo) and works for uncovered sources. It costs a per-cell layout and the
budget accounting; the memo is the cheap half of the same saving.

### Gain estimate

With `b` = the solid's price and my hit price (250 / 70 / 130 ns), from the
same CSV:

| Device, fixture | today | h = 0.5 | h = 0.72 | h = 0.82 | ceiling h = 1 | 1.5× from | 2× from |
|---|---:|---:|---:|---:|---:|---:|---:|
| A16, house | 112.1 ms | 64.0 (1.75×) | 40.5 (2.77×) | 29.8 (3.76×) | 10.6× | 0.40 | 0.57 |
| A16, bridge | 20.3 ms | 14.5 (1.40×) | 10.6 (1.91×) | 8.9 (2.29×) | 3.6× | 0.55 | 0.75 |
| Mac, house | 27.1 ms | 15.6 (1.74×) | 9.8 (2.76×) | 7.2 (3.76×) | 10.8× | 0.40 | 0.58 |
| Mac, bridge | 5.7 ms | 3.9 (1.45×) | 2.8 (2.04×) | 2.3 (2.50×) | 4.2× | 0.53 | 0.71 |
| S26 Ultra, house | 32.7 ms | 20.7 (1.58×) | 14.1 (2.32×) | 11.1 (2.94×) | 5.7× | 0.46 | 0.64 |
| S26 Ultra, bridge | 9.9 ms | 7.3 (1.36×) | 5.4 (1.82×) | 4.6 (2.14×) | 3.2× | 0.58 | 0.78 |

All four fixtures, one edit each, at h = 0.72: A16 139.4 → 58.1 ms (2.40×;
the note: 53.4, 2.61×), Mac 34.3 → 14.0 ms (2.44×). At h = 0.82 the A16
reaches 45.7 ms (3.05×). Tower and solid do not move.

So the house is likely to clear 1.5× in honest play (it needs `h ≥ 0.40`
and my model puts `h` at 0.67–0.85); the bridge is the marginal one
(`h ≥ 0.55`, unmodelled). Inside `c` also sits whatever is not proportional
to vertices (the support flood, extraction); if 10 ms of the house's 112 ms
is such, h = 0.72 gives 2.46× instead of 2.77×. In the lab as proposed the
number will be ten times too large (O1).

### Prior art

- The note's two citations check. From the PDF text (`pdftotext -layout`):
  "They reason that, given one isosurface at a given time step, a high
  probability exists that that isosurface will pass through the same
  neighborhood on the next time step", "…attempts to accelerate isosurface
  extraction by minimizing this bottleneck rather than by exploiting temporal
  coherence in the isosurface", and three times "the T-BON does not utilize
  temporal coherence" (once with "currently"). The paper reuses a search
  structure and says
  "Interpolation and triangle construction times dominate" — no geometry or
  attribute is carried between steps. Michie, Nature 218(5136), 19–22, 1968,
  [doi:10.1038/218019a0](https://doi.org/10.1038/218019a0) is confirmed by
  search; the page itself was not opened.
- The family around it, found by search and not read here: Weigle and Banks,
  *Extracting iso-valued features in 4-dimensional scalar fields*, IEEE
  Visualization 1996; Shen, *Isosurface Extraction in Time-Varying Fields
  Using a Temporal Hierarchical Index Tree*, IEEE Visualization 1998; Shen and
  Johnson, *Sweeping isosurfaces across volumes*, IEEE Visualization 1995.
  All carry the *search* forward between steps, as T-BON's introduction says.
- Nearest in shape that I found: [Spatial hashing for raytraced ambient
  occlusion](https://interlayoflight.wordpress.com/2025/11/23/spatial-hashing-for-raytraced-ambient-occlusion)
  (2025) — ambient occlusion kept in a spatial hash keyed by position and
  normal and reused between frames. A memo keyed by position for a pure local
  function, in rendering. Found by search; not read.
- In the repository: R&D 1.2's corner cache for one tile and R&D 1.3's column
  index, as the note says; the survey's seed names the cross-tile step only
  (`research/rd05-new-math/survey/destruction.md:449-451`).

The narrow claim — no published mesh-to-source projection memo for
destructible voxels — also held against four searches of mine. The principle
is ordinary memoization under temporal coherence; the contribution is an
engineering one, not a method.

### Decisive experiment

1. **A shared table** (O2): one per process, keyed by the blueprint's
   `Arc<SourceMesh>` and pitch bits (O3), sharded by hash, under one byte
   budget; hit and miss counters per edit in `stats()`.
2. **Strokes that do not repeat** (O1): in a throwaway copy of
   `support_lab.gd`, offset the stroke centres of run `i` by
   `i · (0.0137, 0.0291, 0.0113) m` — no multiple of the pitch — so no run
   produces the triangles of another; compare `after` run `i` with `before`
   run `i`. Without a scene change: read run 0 of every process from
   `trace.json` (the cold run) and take the median of the twelve; drop the
   other five.
3. **Where it runs** (O4): on the Mac, whose tooling these scripts are; or in
   a copy of `projection_lab.py`, `gallery.py` and `projection_report.py`
   outside the repository with `.so` and "Linux". On this machine without
   Godot, a `voxel-core` test with a covered multi-shell fixture and
   seventeen distinct cuts, timed with the memo off and on.
4. **The threaded path once** (O2): a `rebuild(true, …)` fork, to see the hit
   rate survive the pool.
5. **Criteria.** Confirms: house and bridge at least 1.5× with a cold-run hit
   rate between 0.4 and 0.9 — a rate of 0.95 or more marks a warm repeat and
   voids the run. Refutes: below 1.2× on both with a hit rate of 0.4 or more,
   or a hit rate below 0.3 on unique strokes.
6. **Correctness.** The mesh audit on every timed edit; `destruction_finish`
   and `destruction_unions`; a new core test with one source at two pitches
   and two UV2 variants, memo on and off, `assert_eq!` after every edit; a
   ThreadSanitizer test of the shared table.

### Verdict

**Rework.** The claim is right — `project_with` is pure in its inputs, the
dirty set leaves most of a tile's triangles unchanged, and the projection is
about 95 % of the house's time — and my recount puts the house at 2.8–3.8×
and the bridge at 1.9–2.3× in play-like conditions. The experiment as
proposed would neither run here nor measure that: it repeats one sequence on
warm forks (O1), in the one threading where a `thread_local!` works and play
does not (O2), under a key that can answer for another pitch (O3).

### Not checked

- Nothing built; no hit price on a phone; the house's triangle count is an
  estimate from the art script, not a count.
- The bridge's strokes were not modelled (thin beams and deck, not a wall).
- Whether the district's walls and joinery are `covered` was read from the
  scene scripts, not asked of `has_covered_faces()`.
- Weigle and Banks 1996, Shen 1998, Shen and Johnson 1995 and the ambient
  occlusion post were found by search and not read.

### Recount scripts

Run with `python3 -I` from the root of the repository (the first reads the
CSV by a path relative to it) and `cc -O2 -o memo_bench memo_bench.c &&
./memo_bench <entries>`. All three were re-run in this form after being
pasted here: the two Python scripts printed the tables above; the C probe
gave 24.9, 40.9 and 89.5 ns where its first run gave 25.2, 40.8 and 88.1.

**The gain table** — medians of the CSV, both hit prices:

```python
import csv, statistics as st, collections
rows = list(csv.DictReader(open('research/rd01-3-surface/measurements.csv')))
by = collections.defaultdict(list)
for r in rows:
    if r['build'] == 'after':                      # build `after` = ba5d020d
        by[(r['device'], r['fixture'])].append(r)
C = {}
for k, v in by.items():
    vv = st.median(float(a['vertices']) for a in v); ee = st.median(float(a['edit_us']) for a in v)
    C[k] = (ee / vv * 1000.0, ee / 1000.0 / 17.0, vv / 17.0)   # ns/vertex, ms/edit, vertices/edit
for tag, m in (("note m", {'A16': 150, 'Mac': 50, 'S26': 100}), ("skeptic m", {'A16': 250, 'Mac': 70, 'S26': 130})):
    print(tag)
    for dev in ('A16', 'Mac', 'S26'):
        b = C[(dev, 'solid')][0]
        for fx in ('house', 'bridge'):
            c, ms, vp = C[(dev, fx)]
            P = c - b
            cells = []
            for h in (0.5, 0.72, 0.82):
                cp = b + m[dev] + (1 - h) * P
                cells.append(f"h={h}: {vp * cp / 1e6:.1f} ms ({ms / (vp * cp / 1e6):.2f}x)")
            need = [(c / g - b - m[dev]) / P for g in (1.5, 2.0)]
            ceil = ms / (vp * (b + m[dev]) / 1e6)
            print(f"  {dev:3} {fx:6}: c={c:.0f} b={b:.0f} P={P:.0f} ns/vertex, {vp:.0f} vertices/edit, {ms:.1f} ms/edit | "
                  + " | ".join(cells) + f" | ceiling h=1: {ceil:.1f}x | 1.5x needs h>={1 - need[0]:.2f}, 2x h>={1 - need[1]:.2f}")
```

**The hit rate `h`** — the wall model of *Recounts*:

```python
import itertools, random
random.seed(7)
TILE = 16

def run(r, half_box=None, w=2.4, outside=0.72, n=300):
    hit = miss = tiles_total = 0
    half = [r, r, r] if half_box is None else half_box
    for _ in range(n):
        c = [random.uniform(40, 120) for _ in range(3)]   # brush centre, cells
        off = random.uniform(0, 1); zoff = random.uniform(0, 1)   # lattice offset of the samples
        changed = set()
        for x in range(int(c[0] - half[0] - 3), int(c[0] + half[0] + 4) + 1):
            for y in range(int(c[1] - half[1] - 3), int(c[1] + half[1] + 4) + 1):
                for z in range(int(c[2] - half[2] - 4), int(c[2] + half[2] + 5) + 1):
                    q = [x + off - c[0], y + off - c[1], z + zoff - c[2]]
                    zc = q[2] + outside                            # z from the outer face; the wall is -w < zc < 0
                    if not (-w < zc < 0):
                        continue                                   # only solid samples change under a Cut
                    if half_box is None:
                        d = sum(v * v for v in q) ** 0.5 - r
                    else:
                        d = max(abs(q[0]) - half[0], abs(q[1]) - half[1], abs(q[2]) - half[2])
                    own = min(-zc, zc + w)                         # distance to the nearer wall face
                    if d < 2.0 and d < own:                        # volume.rs:651
                        changed.add((x, y, z))
        if not changed:
            continue
        first = [min(p[i] for p in changed) for i in range(3)]
        last = [max(p[i] for p in changed) for i in range(3)]
        lo = [(f - 2) // TILE for f in first]; hi = [(l + 1) // TILE for l in last]   # volume.rs:519-530
        for tx, ty, tz in itertools.product(*[range(lo[i], hi[i] + 1) for i in range(3)]):
            tiles_total += 1
            for face_z in (0.0, -w):                               # outer and inner face
                cell_z = int((face_z - outside + c[2]) // 1)       # the cell that holds the face
                if not (tz * TILE <= cell_z < tz * TILE + TILE):
                    continue
                for cx in range(tx * TILE, tx * TILE + TILE):
                    for cy in range(ty * TILE, ty * TILE + TILE):
                        box = itertools.product(range(cx - 1, cx + 3), range(cy - 1, cy + 3), range(cell_z - 1, cell_z + 3))
                        if any(b in changed for b in box):
                            miss += 1
                        else:
                            hit += 1
    return hit, miss, tiles_total / n

for label, r, hb in [("sphere r=3.12 (0.39 m)", 3.12, None), ("sphere r=5.28 (0.66 m)", 5.28, None),
                     ("box half (22.4,3.2,4.4)", None, [22.4, 3.2, 4.4]), ("box half (4.5,3.2,23.2)", None, [4.5, 3.2, 23.2])]:
    hit, miss, tiles = run(r, hb)
    print(f"{label}: dirty tiles/edit {tiles:.2f}; wall-face cells in them: hit {hit}, miss {miss}; h = {hit / (hit + miss):.2f}")
```

**The hit price** — `memo_bench.c`:

```c
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <string.h>
#include <time.h>

typedef struct { uint32_t k[9]; uint8_t v[114]; } Entry;

static inline uint64_t h(const uint32_t *k) {
    uint64_t x = 0x9e3779b97f4a7c15ull;
    for (int i = 0; i < 9; i++) { x ^= k[i]; x *= 0xff51afd7ed558ccdull; x ^= x >> 29; }
    x ^= x >> 32; x *= 0xc4ceb9fe1a85ec53ull; x ^= x >> 29;
    return x;
}

static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + 1e-9 * t.tv_nsec; }

int main(int argc, char **argv) {
    long n = atol(argv[1]);
    long cap = (long)(n * 8 / 7) | 1;               /* slots: seven eighths load */
    Entry *tab = calloc(cap, sizeof(Entry));
    uint32_t *keys = malloc(n * 36);
    srand(1);
    for (long i = 0; i < n * 9; i++) keys[i] = ((uint32_t)rand() << 17) ^ rand();
    for (long i = 0; i < n; i++) {
        uint32_t *k = keys + i * 9; long s = h(k) % cap;
        while (tab[s].v[0]) s = (s + 1) % cap;
        memcpy(tab[s].k, k, 36); memset(tab[s].v, 1, 114);
    }
    volatile uint64_t sink = 0; double best = 1e9;
    for (int rep = 0; rep < 5; rep++) {
        double t0 = now(); uint64_t acc = 0;
        for (long i = 0; i < n; i++) {
            uint32_t *k = keys + i * 9; long s = h(k) % cap;
            while (memcmp(tab[s].k, k, 36) != 0) s = (s + 1) % cap;
            uint8_t out[114]; memcpy(out, tab[s].v, 114); acc += out[0] + out[113];
        }
        double dt = (now() - t0) / n * 1e9; if (dt < best) best = dt; sink += acc;
    }
    printf("entries %ld  table %.1f MiB  %.1f ns per hit (best of 5)\n", n, cap * sizeof(Entry) / 1048576.0, best);
    return (int)(sink == 1);
}
```
