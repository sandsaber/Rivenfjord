# Baked fracture and local cuts

**Decision for R&D 4.** Prepare stable parts and their candidate joints
before play. Resolve live supports, damage and motion at the time of the
hit. [4.2c](../rd04-2c-room/README.md) exercised the first room.
[4.2d](../rd04-2d-inertia/README.md) checked two successive releases.
The [4.3a comparison](../rd04-3a-hybrid/README.md) covers joint releases, local cuts and passage checks. The [stage list](../rd04-plan.md)
keeps the mine, water and recovery experiments in order.

## What already exists

| Path | Prepared ahead of time | Computed during play |
| --- | --- | --- |
| [Bake source grid](../../doc/source/fracture.md#set-resolution-and-bake-a-resource) | An immutable RVT1 distance grid, source identity, dimensions, origin, pitch and padding in a resource | Brushes, live anchors, connected pieces and collision |
| [Castle 8.2](../../rust/docs/LIVE_CASTLE.md#protocol-and-limits) and [8.4](../../rust/docs/CASTLE_EDITS.md#how-a-hit-works) | A fixed set of 60 visual members and the starting support cuts | Jolt motion and, in 8.4, reassignment from 25 to 28 bodies after three splits |
| [Local assemblies](../../doc/source/fracture.md#release-a-connected-structure) | Source objects and reusable geometry | The district records surviving joints on release. The pool can split a compound again and persist its members. |
| [Five towers](../../rust/docs/TOWER_STORAGE.md) | 55 parts share 22 source arrays | Each instance owns its edits. |
| [Rooms 11.3](../../rust/docs/ROOM_COLLAPSE.md#physics) | House panel layouts and four bearing identities | The first cut replaces the house proxy. Any surviving wall can carry the upper compound. The save includes a wall mask, pending inputs and motion. |

The editor's [bake command](../../rust/demo/addons/rivenfjord/fracture.gd)
writes a [source template](../../rust/voxel-core/src/destruction/archive.rs).
The 8.4 server breaks a prepared assembly at an authored member. Neither
path currently exports a general reusable hierarchy of pieces, local
volumes and joints from an arbitrary model. Keep existing RVT1 files
readable. A new assembly asset should reference them by identity.

**Editor check on Mac.** With Godot 4.8 and the release extension,
the [Inspector fixture](../../rust/voxel-gdext/tests/editor_bake/bake.gd)
baked a 936-byte grid payload. A [fresh process](../../rust/voxel-gdext/tests/editor_bake/reopen.gd)
opened the rotated scene, reused all 3,072 occupied samples, cut it
down to 2,584 and confirmed the ray passed through. This verifies
template reuse followed by a live cut. The older [template study](../../rust/docs/TEMPLATE_REUSE.md)
also separates reuse of input geometry from live fracture decisions.

## What transfers from other engines

- NVIDIA's [Blast low-level guide](https://docs.omniverse.nvidia.com/kit/docs/blast-sdk/latest/docs/api/api_ll_users_guide.html)
  describes bonds, world attachments and damage commands. Its
  [stress extension](https://docs.omniverse.nvidia.com/kit/docs/blast-sdk/latest/docs/api/extensions/ext_stress.html)
  propagates forces iteratively with distinct compression, tension and
  shear limits. Test mode-specific limits and a bounded solve with a
  recorded residual. Keep the existing support graph for reachability.
- Epic's [Chaos overview](https://dev.epicgames.com/documentation/unreal-engine/destruction-overview)
  explains rigid clusters and connections between prefractured members.
  [Chaos fields](https://dev.epicgames.com/documentation/unreal-engine/chaos-fields-user-guide-in-unreal-engine)
  separate anchoring, weakening and sleep. Reuse an intact compound until
  a joint breaks. A sleeping member must still wake when its support goes.
- Volition's [Sean Kennedy interview](https://www.sknr.net/2008/09/06/sean-kennedy-of-volition-inc-talks-red-faction-guerrilla/)
  confirms stress-driven destruction in Red Faction: Guerrilla.
  Use the loss of stability while a load path survives as a gameplay
  target. The interview does not establish a specific graph algorithm,
  file format or replication scheme.
- Ubisoft's [RealBlast interview](https://news.ubisoft.com/en-us/article/4GHX2yepSaKkflLjLAlpwO/the-art-of-destruction-in-rainbow-six-siege-an-interview-with-julien-lheureux)
  discusses procedural and prefragmented tools. The [Siege rendering talk](https://media.gdcvault.com/gdc2016/Presentations/El_Mansouri_Jalal_Rendering_Rainbow_Six.pdf#page=17)
  identifies the visibility cost of holes. Test both a ray through the
  breach and a distant view. A polygonal surface can still use an
  editable voxel field behind it.

## One joint control

The [test](../../rust/voxel-core/tests/edit_models.rs) uses a ground node,
one wall and an upper room. All three are initially connected. One
bonded rectangular interface is allowed to carry a moment. The model
is a synthetic game fixture. It does not describe an unbonded contact
or predict safe loads for a building.

Take compression as positive. For normal force N, one bending moment M,
area A and section modulus Z, evaluate **both** extremes of the
[combined stress](https://eng.libretexts.org/Bookshelves/Mechanical_Engineering/Strength_of_Materials/14%3A_Combined_Loads).

```text
s_high = N/A + |M|/Z
s_low  = N/A − |M|/Z
u = max(max(s_high, 0) / (h C), max(−s_low, 0) / (h T))
```

C and T are the intact compression and tension limits in Pa.
The remaining strength fraction h is in (0, 1]. Remove already broken
links before solving. Here N = 9,810 N, M = N times eccentricity,
A = 1 × 0.25 m², Z = 1 × 0.25² / 6 m³, C = 300 kPa and T = 100 kPa.
The test removes a link when u exceeds one and calls the existing
[graph solver](../../rust/voxel-core/src/destruction/support/graph.rs)
to check which node lost its anchor.

| Offset | Strength left | Peak ratio | Result |
| ---: | ---: | ---: | --- |
| 0 cm | 60% | 0.218 | Holds |
| 12.5 cm | 100% | 0.785 | Holds |
| 12.5 cm | 60% | 1.308 | Fails in tension |

The last two states start with the same broken-link mask. A save that
discards partial damage will give the wrong answer in one of them.
This check exercises an analytic limit and graph reachability only.
There is no Jolt room solver or load calibration in this test.

## Proposed experiment

The [room replay](../rd04-3a-hybrid/README.md) covers step 3 for
cell-aligned boxes. The [load controls](../rd04-3a-hybrid/bonds.md)
cover fixed rectangular patches in step 4. Applying the bonded model
to a moving cut surface and restarting the live simulation remain open.

1. **4.2c, tested on a small assembly.** Use the four bearings and upper room
   from 11.3. Give every member a stable ID, parent, local transform,
   collision proxy, source grid reference and material key. Store joint
   endpoints, contact patch, local frame, section data and intact limits.
   Bind the asset to source, scale, pitch, pack and schema version.
   Distinguish candidate contacts from anchors actually present in the
   current terrain. Share immutable data across instances. Edit one of
   two copies and verify the other remains byte-identical.
2. **4.2d, tested on a loaded upper room.** Compute mass, centre and full
   second moments in a common frame. A closed consistently oriented
   triangle mesh gives signed volume Σ a·(b×c)/6. Reject open or
   inconsistent meshes for this control. Use [Mirtich's volume integrals](https://people.eecs.berkeley.edu/~jfc/mirtich/massProps.html)
   on uniform stock and compare with voxel sums at several resolutions.
   Mix materials explicitly. Preserve the principal basis, world pose,
   momentum and unique ownership through a split.
3. **4.3a, compare three paths.** Use a fixed authored assembly, a fully
   editable voxel reference and a hybrid. In the hybrid, hits on an
   authored seam can break a bond. An arbitrary hole materialises only
   intersected members and their read borders. Recompute affected
   sections and joints, then propagate connectivity and load changes
   as far as required. Reject stale publication through the journal.
   Keep the old collider live until the replacement is ready and never
   count the proxy and its children twice. For an unsupported arbitrary
   cut in the authored arm, record a capability miss and exclude that
   pair from equal-quality timing.
4. **Control physics separately.** First compare the three representations
   under the same break rule. Then hold representation fixed and compare
   the 11.3 last-wall rule, the bonded limit and a bounded iterative
   solver. Rotate through all four last walls. Hold mass constant, vary
   eccentricity, damage and repair, remove terrain support, then strike
   the moving piece. Include a doorway and a repaired joint. Add shear
   as a separate demand/capacity term. The existing [bearing solver](../../rust/voxel-core/src/destruction/stress.rs)
   accepts compression-only acyclic contacts. A moment-bearing bond
   needs an explicit model. Record imbalance and unresolved cases.
5. **4.6, restart and rejoin.** Send a mask delta only against a matching
   asset and base revision. Save partial damage, changed voxel data,
   new members, ownership generations, transforms, velocities, sleep
   state and pending work. Restart before failure, mid-fall and after
   settling. Rejoin with a stale base and require a fresh snapshot.
   A distant LOD must still show an existing breach. Repeat the
   [static replacement wake test](../../rust/docs/AFTER_THE_HARBOUR.md#1-wake-a-supported-pile).
   Deduct visual debris first when the active-body budget is exhausted.

For impact damage, impulse divided by area has units Pa·s. A calibrated
damage rule needs a scale with matching units. Keep the [9.3 contact
work](../../rust/docs/LANDING_JOINTS.md#how-a-joint-fails) as the baseline
and avoid counting the same impulse at every manifold point.

Measure preparation time and bytes per template and per instance,
first-hit and warm latency through usable collision, p95 and worst frame,
active bodies, server time, bytes per change and restore time. Compare
independent versus shared tracking only after the representations pass
the same geometry, support, mass, passage and replay checks. Measure
idle storage and collision queries even for static houses. Keep Jolt
as the contact solver throughout.
