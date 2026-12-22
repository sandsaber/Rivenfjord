# C++ voxel engines after stage 9.1a

**Trace the first secondary choice before changing the physics backend.**
Destructible Voxel Engine (DVE) offers the closest experiment for the castle.
Cubiquity addresses a different cost, retaining several editable versions of
the same volume. Maul3D is a C17 reference for testing replay failures.
This is a source review at the linked revisions. Only Rivenfjord ran on
the Mac and A16. We have no comparative speed measurements.

## A concrete case on tick 186

In the [ten per-impact runs](PUBLICATION_REPLAY.md), Beacon entered the
simulation on tick 185. The first unscheduled group in each recording
had a request dated 186. Its root varied even with one worker.

| First unscheduled root | Mac films | A16 films | Mac headless |
|---|---:|---:|---:|
| EastWall0 | 2 | 2 | 2 |
| Court2_0 | 0 | 0 | 2 |
| NorthWall1Sill | 0 | 0 | 2 |

To reproduce the table, open each [trace](benchmarks/publication-91a/traces.zip)
with offsets `[8, 14, 34, 22]`. Take the first entry in `publications`
with a null target and read `requests`. Even for EastWall0 the films
show a commit at 190 on Mac and 195 on A16.

The [clock](../demo/fortress/publication_clock.gd) records surviving groups.
It cannot tell us whether the input sets differed or two candidates traded
places. The [debris queues](../demo/addons/rivenfjord/debris.gd#L988-L1103)
cap entries at eight and dispatch the first key. The
[district](../demo/fortress/district.gd#L570-L621) can choose a ready group
in per-impact mode. Only uniform delay enforces strict input order here.
[Overload](../demo/fortress/district.gd#L857-L881) also submits cuts.
These are places to observe. The traces do not establish which path was
responsible.

## Which differences matter?

By the end of the ten runs, 16 source objects had shed material in every
run. Each run affected 20–24 distinct sources. For instance, CaveGate
shed material in six runs and CaveGateBase in two. Count unique source
IDs in each trace's `releases` with positive detached samples. The
[collector](../demo/tools/rockfall_route.gd#L194-L209) measures material
leaving the source. It does not test whether a gate is passable, a support
still carries load or a saved world restores the same opening.

Treat short-lived cosmetic chips as free to vary once they cannot affect
gameplay. For an authoritative session, compare the clients with the same
server at a settled tick and after reload. Check openings, remaining
supports, collision ownership and damage to players. Keep the trajectories
of harmless debris out of that acceptance test. These ten independent
simulations cannot establish a multiplayer desync.

## DVE · budget work by tick

DVE uses a [Jolt contact listener](https://github.com/HiroSakuraba/destructible-voxel-engine/blob/a996ba5076844bec18d9787c5f80de7ef733ede0/src/physics_jolt_backend.cpp#L287-L375)
and estimates collision response at the manifold. Keep that estimate
separate from any impulse reported after solving.

Its [destruction queue](https://github.com/HiroSakuraba/destructible-voxel-engine/blob/a996ba5076844bec18d9787c5f80de7ef733ede0/src/game_world.cpp#L1698-L1743) captures the
local hit point on submission. The front job consumes a fixed allowance of
work each tick. Leftover units can serve later requests. A revision check
guards the commit. The [resumable job](https://github.com/HiroSakuraba/destructible-voxel-engine/blob/a996ba5076844bec18d9787c5f80de7ef733ede0/src/resumable_destruction.cpp#L42-L185)
advances through bricks, connectivity, geometry and collision boxes.
One brick and one frontier visit each cost one unit despite different CPU
costs. A large job can delay everything behind it. The
[restore path](https://github.com/HiroSakuraba/destructible-voxel-engine/blob/a996ba5076844bec18d9787c5f80de7ef733ede0/src/game_world.cpp#L3290-L3309) rebuilds unfinished
work by replaying the saved unit count.

**Try first.** Preserve parallel preparation. Record a stable sequence
for conflicting cuts and compare it with completion order. Count tiles,
fragments and proxy boxes alongside elapsed time. Apply the same work
allowance to one and four workers in a replay. Measure missed ticks,
worst frame time on A16 and input latency for an unrelated wall. Keep
the old collider until the whole replacement passes validation. A fixed
work allowance alone cannot guarantee an 8 ms slice.

Also adapt the [falling block test](https://github.com/HiroSakuraba/destructible-voxel-engine/blob/a996ba5076844bec18d9787c5f80de7ef733ede0/tests/test_weathering_damage.cpp#L326-L355)
to the fifth stone. Move and rotate a fragment between hit and commit,
then check the cut in local coordinates. This isolates an error that
matching commit ticks would miss.

## Cubiquity · share unchanged volume data

[Changing a shared node](https://github.com/DavidWilliams81/cubiquity/blob/cf5125c264c6bb58871b8276c475a6ad586eb243/src/library/storage.cpp#L152-L167) copies
it before updating its child. A [checkpoint](https://github.com/DavidWilliams81/cubiquity/blob/cf5125c264c6bb58871b8276c475a6ad586eb243/src/library/storage.cpp#L358-L393)
keeps the previous root. A separate [merge](https://github.com/DavidWilliams81/cubiquity/blob/cf5125c264c6bb58871b8276c475a6ad586eb243/src/library/storage.cpp#L208-L284)
deduplicates subtrees, compacts storage and rewrites indices.

**Stage 9.5 result.** The [five-tower inventory](TOWER_STORAGE.md) found
no identical 4 KiB pages after template reuse. Sharing exact blocks of
eight distances within each template saved 1,086,024 bytes. The field
keeps its existing copy-on-write pages and stable archive indices.

**Original experiment.** Profile retained bytes and copy time during a
save overlapping a tower cut. If copying dominates, prototype immutable
pages on one repeated tower template with a private changed-page list per
instance. Compare peak bytes, save time and edit latency. Check that the
old snapshot stays readable after a second cut and reload. Keep compacted
node indices out of persistent identities. A world-wide storage rewrite
would leave the tick-186 choice unresolved.

## Maul3D · test rejected edits

Its [replay container](https://github.com/Rawframe-Project/maul3d/blob/0c59974a8da10ab5de9a4d9031d3ae2124cda995/src/replay.c#L98-L158) combines a snapshot,
command journal and expected final hash. Its [voxel tests](https://github.com/Rawframe-Project/maul3d/blob/0c59974a8da10ab5de9a4d9031d3ae2124cda995/test/test_replay_voxel.c#L124-L179)
alter a recorded cell, require replay to reject it and check that the world
hash is unchanged. For our server, replay a cut against a stale source
revision and verify that ownership, reservations, colliders and terrain
stay intact. Restrict exact comparisons to discrete state. Report pose
and velocity errors separately across Godot builds.

## Proposed 9.1b experiment

1. Capture ticks 184–196 before queue limits, at acceptance, at group
   selection and at commit. Record the cause, source, target, generation,
   local hit, score, rejection reason and ordered members. Use persistent
   IDs so a different allocation order cannot change a tie.
2. Compare candidate sets before comparing order. If the sets already
   differ, inspect body poses and contact manifolds before dispatch.
   If they match, replay reversed callback order including nine competing
   targets. Check the same eight survive and the same cut wins.
3. Repeat the ten trials with the original motion threshold. Report the
   first difference and all late commits. Preserve the baseline behavior
   for ordinary play until latency and secondary motion have been measured.

## Castle experiments after 9.1b

The [split debris runs](SPLIT_DEBRIS.md) reduced the direct piece count
from 39 to 20. Secondary hits fell from 18 to 4 in the Mac films but rose
from 6 to 7 on the phone. The A16 baseline and split films detached 395
and 318 samples respectively from EastWall0. The uncaptured A16 repeats
gave the same pair of counts. To check this, sum the third field of
`releases` for that source in each [trace](benchmarks/debris-91b/traces.zip).
These observations do not identify a cause. They show why a smaller
body count alone cannot decide which collisions to suppress.

### 1. Maul3D (C17) · count missing events first

The [fracture sweep](https://github.com/Rawframe-Project/maul3d/blob/0c59974a8da10ab5de9a4d9031d3ae2124cda995/src/voxel_fracture.c#L12-L154) visits cells in
a fixed order. An island event carries the shape generation, bounds,
centre, size and an optional list of cell indices. The sweep can run out
of space for either the list or the event itself. It signals the two
conditions separately. The [event reader](https://github.com/Rawframe-Project/maul3d/blob/0c59974a8da10ab5de9a4d9031d3ae2124cda995/src/world_events.c#L94-L106)
exposes dropped fragments and the [step reset](https://github.com/Rawframe-Project/maul3d/blob/0c59974a8da10ab5de9a4d9031d3ae2124cda995/src/world_events.c#L188-L198)
clears that count.

In Rivenfjord a [moving body](../demo/addons/rivenfjord/debris_body.gd#L185-L219)
can spend its one hit when the pool accepts a contact. The
[pool](../demo/addons/rivenfjord/debris.gd#L1060-L1103) can coalesce it
with a stronger contact or discard it later if the target is busy.
The final hit count cannot distinguish either case from a quiet landing.

Record per-tick counts of candidates, replacements, full queues, rejected
dispatches and committed damage. Keep the winning source, generation,
target and score. Start with ticks 184–196. Present nine distinct targets
in both orders to an eight-entry queue, then try two pieces hitting one
target. Check which bodies spent their hit. A missing diagnostic record
must never remove material. Retain the current atomic handoff.

### 2. DVE (C++) · measure contacts between loose pieces

The [Jolt filter](https://github.com/HiroSakuraba/destructible-voxel-engine/blob/a996ba5076844bec18d9787c5f80de7ef733ede0/src/physics_jolt_backend.cpp#L163-L185) rejects
a pair only when both moving objects use the debris class. It still
allows that class to hit static and regular moving bodies. The
[queued split](https://github.com/HiroSakuraba/destructible-voxel-engine/blob/a996ba5076844bec18d9787c5f80de7ef733ede0/src/game_world.cpp#L1753-L1819) gives full collision
to the primary component of a structural parent. Its capacity policy
also allows excess fragments to disappear. That would violate the
sample accounting used in the castle.

First count loose-piece pairs in a pile and at the gate. If they dominate
physics time, test pair filtering on small, independent pieces in a
separate replay. Keep the player, walls, projectiles, joined bodies and
supports collidable. Preserve ray picking. Check whether two pieces can
now overlap, plug a doorway differently or change a subsequent strike.
Compare uncaptured A16 physics time, clearance and damage after reload.
Reject the change if the player can walk through a different opening.
The [server adapter](../voxel-jolt/src/lib.rs#L88-L93) rejects unsupported
masks, so a client-only layer change cannot implement a server policy.

### 3. Cubiquity (C++) · scale visual detail with visible surfaces

Its [extractor](https://github.com/DavidWilliams81/cubiquity/blob/cf5125c264c6bb58871b8276c475a6ad586eb243/src/library/extraction.cpp#L72-L126) can emit one
instance for a uniform region or visit exposed boundary cells. The
[instancing demo](https://github.com/DavidWilliams81/cubiquity/blob/cf5125c264c6bb58871b8276c475a6ad586eb243/src/application/commands/view/instancing_demo.cpp#L91-L114)
uploads the selected records when its data changes. The output cap
limits writes while the extractor can keep scanning.

Our [effect](../demo/addons/rivenfjord/fracture_effects.gd#L54-L99)
already batches chips per emitter. If peak particle cost warrants it,
sample positions from newly exposed faces already available in the
worker output. Use a single coarse burst at distance and a bounded set
of coloured splinters close up. Stop sampling at the budget. Compare
close-up coverage on timber and stone, CPU time and draw calls. The
same hit with visuals disabled must still produce identical saved
fragment deltas. This experiment needs no new volume storage format.
