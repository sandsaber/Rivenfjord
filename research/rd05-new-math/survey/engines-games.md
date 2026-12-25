# Engines and games: how commercial destructible voxel worlds pay for themselves

Branch `poc_new_math_formula`, read on 2026-12-25. A web study, read-only:
nothing was built, run or measured — no `cargo`, no Godot, no script of the
repository, and no state-changing git command. Every claim below is one of:

- **quoted** — from a source I opened, with its link;
- **read** — from this repository, with `path`;
- **derived** — arithmetic on quoted or read numbers, shown inline;
- **unverified** — a claim a source repeats but does not measure (marketing,
  a community wiki, a reverse engineering) or that I could not trace to a
  primary author. Each such row says so.

This note is the commercial-games lens of the R&D 5 survey. It does not
repeat the twenty-one techniques of [prior-art](prior-art.md) (T1–T21);
where the two overlap (Teardown's RLE quicksave, the multiplayer command
sync, the occupancy mip pyramid), it links and adds only what that note
does not hold. Search-engine AI summaries were not used as evidence; two of
them invented a GDC 2023 Teardown talk and an SE voxel size that the sources
do not contain, and both were dropped. Paths are from the root of the
repository.

The measured costs this note maps onto, from the opening record
([README](../README.md), Baseline): the demo generator fills a 16³ data
block in 30 µs (16.8 on lanes); the transvoxel regular kernel takes 26 µs a
mesh block; the six transition passes cost 14 µs (no surface), 21 µs (all
faces), 8.7 µs (typical); on K an arrival loads 1 104 data blocks and builds
432 meshes over 6 frames, the worker sits inside tasks 43–60 % of the calm,
loads are ~75 % of the worker's task time, the main thread's worst update
publishes 7.9–9.4 ms; a brush stroke shows in 2 frames. The destruction
records of R&D 1.3 (`research/rd01-3-surface/measurements.csv`: the A16
house edit 112.1 ms at h = 0.72, the bridge 20.3 ms) and the A16 record
(`rust/docs/benchmarks/android-1/README.md`: collider 10.9 ms of a 36 ms
edit job) stand behind the destruction rows.

## Summary

The commercial destructible games that ship on hardware weaker than the
dev machine buy their frame with four moves this codebase has not made:

1. **They refuse to mesh.** Teardown — the most complete CPU-voxel
   destruction shipped — never builds a triangle mesh of the world at all:
   it rasterizes each object's oriented bounding box and DDA-marches the
   voxel grid in the fragment shader, with a mip pyramid for cheap far
   rays. The cost a brush stroke pays is a texture update, not a
   `TransvoxelMesher::build`. This is the one technique that removes the
   26 µs kernel and the 8.7–21 µs transition passes from the frame
   entirely, and it is why Teardown's minimum GPU (GTX 1060-class,
   community-measured) is still far above Rivenfjord's A16 target: the
   work moved to a GPU Rivenfjord does not get to assume.
2. **They fake or defer the far field.** Space Engineers 2 keeps planets on
   a heightmap and adds voxel storages only where the surface leaves 2.5D
   (overhangs, boulders, caves); SE 1 flattened mountain ranges beyond a
   critical distance; Voxel Farm renders far detail from streamed map
   mipmaps and emits geometry only near the camera — and raises the LOD of
   exactly the areas the player modified. 7 Days to Die keeps one flat
   block world but rebuilds no meshes when support collapses: falling
   blocks are entities, not re-meshed geometry.
3. **They price connectivity, then refuse to pay it every frame.** Nobody
   ships continuous structural stress. 7 Days to Die replaces it with a
   scalar ledger (per-block mass and horizontal-support budgets, bedrock
   anchor, local recalculation on edit). Voxel Farm runs a dye flood-fill
   only when something breaks and feeds the physics engine a mesh
   envelope, not voxels; stress/skeleton analysis stayed research, never
   shipped. Teardown skips connectivity for static buildings altogether —
   cut walls stand until gameplay objects (which carry the voxel collision
   the engine rewrote for) become dynamic.
4. **They keep authored matter out of the object count.** Atomontage's
   published numbers are the only hard before/after in this lens: stamping
   2 236 voxel objects into the static terrain took a city's load from
   36.5 to 8 minutes, server memory from 21.8 to ~17 GB, and idle frame
   rate from 5–10 to 60 fps.

The uncomfortable finding for a weak-machine target: the two engines built
around real destruction physics (Teardown, Atomontage) both target desktop
GPUs and server frames, not phones. The engines that do run weak hardware
(7 Days to Die's world, DRG's caves, Landmark/Voxel Farm) get there by
removing either the physics (7DtD), the runtime generation (DRG generates
during a loading sequence), or the geometry (Landmark's far field). No
source in this lens gives an ms-per-remesh or a voxel-streaming budget on a
phone; that gap, already named in [prior-art](prior-art.md#gaps) item 8,
stands.

## Techniques

| # | Technique | Source | What it buys (the source's numbers) | Conditions and cost | Mapping onto Rivenfjord |
|---|---|---|---|---|---|
| E1 | No meshing: rasterize each object's OBB, trace voxels in-shader with a modified DDA; back faces only so the camera can clip in | Community reverse engineering of the shipped game, [Teardown Teardown](https://juandiegomontoya.github.io/teardown_breakdown.html); the author's own posts ([From screen space to voxel space](https://blog.voxagon.se/2018/10/17/from-screen-space-to-voxel-space.html)) are the pre-Teardown form | The world never holds a mesh to rebuild, upload or cull. The reverse engineering captures the shipped renderer at 2560×1440 max settings; no FPS or profiling numbers — the author says he did not profile. Destruction's render cost is a texture update plus the ray budget | OpenGL 3.3, no compute, no hardware RT (quoted). Per pixel per frame, derived from the same page: 2 ambient rays + 1 sun ray + 1 ray per light volume + reflections + volumetric steps. World volume 1252×128×1252 texels, 8 voxels (2×2×2) per byte — a 2504×256×2504 grid, "over 200 MB"; **unverified** (API observation, not confirmed by Tuxedo Labs) | Removes, not reduces: the 26 µs regular kernel, the 8.7–21 µs transition passes and every mesh upload of the worst 7.9–9.4 ms publication update would not exist. The price is a per-pixel ray budget on the GPU — on the A16, whose frame is already GPU-bound (43–48 ms of GPU at `medium`, `rust/docs/benchmarks/android-1/README.md`), this trade loses. Not a candidate; a boundary marker. |
| E2 | Mip pyramid over the voxel world; far rays sample coarse mips only (super-sparse tracing: ~5 fixed steps, then doubling steps at mip 1, then mip 2) | [Teardown Teardown](https://juandiegomontoya.github.io/teardown_breakdown.html), shadow/ray functions; kinship to the pre-Teardown bit pyramid of [From screen space to voxel space](https://blog.voxagon.se/2018/10/17/from-screen-space-to-voxel-space.html) ("256 + 32 + 4 = 292 Mb" instead of 2 GB, already T10 of [prior-art](prior-art.md)) | The ambient function "only samples the least cache-friendly level up to eight times" (quoted); coarse mips cut both bandwidth and traversal | GPU, binary occupancy; the shipped mips are "a dense octree" per model texture (quoted). Cost: maintaining mips when voxels change — how Teardown updates them on a cut is not published; the reverse engineering could not observe it | The CPU analogue over a gathered 16³ block (sign words, min/max per row) is already hypothesis silicon-sign-words-skip; this row adds the shipped-game proof that coarse-level early-outs are what a real product leans on, and nothing more. |
| E3 | 10 cm voxels as the single world resolution; objects keep their own voxel grids and are rasterized into the world texture | [Teardown design notes](https://blog.voxagon.se/2020/11/05/teardown-design-notes.html) (level size limited by a 3D-texture cap on AMD: the Frustrum chase "had to restrict it to 400 meters"); 10 cm from the community wiki and a [third-party analysis](https://qub.it/blog) — **unverified by Tuxedo Labs** | One resolution everywhere: no LOD seams to stitch, so no transition passes, no cross-LOD remesh cascade | The price is the level size: worlds of "roughly half a billion voxels" ([Teardown quicksave](https://blog.voxagon.se/2020/11/18/teardown-quicksave.html)), levels so small the designer felt the cap. Teardown streams nothing — the whole level is resident | Rivenfjord's variable LOD exists to stream farther than one resolution allows. Teardown's answer — cut the world until one resolution fits — is the opposite trade and the reason its destruction is cheap: one stroke remeshes one resolution, never the LOD cascade. Quantifies what the transition passes buy: the demo pays 8.7–21 µs a block to stream what Teardown refuses to reach. |
| E4 | Destruction without structural integrity for static matter: subtraction only; gameplay objects (planks, vehicles, furniture) are voxel volumes with their own dynamics | 80.lv interview: objects "represented and modeled as voxel volumes on a regular grid", collision detection "rewritten for voxels", early access spent on "SIMD and multithreading" ([80.lv](https://80.lv/articles/teardown-developer-breaks-down-multiplayer-and-voxel-destruction-tech)); Game Developer interview: "The destruction came first" ([gamedeveloper.com](https://www.gamedeveloper.com/design/combining-bombastic-heists-with-a-fully-destructible-voxel-world-in-i-teardown-i-)). That static walls get no support sim: consistent with the design notes (only rock and ground are unbreakable) and player-visible, but I found no primary statement — **unverified as a claim, verified as behaviour** | Connectivity and stress cost nothing because they do not run. A cut in a wall remeshes (in Teardown's case re-rasterizes) only the cut; nothing else is re-examined | Cuts do not topple buildings; the heist design is built around that freedom (design notes). The dynamic objects that do simulate pay real collision cost, which the SIMD/MT pass addressed | The falsifiable half of Rivenfjord's destruction: today a stroke pays the support flood and fragment extraction (`rust/voxel-core/src/destruction/support.rs`). Teardown's shipped answer says the flood can be gameplay-scoped — only pieces the game makes dynamic need it. See Idea 5. |
| E5 | Detached matter stays voxel: voxel data is the physics representation, a mesh envelope is extracted only for the solver, and is re-contoured when further cuts land | [Voxel Farm, Voxel Physics](https://procworld.blogspot.com/2013/12/voxel-physics.html): "You can think of it as a flood-fill. Imagine you drop some dye in a few places you know they are supported"; "There is a mesh envelope that is fed to the physics solver"; shooting a tumbling body "re-contours to obtain a new mesh" | Fragments keep materials and interiors (mass from voxel densities "trivial"), and the solver never sees voxels — it sees one mesh per fragment | Demo at 30 cm voxels on an i5 + ATI 4770 (quoted); no timings, no counts. Mass conservation "violated" (the author's joke, quoted) — fragments lose or gain material at detachment | Opposite of E4 for the fragment path: Rivenfjord's tiles already keep voxel data, but the collider path cooks triangles per tile (the A16 edit's collider is 10.9 of 36 ms, `rust/docs/benchmarks/android-1/README.md`). Voxel Farm's envelope is rebuilt per edit, not per body — the same amortization destruction-projection-memo asks of `SourceMesh::project_with`. |
| E6 | Support as a scalar ledger, not a flood: per-block mass and horizontal-support budgets, bedrock as unconditional anchor, recalculation on the edit only | [7 Days to Die wiki, Structural Integrity](https://7daystodie.wiki.gg/wiki/Structural_Integrity): wood block horizontal support 40 at mass 5 (9 wood on one post falls), concrete 120 at mass 10; "all now-unstable blocks will immediately collapse and fall to the ground"; a vertically supported column "can hold an unlimited number and mass of blocks" | O(edited region) bookkeeping instead of whole-structure search; known, explainable collapses (the wiki documents the exact arithmetic players use) | No stress, no torque, no cantilever physics: support spreads by face budgets only; horizontal-only propagation produces collapses players argue about (official-forum threads). Falling blocks are entities that take fall damage — not rigid debris with colliders — so a collapse buys **no remesh and no collider cook at all** | The cheapest known collapse that ships on 2013-era consoles and laptops. Against Rivenfjord's flood-based support: the ledger's per-edit cost is bounded by the edited column's neighbourhood, not by structure size. See Idea 4. |
| E7 | Stamp authored content into the static volume; keep only fine detail and moving parts as objects; simulate object physics only within an activity radius | [Atomontage, A City Made From a Single Image](https://www.atomontage.com/news/a-city-made-from-a-single-image): 2 236 objects → stamped: load 36.5 → 8 min, server memory 21.8 → ~17 GB, idle server fps 5–10 → 60; "Only the objects near a person walking around are active, and the rest wait" (quoted) | The only published before/after of this lens, and it is large: 4.6× load, ~22 % memory, 6–12× idle frame rate | Server-side numbers (their platform); the client-side cost of stamping (one big static volume vs many small) is not given. Objects kept: elevators, doors — things that move or carry state | Rivenfjord's demo is already mostly-stamped terrain, but its destructible actors are per-tile bodies with per-tile colliders (`rust/demo/addons/rivenfjord/fracture_tiles.gd`). The Atomontage numbers price the direction: fewer independent voxel objects, more shared static volume, activity-culled dynamics. |
| E8 | Content as text recipes baked to voxels, not stored voxels | [Atomontage](https://www.atomontage.com/news/a-city-made-from-a-single-image): a villa plot is "146 KB of text for 6,763 shapes"; its baked voxel files "total 40.7 MB. That is about 280 times smaller as plain text, and about 900 times once the text is zipped" | Streams/archives content ~900× smaller than baked voxels; edits and regenerates at any resolution ("re-bake … into higher-resolution objects") | Bake step needed; deterministic baking required so every client regenerates identical matter (their engine's job, not measured here) | A transport analogue of Teardown's command-sync (T21 of [prior-art](prior-art.md)) for *content* instead of *edits*: if Rivenfjord's fortress citadel shipped as a recipe, saves and replication carry text and the receiver bakes. Costs a deterministic bake — the same bit-identical generator discipline the repo already holds (parity goldens). |
| E9 | Heightmap base + sparse voxel patches where 2.5D breaks: overhangs, boulders, caves as small voxel storages subtracted/added onto a planetary heightmap | [Marek Rosa, SE2 VS2 planets](https://blog.marekrosa.org/2025/12/space-engineers-2-alpha-vs2-planets-survival-foundations-live-now): SE1 was limited to "pyramid-shaped hills" by a heightmap; VRAGE3 "still utilize[s] a planetary heightmap" and spawns "small voxel storages of overhangs and boulders"; caves are Houdini meshes "voxelized inside our own VRAGE3 Editor" and subtracted; "Destruction LODs" listed with no detail (**unverified**) | The dominant storage and generation cost of a planet stays 2D; 3D voxels are spent only where the silhouette needs them | Splitting content across representations costs seams: the heightmap and patch storages must agree where they meet (the post does not say how). No performance numbers in the post | The Fjord generator is already a 2.5D field with a band; today every 16³ block in bounds materializes anyway. E9 legitimizes *not materializing* the constant part — the same direction as field-separable-column-memo's constant fill, taken one step further (no storage at all). See Idea 1. |
| E10 | Cheap far field: flatten mountains beyond a critical distance; far detail as streamed map mipmaps + real-time normal maps, geometry near the camera only; LOD raised where the player modified | SE1: "mountain ranges goes flat once you hit a critical distance from the planet" ([Planets! Because you wanted them](https://blog.marekrosa.org/2015/11/planets-because-you-wanted-them_12)); Voxel Farm moon system: fragment colour computed per scale and blended by distance, normal maps "generated in real-time from the procedural definition", biome maps streamed as mipmaps "in and out of GPU as the viewer position changes", and the "adaptive scene manager will increase the LOD for any areas with modifications deemed important" ([Procedural World](http://procworld.blogspot.com/), moon post) | Geometry exists only within the near ring; everything else is texels. Voxel Farm: a 1 500 km-radius moon planned at 30 000 000 km² with ~300 000 biome patches carried analytically, "not keep track of these individually" | Texel detail cannot be destructed; the seam between texel-land and voxel-land moves with the camera. Voxel Farm admits its blog features "may only be feasible in a single player, or small scale multiplayer game" | Directly attacks `meshes_built` = 432 and the 7.9–9.4 ms publication update: an arrival's far LODs (LOD2/3 rings in the demo's five-level terrain) could be one heightmap surface each instead of hundreds of mesh blocks. See Idea 2. |
| E11 | Generation behind a load screen: the whole cave exists before the player lands | [Ghost Ship, Below Decks](https://store.steampowered.com/news/app/548430/view/4593196713081471258): rooms "like pearls on a string" (100+ hand-made templates) + tunnels carved from a "start cell" toward connection nodes on a voxel grid; generation runs during the drop-pod sequence, seed fixed at mission select | No in-game arrival burst at all: the K arrival's 1 104 loads and 6-frame calm are replaced by a one-time load the player accepts as a loading screen | Missions are small and closed (one cave, a few hundred metres); traversal, not open world. No numbers published for grid size, remesh cost or hardware; DRG's meshing/destruction internals are **not public** — I found no chunk size, no ms, no LOD distances | Rivenfjord's promise is a streamed open coast, so E11 cannot ship as-is. What transfers: shape generation to be *front-loaded* — a teleport on K (792 loads) is exactly a DRG drop, and nothing in the engine forbids spending 1–2 s of loading to hand the update a warm world. See Idea 3's cheaper cousin; also validates the probe's teleport phase as the burst worth optimizing first. |
| E12 | Marching cubes "quick polygonization" for a fully deformable planet; the whole terrain system rewritten from scratch during Early Access | Game Developer interview with the Astroneer devs: "We use one called marching cubes, it's very very common… to do this kind of quick polygonization" ([gamedeveloper.com](https://www.gamedeveloper.com/design/what-i-astroneer-i-s-devs-learned-while-leaving-early-access)); dev log 032: "entire terrain system was remade from the bottom to top" (Oct 2018) | Shipped deformable planets on UE4 on consoles; the rewrite is the cost of the choice | No numbers in the interview on chunk sizes or remesh cost. Rewrite risk is the finding: terrain architecture is cheap to change early and expensive late | Context, not a technique: Rivenfjord's transvoxel choice (smooth SDF) is Astroneer's class of solution, and its rewrite story is a warning about changing the data pipeline mid-production. |
| E13 | Dual contouring + "unlimited LOD" for planet-scale player construction | [Dual Universe press release](https://www.gamespress.com/Dual-Universe-Establishes-New-Grounds-for-Voxel-Based-Constructi-26435) ("unlimited LOD technology… 64-bit planetary engine"); community wiki states dual contouring ([dualuniverse.fandom.com](https://dualuniverse.fandom.com/wiki/Dual_Universe)) | Claimed seamless planet-to-megstructure scaling | Press-release language; **unverified** — no number, no condition, no independent measurement. Novaquark's original devblogs have aged off the index | Nothing usable. Listed so the programme knows the claim exists and that no public evidence was found behind it. |
| E14 | Lock-free task manager, data parallelism, substepped parallel physics (Temporal Gauss-Seidel) in the successor engine | Gustafsson, [Year summary 2024](https://blog.voxagon.se/2024/12/29/year-summary.html): task manager rewritten "to use atomics and lock-less programming… (instead of relying on operating system primitives, such as mutexes and condition variables)"; the Teardown engine "is based around data parallelism"; physics uses "substepping instead of solver iteration" with "a parallel solver that can solve large piles of objects on multiple threads" | The successor engine to a shipped 2020 title chooses, with a team and years: fine-grained data-parallel CPU work and a hand-written solver — not GPU compute, not an off-the-shelf physics engine | No numbers (a summary post). Lock-free "is hard, and you never really know if you got it right" (his words) | The worker-gap question K leaves open (in tasks 43–60 % of the calm; what happens outside is unmeasured) is exactly what a lock-free runner targets. Rivenfjord's `ThreadedTaskRunner` is mutex/condvar-based (`rust/voxel-core/src/tasks/`). See Idea 3. |
| E15 | Deterministic command-based destruction sync; destruction logic in fixed-point integer math; state sync ~1 Mbit/client; scene files 30–50 MB | Already collected as T21 of [prior-art](prior-art.md) from [Teardown Multiplayer](https://blog.voxagon.se/2026/03/13/teardown-multiplayer.html) and [80.lv](https://80.lv/articles/teardown-developer-breaks-down-multiplayer-and-voxel-destruction-tech) (2026); the 80.lv piece adds: join-in-progress is disabled "when there have been a lot of changes; it would take forever to join" | Multiplayer destruction without shipping voxel bytes | Every client must apply commands in the same order with identical math; a long replay delays join | Not re-collected. The Rivenfjord analogue (`rust/voxel-core/src/terrain/replication.rs` sends whole edited blocks) is upstream of this choice: commands would replace the block frames for brush strokes whose brush is deterministic. |

## Notes per engine

### Teardown (Tuxedo Labs) — the deepest public record

Data and resolution. One 8-bit material byte per voxel, palette shared per
object, packed "in a texture that is 256 in width and number of materials
in height" ([The Spraycan](https://blog.voxagon.se/2020/12/03/spraycan.html)).
The world texture observed by the reverse engineering is 1252×128×1252
texels of 8 packed voxels — 2504×256×2504 voxels at 10 cm, "over 200
megabytes"; per-object 3D textures carry the detail and index palette rows
([Teardown Teardown](https://juandiegomontoya.github.io/teardown_breakdown.html)).
Both the 10 cm size and the texture layout are **community observations**;
Tuxedo Labs' own posts give the level scale instead: "roughly half a
billion voxels" per larger level, quicksave RLE-compressed to "around
80 Mb" ([Teardown quicksave](https://blog.voxagon.se/2020/11/18/teardown-quicksave.html)).

Streaming and LOD. There is none: the whole level is resident; the engine
streams nothing and keeps one resolution, and level size is capped by a 3D
texture limit that "had to restrict it to 400 meters" on AMD cards (design
notes). The distance trick is in the renderer, not the world: super-sparse
mip tracing for ambient, sparse adaptive-mip rays for lights and
reflections (reverse engineering).

Destruction and physics. Cuts carve the grid; there is no structural
stress or support flood for static buildings (behaviour; claim unverified).
Gameplay objects are voxel volumes with their own transform; their
collision "was rewritten for voxels" and optimized with SIMD and
multithreading through early access; Saber optimized the console ports
further ([80.lv](https://80.lv/articles/teardown-developer-breaks-down-multiplayer-and-voxel-destruction-tech)).
Lighting is raytraced in voxel space; the interview is explicit that the
shipped renderer has "no true global illumination (light doesn't bounce)"
— rays serve AO, soft shadows and specular occlusion. The 2024 successor
engine replaces dense grids with 8³ sparse chunks tracked by a 3D bitmap
("updates are fast, most algorithms can be implemented more efficiently"),
replaces the shadow volume with hardware raytracing (intersection
shaders, "still no triangles!"), and moves physics to substepping with a
parallel solver ([Year summary 2024](https://blog.voxagon.se/2024/12/29/year-summary.html)).
The GPC 2025 talk "Raytracing Voxels in Teardown and Beyond" is announced
as covering "an unconventional raytracing technique that runs well on
older GPUs without dedicated raytracing hardware"
([GPC archive](https://graphicsprogrammingconference.com/archive/2025)) —
the video transcript was not available to me; cite as description-only.

Hardware. Official minimum is a quad-core CPU and GTX 1060-class GPU per
the game's site as echoed by press and community; community reports of
GTX 750 Ti and iGPU struggles exist. All **unverified** (store pages and
forums, no measurement). The design-relevant fact is the shape of the
spec: Teardown does not target integrated graphics or phones, and its
cheap destruction is bought with a GPU budget Rivenfjord's A16 cannot pay
(A16 GPU already saturated at `medium`, `rust/docs/benchmarks/android-1/README.md`).

What was not found: any ms figure for a cut's texture update, any voxel
count destroyed per event, any CPU profile. Six of Gustafsson's posts and
three interviews give none (confirmed while reading them).

### Space Engineers / VRAGE (Keen Software House)

Data and resolution. Fully deformable planets up to 120 km diameter;
"mountain ranges goes flat once you hit a critical distance from the
planet"; planets require DirectX 11 — the feature shipped by raising the
hardware floor ([Planets! Because you wanted them](https://blog.marekrosa.org/2015/11/planets-because-you-wanted-them_12)).
No voxel size or LOD-ring distances are published in the posts I could
open; the optimization posts that might hold them (2015–2016 planet
optimizations) were not retrievable (HTTP 403 / 404 on two mirrors).

Destruction. Voxel terrain does not simulate support: cut asteroid pieces
do not fall. Grids (ships/stations) do: a station is "static only when
touching the voxel… When you cut some parts of the station away it will
become a dynamic object and could break apart" (planets post) — i.e.
connectivity exists only as a contact-to-voxel test on block grids, and
detachment hands the piece to Havok as a rigid body.

VRAGE3 / SE2 (2025). Planets stay heightmap-based with "small voxel
storages of overhangs and boulders" spawned on top; caves are authored
Houdini meshes voxelized and subtracted; small rocks are deliberately "not
voxelized, which allows them to fracture into multiple pieces when
destroyed"; "destruction LODs" are named with no detail
([SE2 VS2 post](https://blog.marekrosa.org/2025/12/space-engineers-2-alpha-vs2-planets-survival-foundations-live-now)).
The design pattern worth stealing is the last one: **deformable matter is
voxel only where destruction must resculpt it; everything else stays
cheap geometry.**

### 7 Days to Die (The Fun Pimps)

Data and resolution. One flat block world (1 m blocks), chunks streamed
around players; no published chunk-dimension or meshing numbers were
found — the wiki pages I could open do not carry them, and The Fun Pimps
have no public tech talks I could locate.

Collapse. The shipped structural-integrity system is a scalar ledger
(E6): three stats per block (mass, vertical support yes/no, horizontal
support budget), bedrock as an unconditional anchor, recalculation
triggered by placement or destruction of a block, and unsupported series
that "immediately collapse and fall to the ground" as falling entities
([wiki](https://7daystodie.wiki.gg/wiki/Structural_Integrity)). No remesh,
no collider, no rigid body — the collapse is gameplay state, not geometry
work. Its documented pathologies (collapses at the wrong block, chunk-
boundary inconsistencies in community reports) are the price of the
cheapness.

What it buys for Rivenfjord: a collapse whose cost is O(edited
neighbourhood) bookkeeping on the CPU, independent of structure height —
against the flood-based support whose cost grows with the disconnected
part (R&D 1.3's house edit pays 112.1 ms at h = 0.72,
`research/rd01-3-surface/measurements.csv`).

### Deep Rock Galactic (Ghost Ship Games)

Caves are generated at mission start from a seed: 100+ hand-made room
templates placed "like pearls on a string", tunnels carved from a "start
cell" walking toward connection nodes, on a voxel grid, finished during
the drop-pod sequence before the player lands ([Below Decks](https://store.steampowered.com/news/app/548430/view/4593196713081471258)).
Destruction is digging: removed voxels, remeshed locally. I found **no
published numbers** on grid resolution, chunk size, remesh cost, LOD
distances or hardware; the developers' public material is design-side
(room templates, mission seeds). What the record supports is the
scheduling claim E11: generation placed behind an accepted loading
sequence instead of streamed into frames.

### Atomontage (Tomas Slavkovsky)

The current platform ("Virtual Matter") publishes the only hard A/B of
this lens: stamping a 685 m city from 2 236 voxel objects into the static
terrain at 32 voxels/m took world load from 36.5 min to 8 min, server
memory from 21.8 GB to ~17 GB, idle server frame rate from 5–10 fps to 60
([A City Made From a Single Image](https://www.atomontage.com/news/a-city-made-from-a-single-image)).
Resolution ladder: 32 voxels/m base (~3 cm), 64 and 128 for detail.
Elevators shrank "from 2,765 to 1,201" objects by becoming data. Physics
plan: "Only the objects near a person walking around are active, and the
rest wait until someone comes close" (stated as ongoing work, not
measured). The earlier engine's claim that a typical voxel packs to "less
than 1 bit in memory" appears only in a video description —
**marketing, unverified**. The 2016–2019 devblogs with desktop numbers
were not reachable in this pass.

### Voxel Farm / Landmark / EverQuest Next (Miguel Cepero)

Physics: the dye flood-fill runs on destruction, not continuously;
fragments keep voxels and feed the solver "a mesh envelope"; re-contour on
later cuts; demo at 30 cm voxels on an i5 + ATI 4770 ([Voxel Physics](https://procworld.blogspot.com/2013/12/voxel-physics.html)).
Stress/skeleton analysis (thinning to a topology graph, per-link stress)
was proposed and researched at reduced resolution and **never shipped** —
"too early to tell" ([Appetite for Destruction](https://procworld.blogspot.com/2014/08/appetite-for-destruction.html)).
Far field: three-scale system — procedural texel detail at range, geometry
near camera, biome maps streamed as GPU mipmaps; and the adaptive scene
manager "will increase the LOD for any areas with modifications deemed
important by the application" (moon post on [Procedural World](http://procworld.blogspot.com/)).
That last sentence is a small, shipped answer to a problem Rivenfjord
has not stated yet: edits change the field statistics of a region, so the
LOD choice should not be purely distance-based.

Landmark/EQN context: Daybreak used a modified VoxelFarm; the fork's
inability to take upstream improvements is named in the cancellation
coverage ([EQ2Wire](https://eq2wire.com/2017/01/05/closing-the-book-on-everquest-next-and-landmark)).
Lesson: engine forks age.

### Trove and PixARK

No public technical material was found for either — no chunk sizes, no
meshing details, no numbers from the developers. (Trove is described in
retail and player-facing sources only; PixARK ships UE4 voxel terrain via
a dev kit with no published internals.) I state the absence rather than
guess.

### Others checked, thin or out of lens

- **Astroneer** (E12) — marching cubes on UE4; a full terrain rewrite
  during Early Access; no numbers.
- **Dual Universe** (E13) — dual contouring + "unlimited LOD" claims,
  press level only.
- **Red Faction: Guerrilla** — destruction of pre-fractured meshes and
  terrain that does not deform; mesh-cutting, not a voxel engine; excluded
  after a source check showed no voxel layout to learn from.
- **Noita** — 2D falling-sand, outside the 3D voxel lens; its GDC talk was
  not fetched (budget), and its cell model does not map onto block tasks.
- **FortressCraft / Planet Explorers / Boundless / StarMade** — no
  reachable primary technical material in this pass; not claimed either
  way.

## Ideas to test

At most five, each with the smallest experiment that would decide it
against the measured costs. None was prototyped; all respect the repo
rules (no `unsafe`, logic in `voxel-core`).

1. **Never materialize the constant band (E9 taken to storage).**
   `Fjord::generate_block` already knows, from its footprint heights
   before sampling, which blocks lie wholly above or below the band.
   Return the uniform fill through the existing whole-channel path (or skip
   allocation, if the streaming contract allows absent blocks) when the
   f64 comparison proves the block constant, exactly as the screening of
   field-separable-column-memo demands. Smallest experiment: one arm in
   `generator_bench` + one oracle run comparing every voxel against today's
   output at Bit16; read `generators/fjord_16` and one K arrival's
   `blocks_loaded`/`load_usec`. Decides: whether the 327 clearable blocks
   of the screening's model become 0-cost loads, cutting the 68–78 % share
   loads take of the worker's task time. Kills the idea if the check
   (block posting, neighbours, colliders) requires materialized blocks.
2. **A heightmap far ring (E10).** The Fjord computes column heights
   anyway; the demo's `low` profile caps the view distance. Render LOD3
   (the coarsest ring) as one heightfield surface from the existing column
   function, keep voxels for LOD0–2. Smallest experiment: a Godot-side
   probe (no engine change) that draws the heightfield for the ring the
   terrain would stream, and subtracts the ring's share from a probe
   arrival's 432 `meshes_built` and the 7.9–9.4 ms worst publication
   update; the seam test is a walk across the boundary comparing mesh
   silhouettes against the heightfield. Decides whether the far ring's
   blocks (the screening's count: most of an arrival) leave the frame.
3. **Instrument the outside-of-task time, then try a lock-free runner
   (E14).** K's worker is inside tasks only 43.1–59.8 % of the arrival
   calm and the four counters do not say why. Smallest experiment: two
   counters in `ThreadedTaskRunner` (time parked on the condvar, time in
   the dispatch loop) printed on the PROBE line — pure metric, no
   behaviour change; three runs on K. If the gap is park/wait, a lock-free
   or batched-park runner is worth building; if the gap is CPU starvation
   (the scope's one CPU), no runner change can help and E14 dies for K.
   Decides the biggest open question in [README](../README.md) (What
   failed) for the cost of one metric commit.
4. **Scalar support ledger with falling pseudo-bodies (E6).** In the
   destruction add-on only: when a cut severs a group smaller than a
   threshold, record the group's cells as detached state and emit pooled
   falling entities, skipping fragment meshing and collider cooking until
   landing; keep the flood for large groups. Smallest experiment: the
   support lab (`rust/demo/tools/support_lab.gd`) on the R&D 1.3 house and
   bridge with the threshold at its smallest useful value, reading
   edit-to-mesh and edit-to-collider times against
   `research/rd01-3-surface/measurements.csv` and the A16's 10.9 ms
   collider figure. Constraint from the repo: sample accounting must stay
   exact — the experiment dies if a "fell as an entity" group cannot be
   reconciled with the cut ledger.
5. **Debris substitution for small fragments (E4).** The sibling of Idea 4
   on the fragment path: below a voxel-count threshold, a detached piece
   becomes cosmetic pooled debris (the demo already has
   `fracture_effects.gd`), never a remeshed tile. Smallest experiment:
   same lab, count remeshed tiles and collider cooks per stroke before and
   after; the decision number is the A16 edit workload's collider share
   (10.9 of 36 ms). Same accounting constraint as Idea 4; both ideas
   should be tested in one pass, since they share the threshold and the
   ledger.

Explicitly rejected from this lens: adopting Teardown's no-mesh rendering
(E1) — it is the right architecture for a desktop-GPU product and the
wrong one for K and the A16; and any "unlimited LOD" claim (E13) without
evidence.

## Sources

Primary (authors of the engines):

- Dennis Gustafsson, Voxagon blog: [From screen space to voxel space](https://blog.voxagon.se/2018/10/17/from-screen-space-to-voxel-space.html) (2018), [The Spraycan](https://blog.voxagon.se/2020/12/03/spraycan.html) (2020), [Teardown quicksave](https://blog.voxagon.se/2020/11/18/teardown-quicksave.html) (2020), [Teardown design notes](https://blog.voxagon.se/2020/11/05/teardown-design-notes.html) (2020), [Streaming containers](https://blog.voxagon.se/2023/06/01/streaming-containers.html) (2023), [Year summary 2024](https://blog.voxagon.se/2024/12/29/year-summary.html), [Teardown Multiplayer](https://blog.voxagon.se/2026/03/13/teardown-multiplayer.html) (2026)
- [GPC 2025 archive — "Raytracing Voxels in Teardown and Beyond"](https://graphicsprogrammingconference.com/archive/2025) (description only; video not transcribed here)
- [80.lv — Teardown Developer Breaks Down Multiplayer and Voxel Destruction Tech](https://80.lv/articles/teardown-developer-breaks-down-multiplayer-and-voxel-destruction-tech)
- Bryant Francis, [Game Developer — Combining bombastic heists with a fully destructible voxel world in Teardown](https://www.gamedeveloper.com/design/combining-bombastic-heists-with-a-fully-destructible-voxel-world-in-i-teardown-i-)
- Marek Rosa (Keen Software House): [Planets! Because you wanted them](https://blog.marekrosa.org/2015/11/planets-because-you-wanted-them_12) (2015), [SE2 VS2 — Planets & Survival Foundations](https://blog.marekrosa.org/2025/12/space-engineers-2-alpha-vs2-planets-survival-foundations-live-now) (2025)
- Miguel Cepero, Procedural World (Voxel Farm): [Voxel Physics](https://procworld.blogspot.com/2013/12/voxel-physics.html) (2013), [Appetite for Destruction](https://procworld.blogspot.com/2014/08/appetite-for-destruction.html) (2014), the moon-making system post on the [blog index](http://procworld.blogspot.com/)
- Ghost Ship Games, [Below Decks: Cave generation in Deep Rock Galactic](https://store.steampowered.com/news/app/548430/view/4593196713081471258)
- Atomontage, [A City Made From a Single Image](https://www.atomontage.com/news/a-city-made-from-a-single-image) (2026)
- Game Developer, [What Astroneer's devs learned while leaving Early Access](https://www.gamedeveloper.com/design/what-i-astroneer-i-s-devs-learned-while-leaving-early-access)

Community / secondary (used as such, flagged in place):

- Juan Diego Montoya, [Teardown Teardown](https://juandiegomontoya.github.io/teardown_breakdown.html) — renderer reverse engineering; API-observation only
- [7 Days to Die wiki — Structural Integrity](https://7daystodie.wiki.gg/wiki/Structural_Integrity) — game-data mechanics
- Teardown voxel size 10 cm: community wiki and [qub.it analysis](https://qub.it/blog) — unverified by Tuxedo Labs
- [EQ2Wire — Closing the Book on EverQuest Next and Landmark](https://eq2wire.com/2017/01/05/closing-the-book-on-everquest-next-and-landmark)
- [GamesPress — Dual Universe press release](https://www.gamespress.com/Dual-Universe-Establishes-New-Grounds-for-Voxel-Based-Constructi-26435), [Dual Universe wiki](https://dualuniverse.fandom.com/wiki/Dual_Universe) — claims only
- Teardown hardware: store/press echoes of the official minimum spec — unverified
- Atomontage "<1 bit per voxel" video description — marketing, unverified

Not found (searched, absent): Trove and PixARK developer-side technical
detail; DRG meshing/destruction numbers; SE planet voxel sizes and LOD
distances (the 2015–2016 optimization posts were unreachable: 403/404 on
two mirrors); any phone-class streaming or remesh budget in this lens.
