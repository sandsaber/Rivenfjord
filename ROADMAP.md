# Rivenfjord roadmap

**Goal · A standalone voxel engine with a Rust core**

Rivenfjord owns the voxel world, editing, geometry, destruction and
persistence. Godot is the first full integration and the main playable
test environment. Keep the core usable without a Godot runtime, scene
tree or types. The [Rust host](rust/riven-host/README.md) renders a saved wall
or streams the mine and restores cuts across chunk boundaries.

Use the [standalone Rust core](rust/docs/HEADLESS.md) directly or integrate
it through the Godot 4.7+ GDExtension. The
[playable demo](rust/demo/README.md) uses four or five levels of terrain detail,
a seeded coast and editable buildings. See the [feature matrix](doc/source/status.md)
for integration limits and the [migration report](REPORT.md) for the original
C++ comparison.

## Delivery sequence

The [G–N proposal](research/ENGINE_PLAN.md) starts after F4 and awaits
review. G1 tests load redistribution in a furnished two-storey house.
H covers the complete element and interaction inventory, including
wood species. The proposal keeps the parallel R&D 5 branch separate.

The [A–F plan](research/PLAN.md#delivery-sequence) keeps the next
milestones and [deferred ideas](research/PLAN.md#ideas-to-revisit)
together. [Stage A](research/stage-a/README.md) consolidated cube
collision and water updates. The [adoption register](research/ADOPTION.md)
links each study to its consumer. Stage B tested the mutable world.
[C6](research/c6-rollout/README.md) brought repeated anchor repair and
lighter mine ticks into the playable build.

The [demo gallery](doc/source/demos/index.md) and
[engineering index](rust/docs/README.md) connect each demonstration to
its implementation and measurements. [D1](research/d1-host/README.md)
matched the Godot control on Mac, A16 and S26 Ultra. [D2](research/d2-stream/README.md)
verified two edited seams after eviction and restart. [D3](research/d3-prefetch/README.md)
stages the next two chunks and rejects invalidated meshes. [D4](research/d4-aim/README.md)
adds free digging and restores the player's cuts. [D5](research/d5-saves/README.md)
saves in the background and checks recovery during a write. [D6](research/d6-roofs/README.md)
restores a falling span and checks passage after the roof lands.
[D7](research/d7-flood/README.md) restores a moving flood and the
roof together. [D8](research/d8-timber/README.md) restores a timber jam
before pressure breaks the pins. [D9](research/d9-drift/README.md)
checks freely rotating timber and a blockage caused by the opening
itself. [D10](research/d10-twin/README.md) restores a second blockage
and reuses validated terrain across reloads. [E1](research/e1-support/README.md)
shares a Rust support graph across the mine, castle and harbour town.
[E2](research/e2-retry/README.md) handles repeated cuts and restores
falling beams and damaged rooms without releasing them twice.
[E3](research/e3-contacts/README.md) tracks changing contacts on the
189-member castle and checks the order of the falling roof sections.
[E4](research/e4-bridge/README.md) measures the reactions on two bridge
seats and checks the load that brings down the middle span.
[E5](research/e5-rejoin/README.md) restores the falling span and cart
on a replacement Jolt server. The bridge, mine and Rift use one replay
check before accepting new clients.
[F1](research/f1-api/README.md) verifies region loading, a seam edit,
visual meshes, collision triangles and persistence in an independent
Rust application.
[F2](research/f2-castle/README.md) verifies live castle saves with
the same replay check. The journal preserves the order of wall cuts
even when the server restarts before their scheduled tick.
[F3](research/f3-recovery/README.md) measures both slots over 23,400
ticks. Rebuilding an active solver from an intermediate save lost
agreement. One continuous replay through both slots passed the comparison.
[F4](research/f4-rejoin/README.md) enables that path on the live server.
Two Godot clients rejoined after a process kill with a healthy pair and
again with the newer file truncated.
Bindings come later.
Public release remains on hold.

## Research status

[B1](research/cave-water/README.md) connected stacked chambers through
a cut across two pages, then restored the falling water. The
[B2 comparison](research/rift-eviction/README.md) restored a Jolt region
after two process deaths. [B3](research/mine-haul/README.md) checked
footing and cart clearance through a moving gate and a roof fall. The [mine guide](doc/source/mine.md)
shows which features run today. The [research plan](research/PLAN.md)
tracks completed studies, negative results and proposed experiments.

[R&D 4.0](research/rd04-method/README.md)
profiled mining and established the controls for water, sand and timber.
[R&D 4.1](research/rd04-1-journal/README.md) rejected late mesh and
collision results on three devices. The journal remains opt-in.
[R&D 4.1a](research/rd04-1a-timber/README.md) compared pine and oak
under the same load. [R&D 4.2](research/rd04-2-shared/README.md) shares
work selection across mesh, collision and support in the mine experiment.
[4.2a](research/rd04-2a-grains/README.md) checked dry sand and gravel,
including sleep, wake and slope bias. [4.2b](research/rd04-2b-packed/README.md)
reduced mesh build time for the mine arch. The rollout checks fragmentation before packing.
[4.2c](research/rd04-2c-room/README.md) tested a baked harbour room
and local support components. [4.2d](research/rd04-2d-inertia/README.md)
checked mixed-material inertia through two cuts in flight.
[4.2e](research/rd04-2e-purr/README.md) measured page sharing with
[PurrHash](research/PURRHASH.md), now the default fingerprint for
opt-in edit-page sharing. [4.3](research/rd04-3-selection/README.md)
tested two policies for visible faces and occupancy columns. Neither
beat fixed local updates consistently. The [engine rollout](research/rd04-rollout/README.md)
covers greedy meshes, dry grains, palette changes and repeated mass queries.
[4.3a](research/rd04-3a-hybrid/README.md) opened and repaired a doorway
by expanding one bearing. The load controls stayed separate.
[4.4](research/rd04-4-deck/README.md) coupled a failing deck, wet deposits
and a water grid. [4.5](research/rd04-5-dispatch/README.md) kept the
small synchronous jobs on the CPU after checking two threads and
hardware compute. [4.6](research/rd04-6-recovery/README.md) restored
the released beams, sediment and water after process termination.
[4.7](research/rd04-7-grouping/README.md) measured the combined
update on a grid. Independent readers beat the retained journal on
CPU time in both scenes. [4.7a](research/rd04-7a-transient/README.md)
removed history from the shared path. This reduced CPU cost relative
to the journal but missed the frame target against independent readers.
[4.7b](research/rd04-7b-faces/README.md) reduced face uploads with a
compact buffer and validated its active prefix on real hardware.
The [R&D 4 review](research/rd04-results/README.md) records the
decisions and limitations. [Deep Shift](research/streamed-mine/README.md)
restored a flooded mine during its second collapse on all three devices.
The [combined study](research/adaptive-grouping.md)
still needs continuous rigid motion. The standalone host covers a wall and a streamed mine.
Other engine bindings come later. Keep the
[city stress test](research/PLAN.md#final-city-stress-test) for the end.
Public release remains on hold.

## Shattered Coast

Start with the [destruction implementation plan](rust/docs/DESTRUCTION_PLAN.md)
for priorities, acceptance criteria, current work and commands to resume
on another machine. The demo uses Jolt Physics by default. The server has
[Rapier](rust/docs/SERVER_PHYSICS.md) and [native Jolt](rust/docs/NATIVE_PHYSICS.md)
pilots with a shared replay harness. Jolt is the selected server backend.
The [cold restart](rust/docs/CASTLE_RESTART.md) resumes a live collapse
in a new process.
The default voxel core stays independent of both physics engines.

The [14 December checkpoint](rust/docs/COAST_CHECKPOINT.md) records earlier
builds and hardware tests. Use the current plan for the handoff and
the [release gate](rust/docs/RELEASE_GATE.md#the-exit-with-a-failed-shutdown-r9)
for terrain shutdown recovery.

The [fortress demo](doc/source/shattered-coast.md) and [destructible actor](doc/source/fracture.md)
extend Rivenfjord beyond the pinned API. `RivenVolume` owns the sampled
field, local mesh changes and versioned deltas. The actor keeps an intact
source until the first edit, then publishes visual and collision geometry.
[Physical impacts](doc/source/fracture.md#knock-material-loose) transfer
struck material into editable bodies. The pool prepares the bodies before
the static surface changes. The [rockfall](doc/source/shattered-coast.md#record-the-rockfall)
checks the material balance and follows a fifth stone into a moving roof.
[Chain impacts](doc/source/fracture.md#chain-impacts-and-overload) use
material profiles. The [Coast pack](rust/docs/MATERIALS.md) adds charred
wood to the original six materials. [Heat and water](doc/source/shattered-coast.md#heat-a-timber-wall)
affect local samples. A support can fail under its load even before
an edit removes any wood.

See the [architecture audit](rust/docs/ARCHITECTURE_AUDIT.md), [device bake
experiment](rust/docs/COMPUTE_PROBE.md) and [benchmark protocol](rust/docs/COAST_BENCH.md).
The [Radeon measurements](rust/docs/benchmarks/README.md) cover rendering
throughput and frame-time tails. A [software Vulkan run](rust/docs/benchmarks/runtime/README.md)
exposed a streaming failure on a return flight. The fixed terrain now
checks coverage on every circuit. Four [Radeon resets](rust/docs/benchmarks/README.md#device-interruptions)
interrupted hardware trials, including [collapse on Godot 4.8](rust/docs/benchmarks/godot-4.8/README.md#reserved-window)
with competing-process checks. Investigate the desktop resets before
repeating the ten-minute test and the release matrix on that host.
Reserve the machine and use the [workload checks](rust/docs/COAST_BENCH.md#check-for-other-godot-workloads)
to keep other Godot processes out of the comparison.

The [castle motion review](rust/docs/CASTLE_MOTION.md) records the
original upward jumps. Connected pieces now enter physics together.
[Frame and motion measurements](rust/docs/SURFACE.md) track continuity
and the remaining slow frames on the Galaxy A16 separately.

The [load fixtures](rust/docs/STRESS.md) cover a beam, loss of one
arch support, repair and asymmetric tower cuts. [Moving fragments](rust/docs/PRESENTATION.md)
now share a display pose with their trim and signal overload before failure.
[World damage](rust/docs/WORLD_DAMAGE.md) now connects terrain, timber and
moving fragments. [Stage 6.1](rust/docs/INTERIORS.md) opens the five towers
and furnishes the cabin and hall. [Stage 7](rust/docs/MOTION_LATENCY.md)
measures first motion during flight and requests terrain collision early
for a foundation under sustained aim. [Stage 8.2](rust/docs/LIVE_CASTLE.md)
connects two clients to one Jolt authority and supports joining during
a restored collapse. [Stage 8.3](rust/docs/CASTLE_NETWORK.md) sends
lossless deltas and measures traffic, receipt times and frame age on
both devices. [Stage 8.4](rust/docs/CASTLE_EDITS.md) supports breaking
compounds during flight and rejoining the changed world.
[Stage 8.5](rust/docs/CASTLE_STRESS.md) tests eight clients under
sustained load, including real TCP disconnects on a controlled local link.
[Stage 8.6](rust/docs/CASTLE_RECOVERY.md) restores the edited castle
after a server crash and accepts new hits on the recovered groups.
[Stage 8.7](rust/docs/FRAMES_AND_SAVES.md) measures mobile rendering and
moves dynamic checkpoints to a background writer.
[Stage 8.8](rust/docs/RELEASE_88.md) tests the macOS packages, repeats
the eight-client session and records recovery with background saves.
[Stage 9.1](rust/docs/PHYSICS_REPLAY.md) compares one and four workers,
tracks contacts and measures energy in a passive control and the castle.
[Stage 9.1a](rust/docs/PUBLICATION_REPLAY.md) reproduces the four direct
publication ticks in the rockfall test. Secondary impacts still vary.
[Stage 9.1b](rust/docs/SPLIT_DEBRIS.md) separates local chips from the
physical pieces of a direct hit and compares both modes on Mac and A16.
[Stage 9.1c](rust/docs/SECONDARY_CONTACTS.md) ranks secondary hits and
checks which small fragments can pass through one another.
[Stage 9.2](rust/docs/GALLERY_LOADS.md) tests gravity loads across a
timber gallery before and after the two props withdraw.
[Stage 9.3](rust/docs/LANDING_JOINTS.md) measures which joint fails when
a timber or masonry span lands on two posts.
[Stage 9.4](rust/docs/DEFERRED_CUTS.md) resumes a pending hit on a
moving block after a process stop during a save.
[Stage 9.5](rust/docs/TOWER_STORAGE.md) shares repeated distance blocks
in the five castle towers. Retained voxel buffers fell by 59.6% after
two impacts with the first wall snapshot still live.
[Stage 9.6](rust/docs/SLUICE.md) releases a rock when the last terrain
contact disappears and floods a cellar through broken glass.
[Stage 10](rust/docs/LIVE_FLOOD.md) ties the breach to the east wall on
one Jolt server. Mac and Galaxy A16 clients matched on all 261 updates.
[Stage 10.1](rust/docs/LIVE_BREACHES.md) adds three breaches at different
heights. Both clients saw the upper jet stop as the reservoir drained.
[Stage 10.2](rust/docs/LIVE_DRIFT.md) adds six Jolt bodies in the cellar.
Timber floats, masonry sinks and the displaced volume raises the waterline.
[Stage 10.3](rust/docs/LIVE_GRAPHICS.md) selects high quality on the tested
Galaxy S26 Ultra and limits exterior rendering in the A16 cellar view.
[Stage 10.4](rust/docs/LIVE_TOWN.md) surrounds the castle with four town
districts and compares a shared flyover on all three devices.
[Stage 10.5](rust/docs/LIVE_IMPACT.md) lets a falling castle tower crush
houses. Jolt activates nearby lots and saves the moving panels.
[Stages 10.6–10.9](rust/docs/LIVE_DISTRICT.md) cover one secondary hit,
independent house sections, resting debris, snapshot deltas and repeated
Mac and A16 trials. [Stage 11.1](rust/docs/SUPPORT_WAKE.md) removes one
quay bay and wakes the pile resting on it.
[Stage 11.2](rust/docs/REPEATED_SUPPORTS.md) lets players cut individual
halves of those bays after a house breaks. [Stage 11.3](rust/docs/ROOM_COLLAPSE.md)
lets players remove the ground-floor walls of a building and drop its upper
storeys as one body. The town experiments remain opt-in. The separate
[voxel flow study](rust/docs/VOXEL_FLOW_STUDY.md) compares discharge kernels
using the seven cellar openings.

The [research notes](research/README.md) track experiments independently
of gameplay stages. [R&D 1](research/rd01-support/README.md) measures
when cached anchor paths pay for themselves on a destructible tower.
[R&D 1.1](research/rd01-1-adaptive/README.md) tests a density threshold
and a limit on local repair across four structures.
[R&D 1.2](research/rd01-2-projection/README.md) reuses geometric
queries at shared corners while preserving each face’s material and UVs.
[R&D 1.3](research/rd01-3-surface/README.md) indexes vertical ray
candidates for overlapping shells.
[R&D 1.4](research/rd01-4-blocks/README.md) shares exact convex boxes
between support and compound collision.
[R&D 1.5](research/rd01-5-slices/README.md) tests arbitrary planar cuts,
conservative interior simplification and graph Voronoi fracture.
[R&D 1.6](research/rd01-6-punch/README.md) tests live punch contacts
and defers cut surface reduction until after the last stroke.
[R&D 1.7](research/rd01-7-budget/README.md) measures viewport GPU
time and limits the work spent replacing cut surfaces per frame.

### CPU and GPU research

[R&D 1.8](research/rd01-8-compute/README.md) measures the cost of
finding exposed voxel faces, moving data and waiting for the GPU.
The [experiment plan](rust/docs/DESTRUCTION_PLAN.md#cpu-and-gpu-research)
keeps the CPU reference available on servers without a rendering device.
[R&D 1.9](research/rd01-9-direct/README.md) builds and draws exposed
quads directly on the GPU. It reduced host work on all devices, while
the A16 frame interval increased on the largest grid.
[R&D 1.10](research/rd01-10-scheduler/README.md) compares a local
scheduler with fixed CPU and GPU paths on identical revisions. The
scheduler uses queue delay, recent frame intervals and field residency.
[R&D 1.11](research/rd01-11-endurance/README.md) adds transition cost
estimates and pacing during sustained load. The study records device
signals, repeated work, frame intervals and recovery.
[R&D 1.11a](research/rd01-11a-probes/README.md) compares a fixed probe
interval with adaptive timing and a control that disables forced probes.

[R&D 1.12](research/rd01-12-city/README.md) closes this series with
three clients sharing a destructible city. The glass needed four builds
during flooding. Clients agreed at the restored checkpoint, but nine
of 53 building pieces ended more than 10 cm from their uninterrupted
positions. Test the effect on gameplay before relying on replayed motion.

The [staged adoption plan](rust/docs/DESTRUCTION_PLAN.md#staged-adoption-from-other-engines)
puts internal load paths first, followed by material failure, recovery,
storage and world interactions. Later stages are proposals.
Elastic bending, fatigue, sharper texture
seams, streaming one large source and moving collision under a fixed
body budget remain open.

### Large debris fields and later scenes

[Paper hypothesis](research/adaptive-grouping.md) — compare independent
optimisations with shared tracking of changes across geometry, physics,
fracture and water. Measure combined cost and verify gameplay outcomes.

[R&D 2 · GPU debris](research/rd02-debris/README.md) tested four and
sixteen simultaneous bursts on the harbour quay. A16 lost its Vulkan
device at 1,048,576 fragments. Mac and S26 Ultra finished at 99.0 and
10.4 draws per second respectively. That test advanced one
1/120 s step per draw.

[R&D 2.1 · Real-time debris budgets](research/rd02-1-realtime/README.md)
decoupled the clock from drawing. At 30 Hz, 180 steps took about
1.5 seconds on all three devices. The controller picked 2,048 to
131,072 fragments before each burst. A16 stepped down from 16,384
to 2,048 after the first close view. The test excluded setup and
kept each burst separate.

[R&D 2.2 · Group motion and local break-up](research/rd02-2-groups/README.md)
cut body updates by 36% during two overlapping waves. The frame-time
benefit did not repeat. Keep grouping experimental. A16 ran a 6,912-piece
tier at about 22.6 ms p95. Measure regrouping costs before merging
pieces that have already separated.

[R&D 2.3 · Local debris in a shared city](research/rd02-3-city/README.md)
connected the effect to the loss of the final bearing at house 117.
All clients agreed on wall cover, damage and flooding with 6,912 to
32,000 local pieces. A16 spent 3.12 seconds preparing the effect before
connecting. Keep gameplay debris on the Jolt server and measure startup
before enabling this by default.

[Character animation · Harbour square](research/harbour-walk/README.md)
compared a fixed view, a camera pass, 1, 10, 50 and 100 walkers and a
100-person control with held poses. Mac and S26 Ultra stayed near
120 FPS. A16 averaged 53.3 FPS with 100 walkers. The resident terrain
reported no mesh rebuilds or uploads during the timed passes.

[Navigation · Harbour crossing](research/harbour-routes/README.md)
adds a shared exit field and step reservations. Closing the passage
diverted 39 of 100 residents. Last arrival rose from 17 to 29 seconds.

[Congestion and four-step forecasts](research/harbour-flow/README.md)
reduced the last arrival for 100 residents from 29 to 18 seconds after
the closure. Keep the forecast optional. Four of 64 separate doorway
trials finished one step later.

[Two closures and assigned exits](research/harbour-crossing/README.md)
tested 1 to 1,000 residents with three market destinations. Outbound
lanes eliminated immediate reversals on this map but slowed smaller
groups. The [pedestrian planner](rust/riven-crowd/) is a standalone
Rust crate. Keep destination assignment and crowd experiments outside
the voxel core. Future engine work should expose changes to passable
surfaces and support after edits. The application decides how to handle
an occupied collapse cell or a change of destination.

**Next character tests.** Add moving machinery, wind in foliage and lights with
shadows in separate passes. Measure the miner's headlamp separately
from crystal emission. Finish with collapse and flooding together.

### The abandoned mine beneath the castle

The [playable expedition](rust/demo/README.md#abandoned-mine) starts on
the walkway at the foot of the castle stairs. Eight connected routes
cross at two elevations. A headlamp casts shadows, a trolley carries a
lantern and a timber balcony overlooks the flooded shaft.
The [first tour](research/abandoned-mine/README.md) checks clearance,
lighting and frame times on Mac, A16 and S26 Ultra.

[R&D 3 · Crossing mine passages](research/rd03-mine/README.md)
tested two levels, support loss, a bypass and saved edits on all three
devices. Filtering cuts by block sped up the carving test by 6.9–8.7×.

The [gold working face](research/ore-collapse/README.md) adds a mineable
voxel seam and two timber supports. The roof survived extraction and
the loss of either post. Removing both released the crossbeam, six boards
and 18 rocks on all three devices. The [mesh and collision update](research/ore-updates/README.md)
now reuses the same CPU triangles and prepares effects while the mine loads.
Mining covers this one chamber. The positions of individual rocks vary between runs.

The [lower drainage level](research/mine-flood/README.md) connects to
a finite lake through an editable wall. A Jolt cave-in delayed the flood
by 5.4–6.5 seconds at the 21 m gauge. The solver tracks water passing
through rubble, over it and around it via the bypass.

In the [debris experiment](research/mine-jam/README.md), submerged
timbers and stones receive buoyancy and drag from the water grid.
A pile of sleepers held back water until the pressure difference
released the rack. The same breach left reinforced pins intact.
Test a wider range of opening sizes and jam positions before using
these loads for other structures.

The [hybrid water test](research/hybrid-water/README.md) tracks water
in the lake, on the grid and in flight. All three devices conserved volume
through a breach, a timber jam and a spillway discharge. The first water
from the spillway landed after 0.58–0.60 seconds in the flooded passage.
Repeat the jam test across particle budgets before using the hybrid
result to drive shared gameplay.

The [adaptive water comparison](research/adaptive-water/README.md)
measures how often coherent parcels can share a trajectory and how
much extra spray heavy impacts create. Keep the fixed mode for
comparison. Check the same rules on narrow streams and multiple
simultaneous falls before tuning the budget across devices.

The [water transfer test](research/water-transfers/README.md) compares
one spillway and three simultaneous falls. Updating only live instances
cut the requested particle buffer bytes by 54–56% over the route.
Frame rates changed by less than one FPS. Profile the remaining grid
and texture work before increasing the particle budget.

The [adaptive water grid](research/water-grid/README.md) merges calm
2×2 patches and restores fine cells near inlets, rubble and wet fronts.
The dense buffers and per-step classification still cost CPU time.
Keep the uniform grid as the default. The slowdown persisted on a
still 256×256 pool. Test reusing unchanged regions and avoiding dense
reconstruction separately.

The [streamed mine](research/streamed-mine/README.md) keeps four to six
of sixteen terrain chunks live. The first cave-in blocked the track and
a cross-chunk cut diverted water around it. Restarting before and after
checkpoint publication reproduced the same final state.
The [prefetch comparison](research/mine-prefetch/README.md) moved
voxel generation and meshing to a Rust worker. Deep Shift prepares
at most two detached chunks and rechecks edits before adding them to
the scene. S26 Ultra had fewer slow crossings.
[Early activation](research/mine-activation/README.md) warms Jolt shapes
outside the playable world and reuses stationary scenery. On Galaxy A16,
crossing work fell by 41% while the interval p95 stayed near 33.5 ms.
The [presentation study](research/mine-pacing/README.md) measured
43.00 fps during a walk on the 90 Hz A16. Half-scale 3D reached
59.70 fps. Keep Swappy and the current quality settings. Leave mobile
rendering policy to the Godot integration.

[Underflow](research/mine-levels/README.md) connects three stacked
galleries through two cuttable floors. Each gallery advances its own
water grid. Recovery includes water falling between floors.
The [mine contact restart](research/mine-rejoin/README.md) restores
the Jolt solver by replaying from a contact-free checkpoint. All three
clients rejoined the same local authority before a second cut.

[Rift](research/cave-water/README.md) keeps a sparse graph of void
cells while the host pages rock meshes, collision and scenery. The
lower chamber filled to its ceiling on tick 549. The neighbouring
pocket stayed dry. The [B2 server](research/rift-eviction/README.md)
released the complete region after a stone hit a beam. The Mac retried
both unacknowledged edits, Galaxy A16 received every tick and S26 Ultra
joined from a complete snapshot.

**Next mine tests.**
Use [Ghost Ship Games' cave design notes](https://steamcommunity.com/games/DeepRockGalactic/announcements/detail/4593196713081471259)
as a reference for room templates, tunnel exits and limits on surface
noise. Reserve clearance for a loaded cart before roughening the walls.
Keep the castle entrance and rail junctions fixed across test runs.

The [Fjord generator](rust/voxel-core/src/generators/fjord.rs) now
carves multiple passages per column in streamed terrain.
A [Rust test](rust/voxel-core/tests/cave_water.rs) feeds two
crossing Fjord passages into the bounded Rift solver. Measure the cost
of retaining hydraulic state outside the viewing window on larger maps.

Test two ways to mine the same vein. Leave a rock pillar in place on
the first pass, then remove it on the second and check which sections
of the roof fall. Extend the bounded stone and timber replay to those
irregular fragments after unloading and reloading the region.

[Haul Road](research/mine-haul/README.md) isolated animation, cart
motion, the gate, lamp shadows and the collapse on a straight track.
Use it as a control for a blocked junction with a working bypass.
[C1](research/c1-mine/README.md) cut page rebuilds from 176 to 21
with either local policy. [C2](research/c2-arch/README.md) verified a
stepped arch with seven moving fragments. [C3](research/c3-sluice/README.md)
tracked erosion and a hydraulic restriction across a field reload.
[C4](research/c4-policy/README.md) found no consistent advantage over
fixed local updates. [C5](research/c5-combined/README.md) tested falling
structures, rendering and checkpoint recovery. Read the [combined
findings](research/c5-combined/findings.md) for the limits of shared tracking.
[C6](research/c6-rollout/README.md) enables bounded anchor repair on
repeated queries and skips diagnostic work during normal mine ticks.
The [register](research/ADOPTION.md) identifies which callers use each result.
The [research plan](research/PLAN.md#next-goal) tracks G1, remaining recovery limits and later integration work.

<a id="r9--canonical-api-compatibility"></a>

## Godot API compatibility

See the [separate compatibility plan](rust/docs/API_COMPATIBILITY_PLAN.md)
for class coverage, deferred dependencies and review requirements.
The previous heading was R9.

### Separate maintenance task · Upstream history

Rivenfjord starts with one [attributed import](CREDITS.md) of the tree
that preceded the first Rust change. The original project retains its
4,961 commits upstream. The migration preserved all 751 Rivenfjord commits
on master through B3, including 14 merges. Only parent IDs changed inside
those commits. The [licence notices](LICENSE.md) are unchanged.

The source import and the [pinned C++ reference](rust/cpp-baseline/README.md#get-the-pinned-sources)
serve different purposes. A clean clone fetched the reference separately.
The API comparison and regenerated fixtures matched a control clone on
the same host. Three regenerated files differed from the checked-in
fixtures in both clones.

Historical benchmark reports retain the IDs they recorded. Use the
[revision table](rust/docs/benchmarks/revisions.tsv) to find the
corresponding commits. For an existing checkout, preserve local work
before switching to a fresh clone. Merging an old branch directly would
restore the inherited history.

## Delivered milestones

The R1–R8 identifiers describe the original scope of each milestone. The
sections below also record subsequent changes and known limits.

### R1 — Blocky terrain

`VoxelMesherBlocky` accepts a model library or a type library. Both bake
materials, fluids and model variants for terrain use. Mesh models support
face splitting, orthogonal rotations and cutouts. The
[blocky parity scene](rust/voxel-gdext/smoke_test/blocky_parity.gd) exercises
tiles, collision boxes, tint, fluid levels and shadow occluders.

### R2 — Variable LOD terrain

`VoxelLodTerrain` streams multi-viewer clipboxes by default. It can switch
to a single-viewer legacy octree at runtime. Split and join operations update
transition masks, visible meshes and collision coverage. Both terrain nodes
can switch between 16³ and 32³ mesh blocks while retaining the 16³ data grid.
See [terrain setup](doc/source/terrain_setup.md) and the
[LOD rendering check](rust/voxel-gdext/smoke_test/lod_render.gd).

### R3 — Replication protocol

`VoxelTerrainReplicator` sends whole edited LOD0 blocks as revisioned frames.
A peer's area loads through a data-only viewer. The client can retain a
snapshot until the corresponding block loads. The game supplies transport,
reliability and peer management. See the [protocol and limits](doc/source/multiplayer.md).

### R4 — Terrain editing

`get_voxel_tool()` returns `VoxelToolTerrain` for fixed terrain and
`VoxelToolLodTerrain` for variable LOD. The tools support batched brushes,
paste, raycasts and metadata. In streaming mode, check `is_area_editable`
before writing. LOD edits also require the affected parent blocks.
See [editing voxels](doc/source/editing.md).

### R5 — Instancing

`VoxelInstancer` streams MultiMesh and scene items over LOD0 mesh blocks.
It supports distance-based detail, colliders, fading and removal callbacks.
A shared `VoxelStreamMemory` and stable item IDs preserve edited layers across
unloads and terrain recreation. Scene items track local position, rotation,
uniform scale and removal in the original block. See [instancing](doc/source/instancing.md).

### R6 — Graph generation and editing

`VoxelGeneratorGraph.get_main_function()` exposes typed nodes, connections
and sub-functions through `VoxelGraphFunction`. The generator writes SDF,
type, single-texture and weight outputs. Range analysis, XZ caching and the
optimized execution map reduce work per section. The
[graph scene](rust/voxel-gdext/smoke_test/graph_function.gd) covers resource
round trips, live settings and output consistency. Editor polish and caching
repeated direct graph calls remain possible improvements.

### R7 — Streams and metadata

The v4 block serializer supports per-block and per-voxel metadata, including
a subset of Godot Variants under tag 32. It upgrades v2 and v3 **block
payloads** in memory. The [region reader](rust/voxel-core/src/streams/region/region_file.rs)
accepts v3 and v4 **region containers**: v4 is v3 with a CRC-32C of its
header and one per block, written under `block_checksums`. Offline
[layout conversion](doc/source/streams.md) can change region, sector and
block sizes within that format. Terrain paging
requires 16³ data blocks. A world has one writer across processes: a save
takes the exclusive lock of a `world.lock` file beside the region files and
a second writing process is refused
([streams](doc/source/streams.md#one-writer-per-world)).

### R8 — Build and verification

The [workflow definitions](.github/workflows) include Rust workspace checks,
manual Godot and Android jobs, and scheduled ThreadSanitizer, fuzz and audit
jobs. GitHub Actions settings and branch protection are repository settings.
Check the [Actions page](https://github.com/sandsaber/Rivenfjord/actions)
for actual runs. Local checks are documented in [AGENTS.md](AGENTS.md).

## Deferred scope

The seven deferred API entries are `VoxelBlockyLibraryBase` (its methods
live on both concrete libraries), `VoxelGeneratorMultipassCB`,
`VoxelToolMultipassGenerator`, `VoxelInstanceGenerator`, `VoxelStreamSQLite`,
`VoxelTerrainMultiplayerSynchronizer` and `ZN_ThreadedTask`.

Terrain GPU generation and detail rendering, SQLite, multipass callbacks,
older region containers and additional networking features require a separate
scope decision. That includes sockets or RPCs, edit deltas, reconciliation
and replication above LOD0. No release date is assigned to these items.

## Final integration work · Other engines

Revisit these proposals after the research series, character animation
and mine scenarios. Keep the [Rust API](rust/docs/HEADLESS.md) directly
usable. Stabilize the shared data model before committing to a binary
interface or supporting multiple editor and engine versions.

1. Define a small versioned C ABI in a separate crate. Build a standalone
   C++ example with scoped ownership of world handles and mesh buffers.
   Specify lifetimes, thread rules, errors and cancellation. Pass changed
   blocks in batches. Measure copies and frame stalls.
2. Build an Unreal Engine C++ plugin over that interface. Keep scene
   objects, coordinate conversion, render uploads and collision cooking
   in the plugin.
3. Build a Unity package with C# bindings over the same C ABI. Test
   native memory ownership and cleanup when unloading a scene.
4. Build a Bevy plugin directly over the Rust crates. Map terrain
   events to ECS updates and keep render state local to the host.

Use one fixture in all four hosts. Load the same world, cut through a
wall, consume changed meshes, unload, restore and compare the voxel and
collision results. Track support for the Jolt network protocol separately.
