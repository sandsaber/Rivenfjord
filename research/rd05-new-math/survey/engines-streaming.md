# Web study: how engines organise streaming, meshing and destruction work across frames

Written 2026-12-25 for R&D 5 (`poc_new_math_formula`). Read-only: nothing was
built, run or measured — no `cargo`, no Godot, no script of the repository.
Sources were read as text: slide PDFs downloaded to a scratch directory
outside the repository and converted with `pdftotext -layout` (or read page by
page where the text layer was empty), documentation and blog pages pulled and
read in full, one source file read from a public GitHub mirror. Where a claim
could not be traced to a text source, this note says so plainly.

Every number below is one of:

- **quoted** — from a source, with its link;
- **read** — from the repository's committed records, cited as such;
- **derived** — arithmetic on quoted or read numbers, with the arithmetic shown.

This note does not repeat the twenty-one techniques of
[prior-art.md](prior-art.md) (T1–T21), nor the per-game techniques of the two
sibling web studies written the same day —
[engines-compression.md](engines-compression.md) (field representation) and
[engines-games.md](engines-games.md) (per-game rendering/destruction/storage
strategies; its E14 already covers Gustafsson's 2024 lock-free task manager).
The lens here is different: **who decides which piece of work runs on which
frame, and how a player is kept waiting less while the work catches up.**
Prior-art's one scheduling entry (Brixelizer's incremental update, T18) is
GPU-only; everything below is CPU-side frame organisation, which no earlier
note in this directory covers.

The measured costs it maps onto (from the R&D 5 opening record,
[README](../README.md) Baseline and Round 1):

- one 16³ data block filled by the generator: **30 µs** (SIMD prototype
  **16.8**); the transvoxel regular kernel **26 µs** a mesh block; the six
  transition passes **13.94 µs** on a block with no surface, **21 µs** across
  all faces, **8.7 µs** typical;
- on K (one CPU, `--max-fps 60`): the arrival loads **1 104** data blocks and
  builds **432** meshes over **6** frames; the pool's one thread is inside
  tasks **43.1–59.8 %** of the arrival's calm; loads are **68–78 %** of the
  worker's task time; the main thread's worst update publishes at
  **7.9–9.4 ms**; a brush stroke shows in **2 frames**; the runner takes
  tasks oldest-first (the screening of field-separable-column-memo,
  `hypotheses/field-separable-column-memo.md`);
- per the opening record's own conclusion: the arrival's time to calm moves by
  a whole frame or not at all, so the frame structure matters as much as the
  raw cost of one block.

## Summary

Sixteen techniques, from nine engines or engines-plus-SDKs and two
engine-side SDKs, each read from a primary source: Naughty Dog's GDC 2015
slides (the full text was extracted), Epic's Nanite deep-dive slides (PDF read
as text), Unity's job-system and physics-bake documentation, NVIDIA's PhysX
cooking and threading documentation, Minecraft's official 1.18 changelog and
the wiki page for the setting it added, Luanti (Minetest)'s `emerge.cpp` and
`settingtypes.txt` read from source, a Veloren devblog with per-chunk
millisecond numbers, an independent voxel-LOD implementation post (dexyfex)
with its costs, Brandon Jones's WebGPU upload best practices, an early
Gustafsson post on physics pipeline shape, and id Software's DOOM 2016 frame
study. Everything in the table is quoted or derived; the unverified items are
listed at the end.

What the survey found, in one line each:

1. **The strongest corroborated pattern is priority lanes plus inline
   completion.** Naughty Dog shipped on three priority queues with no work
   stealing; Unity's `JobHandle.Complete()` is documented to promote the
   awaited job to the front of the queue and then run its remaining work
   inline on the calling thread. Both are production precedents for the two
   paging hypotheses the programme already holds (inline remesh slice,
   plan-same-tick) — which were written before this survey and are
   corroborated here from outside, not derived from it.
2. **The frame structure finding has a shipped precedent with numbers:**
   Naughty Dog's feed-forward pipeline (game logic and render logic
   processing *different frames* in parallel) took a 25 ms critical path to
   15.5 ms without any stage getting faster. The gain was structural.
3. **Latency hiding for un-loaded content is solved twice in the sources:**
   by rendering stand-ins (Nanite's visibility-buffer imposters, 40.5 KB per
   mesh, documented pop) and by keeping enough selection metadata resident
   that a newly visible region requests *all* the detail it needs at once
   instead of level by level over several frames (Nanite's streaming-cut
   design, explicitly justified by pop-in).
4. **Edit latency is a documented, player-visible dial.** Minecraft 1.18
   shipped "Chunk Builder" (originally "Priority updates"): threaded chunk
   building with "visual holes when blocks are destroyed" against "Fully
   Blocking" compilation that "may affect performance when placing or
   destroying blocks". Rivenfjord's 2-frame stroke is the same trade, currently
   fixed at one point.
5. **Predictive prefetch along the player's motion is claimed by a AAA title
   (Marvel's Spider-Man) but no text source with a number exists** — the talk
   is video-only. Recorded here as a lead, explicitly unverified.
6. **Not found anywhere:** a published per-frame budget figure for voxel
   streaming on mobile; a scheduling write-up for Teardown's destruction
   (Gustafsson's blog posts on this were read; engine-internal scheduling is
   not published); any primary text behind "No Man's Sky generates with a
   per-frame budget" (the talk is video-only; the secondary summary names no
   number). Prior-art's gap 8 (no Android budget for streaming) still stands
   after this survey.

A note on a source that had to be corrected: search-engine summaries of the
DOOM 2016 graphics study claim it documents a "game thread one frame ahead of
the render thread". The article text was read in full and **does not contain
that claim**; the idTech 666 slide text layer could not be extracted either.
The DOOM row below keeps only what the article actually says (shadow-map
reuse across frames, reactive megatexture streaming) and drops the rest.

## Techniques

| # | Technique | Source | What it buys (the source's numbers) | Conditions and cost | Mapping onto Rivenfjord |
|---|---|---|---|---|---|
| S1 | Three job-priority lanes (Low/Normal/High), explicitly **no** work stealing; workers pick the highest-priority runnable job | Naughty Dog, [Parallelizing the Naughty Dog Engine Using Fibers, GDC 2015](https://media.gdcvault.com/gdc2015/presentations/Gyrling_Christian_Parallelizing_The_Naughty.pdf), slides "Our job system", "Job System Details" | Shipped 60 fps on PS4 with "~800–1000 jobs per frame in 'The Last of Us: Remastered'"; 6 worker threads locked to cores, 160 fibers | Priorities are static per job at kick time. No stealing means a low-priority queue can starve while another worker's queue is long — accepted cost | The `ThreadedTaskRunner` takes tasks oldest-first. A stroke's remesh tasks sit behind an arrival's bulk loads; on K's single worker, ordering *is* the latency. Two lanes (edit-adjacent remesh before bulk load) would cut the stroke's second frame without touching any kernel. See Idea 1 |
| S2 | A job that waits does not block the thread: it yields (fiber parked on a wait list keyed by a counter) and the worker runs other jobs; completion wakes the waiter | Same slides, "Job System Details", "WaitForCounter" | The 6 threads stay busy without busy-wait; "CPU utilization is nowhere near 100 %!" was the stated problem the redesign attacked | Fibers need platform support and forbid system sync primitives; "Spin locks are used almost everywhere" instead | Rivenfjord has no fiber system, and the owner thread is Godot's — the mechanism does not port. The *property* ports: what the owner waits on should never idle the whole worker pool. K's worker is inside tasks 43–60 % of the calm; what it does the rest of the time is the same question the slides answer with wait lists |
| S3 | Feed-forward frame pipeline: each stage (game logic, render logic, GPU) processes a *different frame*; per-frame state travels in a rotated `FrameParams` (16 of them); memory tagged per stage and bulk-freed | Same slides, "Engine pipeline – Feed forward", "FrameParams", "Tagged Heap" | "Old Design 25 ms" critical path → "New Design 15.5 ms!!! Ship it!" — a 1.6× from structure alone, no stage optimised; "~100 ms worth of work" across 6 cores at 60 fps | One frame of latency per stage crossing; "When should I free my memory?" became the main programmer burden, solved by `HasFrameCompleted(frameNumber)` and the tagged heap (2 MiB blocks) | The owner's publication (7.9–9.4 ms worst update) and the pool's next slice could overlap the way game/render logic do — the publication of the *previous* update's finished meshes while the *current* one plans. The repo's publication budget and the probe's counters give the measurement hooks. Full FrameParams is too big; the memory-lifetime half (tagged, bulk-freed per stage) maps onto the mesh-buffer pool the binding already keeps |
| S4 | Inline completion: waiting for a pending job promotes it and runs its remaining work **on the calling thread**, then returns | Unity, [JobHandle.Complete()](https://docs.unity.com/en-us/engine/6000.0/script-reference/unity/jobs/jobhandle/complete): "The job system automatically prioritizes the job and any of its dependencies to run first in the queue, then attempts to execute the job on the thread which calls Complete(). Once the thread has run the job and all remaining work, Complete returns." | Turns a would-be frame loss ("worker finished just after the check") into same-frame delivery; Unity's docs themselves warn not to complete immediately after scheduling, i.e. the mechanism is for *late* waits | The calling thread pays the job's remaining cost — bounded only if the job is small or already mostly done; docs recommend scheduling early and completing late | This is exactly the mechanism of paging-inline-remesh-slice (a mesh task the pool cannot finish before the next frame runs on the owner inside the frame's slice), independently arrived at in the repo. The skeptic's condition there (only edit-requested mesh tasks, inside `mesh_upload_budget`) is the same bound Unity's advice implies. External corroboration, no new numbers. See Idea 2 |
| S5 | Predictive prefetch: the streaming system loads assets for where the player *will be*, read off the traversal/swing trajectory, ahead of arrival | Insomniac, ['Marvel's Spider-Man': A Technical Postmortem, GDC 2019](https://www.gdcvault.com/play/1026496/-Marvel-s-Spider-Man) (free video; [YouTube](https://www.youtube.com/watch?v=KDhKyIZd3O8)) | The talk's own scope: "adapting rendering, streaming and lighting to build a New York City that fits on a Blu-Ray"; the prediction mechanism is shown with streaming-failure footage. **No number in any text source; the look-ahead horizon is unverified** | PS4, dense open world, high-speed traversal (swinging). Cost: mispredictions waste bandwidth; the system needs a player-motion model | The probe already measures a teleport and a flight; K's arrival is the same problem as Spider-Man's swing: known direction, finite budget. The planner's (lod, x, y, z) posting order could read the viewer's velocity. Marked unverified as a source of numbers — a lead, not a technique with evidence |
| S6 | Keep the *selection* hierarchy resident even where content is not; a newly visible region then requests **all** the detail it needs in one step instead of level by level | Nanite deep dive, [Karis et al., SIGGRAPH 2021](https://advances.realtimerendering.com/s2021/Karis_Nanite_SIGGRAPH_Advances_2021_final.pdf), "Deciding what to stream": "Immediately request all levels needed for target quality"; "Had the hierarchy itself also been streamed, this would have to happen level by level over several frames. IO latency would be multiplied by the number of levels we are off, which would translate to more visible pop in." | The resident metadata is "tiny" (cluster-group statistics only), so the whole hierarchy costs little and traversal is "independent of the current streaming cut" | Works because the hierarchy is metadata, not content. For a voxel terrain the analogue is the LOD planner's boxes and per-block min/max — the repo keeps these in the planner already | On K an arrival settles over 6 frames while levels load in order. The plan for the whole arrival could be issued at the first update (the repo's paging-plan-same-tick says the same thing at the plan level; Nanite is the shipped precedent at the stream level, with the pop-in argument spelled out). See Idea 3 |
| S7 | Priority-by-error streaming with eviction: GPU emits page requests with "priority based on the LOD Error" during culling; CPU issues the highest-priority IO first and "evicts low-priority pages"; pages not drawn for a while are evicted | Same slides, "Streaming requests": "Requests page ranges with priority based on LOD Error"; "It also evicts low-priority pages"; "If we have children resident but haven't drawn them in a while we can evict them" | "Unlimited geometry at fixed memory budget"; fixed-size 128 KB pages with "~1 % slack" | Needs a per-item error the producer and consumer agree on; requests are emitted "even for resident pages to update their priorities" (constant traffic) | Rivenfjord's paging is distance-based, not error-based; the meshing priority could be the same estimator the LOD planner already computes (screen-size of the block). Eviction maps onto the retained-mesh budget (`retained_mesh_bytes`) — drop what no viewer sees before dropping distance |
| S8 | Always something to render: the root of the streamed hierarchy is permanently resident, so no frame is empty while detail streams | Same slides, "Paging": "Root page — First page contains top level(s) of DAG — Always resident, so we always have something to render, no matter what"; Minecraft's 1.18 answer to the same problem: "Unrendered chunk holes in the world should not appear anymore while flying fast with high render distance" (official [1.18 changelog](https://feedback.minecraft.net/hc/en-us/articles/4415128577293-Minecraft-Java-Edition-1-18)) | No pop-in-to-nothing; Minecraft pairs it with "Changed the prioritization order of the chunk rendering pipeline" in the same release | Nanite pays one fixed 128 KB page forever; Minecraft pays a lower-detail render for chunks whose full mesh is not built | The arrival on K builds 432 meshes over 6 frames — nothing shows until each block's own mesh publishes. Publishing the *coarser* LOD of a stack before its fine block (the coarser one is often already loaded for other levels) would show terrain from frame 1. Cost: extra uploads of soon-replaced coarse meshes. See Idea 3 |
| S9 | Cylindrical load order: chunks load by distance ring, not by square, around the viewer | Minecraft Java 1.18 changelog: "View distance now causes chunks to load cylindrically around players instead of in a square" | Prioritises near chunks within the same frame budget; reduces total loaded chunks at equal view distance (the release's stated rationale) | Trivial to compute; corners of the square lose their early load | The demo's paging boxes are boxes; the planner posts loads in (lod, x, y, z) order, which is not distance order. Ordering the same plan by ring distance is free and moves the blocks the player sees into the first frames of an arrival |
| S10 | The edit-latency trade exposed as a user setting: threaded chunk building ("visual holes when blocks are destroyed") vs. "Semi Blocking" (recompile immediately on edits) vs. "Fully Blocking" (pre-1.18 behaviour, "may affect performance when placing or destroying blocks") | [minecraft.wiki, Options → Chunk Builder](https://minecraft.wiki/w/Options); added as "Priority updates" in snapshot 21w37a, renamed in 21w43a | Mojang chose to ship *all three* points of the latency/throughput curve and let the player pick; the wiki documents each point's visible cost | The blocking modes recompile on the calling thread — the cost is bounded by one chunk's compile, not the queue | A stroke shows in 2 frames today, fixed. The repo's quality profiles could hold the same dial (inline slice for edit tasks on/off), and the stream probe would measure it. Cheapest of the five ideas: it is a profile knob over machinery Idea 2 already builds |
| S11 | Queue-length backpressure at enqueue: a bounded queue that refuses new work by kind — total (1200 default), per player, per kind (150 disk-only / 150 generate per player, defaults), with active-block requests capped at "1/2 of total" — and per-thread least-loaded assignment | Luanti (Minetest) [emerge.cpp](https://github.com/luanti-org/luanti/blob/master/src/emerge.cpp) (`pushBlockEmergeData`, `getOptimalThread`) and [settingtypes.txt](https://github.com/luanti-org/luanti/blob/master/builtin/settingtypes.txt): "emergequeue_limit_total … int 1200 1 1000000", "emergequeue_limit_diskonly … int 150", "This limit is enforced per player" | Bounds how far behind the engine can fall; refusal is visible (block stays absent) instead of the queue growing unbounded | Refusal needs a retry policy; per-player fairness matters on servers. No per-frame budget — the limit is the queue length, not the time | The probe's `blocks_loaded` (1104 at the arrival) is the queue's burst. A cap would not shorten K's arrival (the blocks must load anyway) but would bound the worst case behind a teleport-and-edit combination. Low value at `low`; a robustness knob, not a speed one |
| S12 | Measure and publish per-chunk generation cost per content type, then optimise the outliers against a stated view-distance goal | Veloren, [devblog 178](https://veloren.net/blog/devblog-178/): gnarling fortresses "about 2.1 ms / chunk" (~15× faster than master), dungeons "about 3.3 ms / chunk", cities "under 2ms / chunk", giant trees "40 microseconds / chunk", citadels "about 650 μs/chunk"; "Every site type tested now renders in under 1ms / chunk" | The blog ties the numbers to the product goal: slow generation "has a disproportionate impact on perceived latency", especially for "high speed trains, which require loading new chunks very rapidly"; it also notes "many players play single player or use servers with only a handful of cores" | CPU, Rust, worker threads; the numbers are for one content pass, not the whole chunk | Not a technique to port but a practice to adopt: R&D 5's E1 endpoint is exactly one block through generation+meshing; devblog 178 shows the same number published per content type, on "a handful of cores" — the machine class K emulates. The repo has the benchmark targets to extend |
| S13 | Geomorphing between LOD levels instead of separate transition geometry: each vertex stores its own and its parent's position/normal and blends by a factor derived from the parent's split value; an edge-blend array keeps border vertices consistent across neighbours | dexyfex, [Voxels and Seamless LOD Transitions](https://dexyfex.com/2016/07/14/voxels-and-seamless-lod-transitions/): "the vertex positions and normals are blended with the vertex at the equivalent location in the parent node"; `BlendFactor = saturate(ParentNode.SplitValue * 10.0f)`; per-vertex cost "just performing the same set of calculations twice for the vertex"; the post credits Voxel Farm as likely prior art | The transition *surfaces* disappear: no separate geometry to generate, upload or draw at LOD borders; refinement is visually seamless instead of a discrete switch | Documented pitfalls: border cracks need the edge-blend array keyed by neighbour lookup; corner cases left open; and a real pop remains where "the vertex … doesn't exist at the parent LOD, resulting in a visible 'pop'". Cost: ~2× vertex data and shader work; implementation "incomplete but functional" | The six transition passes cost 8.7–21 µs a block, and the raw-sign hypotheses (meshing-transition-raw-sign-typed, silicon-transition-typed-stamped-cache) attack them. Geomorphing removes them instead of speeding them. It replaces the transition geometry the parity goldens know, so it is a bigger change than the raw-sign fixes — test only after those land and the passes are still dear. See Idea 4 |
| S14 | Cook collision off the critical path: baking is "a resource-intensive operation so you might want to run it when the moment is right"; `Physics.BakeMesh` "is thread-safe, and does computations on the thread it was called from", with the collider instantiated on the main thread afterwards — "No mesh baking will happen here because the mesh was pre-baked, making instantiation faster" | Unity, [Physics.BakeMesh](https://docs.unity3d.com/6000.1/Documentation/ScriptReference/Physics.BakeMesh.html); PhysX: cooking is a standalone, simulation-independent API run on the game's own background thread ([PxCooking](https://nvidia-omniverse.github.io/PhysX/physx/5.1.1/_build/physx/latest/class_px_cooking.html), [Threading](https://nvidia-omniverse.github.io/PhysX/physx/5.1.3/docs/Threading.html)) | Collider instantiation on the main thread shrinks to installing pre-cooked data; the cook moves to background threads or a quiet moment | Cook must finish before the shape is used — the same "before it is needed" scheduling problem as meshing; concurrent bakes of the same mesh are undefined in Unity | Upstream itself says a mesh collider costs 3–5× the meshing (already T13 of prior-art); the release gate measured up to **1.86 ms** for one block's mesh *with its collider* published. The worst update (7.9–9.4 ms) is where that lands. The repo has `collision_sync.rs` and a publication budget; the question Idea 5 asks is what share of the worst update is collider, and whether deferring it a frame buys a frame of calm |
| S15 | A small ring of staging buffers for per-frame uploads, so upload cost is paid in copies the GPU consumes asynchronously instead of stalling in-flight frames | Brandon Jones, [WebGPU Buffer Uploads](https://toji.dev/webgpu-best-practices/buffer-uploads.html): per-frame updates use "2–3 staging buffers", "copy out, then immediately re-map … and reuse when the promise resolves"; `writeBuffer` keeps an "implicit staging buffer" | Uploads stop waiting for the previous frame's reads; the ring trades "Higher complexity" and "Higher ongoing memory usage" for pipelining | GPU-API specifics vary; the pattern is general, the numbers are none (the post deliberately measures nothing) | The binding copies a block's arrays on the main thread and keeps a mesh-buffer pool (at most 8 MiB). In Godot the `RenderingServer` marshals cross-thread calls (Godot docs, [Thread-safe APIs](https://docs.godotengine.org/en/4.4/tutorials/performance/thread_safe_apis.html)), so a staging ring inside the binding is the practical form. Buys the per-upload overhead the gate measured, at 1.86 ms worst — a main-thread amortisation, second-order on K |
| S16 | Amortise per-frame work by reusing the previous frame's results and regenerating only what changed; feed streaming decisions from a small screen-space feedback buffer | id Software, [DOOM (2016) Graphics Study](https://www.adriancourreges.com/blog/2016/09/09/doom-2016-graphics-study/) (GTX 980, Vulkan, Ultra; frame "in less than 16 ms", 1331 draw calls): shadow maps — "DOOM heavily re-uses the result of the previous frame and regenerates only the depth maps which need to be updated", with the static portion cached; megatexture — a "160 x 120 feedback buffer … tell[s] the streaming system which textures … should be streamed-in. The mega-texture engine works in a reactive way" | Whole passes become near-free in the steady state; streaming reacts to what was actually rendered rather than predicting | Stale data is visible where things changed (DOOM recomputes on motion); the feedback path is one frame behind by construction | The same shape as the repo's publication gate (only dirty blocks republish) — the source's contribution is the *feedback buffer* variant: let the renderer say which blocks were actually visible last frame, and make that the priority input to the planner. Cheap to test on the probe: one counter of visible blocks already exists in the smoke scenes |
| S17 | Keep subsystems sequential per frame and data-parallel *inside*; multi-threaded *across* subsystems costs input latency; spin-then-sleep for short barrier-heavy steps | Gustafsson, [Schedulicious](https://blog.voxagon.se/2010/10/13/schedulicious.html): running physics and rendering on separate threads "introduces two extra frames of lag"; workers "start munching jobs off a queue in any order they like"; goal "from say 3 ms per frame down to 1 ms" by replacing semaphore sleep/wake with interlocked spin during the physics step; the cost: Windows penalised the spinning process with "a 60 ms hickup every second or so" when other work ran | Small-scene throughput (~3× claimed as a goal, not a measurement) and one fewer frame of lag than a cross-subthread pipeline | Spin burns the quota a co-tenant scope grants — on K, one CPU is shared with the whole process; a spinning worker would steal it from the owner thread | Two cautions, not features: (1) the repo is already inside Godot's frame — a pipeline that adds stages adds lag to the 2-frame stroke; (2) if the runner ever busy-waits for the pool (the 43–60 % question), the K scope's quota is what the spin burns. The successor-engine fix is engines-games.md's E14 (lock-free runner), which this row predates and corroborates |

### Notes per engine

**Naughty Dog (PS4, The Last of Us Remastered, GDC 2015).** The slides are the
one source this survey found that shows the *whole* frame-organisation problem
solved at once: priorities, yield-not-block, feed-forward stages, and memory
lifetime, each with the number that forced it. The sequence matters for
R&D 5: they jobified first (132 ms), jobified more (55 ms), hit a GPU-bound
period, and *still* had a 25 ms CPU critical path with "Lots of idle time on
CPU cores" — the 15.5 ms came from moving stages onto different frames, not
from making stages faster. That is the strongest published argument for the
opening record's claim that the arrival's structure matters as much as the
cost of one block. The "no job stealing" choice is also instructive: ND
preferred deterministic priorities over throughput balancing, which is the
same trade Idea 1 proposes.

**Nanite (UE5, SIGGRAPH 2021).** Everything quoted here is from the slides'
narration text, read page by page where `pdftotext` lost it. The design's
scheduling content is easy to miss behind the geometry: a streaming system is
first of all a *decision system* — who asks (GPU, during culling), what
priority (LOD error), what is resident (pages, root always), what is
metadata (the whole culling hierarchy, so requests never wait on the stream).
The explicitly-stated anti-pop-in argument ("IO latency would be multiplied
by the number of levels we are off") is the published form of
paging-plan-same-tick's "issue the whole plan early" intuition. The imposters
(12×12 directions, 40.5 KB per mesh, "always resident") are the stand-in
answer for content that never loads; the pop is documented as noticeable
"when many of the same mesh are next to one another".

**Minecraft (Java 1.18, 2021).** The changelog is thin but is Mojang's own
word: cylindrical load order, the Chunk Builder setting, the changed
"prioritization order of the chunk rendering pipeline", and the flying-holes
fix. The wiki's Option page documents the three Chunk Builder points with
their visible costs. What Rivenfjord can take is not the implementation (not
public) but the shape: Mojang treats edit latency vs. threaded throughput as
a *player-visible dial* with three shipped points, and treats load order as a
product decision ("cylindrically") rather than an accident of the data
structure.

**Luanti (Minetest, emerge system).** Read from source at master. The emerge
queue is FIFO per thread (`UniqueQueue`), with no distance priority at pop
time; the scheduling content is at *enqueue*: hard caps by total queue length
and per-player per-kind counts, and least-loaded thread assignment. The
defaults (1200 total, 150/150 per player) are the only numbers. It is the
counter-example in this survey: backpressure alone, without priority or
budget, is the oldest and least ambitious answer — and it ships in an engine
that runs on very weak machines.

**Veloren (Rust, FOSS).** Devblog 178 is the closest analogue to R&D 5's own
method found outside the repo: per-content-type millisecond numbers, a
shipped-optimisation before/after ("15× faster than master"), and the
weak-machine framing in the author's own words ("a handful of cores",
"high speed trains"). It validates the E1 endpoint's form; it offers no
scheduling technique the repo lacks.

**Unity / PhysX (SDKs).** Both document the same division of labour: cooking
is expensive, deterministic and thread-portable; instantiation is cheap and
main-thread. Unity's wording is unusually precise about the scheduling
contract of inline completion (S4) — it is the production form of "run small
jobs inline on the main thread" from the survey brief.

**dexyfex (independent, 2016).** The only readable primary on geomorphing
between voxel LODs found in this survey (Voxel Farm's own posts predating it
were mined by engines-games.md for other techniques). The costs and the two
documented failure modes (border cracks, parent-missing-vertex pop) are
exactly what Idea 4 would have to reproduce in a bench.

**Gustafsson (blog, 2010 and 2024).** The 2010 post (S17) predates Teardown
and is about pipeline *shape*; the 2024 successor-engine notes are
engines-games.md's E14. Neither publishes a per-frame destruction schedule;
that remains a gap.

**DOOM 2016 (id Software).** The frame study's verified scheduling content is
reuse-across-frames (shadow maps) and reactive streaming driven by a tiny
feedback buffer. The article's per-pass cost table (shadow caching ~3 ms,
opaque forward ~6.5 ms, post "Async" ~2.5 ms) is console-generation
desktop hardware, quoted for scale only.

## Ideas to test

Each against the measured costs, each the smallest experiment that decides
it. None was built or run for this note.

1. **Two-lane task queue in the `ThreadedTaskRunner`.** Edit-adjacent remesh
   tasks drain before bulk load tasks; everything else unchanged. Smallest
   experiment: one probe run on K with the lane on, the ten strokes and one
   arrival; the endpoint is the stroke's frame count (2 today) and the
   arrival's calm (100.2–117.3 ms must not regress). Decides S1 with no new
   theory: on one worker, ordering *is* the answer, and the runner is the
   only file.
2. **Inline completion of edit-requested mesh tasks on the owner thread**
   (the repo's paging-inline-remesh-slice, with Unity's S4 wording as the
   external precedent). Smallest experiment: a setter the probe flips, the
   skeptic's condition from the hypothesis note (only tasks an edit asked
   for, inside `mesh_upload_budget`, under `catch_unwind`), the probe's
   `PROBE edit` lines as the endpoint — stroke 2 → 1 frame would confirm the
   repo's own 33.0–33.3 → 16.7 ms estimate; the arrival untouched by
   construction.
3. **Coarse-to-fine publication order and whole-arrival planning.** Two
   halves of one probe change: (a) the planner issues the full arrival's
   plan at the first update (S6's resident-metadata argument, the repo's
   paging-plan-same-tick), (b) publication publishes a stack's coarse blocks
   before its fine ones (S8). Smallest experiment: reorder in the paging
   path only, three probe runs on K; endpoints are time-to-first-visible
   geometry (new, one print), calm (100.2–117.3 → one frame less is
   83.5–100.6 per the repo's own model), and `blocks_loaded` (must stay
   1104 — only the order moves).
4. **Geomorphing instead of transition passes.** Only after
   meshing-transition-raw-sign-typed lands: bench one
   `fjord_16_halo_lod_hint` block with the passes against a build that skips
   them and stores parent-LOD positions in the regular mesh's vertices; the
   endpoints are T_tr (13.94–21 µs today) against the extra per-vertex
   stores and upload bytes, and a visual A/B in the demo for the two
   documented failure modes (border cracks, parent-missing-vertex pop). If
   T_tr drops below ~3 µs by the raw-sign fixes, this idea dies on its own —
   which is why it is ordered last among the cheap ones.
5. **Collider share of the worst publication, then defer.** Smallest
   experiment: time the collider part of a block's publication inside the
   existing publication budget (the gate measured 1.86 ms for mesh *plus*
   collider; the share is unmeasured); if it dominates the 7.9–9.4 ms worst
   update, move the cook into the next update's budget and measure the
   worst update and the frames until the collider is live. Decides S14 with
   one counter and one deferred call; if the share is small, the idea is
   dropped without touching anything.

## Not verified / not found

- **Spider-Man's prefetch horizon** ("seconds ahead") and any streaming
  budget: the GDC talk is video-only; no text source carries a number. The
  mechanism as described in summaries is recorded in S5 as a lead.
- **"No Man's Sky generates with a per-frame budget"**: the GDC 2017 talk is
  video-only; the secondary summary read names no number. Not a row here.
- **DOOM's "game thread one frame ahead of the render thread"**: claimed by
  search summaries for the graphics study; the article text does not contain
  it and the idTech 666 slide text layer does not extract. Dropped.
- **Teardown's destruction scheduling** (what runs per frame during and
  after a cut): not published in the posts read for this survey or by
  engines-games.md. Prior-art gap 7 stands.
- **Red Faction Guerrilla destruction budgets**: no talk text with
  millisecond figures found; the GDC session found is design-side.
- **Deep Rock Galactic terrain internals**: not public; the load-screen
  approach is engines-games.md's E11.
- **Work stealing numbers**: no primary game source with numbers was found
  (ND is explicitly without stealing). TBB/Cilk theory was not fetched; no
  row carries it.

## Sources

- Christian Gyrling, Parallelizing the Naughty Dog Engine Using Fibers, GDC
  2015 — slides PDF read in full:
  <https://media.gdcvault.com/gdc2015/presentations/Gyrling_Christian_Parallelizing_The_Naughty.pdf>
  (vault page: <https://www.gdcvault.com/play/1022186/parallelizing-the-naughty-dog-engine>)
- Brian Karis, Rune Stubbe, Graham Wihlidal, A Deep Dive into Nanite
  Virtualized Geometry, SIGGRAPH 2021 Advances — slides PDF read:
  <https://advances.realtimerendering.com/s2021/Karis_Nanite_SIGGRAPH_Advances_2021_final.pdf>
- Unity JobHandle.Complete(), official reference:
  <https://docs.unity.com/en-us/engine/6000.0/script-reference/unity/jobs/jobhandle/complete>
- Unity Physics.BakeMesh, official reference:
  <https://docs.unity3d.com/6000.1/Documentation/ScriptReference/Physics.BakeMesh.html>
- PhysX PxCooking and Threading documentation:
  <https://nvidia-omniverse.github.io/PhysX/physx/5.1.1/_build/physx/latest/class_px_cooking.html>,
  <https://nvidia-omniverse.github.io/PhysX/physx/5.1.3/docs/Threading.html>
- Minecraft Java Edition 1.18 changelog (official):
  <https://feedback.minecraft.net/hc/en-us/articles/4415128577293-Minecraft-Java-Edition-1-18>
- minecraft.wiki, Options (Chunk Builder section):
  <https://minecraft.wiki/w/Options>
- Luanti (Minetest) emerge.cpp and settingtypes.txt at master, read from
  source:
  <https://github.com/luanti-org/luanti/blob/master/src/emerge.cpp>,
  <https://github.com/luanti-org/luanti/blob/master/builtin/settingtypes.txt>
- Veloren devblog 178:
  <https://veloren.net/blog/devblog-178/>
- dexyfex, Voxels and Seamless LOD Transitions (2016):
  <https://dexyfex.com/2016/07/14/voxels-and-seamless-lod-transitions/>
- Brandon Jones, WebGPU Buffer Uploads:
  <https://toji.dev/webgpu-best-practices/buffer-uploads.html>
- Dennis Gustafsson, Schedulicious (2010):
  <https://blog.voxagon.se/2010/10/13/schedulicious.html>;
  Teardown design notes (2020), checked and found design-side:
  <https://blog.voxagon.se/2020/11/05/teardown-design-notes.html>
- Adrian Courrèges, DOOM (2016) Graphics Study:
  <https://www.adriancourreges.com/blog/2016/09/09/doom-2016-graphics-study/>
- Elan Ruskin, 'Marvel's Spider-Man': A Technical Postmortem, GDC 2019
  (video only):
  <https://www.gdcvault.com/play/1026496/-Marvel-s-Spider-Man>
- Godot Engine documentation, Thread-safe APIs:
  <https://docs.godotengine.org/en/4.4/tutorials/performance/thread_safe_apis.html>
- SIGGRAPH 2016 Advances course index (source of the idTech 666 slides
  download):
  <https://advances.realtimerendering.com/s2016/>
