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

### Current direction

Use the [demo gallery](../../doc/source/demos/index.md) for playable
scenes and the [engineering index](README.md) for individual reports.
[D1](../../research/d1-host/README.md) checked a standalone Rust
renderer against the rail wall in Godot. [D2](../../research/d2-stream/README.md)
checked two streamed boundaries and both passage sizes after reentry
and restart. [D3](../../research/d3-prefetch/README.md) added asynchronous
preparation and checked invalidation on a returning chunk. [D4](../../research/d4-aim/README.md)
checks camera-directed cuts and recovery. [D5](../../research/d5-saves/README.md)
moves saves off the render thread. [D6](../../research/d6-roofs/README.md)
checks roof motion during travel and reload. [D7](../../research/d7-flood/README.md)
checks flooding and simultaneous roof recovery. [D8](../../research/d8-timber/README.md)
restores a jam and checks pressure release against a fixed grille.
[D9](../../research/d9-drift/README.md) releases rotating timber from
a cut frame and measures the flow lost to a jam. [D10](../../research/d10-twin/README.md)
restores a second blockage and checks safe terrain reuse.
[E1](../../research/e1-support/README.md) uses the same Rust search
for mine supports, castle contact paths and town walls.
[E2](../../research/e2-retry/README.md) handles repeat cuts and
restores the attached set in the mine and town.
[E3](../../research/e3-contacts/README.md) follows the loss of contact
patches while both members survive.
[E4](../../research/e4-bridge/README.md) measures how a moving cart
loads the two seats of a damaged arch.
[E5](../../research/e5-rejoin/README.md) moves all 19 bodies to a
single Jolt server. The replacement verifies a replay before the clients
resume. [F1](../../research/f1-api/README.md) checks the public Rust
API and pairs compact castle slots for replay.
[F2](../../research/f2-castle/README.md) records accepted commands in
each new castle world. The server verifies both slots before admitting
clients. [F3](../../research/f3-recovery/README.md) measured the cost
of that policy and tested two ways to reduce it.
[F4](../../research/f4-rejoin/README.md) uses shared replay for
compatible slots. The client tests cover reconnecting after a crash
and falling back to an older save.

### Completed work and open questions

[Stage A](../../research/stage-a/README.md) transferred the mine's
CPU collision path to scaled colour-grid tiles. The
[adoption register](../../research/ADOPTION.md) lists the current
consumers and the [A–D plan](../../research/PLAN.md#delivery-sequence)
keeps the remaining integration work separate from numbered studies.

The [research plan](../../research/PLAN.md) records the handoff from
the local mine and water studies. The [adaptive grid](../../research/water-grid/README.md)
remains optional after the CPU comparison. The last completed numbered
destruction stage is 11.3. [R&D 4.0](../../research/rd04-method/README.md)
established a baseline. The [4.1 replay](../../research/rd04-1-journal/README.md)
checks stale publication and region lifetimes. The [4.1a test](../../research/rd04-1a-timber/README.md)
separates timber strength from finish and tracks grain through a split.
[R&D 4.2](../../research/rd04-2-shared/README.md) compared independent
and joint publication on the rail wall. [4.2a](../../research/rd04-2a-grains/README.md)
checked dry grain motion and wake-up across a block seam. [4.2b](../../research/rd04-2b-packed/README.md)
measured packed face masks, sparse edits and block lookup. [4.2c](../../research/rd04-2c-room/README.md)
tested two copies of a baked room, including a loss of ground with the
geometry intact. [4.2d](../../research/rd04-2d-inertia/README.md) compared
direct and cached mass properties and measured the tensor applied by
Godot Jolt. [4.2e](../../research/rd04-2e-purr/README.md) compared
live page sharing and incremental lookup. [4.3](../../research/rd04-3-selection/README.md)
tested cost-based selection for face masks and occupancy. Keep it
experimental. The [rollout](../../research/rd04-rollout/README.md)
covers mesh dispatch, grain sleep, mass reuse and bounded palette updates.
[4.3a](../../research/rd04-3a-hybrid/README.md) tested hybrid rooms. [4.4](../../research/rd04-4-deck/README.md)
coupled a timber deck, grains and water in a local test.
[4.5](../../research/rd04-5-dispatch/README.md) measured CPU and GPU costs.
[4.6](../../research/rd04-6-recovery/README.md) restored the coupled deck
after process termination. The [combined grid test](../../research/rd04-7-grouping/README.md)
kept independent tracking. [4.7a](../../research/rd04-7a-transient/README.md)
tested a transient alternative with the same grid and draw path.
[4.7b](../../research/rd04-7b-faces/README.md) reused the grid and
tested incremental MultiMesh publication on the three devices.
[Deep Shift](../../research/streamed-mine/README.md) restored streamed
terrain, two guided spans and a live water field after process loss.
The [prefetch run](../../research/mine-prefetch/README.md) reduced work
at chunk boundaries and retained synchronous fallback.
[Chunk activation](../../research/mine-activation/README.md) warms shapes
in a separate physics space and reuses stationary scenery. The
[first-person pacing test](../../research/mine-pacing/README.md) found
a large A16 response to 3D render scale.
[Underflow](../../research/mine-levels/README.md) recovers water in
transit between three fixed galleries. Its
[contact restart](../../research/mine-rejoin/README.md) replays the
native Jolt world through a confirmed collision and serves three
reconnecting clients. [B1](../../research/cave-water/README.md) derives cavities from
editable rock and streams dense pages. [B2](../../research/rift-eviction/README.md)
recovered the Jolt world through eviction and two process deaths. [B3](../../research/mine-haul/README.md)
checks a walking miner and a loaded cart against a moving gate and a
falling roof. [C1](../../research/c1-mine/README.md) verifies matching
terrain, clearance and water when a support breaks above a moving flow.
The [combined C1–C5 report](../../research/c5-combined/findings.md)
covers the cut arch, sediment, policy selection and rendered replays.
[C6](../../research/c6-rollout/README.md) checks automatic anchor repair
and playable mine updates against the previous engine build.
The [research plan](../../research/PLAN.md#next-goal) tracks remaining work.

[Godot class compatibility](API_COMPATIBILITY_PLAN.md) has its own plan.
The former R9 label there is independent of stages 9.1–9.6 below.

| Stage | Status | Acceptance check |
|---|---|---|
| 10–10.5 | Measured | One authority for the castle, cellar and local house impacts. Retain the three-client baseline. |
| [10.6](LIVE_DISTRICT.md) | Measured | A measured wall impact can break one adjacent house. Compare light, missed and direct impacts, then check recovery. |
| [10.7](LIVE_DISTRICT.md#107--two-independent-sections) | Measured | Remove one support and keep a room standing. Remove its last support and check recovery of both states. |
| [10.8](LIVE_DISTRICT.md#108--sleep-and-traffic) | Measured | Retire resting panels, bound active bodies and avoid retransmitting settled poses. Rejoin using a complete snapshot. |
| [10.9](LIVE_DISTRICT.md#109--mobile-stability) | Measured | Repeat the same route on Mac and Galaxy A16. Report frame tails, server cost and traffic separately from capture. |
| [11.1](SUPPORT_WAKE.md) | Measured | Cut a quay bay, wake the resting pile, preserve a distant control and restore at the cut. |
| [11.2](REPEATED_SUPPORTS.md) | Measured | Choose quay halves independently, wake connected panels and restore queued cuts without duplicates. |
| [11.3](ROOM_COLLAPSE.md) | Measured | Cut ground-floor walls in any order, compare connected and loose rooms, and recover during a fall. |

Stages 9.1–9.6 produced experiments and measurements. The contact filter,
beam and landing models and deferred cut pool remain opt-in. The live
castle uses authored joints. Preserve the existing motion thresholds,
repeat the gate clearance test before broadening contact filtering, and
track the open engineering checks below. Keep captures and raw logs local.

### Earlier results

**Public release is on hold until the project owner explicitly resumes it.**
The [engine comparison and spire experiment](VOXEL_ENGINE_COMPARISON.md)
record the basis for stage 9.1. The original motion limits still apply.
The stage 8.8 source checkpoint is `cc46e718f`. No release tag was created.

**Stage 10.5 brings castle impacts into the town.**
The [harbour impact](LIVE_IMPACT.md) uses the same 126 sites. Only
nearby lots receive colliders. Check the impact recording, the distant
ridge test and recovery while walls are moving before changing the limits.

**Stage 10.4 adds a harbour town to the live castle.**
The [city load test](LIVE_TOWN.md) compares the original castle, 126
full-detail houses and the same houses with distance-based detail and
instancing. The A16 also groups tile surfaces per moving castle member.
The A16 reached 46.5 FPS with the town, up from 39.9 at full detail.
In the 10.4 flyover the town is static scenery. Castle damage and flooding remain authoritative.

**Stage 10.3 tunes the two Android clients.**
In the [three-device comparison](LIVE_GRAPHICS.md) the A16 improved
from 44.9 to 51.2 FPS. Its exterior view still drops below 60 FPS.
The S26 Ultra reached 118.0 FPS at 2340 × 1080 with the high profile.
All three clients agreed on every update within each run.

**Stage 10.2 releases floating timber and sinking masonry.**
The [three-client run](LIVE_DRIFT.md) matched on Mac, A16 and S26 Ultra.
The six bodies displaced 1.020 m³ at the end of the recording. The
separate run without video measured 41.0 FPS on A16 and 119.5 on S26 Ultra
at the same mobile profile.

**Stage 10.1 adds three openings at different heights.**
The [paired recording](LIVE_BREACHES.md) shows both clients switching
from one jet to two, then three, then two as the reservoir drains.
The server commits independent pane hits even when no body splits.

**Stage 10 connects castle damage to a flooded cellar.**
The [playable session](LIVE_FLOOD.md) keeps the east wall, glass opening,
basin volumes and guided crate on one Jolt server. The Mac and Galaxy A16
agreed on all 261 snapshots. A separate check restored the flow after
a crash. Only the east wall can break this seal.

**Stage 9.6 tests a boulder, a glass pane and a flooded cellar.**
The [paired trials](SLUICE.md) kept the rock attached through partial
excavation, opened two holes at different heights and restored a live
flow. The water balance matched on all 360 ticks. The boulder and water
components are opt-in. The network protocol remains unchanged.

**Stage 9.5 shares repeated distances inside each tower template.**
The [five-tower test](TOWER_STORAGE.md) measured 61.2% less retained
field data before editing and 59.6% less after two hits with the first
wall snapshot still live. The template cache stays enabled in both
modes. All four untouched towers retained their original samples.

**Stage 9.4 recovers queued cuts on moving debris.**
The [interruption test](DEFERRED_CUTS.md) stops Godot between writing
and renaming a checkpoint. Only the second hit needs rebuilding. Both
devices reproduced all nine fragments. This opt-in pool has a separate
save path. District and server saves retain their existing formats.

**Stage 9.3 measures the first joint failure on impact.**
The [landing trials](LANDING_JOINTS.md) compare seven drops on Mac and
Galaxy A16. The hard drop broke the centre joint. A weaker left joint
failed at a lower speed that intact timber survived.

**Stage 9.2 measures internal bending in the harbour gallery.**
The [recordings and equilibrium checks](GALLERY_LOADS.md) compare a vertical
section check with a horizontal member on two removable props. The new
model is opt-in. The castle graph still uses its existing reactions.

**Stage 9.1c tracks secondary contacts.**
The [contact report](SECONDARY_CONTACTS.md) distinguishes queue admission,
publication and pair filtering. Both switches remain optional.

**Stage 9.1b limits physical subdivisions on direct hits.**
The [debris comparison](SPLIT_DEBRIS.md) tracks transferred material,
physical bodies, local chip emission and spire motion in both modes.
Use `--split-debris` to opt in. Keep secondary contacts in the checks.

**Stage 9.1a schedules the four direct hits in a diagnostic replay.**
The [per-impact results](PUBLICATION_REPLAY.md) reproduce their commit
ticks and membership. Later collisions and poses still vary.
The [C++ engine study](CPP_ENGINE_STUDY.md) identifies three different
secondary roots at tick 186 and proposes a test for the selection order.

**Stage 9.1 measures replay divergence, contact impulses and energy.**
The [recordings and traces](PHYSICS_REPLAY.md) distinguish native Jolt
thread counts from voxel worker counts. Identical launches still produce
different release times. Two spire endpoints fell short of one metre.

**Stage 8.8 prepares the macOS packages and checks recovery on two devices.**
The [release report](RELEASE_88.md) lists the tested binaries, remaining
gates and commands for both physics backends.

**Stage 8.7 reduces Android frame drops and moves saves to a worker.**
The [paired measurements](FRAMES_AND_SAVES.md) show 39.4 to 45.7 FPS
on the A16 and 1,276 to 50 ms of server save work per collapse on the
simulation thread. Long mobile frames and the 60 FPS target remain open.

**Stage 8.6 recovers an edited castle after SIGKILL.**
Both [live clients](CASTLE_RECOVERY.md) rejoined the new process and
accepted the last durable tick. The next hit split the recovered tower.
The original synchronous checkpoint paused simulation for about 120 ms.

**Stage 8.5 exercises eight peers across repeated collapses.**
The [stress report and recordings](CASTLE_STRESS.md) cover a stalled
reader, missing updates and automatic recovery after connection loss.

**Stage 8.4 lets either client split moving compounds.**
The [recorded run](CASTLE_EDITS.md) breaks a wall and a tower, then
splits the detached upper tower again. A reconnect restores the new map.
The fixture uses the existing 60 parts and their meshes.

**Stage 8.3 reduces snapshot traffic by 87.7% for this castle.**
The [twelve trials and video](CASTLE_NETWORK.md) use the foreground
Godot client on both devices. A missing delta recovers on a full snapshot.

**Stage 8.2 connects a Mac and Galaxy A16 to one live Jolt server.**
The [session and recordings](LIVE_CASTLE.md) include a second run from
the stage 8.1 checkpoint. The phone joined while Salt was falling.

**Stage 8.1 resumes a castle collapse in a fresh Jolt server.**
The [restart test](CASTLE_RESTART.md) covers atomic replacement, member
damage and a continuous handoff. The later path diverges from a run
without interruption. Use the server as the authority for stage 8.2.

**Stage 7b compares both standalone adapters.** The [native runs](NATIVE_PHYSICS.md)
used shared snapshots on Mac and Galaxy A16. Keep authoritative poses
for stage 8. Jolt gave different trajectories on the two devices.

**Stage 7a has a standalone physics pilot.** See the [run instructions,
limits and measurements](SERVER_PHYSICS.md).
The 60 Hz server runs without Godot. Stage 8 still owns transport, late
join and atomic recovery across terrain, objects and rigid motion.

**Stage 7 reduces the wait for ground collision during aimed cuts.**
The [latency trials and comparison video](MOTION_LATENCY.md) separate
the first cut from repeats and a steady aim from turning at the cut.
The immediate-turn route and the A16 remain open for further work.

**Stage 6.1 opens and furnishes all five towers, the hall and the cabin.**
See the [walk, collision checks and recording](INTERIORS.md). Use a new
world for stage 7. Older district layouts retain solid tower shafts.

**Stage 6 connects world damage, timber fires and persistent terrain edits.**
See the [interaction recording, coverage and limits](WORLD_DAMAGE.md).
Stage 5 adds interpolated debris, visible strain and impact feedback.
See the [pixel tests, recording and remaining frame outliers](PRESENTATION.md).
Stage 4 covers [eccentric loads and seeded fracture paths](STRESS.md).
The [material catalogue](MATERIALS.md) covers heating, wetting,
charring and repairing timber. Stage 2.1 tuning has stopped.
The A16 frame and first movement targets remain unmet. Resume tuning for a
reproducible gameplay problem or a measured regression. See the [source projection
and frame measurements](SURFACE.md), [moving edit and
surface profile](REINSTALL.md), [simultaneous
edit measurements](BURST.md), [joint failure report](JOINTS.md),
[template and frame timings](TEMPLATE_REUSE.md)
and [initial measurements](GOAL_2_1.md).
The [stage 2 report](CASTLE_HANDOFF.md)
records the earlier queue and activation behaviour. The [stage 1 report](CASTLE_CONTACT.md)
retains the independent baseline. Keep the 64-member pool limit and the
original movement gates.

| Revision | What changed | Consequence for this plan |
| --- | --- | --- |
| `73b3a9b14` | Historical M5 Pro benchmark and source baseline for the [castle review](CASTLE_MOTION.md). | Preserve this reference for like-for-like measurements. The original north wall sill rose 1.977 m in one 60 Hz tick while moving down. |
| `56b196611`, `62537b5f7` | The build script tracks Git metadata in regular and linked worktrees and supplies an explicit fallback. | Verify the binary's embedded revision and record the dirty state. A hash alone cannot identify uncommitted changes. |
| `a72c790fe`, `6f8b7dae1` | The [Linux release build notes](INTEGRATION.md) explain the rustc weak-binding warning. | Treat the documented warning separately from link failures. No linker changes are needed for this work. |
| `05d330d36`, `07f7b2ccc`, `9114f897b` | The Godot driver adds shutdown recovery, handles Git ownership during the build and stops interrupted checks. | Reuse the 21st check. Add separate coverage for destruction transactions interrupted during a failed save. |
| `1a404dd6a`, `94db4be62` | Standalone guide and motion plan published after the fast-forward to `9114f897b`. | Run headless Rust checks and real Godot integration checks independently. |

The seven commits between `73b3a9b14` and `9114f897b` changed build,
verification and documentation files. They changed neither the destruction
algorithms nor the demo. They do not resolve the observed jump. The
[14 December checkpoint](COAST_CHECKPOINT.md) and [release gate](RELEASE_GATE.md)
describe earlier builds. The shutdown failure in the terrain smoke suite
is now covered. See the [API compatibility plan](API_COMPATIBILITY_PLAN.md) for missing classes.

### What changed after the prototype

The first prototype fixed many immediate jumps but let some debris fall
out of loaded terrain. The district now shares collision-only viewers
among pending foundations and moving or sleeping fragments. The original
views and controlled cuts still run independently. The [stage 1 results](CASTLE_CONTACT.md)
distinguish the old evidence from the repeated runs after this change.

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
| 2.1 | Response under mixed load | Preserve stage 2. Check active movement, world edits, streaming and saves on Android and at desktop display resolution. |
| 3 | Physical material IDs and sparse reactions | Initial properties in parallel with 1. Stable external IDs before saves or packs use a seventh material. |
| 4 | Loads and failure paths | Stable groups and material identities. Validate beam, arch and tower fixtures. |
| 5 | Presentation and responsiveness | Stable physics and a baseline visual trace. Keep a separate render gate. |
| 6 | Cross-system damage | Working single-object and group ledgers. Verify a chain through multiple owners. |
| 6.1 | Furnished, walkable interiors | Check all five stairs, damaged furniture and openings on reload, and the original motion gates. |
| 7 | Voxel and scheduler performance | Profile each stage. A replacement must match the reference output and improve a measured budget. |
| 7a | Standalone server physics with Rapier 3D | Stable group ownership and material mass from stages 2–3. Qualify against the same fixtures as Jolt before multiplayer integration. |
| 7b | Standalone Jolt through Rust | Compare both native adapters on macOS and Android without a Godot host. |
| 8.1 | Jolt and cold restart | Save at tick 300. Verify ownership and first motion on a new process. |
| 8.2 | Multiplayer | Transfer a snapshot and subsequent revisions to a late joiner. |
| 8.3 | Network performance and release | Test delay, reconciliation, bandwidth and sustained load. |
| 8.4 | Changing rigid bodies | Split live compounds, hit a detached piece again and restore ownership on reconnect. |
| 8.5 | Sustained load and interrupted links | Repeat edits at the eight-peer cap, lose updates and reconnect to the current world. |
| 8.6 | Edited world recovery | Kill the authority, load one complete generation, rejoin and split a restored group. |
| 8.7 | A16 rendering and background saves | Compare real frame intervals and save costs, retain crash recovery and validate the previous format. |
| 8.8 | Release rehearsal | Verify native archives, repeated collapses and recovery on the two live clients. |
| 9.1 | Reproducibility and energy | Compare native states, contact records, release ticks and the spire trajectory against a four-shot control. |
| 9.1a | Scheduled publication | Compare readiness, physics ticks and extra preparation time across replay policies. |
| 9.1b | Local chips | Compare direct pieces, structural transfers and solver bodies under a fixed impact limit. |
| 9.1c | Secondary contacts | Reconcile both queues and verify pair exceptions after reload. |
| 9.2 | Internal load paths | Compare an intact gallery, a lost intermediate support and a lost final path under identical loads on Mac and A16. |
| 9.3 | Dynamic joint strength | Compare light and hard impacts, move the weakest joint and verify the surviving connections after reload. |
| 9.4 | Deferred cuts | Reverse preparation order, change a target owner and restart during a save. Compare the fragment records on Mac and A16. |
| 9.5 | Shared template storage | Count unique source buffers, verify a second hit leaves the first snapshot intact and reload the first breach on both devices. |
| 9.6 | Rock, glass and water | Check partial excavation, loss of the last anchor, an above-water breach and a submerged breach. Reload during flow and compare both devices. |
| 10 | [Playable castle and cellar](LIVE_FLOOD.md) | Break the east joint from either device, compare both clients and recover the flow after a crash. |
| 10.1 | [Three cellar breaches](LIVE_BREACHES.md) | Compare all three jets as water falls below the upper opening. Check independent glass hits through a late join and restart. |
| 10.2 | [Floating debris](LIVE_DRIFT.md) | Check drift, sinking, displacement and recovery. Compare three clients in one session and measure rendering without capture. |
| 10.3 | [Mobile graphics](LIVE_GRAPHICS.md) | Verify the S26 Ultra profile and A16 room culling. Compare frame intervals without capture and check the return to the exterior. |
| 10.4 | [Harbour town](LIVE_TOWN.md) | Keep all building sites while reducing draw calls. Compare the same camera path with and without the town on three clients. |
| 10.5 | [Harbour impact](LIVE_IMPACT.md) | Drop the Salt tower on the quays, check local activation, compare all three clients and recover moving rubble. |
| 10.6 | [Secondary impact](LIVE_DISTRICT.md) | Compare direct strikes with one measured wall hit and recover its source. |
| 10.7 | [Two sections](LIVE_DISTRICT.md) | Verify the surviving section before and after the benchmark removes its pier. |
| 10.8 | [Sleep and traffic](LIVE_DISTRICT.md) | Keep moving panels active, restore sleeping poses and reject stale deltas. |
| 10.9 | [Repeated runs](LIVE_DISTRICT.md) | Compare the low profile twice per setting, with a separate capture. |
| 11.1 | [Support removal](SUPPORT_WAKE.md) | Check both clients, the live budget, a cold pile spanning two lots and a late join. |
| 11.2 | [Repeated support cuts](REPEATED_SUPPORTS.md) | Test opposite orders, simultaneous cuts, a repeated wake and three live clients. |
| 11.3 | [Room collapse](ROOM_COLLAPSE.md) | Hold the upper storeys until the last bearing fails. Compare the same mass and four inputs on three clients. |

### Staged adoption from other engines

Use the [Rust engine comparison](VOXEL_ENGINE_COMPARISON.md) and
[C++ and C study](CPP_ENGINE_STUDY.md) as design references. Preserve the
Rust core, Godot client and authoritative Jolt server. Each experiment
needs a baseline, a counterexample and a decision before becoming a default.

| Stage | Idea and source | Evidence needed |
|---|---|---|
| 9.1–9.1a · measured | Voxel repeatability and scheduled handoff, VoxelPhase contact work | [First divergence](PHYSICS_REPLAY.md) and [actual commit ticks](PUBLICATION_REPLAY.md). Keep the fixture deadlines out of ordinary play. |
| 9.1b–9.1c · optional | DVE collision classes, Maul3D overflow accounting, Cubiquity surface detail | [Preserve material](SPLIT_DEBRIS.md), [reconcile contact queues](SECONDARY_CONTACTS.md) and verify picking after restore. Check pile cost and gate clearance before broadening filtering. |
| 9.2 · measured | Voxel alternate load paths and leverage, combined with our surviving contact patches | Compare a gallery with multiple supports against a cantilever. Check load conservation, local weakness, loss of a route and recovery. Keep the existing vertical section calculation as a control. |
| 9.3 · measured | Voxel bond capacity and VoxelPhase contact work | Compare [contact work and first failure](LANDING_JOINTS.md) for timber and masonry. Check the effect of one weak joint at fixed mass and speed. |
| 9.4 · measured | DVE resumable work and local hit coordinates, Maul3D journal validation | Check [motion, stale ownership and recovery](DEFERRED_CUTS.md). Track p99 publication cost separately from queue latency. |
| 9.5 · measured | Cubiquity shared subtrees and surface instances | Compare [dense arrays and shared blocks](TOWER_STORAGE.md) after both impacts and reload. Keep the existing chip budget. |
| 9.6 · measured | VoxelPhase rock separation, glass and water | Compare [terrain contact, shard ownership and water balance](SLUICE.md) through reload. Stage 10 moves the two basins into the castle server. |

### After 11.3

The [G1 proposal](../../research/ENGINE_PLAN.md) tests partial damage
under load in a furnished house. It uses the two-seat bridge and tower
contact experiments as controls.

The last wall can hold the entire floor in the current room experiment.
The [baked room](../../research/rd04-2c-room/README.md) supplied the
upper compound in [4.2d](../../research/rd04-2d-inertia/README.md). [4.3a](../../research/rd04-3a-hybrid/README.md)
compared the four last walls and tested eccentric loading, partial
damage and repair separately from Jolt motion. Live load transfer
across a newly cut patch still needs a coupled test.
The existing editor bake stores an initial field. The castle already
separates authored members. The proposed assembly asset links these
two paths while leaving damage, anchors and movement live.
The [voxel flow study](VOXEL_FLOW_STUDY.md) proposes a separate experiment
on changing columns, local support and connected cellars. See also the
[engine study](AFTER_THE_HARBOUR.md) for bond stress and snapshot encoding.

### Independent research

[R&D 1](../../research/rd01-support/README.md) compares a full support
scan with incremental repair on the same tower. Keep the index opt-in.
[R&D 1.1](../../research/rd01-1-adaptive/README.md) tests bounded repair
on a tower, bridge, house and solid block. Check longer mixed edit
sequences on new structures before changing the default.
[R&D 1.2](../../research/rd01-2-projection/README.md) caches corner hits
within a tile and checks all uploaded vertex streams against the previous
build. [R&D 1.3](../../research/rd01-3-surface/README.md) uses an XZ
index for vertical rays through overlapping shells. It retains the
original tree search when the index would exceed its memory budget.
[R&D 1.4](../../research/rd01-4-blocks/README.md) compares shared convex
blocks with adaptive support and separate collider preparation. Keep the
block path optional for volumes that need both outputs.
[R&D 1.5](../../research/rd01-5-slices/README.md) compares oblique and
graph Voronoi partitions on the same cut material.
[R&D 1.6](../../research/rd01-6-punch/README.md) keeps contacts live
during extraction and defers visual reduction. Keep both options local
to the cut path.
[R&D 1.7](../../research/rd01-7-budget/README.md) compares GPU time
for one panel and 16 shared copies. A soft upload budget can still miss
a frame deadline during an indivisible upload. Profile those stalls on
the A16 before choosing a default.

### CPU and GPU research

Keep authoritative edits, support, saves and Jolt independent of a GPU.
Use the same inputs on both paths and check the result before comparing
latency. Keep the A16 upload spikes from 1.7 in the regression set.

| Stage | Experiment | Evidence to collect |
| --- | --- | --- |
| [1.8](../../research/rd01-8-compute/README.md) | Compare native Rust and GPU Compute on dense voxel fields. | Exact face masks, setup, warm dispatch and wait, transfer cost and effective buffer bandwidth on all three devices. |
| [1.9](../../research/rd01-9-direct/README.md) | Draw exposed quads directly from a GPU instance buffer and indirect count. | Exact transforms and materials, overflow recovery, edit-frame checks, memory and frame times. |
| [1.10](../../research/rd01-10-scheduler/README.md) | Choose a path per batch using data location, size, queue delay and measured CPU and GPU headroom. | Replay identical edits against CPU-only and GPU-only controls. Check stale results, fallback, switching cost and tail latency. |
| [1.11](../../research/rd01-11-endurance/README.md) | Forecast transition cost and adjust refresh budgets during sustained edits. | Compare frame intervals, skipped rebuilds, available power and thermal signals and recovery after load drops. |
| [1.11a](../../research/rd01-11a-probes/README.md) | Compare periodic, disabled and adaptive probes with the same switch forecast. | Count switches, immediate reversals and edits. Measure frame intervals on all three devices. |
| [1.12](../../research/rd01-12-city/README.md) | Replay district collapse, flooding and recovery on the shared city scene. | Compare sustained frame times, memory, server state hashes and reconnects. Record visual differences and failure cases. |

The city trial measured scheduling on the breached cellar pane. Keep
the existing renderer as the default. Check whether divergent debris
after a cold restart can change a route or a later hit before using
recorded inputs as a substitute for authoritative state.

### GPU debris

[R&D 2](../../research/rd02-debris/README.md) keeps presentation-only
fragments in GPU buffers. A fixed-step contact test and a rendered
coverage check guard the timing runs. Do not feed particle state back
into collision, structural support, saves or replication.

[R&D 2.1](../../research/rd02-1-realtime/README.md) ran ten sequential
16-pillar bursts per device. The controller picks a pitch before
allocation and queues up to six 120 Hz steps per draw. Keep the failed
A16 million-fragment case as the upper stress reference.

[R&D 2.2](../../research/rd02-2-groups/README.md)
tested overlapping waves. Shared motion reduced body updates but did
not consistently improve frame time. Keep it optional.

[R&D 2.3](../../research/rd02-3-city/README.md) linked local GPU effects
to the final wall release in a shared city. At 6,912 pieces A16 spent
29.16 ms per frame at p95 during collapse and 3.12 s preparing buffers
and the pipeline before joining. Investigate setup separately.

### Other open checks

The three targets each break once. Before supporting repeat hits on the
same opening, check overlapping cuts against the union of through cells.
Keep the single east wall as the control for late joins and recovery.

Before extending the gallery to other structures, derive the bearings from
live contact patches and check a moving load, a repaired span and an
off-centre landing. Preserve the spire endpoint and Salt and Raven gallery
limits as separate checks.

Finish the [open release checks](RELEASE_88.md). Track the remaining A16 p99 intervals and
local first motion separately from network playback. Retain the
[frame comparison](FRAMES_AND_SAVES.md), [eight-peer test](CASTLE_STRESS.md),
[crash recovery](CASTLE_RECOVERY.md) and live district regressions.

### Deferred mobile investigations

1. Trace the time from the first input through ground residency, contact
   preview, actor readiness and the first visible motion on the A16.
   Independent support paths now publish separately. Android prepares
   up to three nearby foundations after a short stop. Retain the 105 m
   traversal check and measure startup and district return separately.
2. Measure solver jobs, rendering and terrain competition over consecutive
   physics ticks. Repeat the two-wave and five-hit routes in reversed build
   order. Record the slower wave as well as the faster one. Separate time
   spent installing a group, waiting for a frame and stepping contacts.
   The [surface fixture](COAST_BENCH.md#compare-full-surface-rebuilds)
   now isolates rebuild time. A separate physics thread failed picking
   outside physics ticks and made the measured collapse slower. Keep it
   off. Recheck Android thread limits on a second class of device
   and include startup time. Keep `debris` and `debris5` as separate loads.
   Retry with power saving and repeat the mixed route from an empty save.
3. Replay late SaltBase rises and ejected timber under Godot Physics.
   The district now retains connected groups when a struck member parts
   from its neighbours. Trace the remaining forces before distinguishing
   individual joints on that member. Test simultaneous bearing impacts,
   alternate paths through a roof, save order and edits on a full pool.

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

### 2.1. Responsiveness while the world remains editable

The [implementation report](GOAL_2_1.md) includes what worked, failed
experiments and reproduction steps. Use the same input routes, renderer,
resolution, profile, body capacity, physics ticks and observation window
on both sides. Check full-screen Metal and physical Android separately.

- Aim for at least 30 FPS, p99 at most 50 ms and first measured movement
  within 500 ms on the A16. Keep the final three seconds of each release
  wave, including drain time. Report the active-body window as well.
- Repeat all 60 motion checks across Jolt and Godot Physics. Require
  material balance, coverage, unchanged movement limits and a zero-tick
  generation swap. Keep adverse trials in the report.
- Require successful camera motion, picking, terrain edits, streamed
  departure and return, queued save and live reloaded debris. Measure
  these operations during a collapse and on their own.
- Keep sparse terrain and object-local fields. Reconsider storage only
  after a measured bottleneck, independent review and a comparison with
  the CPU reference on the same edits. Preserve standalone operation.

### 3. Material catalogue and sparse element state

The [implementation](MATERIALS.md) uses local edit events. It has no
continuous reaction loop. Defer neighbour propagation and seeded
randomness until a concrete reaction needs them. Preserve the following
constraints for future extensions.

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

The [first implementation](STRESS.md) covers contact reactions, local
bending demand, delayed crushing, grain and masonry variation, seed
persistence and repeatable transfers. The scope below includes longer
term work. Defer elastic bending, plastic yield, cyclic load sharing and
fatigue until each has a gameplay fixture. Preserve the existing
compression API and keep the voxel field authoritative.

- Prototype reusable local weaknesses alongside the immutable template.
  Store candidate mortar seams, grain directions or bond strengths in
  model coordinates. A stable world seed, piece ID and local coordinate
  can vary strengths across instances without storing a separate break
  pattern for every object. Persist the seed and algorithm version.
  A repair must replace or invalidate affected bonds. At impact, use
  current material, remaining contacts, load, hit direction and energy
  to decide which bonds fail. Recompute connectivity on the edited field.
  Avoid predetermined islands, transforms or launch velocities.
- Check the same seed across save, load and worker counts. Compare
  different seeds under the same load, then vary the hit position,
  undercut a support and repair it. A variation must never break an
  intact unloaded object or keep cut material attached. Measure template
  bytes, first use, sustained edits and traversal with no damage.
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

The [first implementation](PRESENTATION.md) keeps presentation separate
from physics. Retain the timing targets below. One sustained debris run
missed both the p99 and maximum targets. Mobile presentation and physical
high-refresh displays still need separate checks.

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

The [first playable pass](WORLD_DAMAGE.md) covers the ownership and
save gate below. Small terrain islands settle in the SDF. Free rigid
terrain, granular piles, fire crossing between objects and general
imported-scene targeting remain extensions. Keep the following design
targets for those follow-ups.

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

The [first measured pass](MOTION_LATENCY.md) uses the current pick to
request ground collision before an aimed cut. It keeps the original
voxel path. The following experiments remain candidates for measured
bottlenecks. Ship changes independently after measurements.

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

### 7a. Standalone server physics with Rapier 3D

The [standalone server](HEADLESS.md) already handles terrain and edits.
Add [Rapier 3D](https://rapier.rs/docs/user_guides/rust/getting_started/)
as an optional Rust server adapter. The playable demo uses Jolt by default.
Keep Godot Physics as a comparison target. The server owns rigid motion
for authoritative sessions. A Godot client presents the resulting state
and can predict visual motion until it receives an authoritative update.

1. **Define the boundary after stage 2.** Keep the default `voxel-core`
   free of physics engine dependencies. Give each body and compound member
   a stable ID and generation. Export mass, local centre, inertia, shape
   descriptors, material IDs, collision filters, activation tick, pose and
   velocities in metres, kilograms and seconds. Use explicit conversions
   between model space, body space and world space. Keep solver handles
   private to the adapter.
2. **Build a headless pilot after stage 3.** Add a separate, opt-in
   `rapier3d` integration and a fixed-step example alongside the existing
   two-peer server. Install static terrain by accepted mesh revision.
   Replace a parent and its children together. Handle streaming, sleep,
   continuous collision detection and removal without ghost colliders.
   Return contact points, normals, relative speeds and applied impulses
   to the core. Consume each physical hit once.
3. **Run an identical-input comparison.** Replay free fall, resting piles,
   the original six and ten supports, the bridge, secondary contacts,
   excavation and a full pool. Compare ownership, mass, initial momentum,
   rise, settling, missed contacts, p50/p95/p99 step time, peak resident
   memory and active collider counts against Jolt. Include one and many
   worker configurations. Record crate versions and feature flags.
4. **Integrate with stage 8.** Persist engine-independent state and
   rebuild solver handles on load. The server assigns fracture IDs,
   validates inputs and transmits ownership changes, tick-stamped poses
   and velocities. Deduplicate out-of-order events, reconcile prediction
   and test a late join and a save during a collapse. Keep cosmetic dust
   client-side. Different solvers need no bit-identical trajectories.

Exit with a reproducible Linux headless run without Godot, the original
stage 2 motion and capacity checks, exactly one owner per sample through
reconnect and restore, and a published CPU and memory comparison. Verify
that a default core build still has no Godot or Rapier dependency. Decide
the server tick and concurrency limits from those measurements.
The [pilot](SERVER_PHYSICS.md) covers the standalone boundary, local restore
and identical-input replay. Reconnect and production sizing remain open.

### 7b. Standalone Jolt through Rust

The [native adapter and replay](NATIVE_PHYSICS.md) cover the shared
body description, staged replacement and terrain revisions. The
comparison uses
four-thread traces.

### 8.1. Jolt server physics and saves

[Recorded handoff](CASTLE_RESTART.md).
The native server restores the bounded collision world and the district
together. Persisting a live, unbounded paging world and in-flight work
remains open.

### 8.2. Authoritative multiplayer

The [local server and client checks](LIVE_CASTLE.md) cover a fixed
castle scene with a validated release and push, 20 Hz snapshots and
late join.
General replication of edits that change body ownership is still open.

### 8.3. Network performance

The [controlled link](CASTLE_NETWORK.md) tests delay, jitter, traffic and
frame age with a fixed roster. The loopback check covers a missed update
and a slow peer reconnecting during the fall. Stage 8.5 extends this
to repeated rounds.

### 8.4. Live compound edits

The [editable session](CASTLE_EDITS.md) replicates changes to rigid groups.
It can retire a host generation and assign existing parts to new bodies.
Creating new voxel geometry during a networked cut remains open.

### 8.5. Eight-peer load and recovery

The [stress test](CASTLE_STRESS.md) advances the same server through
repeated district replacements. The controlled relay exercises gaps,
delayed delivery and TCP disconnects. Real WAN and cellular conditions
remain unverified.

### 8.6. Recovery after live edits

The [crash test](CASTLE_RECOVERY.md) covers two alternating generations
of the bounded district. Process tests interrupt a save on either side
of the rename. Unbounded streaming, in-flight work and sudden machine
power loss remain open.

### 8.7. Mobile frames and save pauses

The [A16 comparison](FRAMES_AND_SAVES.md) measures the server-driven
castle, including the changing ownership map. Periodic saves return after
copying dynamic state. Changes of ownership wait for the writer to commit.

### 8. Persistence, networking and release

- Extend the existing [failed terrain shutdown test](RELEASE_GATE.md#the-exit-with-a-failed-shutdown-r9)
  with a separate destruction fixture. Interrupt a save between staging
  fragments and publishing their parent. Verify that a retry restores
  exactly one generation, with no lost or duplicated material. The
  terrain journal test alone does not cover the district sidecar.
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

### Available from a clean checkout

From the repository root, synchronize a clean working tree using
`git pull --ff-only origin master`. Check `git status --short --branch`
and `git rev-parse HEAD`. Then change to `rust/`. Use a fresh world path
for the server example.

```sh
cargo test --locked -p voxel-core --lib destruction::
cargo test --locked -p voxel-core --test destruction_volume --test destruction_support
cargo run --locked --release -p voxel-core --example headless_server -- ./target/motion-test-world
scripts/verify.sh --with-godot --with-api
bash demo/start.sh --headless --script res://tools/coverage_check.gd
```

The [API comparison](../../doc/source/contributing.md#regenerate-the-class-reference)
needs the pinned upstream Git object. For the full 21-check smoke suite
run as a non-root user with script callbacks enabled. The 21st scene must
observe the failed shutdown and refusal of terrain updates, then verify
the original edit on disk after retry. A skip under root is a coverage
gap. Treat an interrupted check as incomplete. Record the hash reported by
`VoxelEngine.get_version_git_hash()` with the checkout revision. Rebuild
if the two differ. The marker `not-a-git-checkout` cannot establish a
commit for a comparison.

### Measure the castle

Use an isolated demo copy to compare backends. Jolt is selected explicitly
in the source project. Set `physics/3d/physics_engine` to `GodotPhysics3D`
in the comparison copy or build it with `--godot-physics`. Check the
runtime class in `MOTION_JSON`. Run each case at least three times.
A failing group check returns a nonzero exit so run the remaining
checks individually.

```sh
cargo test --locked -p voxel-core --test destruction_envelope -- --nocapture
cargo build --locked --release -p voxel-gdext
bash demo/start.sh --headless --fixed-fps 60 --script res://tools/contact_graph_check.gd
bash demo/start.sh --headless --fixed-fps 60 --script res://tools/assembly_check.gd
bash demo/start.sh --headless --fixed-fps 60 --script res://tools/handoff_check.gd -- --workers=1
bash demo/start.sh --headless --fixed-fps 60 --script res://tools/handoff_check.gd -- --workers=4
bash demo/start.sh --headless --fixed-fps 60 --script res://tools/ground_contact_check.gd
bash demo/start.sh --headless --fixed-fps 60 --script res://tools/castle_motion_check.gd -- --long --footing
bash demo/start.sh --headless --fixed-fps 60 --script res://tools/castle_motion_check.gd -- --long --single
bash demo/start.sh --headless --fixed-fps 60 --script res://tools/castle_motion_check.gd -- --long --bridge
bash demo/start.sh --headless --fixed-fps 60 --script res://tools/castle_motion_check.gd -- --long
bash demo/start.sh --headless --fixed-fps 60 --script res://tools/castle_motion_check.gd -- --long --ten
bash demo/start.sh --headless --fixed-fps 60 --script res://tools/castle_motion_check.gd -- --long --cascade
```

Append `--trace=/absolute/path.jsonl` for the tick stream. Add
`--move-viewer` to move the viewer 180 m after release. In the single
tower diagnostic, append one of `--without=Court0_0`, `--without=CaveGateBase`,
`--without=NorthFoot0` or `--without=Raven` to omit that intact collider.
For a recording, supply a new absolute directory. This uses all ten
supports with secondary contacts enabled.

```sh
bash demo/start.sh --fixed-fps 60 --disable-vsync --audio-driver Dummy --resolution 1920x1080 \
  --script "$PWD/scripts/capture-castle.gd" -- /tmp/riven-castle
ffmpeg -framerate 60 -i /tmp/riven-castle/%04d.jpg -c:v libx264 -crf 17 -pix_fmt yuv420p castle.mp4
```

Use a fresh save directory for each persistence series. Run district write
then read against the same directory. Check checkpoint recovery, coverage,
quality, fracture, debris, impact, damage, overload and control scenes.
Run the [workspace gate](../scripts/verify.sh), the real rendering suite
and the [standalone example](HEADLESS.md) before publishing a release.
