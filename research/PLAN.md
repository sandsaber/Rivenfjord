# Research plan

The [experiment log](README.md) records completed runs. The
[roadmap](../ROADMAP.md) covers the whole engine. This page tracks
which questions the evidence answers and which experiments still need
to run. The order below is a proposal. Public release remains on hold.

## Delivery sequence

| Stage | Status | Exit check |
| --- | --- | --- |
| A · Consolidation | [Measured](stage-a/README.md) | [Every study](ADOPTION.md) has a consumer and decision. The scaled tile and water comparisons check equal results on three devices. |
| B · Dynamic world | [B1](cave-water/README.md), [B2](rift-eviction/README.md) and [B3](mine-haul/README.md) measured | B1 derives water regions from voxels. B2 recovers ownership, motion, routes and water through server loss during eviction. B3 adds the miner, cart and machinery separately. |
| Repository history | [Migrated](../ROADMAP.md#separate-maintenance-task--upstream-history) | One attributed import precedes the Rust port. The independent backup restored successfully. The clean clone matched the control on API and C++ fixture generation. |
| C · Combined research | [C1](c1-mine/README.md), [C2](c2-arch/README.md), [C3](c3-sluice/README.md), [C4](c4-policy/README.md) and [C5](c5-combined/README.md) measured and [C6](c6-rollout/README.md) integrated | Couple irregular cuts, live support, materials, Jolt and water. Measure coordinated and independent updates against a full reference on held-out traces. |
| Documentation before D | [Demo gallery](../doc/source/demos/index.md) and [technical index](../rust/docs/README.md) | Show recorded results before setup. Link each scene to controls, save behaviour and the relevant test. |
| D · Independent host | [D1](d1-host/README.md), [D2](d2-stream/README.md), [D3](d3-prefetch/README.md), [D4](d4-aim/README.md), [D5](d5-saves/README.md), [D6](d6-roofs/README.md), [D7](d7-flood/README.md), [D8](d8-timber/README.md), [D9](d9-drift/README.md) and [D10](d10-twin/README.md) measured | [Load, render, cut and restore](#later-integration) outside Godot. Reuse that fixture for C++, Unreal, Unity and Bevy. Finish with the [city stress test](#final-city-stress-test). |
| E · Portability | [E1](e1-support/README.md), [E2](e2-retry/README.md) and [E3](e3-contacts/README.md) integrated, [E4](e4-bridge/README.md) measured, [E5](e5-rejoin/README.md) verified | Share support paths, changes and recovery across the existing hosts. Keep rigid ownership with the authority. |
| F · Standalone API | [F1](f1-api/README.md) and [F2](f2-castle/README.md) verified, [F3](f3-recovery/README.md) measured and [F4](f4-rejoin/README.md) integrated | Check the core from an independent Rust project and recover an active Jolt session with scheduled inputs. |

## Next goal

**Proposed G1 · Redistribute load after arbitrary cuts.** Compare an
intact furnished house, a non-bearing cut and a partially severed bearing.
Check whether the remaining contact can carry the floor before it loses
its last connection. Compare full and local solves, repair, reload and
repeat commands. The [G–N review brief](ENGINE_PLAN.md) lists controls,
exit checks and open questions. Implementation awaits review.

**Parallel preparation for H.** Account for every Tony element and
interaction, including inactive reference entries and host events.
Start the wood extension with birch alongside pine and oak. Keep the
[existing pack and compatibility rules](../rust/docs/MATERIALS.md).

**Recovery follow-up if longer sessions need it.** Measure peak memory
when both origins are resident and time a late verification failure
with intact file checksums and a plausible ownership revision. That
case needs an extra replay before the server can offer the older slot.
Keep external bindings in
[later integration](#later-integration).

[F4](f4-rejoin/README.md) enabled shared verification on the live
castle server. Both headless Godot clients recovered within four
seconds after an 850 ms supervisor delay, including the test with
a truncated newest file and the test with an inconsistent revision.
The save format and client timer stayed unchanged.

[F3](f3-recovery/README.md) timed a 390-second interactive world.
Intermediate restarts diverged during motion. The read-only shared
replay kept the solver alive across both checkpoints.

[F2](f2-castle/README.md) recorded accepted inputs and verified both
castle slots using E5. Two process kills preserved all 261 frames of a
room collapse. Removing a pending wall cut triggered fallback to tick 555.

[F1](f1-api/README.md) verified an independent Cargo workspace, a cut
across a block boundary, visual and collision geometry, saves and reload.
It fixed the external noise dependency and made brush publication errors
available through a single result. F1 also prepared compact castle saves for E5.

[E5](e5-rejoin/README.md) closes the bridge comparison. One Jolt process
owned the cart and 18 sections. Three clients on two Godot versions
rejoined at step 204. The shared recovery check now runs on the bridge,
Underflow, Rift and new castle worlds.

[E4](e4-bridge/README.md) measured pressure and longitudinal moment
on the middle span. The damaged bearing held 5 t and failed under 10 t
at step 159. The decision survived a reload and a Godot version change.
Post-release motion diverged between Godot 4.7.1 and 4.8 on the same Mac.

[E3](e3-contacts/README.md) checks the contact revision independently
of the list of attached members. The 189-member castle keeps its full
graph solve. Only the links incident to the edited posts need new
measurements. The regression includes two patches on one joint.

[E2](e2-retry/README.md) separates directly cut members from newly
unsupported neighbours. The streamed mine matched all 216 states of its
continuous control on each of three devices. A restored Jolt room drops
stale conditional commands while preserving absolute schedules.

[E1](e1-support/README.md) extracted directed support paths into
`voxel-core`. The mine uses compact masks, the citadel requests
ordered waves and Jolt rooms release only members that lost support.
Keep the three captures as regression cases. External bindings remain
in [later integration](#later-integration).

[D10](d10-twin/README.md) followed the same beams through two gaps,
restored the second jam and compared 12 pairs of in-process reloads
per device. Preserve the fallback test for a corrupt latest save.
Keep pending writes separate from load cost.

[D9](d9-drift/README.md) released rotating beams from the cut frame.
The narrow opening held a contact chain for 56 ticks across a restart.
Removing only the wood increased net transfer by 0.971 m³ in one second.
After widening, the opening stayed clear through tick 250.

[D8](d8-timber/README.md) restored a four-beam jam at tick 74. The pins
failed at tick 77 on all three devices. Keep the guided chute as a
control and track the A16 reload cost separately from ordinary updates.

[D7](d7-flood/README.md) restored water and a falling roof on tick 299.
The collapse left 2.37 m³ more water in the side gallery at tick 873.
Keep tracking reload time separately. The A16 reload update took 25.23 ms.

[D6](d6-roofs/README.md) matched the resident control at all 204 frames
on each device. The first span resumed at 1.974 m. The second landed
outside the active window and blocked the track on reentry.

[D5](d5-saves/README.md) moved snapshot encoding and writes to one worker.
All three devices recovered the last confirmed tick after an interrupted
write. Keep the synchronous control and measure save latency separately
from main-thread hit time.

[D4](d4-aim/README.md) matched 12 hits, a miss and recovery on three
devices. Synchronous saves took longer than the edit on all three.

[D3](d3-prefetch/README.md) reduced travel update p95 in both run
orders on all three devices. Keep directional prefetch in Deep Shift
with a synchronous fallback. Budget one extra upload per idle frame.

[D2](d2-stream/README.md) verified both seams in [Deep Shift](streamed-mine/README.md)
after eviction and a process restart. Peak vertex buffer size fell 61.3%
with 42 builds versus 28. A16 spent up to 4.13 ms on a crossing.

[D1](d1-host/README.md) matched the Godot wall at seven checkpoints
per device with one resident block. The independent Rust renderer
reopened the repaired wall from disk in a new process.

### Combined research results

The [C1–C5 findings](c5-combined/findings.md) separate local work,
shared tracking and the cost of choosing a policy. [C6](c6-rollout/README.md)
uses local updates and leaves the shared selector experimental. R&D 5 remains a separate branch.

| Stage | Experiment | Decision |
| --- | --- | --- |
| [C1](c1-mine/README.md) | Three update policies for the same support cuts, collapse and lake breach | Both local policies rebuilt 21 pages versus 176. The isolated dispatch timings do not establish a winner. |
| [C2](c2-arch/README.md) | Cut through baked members with irregular blades. Compare a local split with a dense cut and a seeded Voronoi split. | The hybrid and dense partitions matched. Keep checking moving debris even after a clear sweep. |
| [C3](c3-sluice/README.md) | Mix wet sand and gravel with water at a constriction. Break the plug, then reopen the drain. | The active schedule matched dense results. Trace the first Mac water discrepancy at tick 279 before claiming identical saves. |
| [C4](c4-policy/README.md) | Select update policies with the [adaptive cost model](adaptive-cost-model.md). | Calibrating on a slab beat full scans but failed against both fixed local policies on the bridge and distributed edits. |
| [C5](c5-combined/README.md) | Repeat on the castle and mine with restart, quiet intervals and repeated impacts. | The primary comparison missed the adoption threshold. Retain the [negative result](c5-combined/findings.md) and test delayed readers separately. |
| [C6](c6-rollout/README.md) | Compare engine defaults with the previous build on a hollow tower and flooded mine. | Reuse anchor paths on repeated sparse queries. Skip unused mine diagnostics. Keep explicit controls for baked rooms, wet decks and synchronous updates. |

The R&D 5 branch studies kernel costs separately. Keep its baseline
independent until the same inputs can be replayed on both branches.

### B3 haul road

[Haul Road](mine-haul/README.md) compares a fixed pose with walking,
then adds a loaded cart, lift gate and headlamp. The observer crosses
three page boundaries even when the cart stops. A moving gate with
its collision disabled isolates the cause of the first stop. A second
sweep checks clearance after both supports break. Keep rail motion
and lighting in the demo. Test rerouting separately.

### B2 recovery checks

[The native Rift server](rift-eviction/README.md) combined the
[B1 cave](cave-water/README.md) with [contact replay](mine-rejoin/README.md).
The first stop followed a stone hitting a beam as the last viewers left.
The second followed a committed plug. The controller retried both edits.
The late observer joined at tick 156. The 361 authoritative states agreed
with the resident control. A longer command stream, concurrent regions,
cross-region body migration and unreliable delivery remain open.

### B1 acceptance checks

[Deep Shift](streamed-mine/README.md) streams terrain over one water grid.
[Underflow](mine-levels/README.md) keeps three fixed floors. [Rift](cave-water/README.md)
derives cavities from editable voxels. The checks below apply to its
bounded cutaway. Hydraulic state stays in memory during terrain eviction.

1. Stack two passages at the same horizontal coordinates. Keep the lower
   one dry while a layer of rock remains. Check a separate pool throughout.
2. Cut through a chunk boundary, open a spill path and block it again.
   Fill the receiving passage to its ceiling. Account for excess water
   upstream or along an open outlet. Check the volume in each passage
   and in transit on every tick.
3. Unload and revisit the edited area. Restart while water is falling.
   Compare connectivity, edits, water balance and arrival ticks against
   an uninterrupted, fully resident run with the same inputs.
4. On Mac, Galaxy A16 and S26 Ultra, record simulation time, frame p95
   at crossings and peak resident memory separately from video capture.

For current defaults and scene boundaries see the
[integration guide](../doc/source/mine.md).

## Current checkpoint

| Work | Evidence | Still open |
| --- | --- | --- |
| R&D 1 through 1.12 | [Support repair](rd01-support/README.md), [surface search](rd01-3-surface/README.md), [shared boxes](rd01-4-blocks/README.md), [scheduling](rd01-11a-probes/README.md) and [city recovery](rd01-12-city/README.md) have individual measurements. | Does restored motion change cover, access or damage? Does coordinating the individual algorithms help? |
| R&D 2 through 2.3 | [Grouped debris](rd02-2-groups/README.md) reduced updates. The [city test](rd02-3-city/README.md) kept local effects separate from authoritative damage. | Frame-time gains did not repeat. Isolate preparation, regrouping and the cost of a second hit. |
| Characters and navigation | [Repeated closures](harbour-crossing/README.md) exercised up to 1,000 residents. The [planner](../rust/riven-crowd/) is separate from the core. | B3 stops at the fallen span. Test a bypass next. Keep destination policy in the application. |
| R&D 3 and the mine | [Crossing passages](rd03-mine/README.md) tested reachability. [Mining](ore-collapse/README.md) and [collider reuse](ore-updates/README.md) work in a local chamber. [Deep Shift](streamed-mine/README.md) checked a bypass across a chunk boundary and restored the edited world. | [Rift](cave-water/README.md) covered overlapping elevations. Repeat with the animated miner and cart. |
| Water | [Flooding](mine-flood/README.md), [jams](mine-jam/README.md), [airborne water](hybrid-water/README.md), [parcel grouping](adaptive-water/README.md), [GPU uploads](water-transfers/README.md) and [grid resolution](water-grid/README.md) have separate controls. | Keep the uniform grid. [Underflow](mine-levels/README.md) recovered water in flight and the [Jolt server](mine-rejoin/README.md) restored a fixed gallery. B2 recovers one archived region. Water exchange between independently sleeping regions remains open. |
| [R&D 4.0](rd04-method/README.md) | Three fresh Mac runs, an integer gate control and a [model review](rd04-method/models.md) set the baseline. | The one-dimensional gate still lacks two-way coupling. |
| [R&D 4.1](rd04-1-journal/README.md) | Overlapping edits, reloaded neighbours and selective channel checks passed. The journal records edits in the opt-in mine path. | Keep it optional until asynchronous publication saves time. |
| [R&D 4.1a](rd04-1a-timber/README.md) | The same pine and oak profiles drove bending, directional fracture and checkpoint tests. | Calibrate species separately from the 4.4 game profiles. |
| [R&D 4.2](rd04-2-shared/README.md) | The journal selects work for a bounded mesh, collider and floor support. A finish edit saved one shape build. | Keep ownership and stale-job checks. Measure longer queues before changing the default. |
| [R&D 4.2a](rd04-2a-grains/README.md) | Dense and active dry grains agreed through sleep and wake on all three devices. Both share the same directional bias. | Reduce axis bias and test when to switch schedules. The 4.4 wet bed needs calibration. |
| [R&D 4.2b](rd04-2b-packed/README.md) | Packed face masks reduced arch build time on all three devices. Both paths produced the same arrays and Jolt clearance. | New greedy meshers sample alpha boundaries. Force scalar for comparison. |
| [R&D 4.2c](rd04-2c-room/README.md) | All four support paths agreed on the room and the independent ground cut. The tile graph cost more than a full scan for four wall cuts. | Keep the graph optional and measure larger structures before dispatch. |
| [R&D 4.2d](rd04-2d-inertia/README.md) | Direct and cached mass frames agreed. Jolt reproduced the full tensor on rotating fragments of the harbour room. | The two-argument Godot query caches page sums. Test persistent motion and the native server before changing body frames. |
| [R&D 4.2e](rd04-2e-purr/README.md) | Five carved panels shared three pages. Direct comparison remained competitive on repeated content. | Measure the number of distinct candidates and the probability of a hit. Keep PurrHash in the engine for now. |
| [R&D 4.3](rd04-3-selection/README.md) | The basic model beat full traversal on A16 but lost to fixed local updates in all 12 groups. | Keep the selector opt-in. Screen other consumers separately. |
| [R&D 4.3a](rd04-3a-hybrid/README.md) | The hybrid and dense room agreed through cuts, repair, replay and release. A separate [bearing test](rd04-3a-hybrid/bonds.md) checked eccentric load, shear and repair on all four walls. | Connect changing patches to live load transfer, measure publication on A16 and restore moving bodies in the hybrid room. |
| [R&D 4.4](rd04-4-deck/README.md) | Wet timber split, deposits throttled flow, and pressure-driven transport partially reopened the channel. The dense schedule won every paired timing. | Check the same conditions during contact and in a streamed mine. |
| [R&D 4.5](rd04-5-dispatch/README.md) | The direct CPU path beat a persistent helper and synchronous GPU dispatch on the 4.4 scene. Batching independent inputs reduced cost per snapshot. | Test genuinely independent wet regions or resident output before changing scheduling. |
| [R&D 4.6](rd04-6-recovery/README.md) | The restarted deck matched uninterrupted motion, water and grains. Range updates reduced observer payload by about 39%. | Extend the [mine contact replay](mine-rejoin/README.md) to the coupled deck. Test late players with control and packet loss. |
| [R&D 4.7](rd04-7-grouping/README.md) | Eight grid policies matched on both scenes. None of the six device and scene pairs benefited enough from the shared journal. | Repeat with continuous bodies, wet sediment and streamed edits. |
| [R&D 4.7a](rd04-7a-transient/README.md) | Sharing a single batch removed retained history. The median share of rendered time spent on independent tracking was below 0.4% in each case. | See 4.7b for partial publication. Investigate the small mobile image differences. |
| [R&D 4.7b](rd04-7b-faces/README.md) | Partial publication reduced castle payload by 78.9% and mine payload by 70.0%. The adaptive path missed the A16 elapsed gate. | Separate range count, record count and draw cost before tuning the threshold. |
| [Deep Shift](streamed-mine/README.md) | Local process recovery reproduced the resident world with four to six live chunks and two falling spans. | See the [prefetch timings](mine-prefetch/README.md). |
| [Mine prefetch](mine-prefetch/README.md) | Preparing the next band cut main-thread work at crossings. A16 interval p95 stayed near 33.5 ms. | See [chunk activation](mine-activation/README.md). |
| [Mine activation](mine-activation/README.md) | Warming Jolt shapes and reusing scenery cut main-thread crossing work on all three devices. | See [frame pacing](mine-pacing/README.md). |
| [Mine frame pacing](mine-pacing/README.md) | A16 presented 43.00 fps at full 3D scale and 59.70 at half scale. Disabling Swappy increased queue delay. | Keep pacing enabled. Rendering policy belongs to the Godot integration. |
| [Underflow](mine-levels/README.md) | Three independent volumes and two waterfalls preserved all 100,800 L across a process restart. | [Rift](cave-water/README.md) derives volumes from geometry. Test sealed vents separately. |
| [Mine contact restart](mine-rejoin/README.md) | Three live clients resumed a stone-on-timber collision with no missing ticks or duplicate cuts. | See B2 for eviction. A longer input log still needs a replay budget. |
| [Rift eviction](rift-eviction/README.md) | Two process deaths, a delayed retry and a late join preserved all 361 authoritative states. | Bound catch-up work and test migration between independently loaded regions. |
| [R&D 5](rd05-new-math/README.md) | The base passed the check with three optional steps skipped, at the opening and at the end of each round; of the third round's check the scenario keeps the command and the last line in its [file of facts](rd05-new-math/facts/round-3.md), and names no tree — by the order of its code it ran on the tree of the record of the counters. The [metric](rd05-new-math/5.1-measure.md) times a block with transition faces, a task on the worker and the blocks of a phase. In the second round two changes became defaults, each by a rule of the scenario's own — in its code, not in the repository; the endpoint E1 + E2 judged nothing: the [column of the Fjord](rd05-new-math/5.2-fjord-column.md) on lanes took the engine's path's place — 44.7 % under its arm in one binary at Bit16, and on the emulated weak machine a load cheaper in all twelve pairs, by each phase's median 26.5–29.9 % a block — and the [transition passes](rd05-new-math/5.3-transitions.md) — the price of the hint on a block of uniform faces from 13.887 to 3.602 µs, all of it from one line of `#[inline]`. In the third round a rule was written down before the first measurement, master was merged four times, and no default changed: at Bit32, the depth of the demo, the lanes are 38.4 % under the closure; the [counters](rd05-new-math/5.4-counters.md) show the pool's one thread on K inside its tasks for 44.7 ms of the arrival against 534.9 ms waiting for work, and the publication at the arrival split between colliders and meshes; the share of uniform blocks was not counted, so the prototype that depended on it was not made. Measured only where there are no passages. | Which hypothesis is prototyped next is not decided, and whether the rule of the third round stands — it judged no speed-up, because none was tried. The endpoint's threshold has no value, so the endpoint has judged nothing; whether the scenario's own rules are to stand in its place is the owner's question. The column still needs a measurement on the blocks the mine's passages cross. The passes' before and after were two sessions, and the regular kernel's guards did not run after its machine code changed. Not measured: the share of uniform blocks, ARM, Apple Silicon and WASM, Bit8 and Bit64, the return's own gain, why the worker of K waits and how the scope's one CPU is split. With the counters in the tree the price of a loaded block moved by 1.8 %, over the rule's 1.5 %, and whether the counters cause it is not established. ThreadSanitizer, the render bench and real weak devices are not covered. |
| Paper | The [combined study](c5-combined/findings.md) separates locality from coordination. | Broader prior-art review, longer workloads and independent reproduction remain outstanding. |

## Proposed sequence

The numbers identify research tracks. Track 2 includes the
[haul road](mine-haul/README.md). Track 1 retains
the structural work left after 11.3. Track 3 records the combined
workload and the limits of the paper hypothesis.

The [engine rollout](rd04-rollout/README.md) records new defaults and exclusions.
Keep a reference mode for each path. The [model controls](rd04-models/README.md)
show why each consumer needs its own inputs. Keep the
[PurrHash extraction proposal and benchmarks](PURRHASH.md) separate.
The [R&D 4 review](rd04-results/README.md) closes the scheduled grid
comparisons. The [streamed mine](#2-a-changing-mine-across-streamed-blocks)
now has a local recovery baseline. Keep independent tracking and
partial publication separately switchable. Reserve R&D 5 for a measured
limit in that workload.

### 1. Structural failure beyond the last support

[4.3a](rd04-3a-hybrid/README.md) resumed the [11.3 work](../rust/docs/DESTRUCTION_PLAN.md#after-113).
It tested the four last walls, stale and overlapping cuts, a moving wall
and replay from a partially repaired state. The bonded comparison used
fixed patches. Still open are dynamic stress on irregular sections,
general rigid ownership after internal splits and a live server restart
with the hybrid room in motion.

### 2. A changing mine across streamed blocks

[Deep Shift](streamed-mine/README.md) compared inside and cross-boundary
cuts, route clearance, two roof failures and a flooded bypass. It restored
the world after both a partial write and a published save. All three
devices matched the resident control through tick 1,800.

[Prefetch](mine-prefetch/README.md) repeated the route in both orders
and rejected a detached neighbour after a seam edit. The measurements
separate main-thread staging, scenery and terrain work. They still group
the cost of activating meshes, colliders and lights.

[Activation probes](mine-activation/README.md) isolated Jolt shape
attachment as the largest cost. The playable scene now warms one shape
at a time and reuses static scenery on return visits.

[Presentation timestamps](mine-pacing/README.md) now cover the idle
view and an eight-second walk, including five loading steps. At 90 Hz
the typical full-scale A16 frame lasted two refreshes. The 33 ms tail
corresponded to three. Leave the default 3D scale unchanged.

[Underflow](mine-levels/README.md) tested separate water grids, a dry
middle gallery and two perforated slabs. The saved world includes
water in transit. [Rift](cave-water/README.md) filled an irregular
gallery to the roof, kept the sealed pocket dry and restored a waterfall
on three devices. The bounded pressure rule assumes vented air.

[Contact recovery](mine-rejoin/README.md) killed the native server
during a confirmed stone and timber collision. The controller and two
observers rejoined at the next tick. The experiment keeps the region
resident and uses two fixed edits.

1. Retain the [streamed cave water test](cave-water/README.md) as a control.
2. Keep the [two-restart audit](rift-eviction/README.md) as the control
   for damage, ownership, shaft connectivity and water.
3. Keep the [haul road](mine-haul/README.md) controls for contact,
   ground support and the cost of changing obstacles.

Keep intermediate A16 render scales, shadows and frame pacing in the
Godot integration backlog. Repeat B3 with the lamp off, on and casting
shadows in alternating order. On A16 the three passes had 26, 129 and
153 intervals above 25 ms out of 600. Measure presentation times before
changing defaults.

### 3. Combined evaluation of shared change tracking

The [first comparison](rd04-7-grouping/README.md) varied block count
and spread. [C5](c5-combined/README.md) added a Jolt gate query, an
adaptive policy, repeated repairs and independent process recovery.
[C3](c3-sluice/README.md) measured wet sediment separately. A common
workload with moving rigid debris, wet sediment, streaming edits and
delayed readers remains open. Keep independent validity checks for
coverage, structural support, motion and water.

### Parallel questions to retain

- **Water and pressure.** Compare changed columns with a full wall scan
  at 1, 100 and 1,000 openings using the [flow study](../rust/docs/VOXEL_FLOW_STUDY.md#next-voxel-experiment).
  Test connected cellars, reverse flow and a blocked drain. For the grid,
  measure cached classification and avoiding dense output separately.
- **Network and recovery.** Compare [panel deltas](../rust/docs/AFTER_THE_HARBOUR.md#5-measure-a-panel-aligned-delta)
  after a skipped update, late join and layout change. Keep the existing
  keyframe as a control. Evaluate the gameplay impact of pose divergence.
- **Mobile cost.** Keep [first motion and repeated impacts](../rust/docs/DESTRUCTION_PLAN.md#deferred-mobile-investigations)
  separate from GPU preparation and sustained frame cost. Measure cache
  state, temperature and power mode when comparing runs.
- **Prior work.** Extend the [engine comparison](../rust/docs/CPP_ENGINE_STUDY.md)
  to non-voxel approaches where useful. Record prior art, differences
  and failed comparisons before making a claim of novelty.

## Ideas to revisit

**Coupled sand and rigid bodies.** [Newton](https://github.com/newton-physics/newton)
shares scene and state definitions across solvers and can couple rigid
bodies with implicit material point method (MPM) sand. Drop one beam into
a bounded sand bed and compare a local MPM patch to the existing granular
grid. Hold mass and impact speed fixed. Measure penetration, rebound,
displaced mass, frame time, transfer cost and restart error. Keep this
experiment separate from the Jolt server.

[Newton requirements](https://github.com/newton-physics/newton#requirements)
and [NVIDIA Warp](https://github.com/NVIDIA/warp) describe a Python
interface and CPU execution on macOS. GPU experiments need a supported
NVIDIA CUDA system. Start with a separate Python reference run reading
the same initial conditions as Rust. Exchange sampled poses and sand
heights in files. Check the chosen solver on CPU before planning a Mac
comparison. If the results justify a runtime implementation, put the
portable algorithm in `voxel-core` and expose the same operation through
`voxel-gdext` for Godot. Keep Python and CUDA out of phone builds.

Keep the rigid solver comparison independent of this experiment. First
profile contact generation and solving separately from voxel edits. Only
prototype a custom solver if one measured bottleneck warrants it. Test
stack stability, friction, sleeping, replay and recovery against Jolt.

**Portable rigid bodies.** Keep the [Oxijolt adapter](../rust/voxel-jolt/Cargo.toml)
as the first place to try changes. Consider a small Jolt fork only for
a measured limitation inside the solver that the adapter cannot address.
Keep the patch isolated and rerun the same regression after each update.

[Bullet 4](https://github.com/bulletphysics/bullet4#readme) is an early
C++ alpha with multithreaded CPU and CUDA paths. Compare its CPU solver
with Jolt using the same E4 convex bodies, time step, materials and initial
velocities. Check build support on both platforms first. Record contact
counts, step time, sleeping, memory and recovery. Inspect its separate
[scene and state format](https://github.com/bulletphysics/bullet4/blob/main/docs/b4_file_format.md)
for reusable ideas. Keep CUDA optional.

**Rigid body performance.** Keep Oxijolt as the baseline. In the
[RustyJolt data](https://github.com/kkuzar/RustyJolt/blob/master/oracle/speed/results/2026-12-24.csv),
the median single-thread Ragdoll time relative to C++ with LTO was
1.445 on x86-64 and 1.425 with Rust targeting x86-64-v3. On arm64 the
ratios were 1.293 for Ragdoll and 1.000 for Cloth. The
[allocation differences](https://github.com/kkuzar/RustyJolt/blob/master/BENCHMARKS.md)
suggest measuring cache misses, contact counts and step time together.
These are upstream results. Compare identical room collapses on our
hardware before considering another backend.

These are candidates for experiments. Preserve a
rejected idea here when a different workload could change the decision.

| Stage | Question to retain | Decisive check |
| --- | --- | --- |
| B1 follow-up | Branching mine templates, crossing tunnels, crystals and rail clearance | Roughen rock after reserving the cart envelope. Keep the entrance, junctions and passage seed fixed. Compare reachable routes before and after a blocked drain. |
| B1 follow-up | Synchronous page activation | S26 Ultra crossing p95 rose from 9.32 to 19.80 ms. Separate graph expansion, mesh construction, shape activation and scenery. Repeat with prefetch and the same camera. |
| B1 follow-up | Pressure and hydraulic shortcuts | Keep the measured sealed pool and full gallery. Test reverse flow and a blocked vent. Compare exact masks with changed-column summaries at 1, 100 and 1,000 openings. |
| B2 follow-up | [Snapshot deltas](../rust/docs/AFTER_THE_HARBOUR.md#5-measure-a-panel-aligned-delta), duplicate input and contact replay | Skip a delta, change the layout and crash twice while chunks change owners. Compare late controllers and observers against a full snapshot on every accepted tick. |
| B3 follow-up | Moving loads and crowds | Route a second miner around the stopped cart. Reuse the separate [planner](../rust/riven-crowd/) for closures and rerouting. Keep shadows and display tuning in Godot. |
| C | [Baked members with local cuts](rd04-models/hybrid.md), arbitrary blade profiles, erosion and graph Voronoi | Derive the new contact patch, update load and inertia, split ownership and repair. Check the same cut after a restart. Compare with dense cuts. |
| C | [Materials](rd04-plan.md#material-mapping), species and reactions | Keep a reference inventory of matter, effects, reactions and entities. Compile only the enabled subset. Test grain direction, moisture, char, joint strength and pack migration. |
| C | [Sand and gravel](rd04-plan.md#granular-experiment) with water and erosion | Compare worker schedules, corner leaks, slope bias, wet deposits, displacement and reopening under pressure. Track both inventories. |
| C | Large swarms and grouped debris | Separate represented voxels, active bodies, motion groups and submitted geometry. Test splitting on a second hit and distant region persistence. Keep external scale claims out of engine measurements. |
| C | [Common adaptive model](adaptive-grouping.md) and [switching cost](adaptive-cost-model.md) | Compare isolated and combined gains. Charge actual uploads, queueing, regrouping and recovery. Vary active area independently of total size. Start R&D 5 only for a measured limit. |
| C | [Engine comparisons](../rust/docs/CPP_ENGINE_STUDY.md) and non-voxel approaches | Check previous work on contact filtering, sparse sharing, stress graphs and runtime mesh cutting before writing a paper. Retain negative results and require independent reproduction. |
| D | [PurrHash extraction](PURRHASH.md) | Repeat cold and warm comparisons on a second project. Keep exact page comparison and benchmark the full operation before a crate or repository split. |

The history migration left the [Godot compatibility plan](../rust/docs/API_COMPATIBILITY_PLAN.md)
and the pinned upstream revision unchanged.

## Later integration

Keep the [Rust host](../rust/riven-host/README.md) as a reference for
streamed edits and recovery before extending its public interface. Keep the [C ABI, C++ host,
Unreal, Unity and Bevy work](../ROADMAP.md#final-integration-work--other-engines)
at the end. [Godot compatibility](../rust/docs/API_COMPATIBILITY_PLAN.md)
has its own plan and numbering.

## Final city stress test

After the other research and integration work, stage a fictional nuclear
blast over the empty voxel city. Use a single scripted game event with
a stylised flash and an expanding destruction front. Keep the effect in
game units. Run the same seed with an intact control, then increase the
number of affected districts and simultaneous failures. Include the
castle, connected basements and mine.

Track surviving anchors, delayed failures, debris ownership, water balance,
queued updates, peak memory, server tick time and client frame tails.
Compare Mac, A16 and S26 Ultra. Restart during the cascade and check a
late join against the uninterrupted world. Record which subsystem hits
its budget first, how the engine degrades and whether it recovers.
This is a future benchmark. It has no measurements yet.

## Updating the plan

After a study, add the reproducible command and outcome to its report,
link it from the experiment log and update the relevant open question
here. When a finding changes behaviour, update the relevant user guide
with its entry point, default, limits and reference mode. For an experiment
that stays separate, record the missing evidence in its report. Keep
captures and device logs local.
