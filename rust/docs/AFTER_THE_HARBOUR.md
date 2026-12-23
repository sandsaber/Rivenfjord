# After the harbour

The [district trials](LIVE_DISTRICT.md) left 18 of 48 panels asleep at
tick 780. Those pieces became static boxes. Removing a support beneath
one can leave a floating wall. A fully retired lot also loses collision.
This is the first problem to solve before increasing the number of hits.

## 1. Wake a supported pile

[Box2D's simulation islands](https://box2d.org/posts/2023/10/simulation-islands/)
group interacting bodies for sleep and wake. A pile can span two lots, so
a street address is a poor boundary for deciding which bodies may sleep.
[Jolt 5.7](https://jrouwe.github.io/JoltPhysicsDocs/5.7.0/) documents that
removing a body alone does not wake its neighbours. Our pinned Oxijolt
2.0.1 wrapper already wakes nearby dynamic bodies in
`src/body/access.rs::remove_body`. A fixed replacement cannot respond.

Run the [control](../voxel-jolt/tests/wake.rs) from `rust/` with
`cargo test --locked --release --manifest-path voxel-jolt/Cargo.toml --test wake -- --nocapture`.
Two blocks rest for 180 ticks. Remove the pier and step 30 more times.
A third block sits on an independent pier 10 m away.

| State at the cut | Lower drop | Upper drop | Distant drop |
|---|---:|---:|---:|
| Native sleep | 1.255 m | 1.174 m | 0 m |
| Replaced with static boxes | 0 m | 0 m | 0 m |

**Proposed 11.1.** Keep native sleepers while a pile touches a live body.
Index contacts across lot boundaries. Store a cold pile as local poses,
bounds and supporting IDs. Restore its dynamic bodies before an overlapping
edit or approaching impact. Wake the affected pile on the server. Keep
the eight live slots and queue overflow explicitly. The current experiment
only tests a two-block stack. It does not yet change the harbour policy.

Repeat the cut across lots 108 and 109, after a save, and again after both
lots cool. Check for suspended panels, a false wake on the ridge, lost
collision, delayed impulses and rollback after a damaged save. Record
step p99, wake count, bytes to rejoin and A16 frame tails. The phone
continues to render authoritative poses.

## 2. Let intact rooms fall together

[Epic's Chaos overview](https://dev.epicgames.com/documentation/unreal-engine/destruction-overview)
describes grouping pieces into a single rigid body and breaking connections
under strain. Rivenfjord already has compound castle hosts. Try a room
as one host with stable wall IDs, then split only the struck joint. Compare
against all 48 panels under the same gallery cut. Check mass, centre of mass,
angular motion, doorway clearance and persistence of a half-detached roof.
The smaller active set could reduce server work and traffic. Mesh rebuilds
at the split could cost the A16 a frame, so keep the room mesh ready.

## 3. Replace the timed pier cut with load failure

[NVIDIA Blast's stress solver](https://docs.omniverse.nvidia.com/kit/docs/blast-sdk/latest/docs/api/extensions/ext_stress.html)
uses a support graph with separate limits for compression, tension and
shear. Feed the 9.2 bearing reactions and 9.3 impact work into the two
room joints. Hold room mass constant and vary the hit point. A repaired
pier must survive the same load that breaks the damaged one. Keep the
105-tick cut as a control. Bound solver iterations on the server and send
only changes of ownership and resulting poses to clients.

## 4. Flood connected cellars

[Barotrauma's Gap implementation](https://github.com/FakeFishGames/Barotrauma/blob/master/Barotrauma/BarotraumaShared/SharedSource/Map/Gap.cs)
varies update frequency with flow and limits transfers to available room
capacity. Try two cellar volumes linked by a door sill, then a collapsed
floor to a third cellar. Use the union of open cells to avoid counting
overlapping breaches twice. Apply all transfers from the same pre-step
levels, cap outgoing volume per room and wake adjacent rooms when a door
opens. Check conservation in integer millilitres, reverse flow, a blocked
drain and recovery mid-transfer. Render only visible surfaces and jets on
the A16. Keep authoritative item buoyancy at the physics rate.

## 5. Measure a panel-aligned delta

[Glenn Fiedler's snapshot compression study](https://github.com/mas-bandwidth/gafferongames/blob/main/content/post/snapshot_compression.md)
compares a change bitmap with lists of changed indices. Our packed9 blocks
start after the town header. Lot headers shift the alignment, so a moving
panel can dirty two blocks. Replay the same snapshots with one bit per
panel, then choose a sparse index list only when the encoded payload is
smaller. Measure bytes including base64 and the A16 decode cost. Require
identical reconstructed bytes after a skipped frame, a join and a change
of layout. Keep the current full keyframes as recovery points.
