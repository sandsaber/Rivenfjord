# Rivenfjord destruction plan

## Start here

The goal is an editable world in which the player can predict what will
stay up, what will fall and what will break on contact. Use Teardown as a
reference for the range of interactions. The acceptance criteria below
belong to Rivenfjord. They are proposed targets unless labelled measured.
A high frame rate, a visually impressive collapse and a low body count
do not by themselves establish correct destruction.

Start from the latest `master`, read the handoff below, then run the
smallest failing fixture. See the [original motion investigation](CASTLE_MOTION.md),
[performance protocol](COAST_BENCH.md), [standalone guide](HEADLESS.md)
and [add-on contract](../../doc/source/fracture.md). All shell commands on
this page run from `rust/` unless stated otherwise.

### Handoff

- Baseline `5aadcd97`, Godot 4.8, Godot Physics, Apple M5 Pro. A north wall
  sill moved up **1.977 m in one 60 Hz tick** while its velocity pointed
  down. A change to the contact bias alone allowed a footing to rise 3 m
  over time. A six-cut probe with live ground colliders found 18–21 of 34
  bodies moving over 10 cm immediately in three trials. The 10-support
  stress case evicted a moving piece at the 64-body limit.
- Start with stages 0–3. Work on materials begins alongside the first
  contact implementation. A stage is complete only when its exit checks
  pass. Record the revision, machine, backend, input, measurements and
  remaining failures here on each handoff. Never assume ignored binaries,
  private saves or local capture folders follow a checkout.
- Preserve the existing standalone core, GDExtension, smooth and cube
  modes and the world archive. Before changing formats, provide a reader
  for old records and fixtures that prove recovery. Do not silently drop
  debris to make a save fit.

### Decisions after independent review

Separate the local geometry gate from the full structure gate. A contact
fix cannot make individually queued walls and roofs change generation at
the same tick. The first release gate covers an individual foundation and
its terrain. The six- and ten-support regressions run from day one and
become required group gates in stage 2. Capacity belongs in the handoff
design now. A transaction waiting for 65 free slots in a pool of 64
cannot complete.

| Stage | First delivery | Dependencies and exit evidence |
| --- | --- | --- |
| 0 | Per-tick fixture and repeatable baseline | Reproduce discontinuities and distinguish real launches from solver corrections. |
| 1a | Live ground contact for a single footing | Test solid, open, tunnel, stale, save and restored states. |
| 1b | Contact geometry for adjacent masonry | Compare isolated tower, full walls and remaining interpenetration. |
| 2 | Connected handoff and bounded capacity | Stages 1a and 1b. Require the system-level motion gates and a full-pool recovery test. |
| 3 | Physical material IDs and sparse reactions | Initial properties in parallel with 1. Stable external IDs before saves or packs use a seventh material. |
| 4 | Loads and failure paths | Stable groups and material identities. Validate beam, arch and tower fixtures. |
| 5 | Presentation and responsiveness | Stable physics and a baseline visual trace. Keep a separate render gate. |
| 6 | Cross-system damage | Working single-object and group ledgers. Verify a chain through multiple owners. |
| 7 | Voxel and scheduler performance | Profile each stage. A replacement must match the reference output and improve a measured budget. |
| 8 | Persistent multiplayer and release | Versioning starts with the first new state. Rehearse recovery on every schema change. |

### First checkpoint scope

The initial code slice adds a fixed-step Godot fixture, bounded voxel
terrain sampling for static foundations, original convex contacts for
eligible whole pieces and material-aware mass. It does not complete a
milestone by itself. The ten-support case also contains a buried foundation.
Treat it as retained only if the terrain decision accounts for the solid
samples and the parent still owns them. Keep recording unexpected lift
after the first few ticks. Follow the first nonzero motion-test exit
before treating any scene as a release reference.

## Architecture and invariants

**Voxels own the material.** Keep terrain paging, object-local signed
distance fields, edits, connectivity, material properties and fracture
results in `voxel-core`. Keep the terrain sparse across the world.
Keep each moving object in its own local grid with an immutable blueprint,
copy-on-write pages and an explicit world transform. A fragment can rotate
and be edited again without resampling the world at every physics step.

**One simulation, multiple hosts.** Godot owns rigid bodies, rendering,
audio, user input and editor integration. A standalone host consumes the
same geometry, mass, inertia and structural events and supplies its own
solver and transport. Copy bounded inputs on the owning thread. Workers
receive Rust data only. Keep the existing field and use a thin binding
unless an alternative wins the same workload with the same results.

**One owner for each solid sample.** Track material created, deliberately
removed, held by static volumes, transferred to moving pieces and
consolidated into sleeping debris. Verify this per material. Do not count
the positive SDF halo as mass. Never exchange a part's origin for its
centre of mass. Apply an explicit impulse once. A gravity-only release
inherits the parent's motion and receives no arbitrary outward kick.

**One consistent handoff.** A prepared shape, mesh and fragment set refer
to the same revision. Keep the current generation until its replacement
can be installed. A stale worker result, unavailable terrain, denied
reservation or failed upload must leave the last committed state usable.
A worker barrier alone does not publish. Save and unload only after the
owner drains or rolls back the transaction.

## Milestones

### 0. Measure actual motion

1. Reproduce the original six cuts at the original 23% band. Keep the
   camera independent of the physics viewer. Assert active terrain below
   every cut before starting. Include one tower, two bridge piers,
   ten supports and a cascade with secondary contacts.
2. Track each body from activation. Sample world centre of mass, linear
   and angular velocity, rotation, contacts, shape count, sleep, recycling,
   loss of support and first visible motion on every physics tick. Report
   the source ID and release generation for the worst event.
3. Separate impacts from gravity. Initial gravity gates at 60 Hz are
   ≤10 cm on the first step, ≤10 cm of unexplained upward displacement in
   any one tick and ≤25 cm total rise on an unforced fixture. Require
   named dependants to release, downward movement where clearance exists,
   a complete body ledger and no invalid transforms. A supported slab may
   legitimately stay put. Validate a clear fall separately so a frozen
   scene cannot pass.
4. Add a free drop and a static supported control. The first free fall
   step from rest at 60 Hz with default gravity is about 2.7 mm. Log
   contacts independently of damage, the release cause and the time of
   the first contact. Measure displacement residuals in all axes and
   rotation against velocities before and after that contact. The cascade
   fixture must exercise secondary damage. When groups arrive, track
   source, fragment and generation membership instead of assuming one
   body per fragment.
5. Save machine-readable summaries. Repeat at least three times per
   configuration. Include a normal-speed capture and a slow replay for
   visual review. Never use fixed-step capture to claim real-time FPS.

### 1. Terrain, masonry and handoff geometry

Depends on 0. The first production changes belong here.

1. Snapshot the live terrain SDF around a foundation, including an
   interpolation halo. Bound bytes per job. Prefer resident LOD0, disclose
   coarser estimates and never substitute missing data with air. Use the
   full 3D field for tunnels, overhangs and player edits. Detect stale
   terrain revisions before committing. Recheck affected foundations
   after a terrain edit, including removal of buried support.
2. Resolve ordinary anchors before separating embedded material. Retain
   buried samples in the static parent. Recompute connectivity of the
   free samples and preserve paint and the shared fracture boundary.
   Handle direct chips and overloads as well as ordinary cuts. Rebuild a
   saved parent without detaching the same samples twice.
3. Identify initial overlaps in authored solids. Give shared masonry a
   defined owner. Use original convex geometry only when a closed, intact
   source passes geometric checks. Use bounded compounds for concave and
   edited shapes. Measure excess occupied space, missing contact area and
   closed openings under different shape budgets. Correct contact shape
   selection before tuning solver bias.
4. Check release against the original six cuts, arbitrary angled brushes,
   thin supports, a dug-out foundation and a roof over a cave. Reject
   height-only trimming, permanent collision exclusions and increasing
   the cut height to hide a failure. Compare both physics backends.

**1a exit.** Reproduce NorthFoot1 at the original band with active terrain.
Repeat the local tests over an air pocket and over a ridge. Dig during
preparation and verify a stale result cannot reach the scene. The
terrain SDF and the currently active collider can be different revisions
during deferred publication. Wait for the matching collider or roll back
and retry. Require material balance and reload at rest.

**1b exit.** Repeat RavenBase with and without each adjacent support. Check
the collision envelope against actual occupied cells, verify local motion
and report remaining interpenetration. Do not join remote macro-islands
across open air when small-island merging reaches the fragment budget.
Record the actual contact holding any apparently suspended object.

### 2. Structural groups and stable activation

Depends on 0–1. Replace the queue of individually activated structural
pieces incrementally.

- Build a support graph of actual surviving contact patches with local
  centroids, area, orientation and material on each side. Invalidate only
  touched links. Keep disconnected islands independent.
- For each lost load path, gather the affected connected component.
  Prepare contiguous chunks of work in the background. Stage disabled
  children with exact parent-space transforms. Reserve the complete
  handoff, revalidate cuts and repairs, then swap affected static shapes
  and their replacement bodies at a physics boundary.
- Keep a coherent roof or bridge section as a compound until a real joint
  fails. Preserve linear momentum and transfer angular velocity at each
  child's centre. Update attached trim once per generation. Reset render
  interpolation only for true discontinuities such as activation, reuse
  or teleport.
- Measure activation skew in ticks, queue stalls, shapes per body and
  time spent in the swap. Test cancellation on free, pool exhaustion,
  simultaneous repairs, overlapping worker completions and late saves.

At capacity, reserve before destructive publication. If the set can never
fit, retain a coherent compound with a reversible membership ledger or
reject the edit before applying it. If space is only temporarily scarce,
bound retries and prove the next admissible edit still makes progress.
Inject failure before and after reservation and verify the parent, queued
work, child ownership, counters and saved state.

Exit when the original six and ten cuts meet the motion gates and no
measured group spends a physics step with both generations colliding or
neither one present. Confirm identical topology with one and
many workers. Solver trajectories may differ within measured tolerances.

### 3. Material catalogue and sparse element state

Can begin with 0. Integrate with 1–2 and the load solver before tuning damage.

- Preserve numeric IDs of stone, wood, brick, concrete, metal and glass.
  Separate physical substrate, visible finish and per-voxel construction
  overrides. Use a dense validated lookup table. Tune density, impact
  threshold, work per volume and compression independently.
- Weight mass, centre and inertia from occupied samples, independently of
  collision simplification. Reuse moments for uniform bodies. Recompute
  mixed-material section loads on changed blocks. Test a metal repair on
  timber, removal, restoration, split and reload.
- Add stable material keys, data-only content packs and explicit schema
  versions. Validate units, ranges, missing IDs, conflicting definitions,
  migration and client/server manifests. Compile reaction rules once.
- Store damage, heat and moisture only on active or modified pages.
  Maintain a short list of changed cells and neighbours. Sleep quiet
  regions. Never tick every voxel of a 16 km world. Keep deterministic
  reaction ordering and world-seeded randomness independent of worker
  scheduling.

Exit when uniform and mixed mass totals agree across static load,
dynamic fragments and restore. Add a seventh material in a standalone
pack and follow it through construction, damage, rigid-body handoff,
archive validation, network replay and migration. An unchanged world
must incur no reaction work and reordering a pack cannot reinterpret
old saves.

### 4. Loads, stress and fracture paths

Depends on 2–3.

- Replace equal load division with a bounded local solver. Begin with
  compression, cantilever moments and centre-of-mass projection onto
  surviving contacts. Add shear, tension, torsion and fatigue only with
  independent fixtures. Handle support cycles and unloaded neighbours.
- Accumulate strain between steps. A timber beam should bend or split
  along the grain, brittle masonry should crack around a weakened section
  and a steel connection should yield before separation. Keep damage
  responsive to repairs and distinguish temporary load from permanent loss.
- Report failure location, contributing loads and direction. Clamp work
  per tick with explicit carry-over. Avoid injecting energy when a joint
  fails or an unchanged structure streams back in.

Exit fixtures include a centre and edge cut under equal load, an arch
losing one spring, a repaired pier before failure and a lateral strike on a
tower. Require repeatable failure order and no spontaneous collapse at rest.

### 5. Kinematics, surface quality and player feedback

Depends on 1–4. Keep presentation separable from physics.

- Compare 60 Hz physics at 60, 90, 120 and 144 Hz rendering, moving and
  stationary camera. Check interpolation on child meshes and trim,
  teleports, edits to moving fragments, sleep and pooled reactivation.
- Preserve UV seams and interior finishes across new faces. Use fracture
  direction and energy for dust, splinters and contact sound. Keep cosmetic
  particles out of the mass ledger. Make structural cracks readable before
  a delayed failure.
- Trace action, field edit, final tile, collider and first drawn frame.
  Check cold-start pipelines independently. Test holding a brush across
  successive actors, angle changes and input while a prior contact drains.

Exit when slow replay shows continuous handoff with no flashes, duplicated
trim, missing surfaces or repeated audio. Meet the frame and input targets
below without increasing physical drift.

### 6. Destruction across the world

Depends on 2–5. Expand by interaction type, with one measured scene per type.

1. Unify targeting for terrain, the cabin and fortress, imported objects,
   moving debris, props and foliage. Publish the exact capability of each
   object to the player. Keep intentional world boundaries explicit.
2. Add secondary damage between moving bodies, falling bodies and terrain.
   Consume normal contact energy once per pair and tick. Bound chain depth,
   queue work fairly and conserve the material passed between owners.
3. Separate unsupported terrain islands within a bounded edited region.
   Check its border against loaded neighbours before promoting a body.
   A missing chunk cannot trigger a landslide. Preserve a matching seam
   when a settled island rejoins the world.
4. Add fire, heat transfer, water, steam and granular rubble to small active
   regions. Start with a timber beam losing support in a fire and water
   stopping it. Test compartment boundaries and save mid-reaction.

Exit when the same action works on a placed prop, its severed section
and the resulting debris. A streamed-out area returns with the same cuts,
stable identities and pending transformations.

### 7. Voxel architecture and performance

Profile throughout. Ship changes independently after measurements.

| Candidate | Experiment | Required evidence |
| --- | --- | --- |
| Dirty support summaries | Cache face connectivity and contact summaries per 16³ tile. Flood across changed portals and revisit unaffected components only when a boundary changes. | Same islands and anchors as full flood on randomized edits, including long bridges, deletions and joins. |
| Sparse fields | Compare current copy-on-write pages with chunk-local occupancy bitsets, run lengths and a sparse page table on thin buildings and large solids. | Memory per active sample, edit amplification, lookup cost and crossover density. Keep a dense path for small full fields. |
| Reusable outputs | Share immutable collision descriptors, mass moments and template hulls. Generate expensive derivatives on workers. | Same shapes and bounds after restore. Lower main-thread p95 with no unbounded cache. |
| Paging integration | Share read-only SDF windows by block revision and terrain transform. Invalidate on edit, unload or LOD change. | Zero stale publications during viewer reentry and edits. Measure snapshot bytes and contention. |
| Frame scheduling | Budget mesh uploads, dynamic shapes, fragments and instance updates together. Prioritize input while guaranteeing stream progress. | p99, worst frame, oldest job age and starvation across repeated strokes during a collapse. |
| Debris capacity | Consolidate settled nearby material into editable sleeping clusters with reversible ownership. Reserve room for active foreground debris. | No unexplained loss under pressure. Measure wake-up latency, shapes, draw calls, samples and disk size. |

Start with the existing Y-contiguous storage and small independent object
grids. Compare against identical seeds, edits and outputs before replacing
any storage layout. A sparse octree for distant terrain does not by itself
speed up local connectivity or fix bad contact geometry.

### 8. Persistence, networking and release

- Version component and material IDs, damage, joints, pending work, poses,
  local centres and velocities. Test interruption before and after each
  commit point, stale results after unload and rollback after partial writes.
- Keep authoritative structural edits in the standalone server. Replicate
  object generations and ownership changes separately from the existing
  LOD0 terrain block protocol. Reject duplicates and replay old events
  without applying impulses twice. Offer state correction for divergent
  rigid-body solvers.
- Run the complete matrix on Godot Physics and Jolt, cold and warm caches,
  low/medium/high profiles, desktop and a real mobile device. Check 20
  endurance circuits, one extended soak and a clean checkout on a second
  machine. Report untested combinations explicitly.

## Measurement protocol

Start with the [existing project targets](COAST_BENCH.md#product-goals).
At 1080p and a 60 FPS cap, edit-to-next-frame p50 ≤33.3 ms and p95 ≤50 ms,
collapse and debris frame p99 ≤20 ms and maximum ≤50 ms. Uncapped, require
a worst rolling second ≥60 FPS. Compare CPU, GPU and physics costs using
separate timings. Run at least three repetitions on the same host and
report both median and worst cases. Track queue bytes, active bodies,
colliders, dirty tiles and memory after warm-up. Measure gameplay with a
real display. The fixed-step check below isolates physics behaviour.

```sh
cargo test --locked -p voxel-core --lib destruction::
cargo test --locked -p voxel-core --test destruction_volume --test destruction_support
cargo build --locked --release -p voxel-gdext
bash demo/start.sh --headless --fixed-fps 60 --script res://tools/castle_motion_check.gd
bash demo/start.sh --headless --fixed-fps 60 --script res://tools/castle_motion_check.gd -- --single
bash demo/start.sh --headless --fixed-fps 60 --script res://tools/castle_motion_check.gd -- --bridge
bash demo/start.sh --headless --fixed-fps 60 --script res://tools/castle_motion_check.gd -- --ten
bash demo/start.sh --headless --fixed-fps 60 --script res://tools/castle_motion_check.gd -- --cascade
```

Use a fresh save directory for each persistence series. Run district write
then read against the same directory. Check checkpoint recovery, coverage,
quality, fracture, debris, impact, damage, overload and control scenes.
Run the [workspace gate](../scripts/verify.sh), the real rendering suite
and the [standalone example](HEADLESS.md) before publishing a release.
