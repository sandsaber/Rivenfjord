# Engineering guides and measurements

Start with the [demo gallery](../../doc/source/demos/index.md) to see
a feature, then follow the implementation or test below. Numbered
reports describe the revision and hardware they measured. Check the
[adoption register](../../research/ADOPTION.md) for current defaults
and [engine status](../../doc/source/status.md) for compatibility.

## Choose a host

| Goal | Start here | What to verify |
| --- | --- | --- |
| Edit and reopen a world in Rust | [Independent client](../standalone-world/src/main.rs) | [API audit and collision checks](../../research/f1-api/README.md) |
| Recover a pending wall cut | [Castle save files](LIVE_CASTLE.md#compact-saves-and-replay) | [Two crashes and slot fallback](../../research/f2-castle/README.md) |
| Reconnect after a crash | [Godot client test](../scripts/physics/check_castle_rejoin.py) | [Shared replay and damaged saves](../../research/f4-rejoin/README.md) |
| Measure long castle restarts | [Recovery driver](../scripts/physics/measure_castle_recovery.py) | [Intermediate saves and shared replay](../../research/f3-recovery/README.md) |
| Recover a falling bridge | [Jolt checkpoint API](../voxel-jolt/src/checkpoint.rs) | [Server restart and three clients](../../research/e5-rejoin/README.md) |
| Move a cart over a damaged arch | [Span reactions](../voxel-core/src/destruction/stress.rs) | [Bridge loads and recovery](../../research/e4-bridge/README.md) |
| Change bearings on Raven tower | [Castle contacts](../voxel-core/src/destruction/support/contacts.rs) | [Full and local measurements](../../research/e3-contacts/README.md) |
| Retry a cut after a restart | [Support changes](../voxel-core/src/destruction/support/change.rs) | [Mine replay and Jolt room recovery](../../research/e2-retry/README.md) |
| Check structural support in Rust | [Example](../voxel-core/examples/support_paths.rs) | [Portability audit and three-device comparison](../../research/e1-support/README.md) |
| Restore a second blockage | [Two gaps](../riven-host/README.md#two-gaps) | [Contact and reload timings](../../research/d10-twin/README.md) |
| Release beams from cut supports | [Broken supports](../riven-host/README.md#broken-supports) | [Rotation, contact and flow](../../research/d9-drift/README.md) |
| Restore a jam before it breaks | [Timber jam](../riven-host/README.md#timber-jam) | [Pressure, release and recovery](../../research/d8-timber/README.md) |
| Breach the reservoir in Rust | [Free Dig flood](../riven-host/README.md#flood-the-mine) | [Volume, diversion and recovery](../../research/d7-flood/README.md) |
| Drop a roof and restore it mid-fall | [Free Dig roofs](../riven-host/README.md#falling-roofs) | [Motion, clearance and reentry](../../research/d6-roofs/README.md) |
| Recover a background save | [Free Dig writer](../riven-host/src/writer.rs) | [Timing, interrupted writes and recovery](../../research/d5-saves/README.md) |
| Dig by aiming in Rust | [Free dig](../riven-host/README.md#free-dig) | [Ray hits, edit times and saves](../../research/d4-aim/README.md) |
| Prepare chunks ahead of travel | [Rust mine](../riven-host/src/stream.rs) | [Reversals, stale neighbours and memory](../../research/d3-prefetch/README.md) |
| Stream the mine in Rust | [Deep Shift](../riven-host/README.md#deep-shift) | [Two seams, eviction and restart](../../research/d2-stream/README.md) |
| Draw a wall in a Rust window | [Haulage 04](../riven-host/README.md) | [Cell, mesh, motion query and reload checks](../../research/d1-host/README.md) |
| Run a Rust server or tool | [Headless integration](HEADLESS.md) | [Two simulated peers and a reload](../../doc/source/demos/server.md) |
| Use the Godot extension | [Build and install](INTEGRATION.md) | [Class coverage](API_COMPATIBILITY_PLAN.md) and [smoke tests](../../doc/source/contributing.md) |
| Add server physics | [Rapier pilot](SERVER_PHYSICS.md) and [native Jolt comparison](NATIVE_PHYSICS.md) | [Authoritative castle](LIVE_CASTLE.md) and [restart](CASTLE_RESTART.md) |
| Understand the engine | [Architecture](../../doc/source/concepts/architecture.md) and [architecture audit](ARCHITECTURE_AUDIT.md) | [Original migration](../../REPORT.md) and [historical release gate](RELEASE_GATE.md) |

## Follow one wall from import to collapse

| Stage | Technical notes |
| --- | --- |
| Prepare the building | [Interiors](INTERIORS.md), [template reuse](TEMPLATE_REUSE.md), [five towers](TOWER_STORAGE.md), [compute baker](COMPUTE_PROBE.md) |
| Cut a surface | [Source lookup](SURFACE.md), [moving edits](REINSTALL.md), [deferred cuts](DEFERRED_CUTS.md), [material packs](MATERIALS.md) |
| Remove a support | [Stress](STRESS.md), [internal load paths](GALLERY_LOADS.md), [joint failure](JOINTS.md), [landing loads](LANDING_JOINTS.md) |
| Release the pieces | [Castle motion](CASTLE_MOTION.md), [contact](CASTLE_CONTACT.md), [handoff](CASTLE_HANDOFF.md), [first response](GOAL_2_1.md) |
| Follow the impact | [Gameplay and cosmetic debris](SPLIT_DEBRIS.md), [secondary contacts](SECONDARY_CONTACTS.md), [feedback](PRESENTATION.md), [world damage](WORLD_DAMAGE.md) |
| Check repeatability | [Energy and contacts](PHYSICS_REPLAY.md), [publication order](PUBLICATION_REPLAY.md), [simultaneous edits](BURST.md), [motion latency](MOTION_LATENCY.md) |

## Move from the castle into the town

- **Authority and recovery.** [Network traffic](CASTLE_NETWORK.md),
  [live splits](CASTLE_EDITS.md), [load tests](CASTLE_STRESS.md),
  [crash recovery](CASTLE_RECOVERY.md), [asynchronous saves](FRAMES_AND_SAVES.md)
  and the [8.8 release rehearsal](RELEASE_88.md).
- **Water.** [Glass and excavation](SLUICE.md), [flow models](VOXEL_FLOW_STUDY.md),
  [cellar flooding](LIVE_FLOOD.md), [multiple openings](LIVE_BREACHES.md)
  and [floating cargo](LIVE_DRIFT.md). The [mine guide](../../doc/source/mine.md)
  compares the later water models.
- **City.** [Mobile profiles](LIVE_GRAPHICS.md), [town load](LIVE_TOWN.md),
  [tower impact](LIVE_IMPACT.md), [district experiments](LIVE_DISTRICT.md),
  [waking settled debris](SUPPORT_WAKE.md), [repeated cuts](REPEATED_SUPPORTS.md)
  and [room collapse](ROOM_COLLAPSE.md).

## Reproduce a measurement

Start with [the benchmark protocol](COAST_BENCH.md). Match the device,
renderer, clock and sample window before comparing results. See the
[coast checkpoint](COAST_CHECKPOINT.md), [early desktop runs](RIVENFJORD.md),
[benchmark archive](benchmarks/README.md) and [C6 comparison](../../research/c6-rollout/README.md).

The [destruction plan](DESTRUCTION_PLAN.md), [post-harbour questions](AFTER_THE_HARBOUR.md),
[Rust engine survey](VOXEL_ENGINE_COMPARISON.md) and [C++ survey](CPP_ENGINE_STUDY.md)
explain how the [research plan](../../research/PLAN.md) developed.
