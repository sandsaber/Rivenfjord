# Rivenfjord after F4 · Engine plan for review

**Decision requested.** Review G1 as the next engineering experiment and
the order of G–N. The last integrated milestone is F4 on `master`
(`ba93b9753`). G–N are proposals. No runtime change or release is part
of this plan. Public release remains on hold.

Rivenfjord aims to be a standalone voxel engine. Rust owns world data,
edits, geometry, material behaviour and persistence. The authoritative
Jolt server owns moving bodies in networked scenes. Godot is the first
full integration. A separate Rust host exercises the engine without
Godot. Keep rendering, character choices and game-specific effects in
the host. A new mechanic should have a headless check before it depends
on a scene.

## What already works

| Track | Evidence and limits |
| --- | --- |
| R&D 1–3 | Geometry, fracture, CPU/GPU scheduling, large debris fields and mine generation have individual tests. Grouping reduced some work counts. The frame-time gain did not consistently repeat. Crowd navigation has its own module. |
| R&D 4 and A | Tested material packs, shared edits, support, mass properties, grains, partial uploads and recovery. The adoption register distinguishes defaults from optional experiments. |
| B | Overlapping caves, flooding, evicted regions, a miner and a cart have controls. A blocked cart still needs a route around the collapse. |
| C | Compared local updates, shared tracking and adaptive selection. C5 found less than 0.7% change in median paired elapsed time per scene and device. C6 kept independent local updates and adopted specific improvements. |
| D | The independent graphical Rust host streams, edits and restores a mine, including falls, water and repeated debris jams. |
| E | The tower test measures changing support contacts. The damaged bridge carried a 5 t cart and failed under 10 t. The bridge, mine and Rift share verified Jolt replay. |
| F | An external Rust client loads, edits, remeshes and saves terrain across a seam. The castle journals commands and verifies compatible slots in one pass. On a 390-second Mac run the median first frame fell from 3.26 s to 1.82 s. Two headless Godot clients rejoined after a delayed restart. |
| R&D 5, parallel | The separate `poc_new_math_formula` branch studies throughput on weaker hardware. At `299dd415b` round four had recorded an unsuccessful prototype and a second attempt was specified for measurement. This snapshot describes published branch work only. Retest candidates against current master before integration. |

The F4 follow-up is to measure peak memory and the cost of a late failure
that passes early checks and forces a second replay. Keep the existing
four-second client window visible in those tests.

## Proposed sequence

| Priority | Stage | Result to demonstrate |
| --- | --- | --- |
| High | G · Structural failure | An arbitrary cut changes the load path and can cause a partial collapse while a wall still touches the floor. |
| High | H · Materials and interactions | Map the complete Tony element inventory and its interactions into 3D. Extend material families with species, condition and reactions. |
| High | I · Streamed regions | A moving body and water cross a region boundary. Sleep, eviction, delayed edits and restart preserve ownership and inventory. |
| Medium | J · Debris and adaptive grouping | Groups split on a second hit. Compare motion quality, regrouping cost and frame time with independent updates. |
| Medium | K · Core performance | Reproduce R&D 5 candidates on common inputs and adopt the ones that improve the full workload without breaking correctness. |
| Medium | L · Research report | Test the adaptive grouping hypothesis against strong controls, review prior work and reproduce the result independently. |
| Later | M · SDK | Stabilize the Rust model, then test a versioned C ABI and C++ host, Unreal and Unity adapters, and a direct Rust plugin for Bevy. |
| Last | N · City stress test | Run an empty-city destruction event with a stylized flash and expanding damage front. Measure limits, degradation, recovery and late join. Keep release approval separate. |

H inventory work can proceed alongside G. Keep R&D 5 independent until
the branches can run the same inputs. Do not block core work on graphics
tuning, older Godot API compatibility or a new physics backend.

## G · Start with a floor that can fail before the last wall disappears

The current room test releases the upper floor after its last bearing
disappears. A narrow remaining patch can still provide a path to ground.
The open question is how much load that patch carries and whether it
can support the floor. E3 already measures changes to contact geometry.
E4 already computes reactions for a bridge with two seats. A floor with
several supports needs its own load-sharing assumptions and reference.

### G1 · Redistribute load after a cut

Build a furnished two-storey house with masonry walls, timber beams
and a loaded upper floor. Start with a small deterministic Rust fixture.
Use a host overlay to show contact area, reaction force and load relative
to capacity. Record which furniture contributes mass. Count each load
once, including the self-weight of the structure.

1. Establish an intact control. Cut a non-bearing surface, then notch a
   bearing without deleting either connected member. Keep a second run
   with the same removed volume at a different location.
2. Recompute the area and centroid of each changed contact. Re-evaluate
   all supports that can receive redistributed load, even beyond the
   cut's immediate neighbours. Define the stiffness assumptions, units,
   allowable error and failure rule before measuring. A disconnected
   assembly and an overloaded connected assembly are distinct outcomes.
3. Compare a full solve with the local update after each edit. Check
   force and moment balance, nonnegative compression reactions, affected
   joints, release order and ownership. Include an asymmetric load,
   an undersized surviving contact, a repaired support and a repeated
   command. Use the two-seat bridge as an independent calculation check.
4. Save between cuts. Repeat after reloading and compare with the
   uninterrupted run. Keep the bridge, tower and mine as regression
   fixtures. Measure changed contacts, solver time, mesh and collision
   publication, memory and frame-time tails on Mac, A16 and S26 Ultra.
   Report mismatches and separate solver time from presentation time.

**Three-seat control.** Place a rigid beam on equal vertical springs at
`x/L = 0, 0.5, 1`. Apply a total downward force `F` with its resultant at
`0.85 L`. Equal area shares fail moment balance. With bilateral springs,
the reference reactions in units of `F` are `(-1/60, 1/3, 41/60)`.
For compression-only contacts release the left seat and solve again.
Expect `(0, 0.30, 0.70)`. With the centre removed expect `(0.15, 0, 0.85)`.
Force and moment balance alone cannot determine three active reactions
on this line. Vary stiffness separately before moving to a floor in 3D.

**Does the bearing remember how it was cut?** Run this headless control
before the house test. Leave a narrow, off-centre seat on a rectangular
post. Make the same notch three ways on the same sampling grid.

1. Sample the signed distance field (SDF) directly from the final solid.
2. Cut the intact post with one box.
3. Cut it with 100 overlapping boxes whose union is exactly that box.
   Repeat in reverse order and with a save and reload after cut 50.

Keep the pitch, origin, material, contact lattice and load position fixed.
Use voxel contacts for all three paths, including the unedited reference
([E3](e3-contacts/README.md) can use the original mesh). Disable accumulated
damage and apply loads only after shaping the post. This isolates field
history from physical damage during cutting.

Check occupancy and material first. Measure surface displacement against
the analytic notch, then compare contact area, centroid, normal and support
reactions. Increase the load in identical steps and record the first failed
support and the interval containing its failure load. Set geometric and
force tolerances and the load step in advance. Repeat at half the pitch
to separate sampling error from differences between edit paths.

Require the same failure order and threshold within tolerance. If results
diverge, repeat with fresh contact caches and a full solve. If the field
itself explains the discrepancy, compare [local SDF repair](rd04-models/README.md)
near the surface with a fresh bake. Check surface drift and time both paths
before adopting repair. Different SDF values alone do not justify a rebuild.

**Exit check.** The same remaining geometry survives a lighter load
and fails under a heavier one while still connected. The reference
and candidate agree within declared tolerances, give the same failure
sequence, and do not release an object twice after retry or reload.
Keep the full solve as a control if local updates miss a load path.
These are game models, without structural engineering certification.

| Follow-up | Scope |
| --- | --- |
| G2 | Separate bending, compression, tension and shear limits. Check joint orientation, eccentric loading and material direction. |
| G3 | Partially break walls, columns and floors. Transfer mass, inertia and ownership to detached pieces. |
| G4 | Propagate failures through several storeys. Track falling contents, impact damage and secondary collapse. |
| G5 | Combine baked assemblies with free voxel cuts, split contacts and repairs. Restart the authoritative server during motion. |
| G6 | Measure across house, bridge, tower and mine. Integrate successful paths in the Rust core, keep reference controls and update the adoption register. |

**G3 · Rotating fragments in Jolt.** Replay the asymmetric loaded room
from [4.2d](rd04-2d-inertia/README.md) through the [server split](../rust/voxel-jolt/src/fracture.rs).
Compare the current diagonal approximation with voxel-derived mass,
centre and full inertia expressed in principal axes. Hold collision shapes
fixed. Before any kick, each piece should inherit the parent's angular
velocity and the velocity at its own centre. Check world poses, total mass,
linear and angular momentum about a common origin, and kinetic energy.
Repeat a cut after restart and verify that the change of axes preserves
member identity and the cut location. Measure server tick cost.

## H · Complete element and interaction coverage

The scope is every Tony element and interaction, including entries
that exist only as reference data. Preserve their provenance and
distinguish observed behaviour from new design. Give each source entry
a stable mapping, an explicit alias, or an outstanding task with a reason.
An inactive entry without a rule needs design work before activation.
Game-specific items and actor responses still need mappings even when
their behaviour belongs to the host.

| Step | Work and evidence |
| --- | --- |
| H0 · Inventory | Track source revision, key, active or reference status, units, behaviour, source attribution, destination and test. Reconcile aliases. Count mapped, tested and unresolved entries separately for elements and interactions. |
| H1 · Packs | Resolve stable names to compact per-world IDs. Preserve old manifests. Test unknown keys, missing materials, duplicate definitions, load order and migration before expanding the 64-material and 64 KiB limits. |
| H2 · Species | Compare pine, oak and birch under the same geometry, grain, moisture, heat and external load. Keep the original material identity through damage and repair. |
| H3 · Reactions | Specify ordered transformations, movement, displacement, ignition, cooling, dissipation and exposure events. Define competing writes and a reproducible random stream. Test both operand orders, boundaries, simultaneous contacts and save/reload. |
| H4 · Coupled matter | Test pressure, reverse flow, sealed pockets, wet grains, erosion, clogging and reopening. Account for transferred mass, explicit sources, sinks and phase changes. Compare a local MPM sand experiment with the granular grid. |
| H5 · Integration | Run mixed scenes across streamed regions, including actor contacts, mining drops and environmental triggers. Compare authoritative results, late joins, mobile cost and pack compatibility. Close every inventory gap or keep it visible. |

**Migration control.** Keep a saved world and its original ID-to-key
mapping. Permute the incoming pack, remove an alias and try to reuse
its numeric ID. Verify the identity of every restored material or reject
the migration before changing the save. An unresolved key must never
silently become air, the default material or a different species.

**Wood example.** A wood family supplies shared behaviours. A species
profile supplies density, directional strength, fracture work and wet
response. A beam supplies shape, grain axis, joints and applied load.
Local damage, moisture and heat change over time. Paint and visible grain
belong to rendering. A painted oak beam should still behave as oak.

The existing optional timber pack has pine and oak. Add birch first in a
separate test pack using the current species schema. Keep the original
pack as a save compatibility control. Run dry, wet, notched and
cross-grain comparisons. Vary self-weight separately from applied load.
Label game presets clearly and document the source of any calibrated
values. Do not assume a universal strength ranking between species.

A reference catalogue can be larger than any active world. Compile the
enabled subset once and keep a complete offline mapping. Verify the
meaning of 2D movement and density values before choosing 3D parameters.
A reference key alone does not establish a working interaction.

## I–N · Questions to retain

- **I.** Specify the Rust ownership, cancellation and retry rules from M
  before moving state across regions. Exchange water between independently sleeping regions, move
  bodies across ownership boundaries and bound catch-up work. Test
  concurrent regions, interrupted saves, delayed readers, late players
  and packet loss. Use the mine bypass to test a miner and cart. Keep
  destination policy in the application.
- **J.** Vary total volume and active volume separately. Count represented
  voxels, active bodies, motion groups and submitted geometry. Preserve
  gameplay damage when cosmetic debris is culled. Test a second impact
  after settling, then unload and restore the district.
  At fixed visual detail, compare the current colliders with simpler
  boxes, hulls and compounds selected by fragment size and activity.
  Keep mass properties fixed. Check stacking, narrow openings, wake-up
  and damage on a second hit. Include shape replacement in the tick cost.
- **K.** Compare identical builds and traces. Charge the cost of selecting
  algorithms, memory transfers, worker coordination and partial uploads.
  Measure cold and steady runs separately. Keep Oxijolt as the baseline
  for Newton, Bullet and RustyJolt comparisons. Revisit PurrHash extraction
  after a second consumer and independent benchmarks. Use the
  [stress cases](#k--stress-cases) below.
- **L.** Hold changed volume fixed while varying reader count and lag.
  Compare independent updates, a transient shared list and a retained
  journal. Add an independent control with the same batching and tick
  cadence as the grouped run. Match final state and work per reader.
  Measure tracking costs, median time and p99 frame time at 1, 2, 4 and
  8 readers. Set a practical improvement threshold before each run.
  Hold output volume constant before testing partial publication.
  Include moving debris, sediment, streaming and repeated cuts. Check
  prior art beyond voxel engines. Record negative findings alongside
  improvements. A general speedup or novelty claim still needs evidence.
- **M.** Specify ownership, cancellation, thread rules, errors and batch
  lifetimes before freezing an ABI. Run the same load, cut, remesh,
  collider update, unload and restore fixture in each host.
- **N.** Increase the number of affected districts against an intact
  control with the same seed. Include the castle, basements and mine.
  Track surviving anchors, delayed failures, debris ownership, water
  balance, queues, memory, server ticks and client frame tails.
  Restart during the cascade and check a late join. Keep game units.

### K · Stress cases

| Workload | Comparison and failure to catch |
| --- | --- |
| Drill a thin wall, sever its last bridge, then repair it | Compare full traversal, path repair and the [tile graph](rd04-2c-room/README.md) on tiny cuts and whole-wall releases. Check islands, anchors and ownership after each edit. Include cache construction and extraction. |
| Repeatedly open and close a doorway while meshes are in flight | For each edit revision, record the first visible frame and the first physics tick with the correct cart sweep. Count blocked visible openings, passable closed walls and stale replacements. Repeat across a tile seam. |
| Collapse a loaded building, let debris settle, then strike again | Track bodies created, active and asleep, contacts, queue peaks and time to settle. Check for lost mass, duplicate releases and missed damage under the body budget. |

Use the same seeded edits and build settings for each pair. Record device,
backend and revision. Separate logical volume, resident bytes, surface cells,
changed cells per edit and voxels in active bodies. Report sample counts,
median, p95 and p99 for support, meshing, collider publication, physics and
frame time. Retain the worst trace and measure edit-to-usable latency.

Two optional trials depend on a measured limitation.

- If large objects exhaust memory, compare the current field with sparse
  bricks storing distances only near the surface. Preserve interior signs,
  materials and anchors. Drill into the interior, detach a piece and reload.
  Count peak memory and the cost of rebuilding the band after each cut.
- If masonry edges or crystal tips lose detail, compare Dual Contouring
  with Transvoxel at equal pitch. Measure edge error, degenerate triangles,
  cracks at tile and LOD boundaries, and rebuild time. Require a working
  transition scheme before considering a terrain change.

## Questions for independent reviewers

1. Which load distribution assumption is easiest to falsify in G1?
   Give a counterexample and an independent numerical check.
2. Which interactions need a 3D reinterpretation? Where could a pack
   migration silently change the material of a saved voxel?
3. Which G–N dependency should move earlier? Name the concrete blocker.
4. What experiment would distinguish a real benefit from grouping
   from the benefit of doing fewer updates? Include a failure criterion.

For each finding, identify the affected stage, evidence, impact and
smallest reproducible check. Separate established defects from hypotheses.

## Repository evidence

- [Roadmap](../ROADMAP.md), [research backlog](PLAN.md) and [adoption register](ADOPTION.md)
- [Structural follow-up](../rust/docs/DESTRUCTION_PLAN.md#after-113), [E3 contacts](e3-contacts/README.md) and [E4 bridge](e4-bridge/README.md)
- [Material model](../rust/docs/MATERIALS.md), [timber experiment](rd04-1a-timber/README.md) and [pack mapping](rd04-plan.md#material-mapping)
- [Comparison limits](c5-combined/findings.md), [adaptive grouping](adaptive-grouping.md) and [PurrHash proposal](PURRHASH.md)
- [External Rust client](f1-api/README.md), [long-session baseline](f3-recovery/README.md) and [F4 recovery](f4-rejoin/README.md)
