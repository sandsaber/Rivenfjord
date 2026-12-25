# Research plan

The [experiment log](README.md) records completed runs. The
[roadmap](../ROADMAP.md) covers the whole engine. This page tracks
which questions the evidence answers and which experiments still need
to run. The order below is a proposal. Public release remains on hold.

## Current checkpoint

| Work | Evidence | Still open |
| --- | --- | --- |
| R&D 1 through 1.12 | [Support repair](rd01-support/README.md), [surface search](rd01-3-surface/README.md), [shared boxes](rd01-4-blocks/README.md), [scheduling](rd01-11a-probes/README.md) and [city recovery](rd01-12-city/README.md) have individual measurements. | Does restored motion change cover, access or damage? Does coordinating the individual algorithms help? |
| R&D 2 through 2.3 | [Grouped debris](rd02-2-groups/README.md) reduced updates. The [city test](rd02-3-city/README.md) kept local effects separate from authoritative damage. | Frame-time gains did not repeat. Isolate preparation, regrouping and the cost of a second hit. |
| Characters and navigation | [Repeated closures](harbour-crossing/README.md) exercised up to 1,000 residents. The [planner](../rust/riven-crowd/) is separate from the core. | Test an animated miner, cart, moving lights and a collapse together. Keep destination policy in the application. |
| R&D 3 and the mine | [Crossing passages](rd03-mine/README.md) tested reachability after edits. [Mining](ore-collapse/README.md) and [collider reuse](ore-updates/README.md) work in a local chamber. | Show that a player can dig through a streamed boundary, alter an escape route, leave and return. |
| Water | [Flooding](mine-flood/README.md), [jams](mine-jam/README.md), [airborne water](hybrid-water/README.md), [parcel grouping](adaptive-water/README.md), [GPU uploads](water-transfers/README.md) and [grid resolution](water-grid/README.md) have separate controls. | Fewer particles and smaller writes did not establish faster frames. The adaptive grid is slower in the measured cases. Mine water recovery and shared authority remain open. |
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
| [R&D 4.6](rd04-6-recovery/README.md) | The restarted deck matched uninterrupted motion, water and grains. Range updates reduced observer payload by about 39%. | Test contact caches, late players with control and packet loss. |
| [R&D 4.7](rd04-7-grouping/README.md) | Eight grid policies matched on both scenes. None of the six device and scene pairs benefited enough from the shared journal. | Repeat with continuous bodies, wet sediment and streamed edits. |
| [R&D 4.7a](rd04-7a-transient/README.md) | Sharing a single batch removed retained history. The median share of rendered time spent on independent tracking was below 0.4% in each case. | Test partial face publication and verify initial-frame stability on A16. |
| [R&D 4.7b](rd04-7b-faces/README.md) | Partial publication reduced castle payload by 78.9% and mine payload by 70.0%. The adaptive path missed the A16 elapsed gate. | Separate range count, record count and draw cost before tuning the threshold. |
| [Deep Shift](streamed-mine/README.md) | Local process recovery reproduced the resident world with four to six live chunks and two falling spans. | See the [prefetch timings](mine-prefetch/README.md). |
| [Mine prefetch](mine-prefetch/README.md) | Preparing the next band cut main-thread work at crossings. A16 interval p95 stayed near 33.5 ms. | See [chunk activation](mine-activation/README.md). |
| [Mine activation](mine-activation/README.md) | Warming Jolt shapes and reusing scenery cut main-thread crossing work on all three devices. | Measure presented frames on A16 and limit unused warmups. |
| [R&D 5](rd05-new-math/README.md) | The base passed the check with three optional steps skipped, at the opening and at the end of each round; of the round's own check no log was written, but the tail of its output is kept in the journal of the scenario's run, and after the history was rewritten the check ran again from a cold build, with its log. The [metric](rd05-new-math/5.1-measure.md) times a block with transition faces, a task on the worker and the blocks of a phase. In the second round two changes became defaults, each by a rule of the scenario's own — in its code, not in the repository; the endpoint E1 + E2 judged nothing: the [column of the Fjord](rd05-new-math/5.2-fjord-column.md) on lanes took the engine's path's place — 44.7 % under its arm in one binary at Bit16, and on the emulated weak machine a load cheaper in all twelve pairs, by each phase's median 26.5–29.9 % a block, a frame off the teleport and none elsewhere — and the [transition passes](rd05-new-math/5.3-transitions.md) — the price of the hint on a block of uniform faces from 13.887 to 3.602 µs, all of it from one line of `#[inline]`. Measured only where there are no passages. | Which hypothesis is prototyped next is not decided. The endpoint's threshold has no value, so the endpoint has judged nothing; whether the scenario's own rules are to stand in its place is the owner's question. Not measured: blocks crossed by a passage, ARM, Apple Silicon and WASM, Bit8 and Bit64, Bit32 — the depth of the demo — on a bench, the return's own gain; the passes' before and after were two sessions, and the regular kernel's guards did not run after. Nothing ran on a real weak device, and what the worker's thread does outside its tasks on K is still not timed. |
| Paper | The [hypothesis and rejection criteria](adaptive-grouping.md) are written down. | Broader prior-art review, longer workloads and independent reproduction remain outstanding. |

## Proposed sequence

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
general rigid ownership after internal splits, and a live server restart.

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

1. Measure actual presentation times and physics callbacks during a
   sustained first-person walk on A16. Compare an idle view, movement
   inside one band and repeated crossings. Count unused warmups and
   measure retained memory before increasing either cache.
2. Connect stacked galleries only after breaking the floor. Keep the
   upper level dry until the opening warrants flow between levels.
3. Restart during rigid contact and rejoin from another client. Check
   ownership, routes, damage and water after unloading the region.
4. Add a moving miner, loaded cart, lamp shadows and machinery one at
   a time. Compare setup and frame tails on all three devices.

### 3. Combined evaluation of shared change tracking

Start with a common edit trace and region revisions. Keep separate rules
for visual coverage, structural connectivity, rigid motion and hydraulic
connectivity. A change to one does not prove a change to the others.

The [first comparison](rd04-7-grouping/README.md) varied block count
and spread. For the [paper experiment](adaptive-grouping.md), extend
the same controls to Jolt, granular transport, longer quiet periods,
edits during streaming and a fresh-process restart. Keep the cost
of delayed readers separate from synchronous work.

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

## Later integration

Demonstrate loading, rendering, editing, collision updates and restore
in a separate application without Godot. Keep the [C ABI, C++ host,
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
here. Record which settings changed by default, which stayed optional
and what would overturn the decision. Keep captures and device logs local.
