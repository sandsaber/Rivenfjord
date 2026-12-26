# Rivenfjord research

These experiments have their own numbering, separate from the
[gameplay plan](../rust/docs/DESTRUCTION_PLAN.md). Each note records a
question, baseline, correctness check, costs, failure cases and commands
to repeat the work. Keep measurements in text form. Captures, device logs
and build products stay local. The [demo gallery](../doc/source/demos/index.md)
presents selected scenes. Its edited reel illustrates game behaviour.
Use the separate [timing samples](c6-rollout/measurements.csv) for
performance comparisons.

Read the [G–N review brief](ENGINE_PLAN.md) for the proposed next
sequence, the G1 acceptance check and the material migration plan.

[F4](f4-rejoin/README.md) enables shared replay on the castle authority.
Two Godot processes reconnect after a delayed restart with
a healthy save pair, a truncated file or an invalid revision.

[F3](f3-recovery/README.md) measures the time to the first recovered
frame after up to 390 seconds of play. It compares two full replays,
an intermediate restart and one continuous replay through both slots.

[F2](f2-castle/README.md) compares a continuous room collapse with
two server restarts. It also removes a pending wall cut to test fallback.

[F1](f1-api/README.md) uses the engine from a separate Cargo workspace.
It checks both sides of a cut after a restart and records the external
noise mismatch that the main workspace had hidden.

[E5](e5-rejoin/README.md) restarts a Jolt process while a bridge is
falling. All three clients rejoined on the next step. The bridge,
Underflow and Rift now share the check before replayed state goes live.

[E4](e4-bridge/README.md) measures both reactions under a moving cart.
A damaged seat carries 5 t and fails under 10 t. The comparison includes
a field reload and a separate check across Godot versions.

[E3](e3-contacts/README.md) cuts four contacts on Raven tower while
keeping the posts. It compares all 209 authored links with local
measurements and reloads the edited fields halfway through.

[E2](e2-retry/README.md) compares a continuous fall with a process
restart and three delayed or repeated hits on each device. It also
checks a queued wall cut on the Jolt server.

[E1](e1-support/README.md) traces support through the mine, castle and
harbour town. It compares D10 and the shared Rust API on all three devices.
[D10](d10-twin/README.md) checks two consecutive blockages and measures
how much of the loaded terrain the host can retain across a reload.
[D9](d9-drift/README.md) follows beams after the supporting posts break.
It isolates their effect on water transfer by clearing the same saved jam.
[D8](d8-timber/README.md) measures the effect of a timber jam on flow.
The host restores the jam three ticks before pressure breaks the pins.
[D7](d7-flood/README.md) measures the water diverted by a fallen
roof and checks the first frame after a restart during flooding.
[D6](d6-roofs/README.md) compares a continuous roof fall with a new
process that resumes the same motion. The second span lands after its
chunks leave memory. [D5](d5-saves/README.md) compares synchronous and background saves.
The recovery test interrupts a write after one record and checks which
cuts survive. [D4](d4-aim/README.md) checks player-directed cuts through rock and
two chunk boundaries. It measures editing and saving separately.
[D3](d3-prefetch/README.md) measures directional prefetch through turns,
repeated cuts and restart. It includes the cost of preparing buffers
between crossings. [D2](d2-stream/README.md) compares a fully loaded Rust mine with a
moving window of chunks. It checks cuts across both axes, clearance
after eviction and recovery in another process. [D1](d1-host/README.md) compares a native Rust window and Android
activity with the existing Godot rail wall. The comparison covers
one saved block, two cuts, a repeated edit, repair and process restart.

The [adoption register](ADOPTION.md) tracks defaults, options, playable
scenes and separate trials. [Stage A](stage-a/README.md) compares scaled
tile collision and stacked water on three devices. The
[delivery sequence](PLAN.md#delivery-sequence) records stages B–D.

The [R&D 4 results](rd04-results/README.md) include a reproducible check
of the final comparisons and a list of changes to engine defaults.
See the [mine guide](../doc/source/mine.md) for playable entry points,
optional switches and the scope of each default.

[Deep Shift](streamed-mine/README.md) follows the mine from a reservoir
breach through two collapses, terrain eviction and process recovery.
The [prefetch test](mine-prefetch/README.md) times the same route with
one Rust worker and up to two detached chunks.
The [activation study](mine-activation/README.md) separates the cost of
terrain shapes, static fixtures and lights as each chunk enters the scene.
The [frame pacing study](mine-pacing/README.md) compares actual presentation
times, GPU waits and VSync readback on the first-person route.
[Underflow](mine-levels/README.md) checks two cuttable rock floors and
tracks water through three galleries, including a restart during a fall.
The [contact restart](mine-rejoin/README.md) compares a cold Jolt load
and a verified replay while three Godot clients reconnect.

[B1 · Rift](cave-water/README.md) derives connections from arbitrary
rock and air voxels. Its two round trips check water after a
plug, a restart and eviction of both sides of the shaft.
[B2 · Server recovery](rift-eviction/README.md) drops the authoritative
region on contact, catches up from its checkpoint and admits a delayed
controller and a late observer. A second stop tests an unacknowledged
plug before the controller drills again.
[B3 · Haul Road](mine-haul/README.md) tests the miner, cart, gate
and headlamp on the same streaming route with and without a roof fall.
[C1 · Flooded gallery](c1-mine/README.md) compares full, independent and
shared updates across a wet collapse. The water and Jolt probes agreed
on all three devices.
[C2 · Stepped arch](c2-arch/README.md) compares a local cut in a baked
wall with dense connectivity and two ways to split the removed material.
[C3 · Sluice](c3-sluice/README.md) tracks erosion and water storage
after timber failure, gate movement and excavation.
[C4 · Policy selection](c4-policy/README.md) tests a cost model on two
held-out workloads against fixed policies and hindsight.
[C5 · Rendered confirmation](c5-combined/README.md) compares four
schedules through collapse, passage checks and mid-fall recovery.
The [research note](c5-combined/findings.md) collects the evidence and
limitations across C1–C5.
[C6 · Engine defaults](c6-rollout/README.md) compares repeated tower
edits and 480 mine ticks against the previous engine build.

See the [research plan](PLAN.md) for what remains open after each
series and the proposed sequence beyond the water tests.

[R&D 4 plan · Shared change tracking, material profiles and granular flow](rd04-plan.md)
covers the completed series. The [4.0 protocol](rd04-method/protocol.md)
defines the controls for subsequent measurements. The [model checks](rd04-models/README.md)
and [baked fracture study](rd04-models/hybrid.md) separate local analytical
results from the proposed device experiments.

[R&D 5 · More voxels a frame on a weak machine](rd05-new-math/README.md)
opens the next series on `poc_new_math_formula`: a base at `97a074e5` that
passed the check with three optional steps skipped, what one block costs on
one machine and what the paging costs on the emulated weak machine, a
[survey](rd05-new-math/README.md#survey) written from the code and the
committed records, and fifteen
[hypotheses](rd05-new-math/README.md#hypotheses) after a skeptical
screening. At the opening nothing was prototyped and no default changed;
after the [first round](rd05-new-math/5.1-measure.md) the metric is built;
in the [second round](rd05-new-math/5.2-fjord-column.md#round-2) the lanes
became how the engine fills a [block of the Fjord](rd05-new-math/5.2-fjord-column.md),
and the [transition passes](rd05-new-math/5.3-transitions.md) return on an
empty mesh — each by a rule of the scenario's own, not by the endpoint.
In the [third round](rd05-new-math/README.md#after-round-3) a rule was
written down before the first measurement, master was merged four times,
the [column](rd05-new-math/5.2-fjord-column.md#round-3-the-arms-at-the-depth-of-the-demo)
was timed at the depth of the demo and the
[counters](rd05-new-math/5.4-counters.md) told where the worker of K spends
a phase; no default changed.

[Paper hypothesis · Adaptive grouping across geometry, physics, fracture and water](adaptive-grouping.md)

| Study | Finding | Decision |
| --- | --- | --- |
| [R&D 1 · Repairing anchor paths after voxel edits](rd01-support/README.md) | Repeated edits on Raven amortize the index. A wide cut with a surviving path makes repair slower. | Opt in per volume. |
| [R&D 1.1 · Choosing a support pass](rd01-1-adaptive/README.md) | The controller keeps local repair on the tower, switches on the bridge and house, and scans the solid block. | Keep the adaptive policy optional pending independent workloads. |
| [R&D 1.2 · Shared corner projection](rd01-2-projection/README.md) | Reusing exact nearest-surface queries cuts CPU rebuild time on the bridge and house. | Enable within each tile. Keep face-specific chart and seam decisions. |
| [R&D 1.3 · Surface queries on overlapping shells](rd01-3-surface/README.md) | A two-dimensional index narrows vertical ray searches to nearby tree leaves. | Check the original intersections in order. Fall back to the tree for expensive indexes. |
| [R&D 1.4 · Shared convex blocks](rd01-4-blocks/README.md) | The same exact boxes can carry support and become rigid-body shapes. | Use when both outputs are needed. Keep coarse collision separate from support. |
| [R&D 1.5 · Profile cuts and graph Voronoi](rd01-5-slices/README.md) | Flat cut patches shrink, but finding them adds CPU time. Graph distance keeps each Voronoi piece connected. | Keep both features opt-in. |
| [R&D 1.6 · Punch contacts and deferred cut surfaces](rd01-6-punch/README.md) | With a contact inset, 23 of 26 pieces cleared the wall on all three devices. Deferral shortened the cut but increased total main-thread work. | Keep deferral optional and measure upload spikes. |
| [R&D 1.7 · Adaptive cut uploads and GPU time](rd01-7-budget/README.md) | Filtering kept 87% of the triangle savings with 39 of 80 replacements. GPU savings depend on device and scene density. | Keep the adaptive budget opt-in. |
| [R&D 1.8 · Compute and memory traffic](rd01-8-compute/README.md) | A resident GPU pass found exposed faces faster on large grids. Immediate readback erased the median gain on both phones. | Keep the reference for transfer costs. |
| [R&D 1.9 · Direct GPU surfaces](rd01-9-direct/README.md) | GPU-built quads matched Rust. At 128³ the A16 frame interval increased despite lower host cost. | Compare frame intervals and data location when scheduling. |
| [R&D 1.10 · Dynamic CPU and GPU scheduling](rd01-10-scheduler/README.md) | The scheduler reduced switching on A16, but a fixed policy still gave better frame tails at 128³ on both phones. | Keep routing optional and test switching costs over longer sessions. |
| [R&D 1.11 · Heat, power and switch forecasts](rd01-11-endurance/README.md) | Pressure-aware pacing preserved every edit. Fixed-frequency probes increased switches, and USB power prevented a battery-life comparison. | Keep pacing optional and test a probe cooldown. |
| [R&D 1.11a · CPU and GPU probe timing](rd01-11a-probes/README.md) | A cooldown after an overrun or a one-build reversal cut switches on both phones. A16 p99 increased. | Keep the adaptive mode optional. Compare it with disabled probes as city workloads change. |
| [R&D 1.12 · Flooded city and recovery](rd01-12-city/README.md) | All three clients resumed at tick 600. The four glass revisions needed four builds. Nine building pieces ended over 10 cm from their continuous-run positions. | Reuse unchanged surfaces. Check gameplay consequences of drift before relying on replay. |
| [R&D 2 · GPU debris](rd02-debris/README.md) | Mac and S26 Ultra completed a million-fragment burst. A16 lost its Vulkan device. With 16 pillars its 64 mm run stayed below 24 ms at p95. | Keep effects local. Limit allocations before launch and test real-time pacing separately. |
| [R&D 2.1 · Real-time debris budgets](rd02-1-realtime/README.md) | At 30 Hz all three devices ran 180 steps in 1.50 s. Each recovered from a 100 ms stall. | Choose detail before each burst. Test grouped motion and overlapping impacts next. |
| [R&D 2.2 · Shared motion](rd02-2-groups/README.md) | Body updates fell by 36%. Frame time did not improve consistently. | Keep grouping experimental and test 6,912 pieces in the city on A16. |
| [R&D 2.3 · Local debris in a shared city](rd02-3-city/README.md) | All 261 world snapshots matched with and without effects in the timing pair. A16 reached 29.16 ms p95 during the collapse. | Keep effects local. Investigate Android setup time before enabling them by default. |
| [R&D 3 · Crossing mine passages](rd03-mine/README.md) | Filtering cuts per block sped up carving 6.9–8.7×. Saved edits preserved both the blockage and the bypass. | See the [streamed flooding experiment](streamed-mine/README.md). |
| [Character animation · Harbour square](harbour-walk/README.md) | With 100 walkers A16 averaged 53.3 FPS. Mac and S26 Ultra stayed near 120 FPS. The terrain reported no new meshes. | Measure navigation and avoidance separately. |
| [Navigation · Harbour crossing](harbour-routes/README.md) | Of 100 residents, 39 switched from the central passage to a bypass. Last arrival rose from 17 to 29 seconds. | Test congestion costs and a second closure. |
| [Congestion and prediction](harbour-flow/README.md) | With 100 residents, the last arrival after collapse fell from 29 to 18 seconds. Four separate doorway tests took one step longer. | Keep direct routing available and measure who takes the detours. |
| [Assigned exits and two closures](harbour-crossing/README.md) | With 1,000 residents, outbound lanes cut reversals from 77 to zero. Last arrival fell from 91 to 88.5 seconds, but smaller groups could take longer. | Keep street policy in the application and the planner in the independent `riven-crowd` crate. |
| [Abandoned mine](abandoned-mine/README.md) | All eight routes passed the clearance check on three devices. A16 averaged 58.3 FPS with a peak frame time of 85.3 ms. | Isolate the headlamp and trolley costs before adding collapses and water flow. |
| [Ore and roof supports](ore-collapse/README.md) | Seven strikes yielded 206 gold cells on all three devices. Both post orders released 18 rocks after the last post broke. | Keep the local support graph. Measure collider rebuilds separately before expanding the seam. |
| [Ore update cost](ore-updates/README.md) | On A16 the longest frame around a strike fell from 94.71 to 27.07 ms. | Use CPU triangles for cube colliders and prepare underground effects during loading. |
| [Mine flood](mine-flood/README.md) | The 21 m gauge reached 5 cm after 11.83 s on clear rails and 17.23–18.35 s with rubble. | Keep separate signed flow counters for the main tunnel and bypass. |
| [Timber jams and pressure release](mine-jam/README.md) | Five trapped sleepers cleared the standard rack on each device. On A16 flow rose from 2.77 to 5.15 m³/s. | Keep pressure and contact as separate release conditions. |
| [Hybrid mine water](hybrid-water/README.md) | The spillway delivered 15.71 m³ on each device. The median water update on A16 rose from 1.51 to 1.85 ms. | Count airborne volume on every step and test saturation separately. |
| [Adaptive water](adaptive-water/README.md) | During discharge, coherent parcels reduced the mean live count by 24–31%. Frame rate stayed flat or dipped slightly. | Measure update time separately from the particle count. |
| [Particle buffer updates](water-transfers/README.md) | The active range saved 57–58% of particle update bytes with one waterfall and 31–33% with three. | Skip empty writes and check the hidden tail on the GPU. |
| [Adaptive water grid](water-grid/README.md) | The calmest sample used 711 control volumes instead of 864. Depth differed by up to 4.94 mm. Grid steps took 29–33% longer. | Keep the uniform default and test the cost of dense reconstruction. |
| [R&D 4.0 · Methods and baseline](rd04-method/README.md) | Mesh and shape rebuilding accounted for 95.22% of synchronous pick time in the median Mac process. The 1D gate preserved both inventories. | Target redundant rebuilds first. Use a collection-only control and measure full latency. |
| [R&D 4.1 · Edit journal](rd04-1-journal/README.md) | All three devices rejected stale wall results. Recording five edits added 10–14 µs to the paired write timer. | Keep the journal optional. Measure avoided rebuild work before choosing a switching threshold. |
| [R&D 4.1a · Timber profiles](rd04-1a-timber/README.md) | The dry pine beam split at 7.3 kN and oak at 12.2 kN on the same ramp. Each released two 64-cell halves. | Keep these as game presets until physical calibration. Revisit wet beams over a channel in 4.4. |
| [R&D 4.2 · Shared updates](rd04-2-shared/README.md) | A change of finish skipped collider construction. Restoring one footing reconnected 307 cells. | Keep the opt-in path and vary locality before fitting switching costs. |
| [R&D 4.2a · Dry sand and gravel](rd04-2a-grains/README.md) | Removing a 4 × 4 support woke 16 grains immediately. Active scheduling saved over 99% of idle solver time on both phones. | Retain both schedules. Measure conversion and improve directional symmetry before wet tests. |
| [R&D 4.2b · Packed face masks](rd04-2b-packed/README.md) | Rebuilding the mine arch took less CPU time, but the phones saw no reduction in time to final draw. | Keep scalar and packed paths. Check the density of visible faces before choosing one. |
| [R&D 4.2c · Baked room](rd04-2c-room/README.md) | A two-level graph, path repair, exact boxes and the full flood released the same room after the last wall cut. | Keep local connectivity optional. |
| [R&D 4.2d · Fragment inertia](rd04-2d-inertia/README.md) | Full principal frames preserve the response to off-axis loads. Page sums reduced repeated work on the harbour loft. | Check native handoff before rollout. |
| [R&D 4.2e · PurrHash](rd04-2e-purr/README.md) | Live edit pages can share payloads after exact verification. Dirty stripes reduce repeat hashing work. | [Validate another project](PURRHASH.md) before extracting a crate. |
| [R&D 4.3 · Algorithm selection](rd04-3-selection/README.md) | The basic policy saved 14.9% against full on A16 but cost 4.4% more than local. | Retain fixed paths and account for feature cost during rollout. |
| [Engine rollout](rd04-rollout/README.md) | Three devices matched through the sea gate cuts. The S26 frame p95 rose despite a faster build. | Use bounded dispatch, whole-bed sleep and page reuse. Retain the [earlier controls](rd04-rollout/earlier.md). |
| [R&D 4.3a · Hybrid rooms](rd04-3a-hybrid/README.md) | One expanded wall reproduced the dense doorway. Both editable paths passed a cart and released the loft. | Keep the hybrid experimental. On A16, faster connectivity did not shorten the whole sequence consistently. |
| [R&D 4.4 · Wet deck](rd04-4-deck/README.md) | Pine failed before oak. Flow carried sediment away before excavation. Dense stepping beat the active queue in 36 pairs. | Keep coupling experimental. Test recovery during active contact. |
| [R&D 4.5 · CPU and GPU dispatch](rd04-5-dispatch/README.md) | All three devices reproduced the reference. The two-thread and blocking GPU paths lost every paired replay. | Keep direct CPU execution for the small synchronous jobs. Test independent batches and resident output separately. |
| [R&D 4.6 · Mine recovery](rd04-6-recovery/README.md) | A new process restored 12 falling pieces and replayed six field inputs. The observer matched the reference on all 300 ticks. | Use a full snapshot for this small field. Test recovery during contact separately. |
| [R&D 4.7 · Combined updates](rd04-7-grouping/README.md) | Independent local updates reduced CPU time. Sharing the retained journal missed the end-to-end gate on all three devices. | Repeat with continuous motion. |
| [R&D 4.7a · Transient updates](rd04-7a-transient/README.md) | A single pass avoided retained history. No rendered scene passed the gate against independent readers. | Profile instance publication before changing the default. |
| [R&D 4.7b · Face buffers](rd04-7b-faces/README.md) | Dense slots and merged ranges reduced submitted bytes. All three paths passed GPU readback. | Keep the renderer opt-in and measure fragmentation separately from payload size. |
| [Exploratory controls after 4.2](rd04-models/README.md) | At the same face delta the walls produced 14 and 49 quads. Two single-cell cuts detached 0 and 36 cells. A weakened joint failed before losing its anchor. | Test colour runs, boundary connectivity and joint capacity separately. No speed claim. |
| [R&D 5 · More voxels a frame on a weak machine](rd05-new-math/README.md) | The base passed the check with three optional steps skipped, at the opening and at the end of each round; of the second round's check no log was written, but the tail of its output is kept in the journal of the scenario's run, and after the history was rewritten the check ran again from a cold build, with its log; of the third round's check the scenario's file of facts holds the command and the last line, and names no tree — by the order of its code it ran on the tree of the record of the counters. In the second round master was merged, and two changes became defaults — each by a rule of the scenario's own, in its code and not in the repository; the endpoint E1 + E2 judged nothing. The [column of the Fjord](rd05-new-math/5.2-fjord-column.md) on lanes took the engine's path's place: 44.7 % under its arm in one binary (A 30.386 → C 16.790 µs a block, at Bit16), against the scenario's mark of a fifth under; measured only where there are no passages. On the emulated weak machine a load is cheaper in all twelve pairs of run and phase — by each phase's median 26.5–29.9 % a block — and the teleport calms a frame sooner, which is within K's own spread, as a base of the third round showed; the arrival and the step back as before. The [transition passes](rd05-new-math/5.3-transitions.md): a return before the passes of a block without a regular mesh and one line of `#[inline]`, taken by the scenario's rule; the price of the hint on a block of uniform faces fell from 13.887 to 3.602 µs, and the whole measured gain is the `#[inline]`'s. In the third round a rule was written down before the first measurement, master was merged four times, and no default changed: at Bit32, the depth of the demo, the lanes are 38.4 % under the closure (A 26.264 → C 16.169 µs a block); on K the pool's one thread spends 44.7 ms of the arrival inside its tasks against 534.9 ms waiting for work, and at the arrival the most any one update spent of the publication was 6284 µs on colliders and 5272 on meshes; with the counters in the tree the price of a loaded block moved by 1.8 %, over the rule's 1.5 %. The share of uniform blocks was not counted, so the prototype that depended on it was not made. Between the first merge and 19:28 one test of the gate's Python suite was red and no check saw it. | Two defaults changed, both in the second round; the third changed none and left two measuring changes in the tree and on `origin`. Decide which hypothesis comes next, and whether the rule of the third round stands: it judged no speed-up, because none was tried. Before one is judged by the endpoint, its threshold needs a value and E1's first term a run on the tree of a candidate; the column still needs a measurement on the blocks the mine's passages cross — Bit32 is measured now. The passes' before and after were two sessions, and the regular kernel's guards did not run after its machine code changed. Not measured: the share of uniform blocks, ARM, Apple Silicon and WASM, Bit8 and Bit64, the return's own gain, why the worker of K waits; ThreadSanitizer has not run over the counters' shared state. |

The earlier [cellar flow experiment](../rust/docs/VOXEL_FLOW_STUDY.md)
compares two discharge calculations on voxel openings. It remains a
separate study.
