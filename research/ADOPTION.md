# Research adoption register

Each row links a study to its current consumer. **Default** means the
named API uses it automatically. **Scene** means a particular application
enables it. **Option** requires a caller to choose it. **Trial** runs in a
controlled workload. **Evidence** records a method or decision. Keep these
scopes separate when estimating the cost of a new project.

[C6](c6-rollout/README.md) revisited the 67 earlier entries on master.
Use this register for current defaults. The original reports describe
the build each experiment measured.

The [experiment log](README.md) retains measurements. The [earlier inventory](rd04-rollout/earlier.md)
covers memory and fallbacks. [Stage A](stage-a/README.md) tests the new
transfers. The [plan](PLAN.md) tracks experiments still worth running.

## Geometry, support and scheduling

| Study | Scope | Consumer and decision |
| --- | --- | --- |
| [1](rd01-support/README.md) | Default | [Volume](../rust/voxel-core/src/destruction/volume.rs) defers the index until a repeated anchored pass. Explicit modes still override it. |
| [1.1](rd01-1-adaptive/README.md) | Default | [Adaptive support](../rust/voxel-core/src/destruction/support/incremental.rs) bounds repair on repeated queries up to 524,288 samples. Dense grids and broad edits use full scans. |
| [1.2](rd01-2-projection/README.md) | Default | [TileProjector](../rust/voxel-core/src/destruction/source.rs) reuses geometric hits while keeping per-face attributes. |
| [1.3](rd01-3-surface/README.md) | Default | [Vertical rays](../rust/voxel-core/src/destruction/source/bvh.rs) use a bounded XZ index for overlapping shells. Keep the tree fallback. |
| [1.4](rd01-4-blocks/README.md) | Option | [Shared boxes](../rust/voxel-core/src/destruction/support/blocks.rs) suit repeated exact collision and support queries. Coarse boxes cannot prove connectivity. |
| [1.5](rd01-5-slices/README.md) | Option | [Profile cuts](../rust/voxel-core/src/destruction/slice.rs) expose graph Voronoi partitions. Keep simplification explicit until draw savings cover the extra work. |
| [1.6](rd01-6-punch/README.md) | Trial | [Punch](../rust/demo/tools/punch_lab.gd) uses contact inset and deferred surfaces. Insets change collision and some pieces still catch. |
| [1.7](rd01-7-budget/README.md) | Option | [Upload budget](../rust/demo/addons/rivenfjord/cut_upload_budget.gd) filters replacements. Test cold upload spikes and dense views. |
| [1.8](rd01-8-compute/README.md) | Trial | [Compute](../rust/demo/tools/compute_lab.gd) measures transfer costs. Both phones lost the gain on immediate readback. |
| [1.9](rd01-9-direct/README.md) | Trial | [GPU surfaces](../rust/demo/tools/direct_surface.gd) retain output on device. Check A16 intervals at 128³. |
| [1.10](rd01-10-scheduler/README.md) | Option | [Scheduler](../rust/voxel-core/src/destruction/scheduler.rs) estimates switching cost. Fixed routing still won some frame tails. |
| [1.11](rd01-11-endurance/README.md) | Trial | [Endurance](../rust/demo/tools/endurance_lab.gd) checks thermal pacing. USB power leaves battery life unresolved. |
| [1.11a](rd01-11a-probes/README.md) | Option | [Pane](../rust/demo/tools/city_pane.gd) can limit probe frequency. Fewer switches raised A16 p99. |
| [1.12](rd01-12-city/README.md) | Scene | [City pane](../rust/demo/tools/city_pane.gd) reuses unchanged surfaces. Check cover, routes and damage after pose drift. |

## Debris, people and generation

| Study | Scope | Consumer and decision |
| --- | --- | --- |
| [2](rd02-debris/README.md) | Trial | [GPU debris](../rust/demo/tools/debris_gpu.gd) stays cosmetic. A million pieces lost the A16 device. |
| [2.1](rd02-1-realtime/README.md) | Option | [Burst budget](../rust/voxel-core/src/destruction/debris_budget.rs) limits allocation. Check repeated hits before increasing capacity. |
| [2.2](rd02-2-groups/README.md) | Trial | [Shared motion](../rust/demo/tools/group_lab.gd) cut updates without a consistent frame gain. Isolate regrouping. |
| [2.3](rd02-3-city/README.md) | Option | [Local effects](../rust/demo/tools/city_debris.gd) leave authority unchanged. Measure Android startup separately. |
| [3](rd03-mine/README.md) | Trial | [Carving](../rust/voxel-core/examples/mine_routes.rs) filters cuts by block. Benchmark irregular cave edits before generalizing the speedup. |
| [Walk](harbour-walk/README.md) | Scene | [Instanced characters](../rust/demo/tools/harbour_walk.gd) share meshes. Compare a moving miner with a static camera. |
| [Routes](harbour-routes/README.md) | Scene | [Navigation](../rust/demo/tools/nav_lab.gd) updates obstacles when a passage closes. |
| [Flow](harbour-flow/README.md) | Option | [Crowd planner](../rust/riven-crowd/src/lib.rs) predicts queues. Preserve direct routing for simple exits. |
| [Crossing](harbour-crossing/README.md) | Scene | [Repeated closures](../rust/demo/tools/repeat_lab.gd) use individual goals. Keep destination policy outside voxel-core. |

## Mine and water

| Study | Scope | Consumer and decision |
| --- | --- | --- |
| [Mine](abandoned-mine/README.md) | Scene | [Tour](../rust/demo/mine/mine.gd) provides the fixed reference route. |
| [Roof](ore-collapse/README.md) | Scene | [Vein](../rust/demo/mine/vein.gd) exposes ore edits. Authored posts still control release. |
| [Ore updates](ore-updates/README.md) | Default | [Colour-grid tiles](../rust/demo/addons/rivenfjord/destructible.gd) now share CPU triangles with the mine. Shader warmup stays scene-specific. |
| [Flood](mine-flood/README.md) | Scene | [Drain](../rust/demo/mine/drain.gd) tracks lake and channel volumes separately. |
| [Jam](mine-jam/README.md) | Scene | [Sleeper rack](../rust/demo/mine/debris_rack.gd) requires contact and pressure for release. Retain the braced control. |
| [Hybrid](hybrid-water/README.md) | Scene | [Parcels](../rust/demo/mine/hybrid.gd) debit the grid before flight. Preserve the grid-only comparison. |
| [Adaptive parcels](adaptive-water/README.md) | Scene | [Flight](../rust/voxel-core/src/destruction/flight.rs) merges coherent parcels. Check saturation and update time. |
| [Transfers](water-transfers/README.md) | Scene | [Uploader](../rust/demo/mine/parcel_upload.gd) writes the live prefix with a full-array fallback. |
| [Grid](water-grid/README.md) | Option | [Flow solver](../rust/voxel-core/src/destruction/flood.rs) keeps uniform resolution. Stage A omits unused outputs independently of grid resolution. |
| [Deep Shift](streamed-mine/README.md) | Scene | [Mine](../rust/voxel-core/src/destruction/mine.rs) updates only opened bed cells. Restore checks the entire bed. |
| [Prefetch](mine-prefetch/README.md) | Scene | [Stream](../rust/demo/mine/shift.gd) checks prepared pages and falls back on stale work. |
| [Activation](mine-activation/README.md) | Scene | [Deep Shift](../rust/demo/mine/shift.gd) warms shapes and reuses scenery. Keep worker and main-thread costs separate. |
| [Pacing](mine-pacing/README.md) | Evidence | [Walk probe](../rust/demo/tools/present_lab.gd) measured presentation. Retain current quality and Swappy. |
| [Underflow](mine-levels/README.md) | Default | [MineLevels](../rust/voxel-core/src/destruction/mine_levels.rs) skips untouched pools and requests simulation state only. Restore starts awake. |
| [Rejoin](mine-rejoin/README.md) | Trial | [Mine server](../rust/voxel-jolt/src/bin/mine_server/session.rs) keeps the replayed solver. See B2 for eviction. Variable inputs remain open. |

## R&D 4 and consolidation

| Study | Scope | Consumer and decision |
| --- | --- | --- |
| [4.0](rd04-method/README.md) | Evidence | [Material replay](../rust/voxel-core/examples/material_replay.rs) measures transfers. The gate does not model two-way coupling. |
| [4.1](rd04-1-journal/README.md) | Option | [Journal](../rust/voxel-core/src/edition/journal.rs) checks stale results. Use it when readers can lag behind edits. |
| [4.1a](rd04-1a-timber/README.md) | Option | [Beam profiles](../rust/voxel-core/src/destruction/timber.rs) separate species from finish. Calibrate strength before treating presets as measurements. |
| [4.2](rd04-2-shared/README.md) | Option | [Vein](../rust/demo/mine/vein.gd) accepts `--edit-journal`. Measure longer asynchronous queues before enabling it automatically. |
| [4.2a](rd04-2a-grains/README.md) | Default | [Dense dry beds](../rust/voxel-core/src/destruction/grains.rs) sleep at rest. Active queues remain optional. Check directional bias. |
| [4.2b](rd04-2b-packed/README.md) | Default | [CubesMesher](../rust/voxel-core/src/meshers/builtin.rs) samples transitions. Keep scalar traversal for fragmented inputs. |
| [4.2c](rd04-2c-room/README.md) | Option | [Hierarchy](../rust/voxel-core/src/destruction/support/hierarchy.rs) costs more on small cuts. Try larger buildings with changing anchors. |
| [4.2d](rd04-2d-inertia/README.md) | Default | [Godot mass query](../rust/voxel-gdext/src/destruction.rs) caches page sums. Native principal-axis migration still needs motion and save tests. |
| [4.2e](rd04-2e-purr/README.md) | Option | [Page sharing](../rust/voxel-core/src/destruction/field/purr.rs) defaults to direct comparison up to eight references and PurrHash above. Always confirm equality. |
| [Model checks](rd04-models/README.md) | Evidence | [Counterexamples](../rust/voxel-core/tests/edit_models.rs) distinguish dirty faces, geometry, attachment and load. |
| [4.3](rd04-3-selection/README.md) | Default | [Palette grids](../rust/voxel-core/src/edition/selection.rs) use a batch-size rule. Fitted selectors remain optional. |
| [Rollout](rd04-rollout/README.md) | Evidence | [Combined checks](../rust/demo/tools/rollout_lab.gd) cover those four defaults. Retain the scalar override given S26 p95. |
| [4.3a](rd04-3a-hybrid/README.md) | Default | [Baked rooms](../rust/voxel-gdext/src/hybrid.rs) use a hybrid instance when the caller omits the mode. Only a baked member can take this path. |
| [4.4](rd04-4-deck/README.md) | Default | [Wet deck](../rust/voxel-gdext/src/wet_deck.rs) selects dense wet stepping unless the caller requests active cells. |
| [4.5](rd04-5-dispatch/README.md) | Option | [Dispatch](../rust/voxel-core/src/destruction/deck_dispatch.rs) keeps small synchronous work on CPU. Compare independent resident regions. |
| [4.6](rd04-6-recovery/README.md) | Trial | [Recovery](../rust/demo/tools/recovery_lab.gd) covers a fall and late observers. Repeat with contact and player input. |
| [4.7](rd04-7-grouping/README.md) | Default | [Coupled step](../rust/voxel-gdext/src/edit_journal.rs) uses independent local readers for synchronous batches. Keep the journal for lagging consumers. |
| [4.7a](rd04-7a-transient/README.md) | Trial | [Transient updates](../rust/voxel-core/src/edition/grouping.rs) save retained history. Measure lagging consumers separately. |
| [4.7b](rd04-7b-faces/README.md) | Trial | [Face uploads](../rust/demo/tools/face_lab.gd) saved bytes. Separate range count, draw cost and mobile image differences. |
| [Review](rd04-results/README.md) | Evidence | [CSV checks](rd04-results/check.py) reproduce the 24 combined comparisons. No candidate passed every timing criterion. |
| [A](stage-a/README.md) | Evidence | [Paired replay](../rust/demo/tools/consolidation_lab.gd) checks scaled tile collision and stacked water in one build. |

## Dynamic world

| Study | Scope | Consumer and decision |
| --- | --- | --- |
| [B1](cave-water/README.md) | Scene | [Rift](../rust/demo/mine/cave.gd) pages dense rock and Jolt shapes over a persistent hydraulic graph. The B2 server drops its entire region when viewers leave. |
| [B2](rift-eviction/README.md) | Trial | [Native Rift authority](../rust/voxel-jolt/src/bin/rift_server/main.rs) resumes from two committed cuts and catches up after eviction. Keep arbitrary commands, WAN transport and unbounded replay separate. |
| [B3](mine-haul/README.md) | Scene | [Haul Road](../rust/demo/mine/haul.gd) sweeps a loaded cart against a gate and a falling span. Keep route choice and lamp shadows in the demo. |
| [C1](c1-mine/README.md) | Default | [Mine edits](../rust/voxel-core/src/destruction/mine.rs) update the page halo, opened bed and affected spans directly. Separate and fused loops remain controls. |
| [C2](c2-arch/README.md) | Trial | [Arch replay](../rust/demo/tools/member_cut.gd) combines a baked support graph, a profile cut and moving Jolt fragments. Keep the synchronous slice experimental. |
| [C3](c3-sluice/README.md) | Trial | [Sluice](../rust/demo/tools/sluice_lab.gd) replays two gates and wet sediment. Retain dense stepping and compare field bits before relying on cross-device replay. |
| [C4](c4-policy/README.md) | Trial | [Policy driver](../rust/demo/tools/policy_lab.gd) charges calibration and transitions separately. Keep fixed local updates. |
| [C5](c5-combined/README.md) | Trial | [Rendered replay](../rust/demo/tools/combined_lab.gd) reconstructs the passage and support from RCG1 in another process. Keep the selector experimental. |
| [C6](c6-rollout/README.md) | Scene | [Deep Shift and Haul Road](../rust/demo/mine/shift.gd) request roof events and surface data. Audit scenes retain full diagnostics. |
| [D1](d1-host/README.md) | Scene | [Rust host](../rust/riven-host/src/lib.rs) renders a single block and checks collision through a cart sweep. The surrounding gallery is application geometry. |
| [D2](d2-stream/README.md) | Scene | [Rust mine](../rust/riven-host/src/stream.rs) streams dense chunks, rebuilds both sides of each cut and restores the edited world. |
| [D3](d3-prefetch/README.md) | Scene | [Rust mine](../rust/riven-host/src/stream.rs) prefetches the next band. Stale or missing candidates fall back to synchronous builds. |
| [D4](d4-aim/README.md) | Scene | [Free dig](../rust/riven-host/src/aim.rs) targets the first solid cell and keeps player edits in a separate world. |
| [D5](d5-saves/README.md) | Scene | [Free Dig writer](../rust/riven-host/src/writer.rs) saves in the background. Use `dig-sync` for the synchronous path. |
| [D6](d6-roofs/README.md) | Scene | [Rust mine](../rust/riven-host/src/stream.rs) uses the saved release tick for roof motion, picking and passage after reentry. |
| [D7](d7-flood/README.md) | Scene | [Rust flood renderer](../rust/riven-host/src/water.wgsl) draws the shared hydraulic field over resident chunks. Free Dig restores the surface before advancing. |
| [D8](d8-timber/README.md) | Scene | [Guided timber](../rust/voxel-core/src/destruction/mine/timber.rs) exchanges momentum with mine water in `jam`. Fixed pins keep the obstruction in the control. |
| [D9](d9-drift/README.md) | Scene | [Support fragments](../rust/voxel-core/src/destruction/mine/drift.rs) rotate and obstruct the flow in `drift`. The control removes only timber from the same checkpoint. |
| [D10](d10-twin/README.md) | Scene | [Rust host](../rust/riven-host/src/stream.rs) reloads unchanged chunks after checking all halo cells. Keep full regeneration as the timing control. |
| [E1](e1-support/README.md) | Default | [SupportLayout](../rust/voxel-core/src/destruction/support/graph.rs) resolves paths in the mine, citadel and Jolt rooms. Each caller still chooses its bodies and release policy. |
| [E2](e2-retry/README.md) | Default | [SupportState](../rust/voxel-core/src/destruction/support/change.rs) separates direct cuts from lost support in timber rows and Jolt rooms. The castle keeps ordered collapse waves. |
| [E3](e3-contacts/README.md) | Default | [Castle graph](../rust/demo/fortress/structure.gd) validates contact revisions and separates new losses from pending releases. Compare with full contact sampling. |
| [E4](e4-bridge/README.md) | Scene | [Bridge crossing](../rust/demo/tools/bridge_load.gd) applies a moving load to two measured seats. The playable district keeps its existing section failure rules. |
| [E5](e5-rejoin/README.md) | Default | [Verified replay](../rust/voxel-jolt/src/checkpoint.rs) guards the bridge, Underflow and Rift replay paths. F2 extends the check to live castle slots. |
| [F1](f1-api/README.md) | Default | [Core manifest](../rust/voxel-core/Cargo.toml) selects the same noise kernel outside the workspace. The independent Rust client checks mesh, collision and persistence. |
| [F2](f2-castle/README.md) | Default | New [castle worlds](../rust/voxel-jolt/src/bin/castle_server/world.rs) verify each slot from its initial state and command journal. Existing worlds retain direct loading. |
| [F3](f3-recovery/README.md) | Trial | [Castle recovery probes](../rust/scripts/physics/measure_castle_recovery.py) compare intermediate starts with a single replay through both checkpoints. Cold intermediate starts remain diagnostic. |
| [F4](f4-rejoin/README.md) | Default | The [castle loader](../rust/voxel-jolt/src/bin/castle_server/world.rs) shares one solver across compatible checkpoints. A failed second verification requires a fresh replay of the older slot. |

## Paging on a weak machine

| Study | Scope | Consumer and decision |
| --- | --- | --- |
| [R&D 5](rd05-new-math/README.md) | Default | [Fjord](../rust/voxel-core/src/generators/fjord.rs) fills a block by column on lanes, and the smooth mesher (`meshers/builtin.rs`) returns before the transition passes of a block without a regular mesh. The study is open: measure where the worker of a weak machine waits before any further kernel change. |

## Keeping the register current

Add a row with the report, scope, real consumer and fallback or next test.
Update the linked user guide if a default changes. Run
`python3 -m unittest discover -s scripts/tests -p test_consolidation.py`
from `rust/`. The inventory test checks coverage and file paths.
A source link alone cannot prove a behaviour change. Exercise the named caller.
