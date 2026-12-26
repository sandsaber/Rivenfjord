# Loads and local fracture paths

20 December 2026 · [Stage 4](DESTRUCTION_PLAN.md#4-loads-stress-and-fracture-paths) · [Measurements](benchmarks/stress.json) · [Materials](MATERIALS.md)

## Eight partial cuts

![The front tower tips after the remaining strip of masonry gives way](../../doc/source/images/shattered/section-failure.webp)

The [script](../scripts/capture-castle.gd) places eight rectangular
notches 2.625 m below the tops of the foundations. Each notch leaves
33.5% or 44% of the original bounding width. Both runs use the same
camera, cuts at frame 45, high profile, Jolt, 64 slots, no extra impulse
and 720 fixed steps at 60 Hz. Both use a fresh save and prepared supports.

The reference stayed upright. In the new run the first section failed
61 ticks after the cuts. Six sections failed and 61 moving pieces
entered the simulation, with no failed handoff, eviction or swap skew.
Watch the two bridge piers. The first loss changes the load on the
other pier. The front tower loses its bearing between those two events.

| Frame | Support | Axial ratio | With bending | Moment (MN·m) |
| ---: | --- | ---: | ---: | ---: |
| 106 | SaltBase | 0.645 | 3.111 | 29.92 |
| 121 | RavenBase | 0.577 | 2.660 | 25.27 |
| 131 | Pier1 | 0.340 | 2.201 | 3.80 |
| 139 | BeaconBase | 0.293 | 2.012 | 10.60 |
| 163 | NorthFoot0 | 0.234 | 1.459 | 2.86 |
| 169 | Pier2 | 0.364 | 1.690 | 4.47 |

The two ratios refer to the same section at failure in the new run.
A value above one accumulates strain. Lower cuts in a separate probe
encountered embedded rock. Thirteen local crush events released 24
pieces and left much of the upper structure supported. Another, more
destructive combination of notches exhausted reservation headroom and
rejected one publication. The 64-body limit is unchanged.

## How a cut changes the load

- The [Rust solver](../voxel-core/src/destruction/stress.rs) visits
  members from leaves to supports. An intact mesh starts with its
  authored mass and bounding-box centre. An edited member uses its
  occupied, density-weighted samples. Each bearing supplies the area
  and position of a surviving contact patch.
- Treat a member as a rigid plate on springs as stiff as each contact is
  wide. A contact that would have to pull lets go. Two bearings give the
  lever rule, three give statics, and a worn seat hands its load to the
  others. Where the projected mass centre lies outside the footprint, up
  to 12 bounded corrections move the pressure centre towards it. Shares
  stay nonnegative and sum to one. A missing member transmits no load. A cyclic graph
  returns an error, and the binding returns no reactions. Use acyclic
  support metadata. The older scalar `carried_loads` API remains available.
- The parts of a cut member that stand apart are members of their own.
  A part falls once its resultant lies more than one 0.25 m cell further
  outside its seats than that of the intact member. It then transmits no
  load, so the edge of a capital does not tip under a span that is leaving
  it. The [check](../demo/tools/balance_check.gd) covers beams, spans,
  pieces built out of a wall and an end let into the ground. The graph
  does not know what touches a piece from the side. A span, a gate or a
  roof that its neighbours jam becomes a body and hardly moves.
- The [section calculation](../voxel-core/src/destruction/load.rs)
  caches six double-precision moments per original height on first
  demand, 48 bytes per row. Subsequent queries adjust the original
  moments using edited pages and local damage. Cell area contributes
  its own inertia even for a single remaining column. Unchanged
  sections stay trusted. Material-only weakening retains axial calibration.
- For a cut, multiply mean compression by
  `1 + sqrt(3 eᵀ C⁻¹ e)`. Here `e` is the horizontal offset of the
  downward resultant from the surviving centroid and `C` the area
  covariance of the section in the same grid units. For a solid
  rectangular section under one-axis loading the multiplier becomes
  `1 + 6 × offset / width`. This is a gameplay approximation for upright
  sections. It does not solve general elasticity.
- Four uncached section checks run per assessment slice. Remaining
  work continues on later ticks. All overloaded sections start ageing
  together when the assessment completes. Normalized strain accumulates
  while overloaded, with nominal failure after 0.18–1.2 s under a steady
  load. A repair can cancel the process. One failure proceeds before
  remeasuring the graph. The highest accumulated strain wins with
  stable source order for ties.
- The worker rechecks demand. A seeded local variation and load direction
  choose one sample per surviving column across two adjacent rows.
  The resulting step cannot leave a face-connected bridge between the
  upper and lower halves of a free ligament. Embedded samples remain
  protected. The existing flood fill identifies loose parts.
- A lateral impact uses the same model-space coordinates to vary the rim
  of the energy-limited capsule. Timber resistance varies slowly along
  its longest axis, masonry has weaker beds, and metal has less variation.
  Painted repairs use their current material. There is no stored fracture
  mesh. The district stores a 32-bit world seed and fracture version 1,
  deriving a per-actor seed from the stable piece ID. Older district
  records default to the scene seed. Standalone callers supply the same
  seed on replay. The RVD2 format is unchanged.

The first implementation deliberately leaves general shear, plastic
yield, permanent fatigue, elastic bending and arbitrary cyclic load
sharing for dedicated fixtures. The failure order and fragment data
are testable before contact. Subsequent solver trajectories can vary.

## Reproduce and verify

Use the [capture instructions](../../doc/source/shattered-coast.md#leave-a-bearing-intact)
from `rust/`. For a reference, use the same external capture script
with the older demo and its matching library and append `--reference`.
The camera recording compares the stage 3 checkout `ca5895411` with
the working tree leading to `fa764cc64`. The binaries report their
build bases `40ed84b90` and `38ea22e49`. The measurements include their
digests. The later script cleanup clears stale bookkeeping after an
empty ground result or the last assessment slice.

```sh
cargo test --locked -p voxel-core --test destruction_stress
godot --headless --path demo --fixed-fps 60 --script res://tools/stress_check.gd -- --workers=1
godot --headless --path demo --fixed-fps 60 --script res://tools/stress_check.gd -- --workers=4
godot --headless --path demo --script res://tools/load_check.gd
```

All seven Rust fixtures passed. The two-tower fixture repaired a notch,
reloaded the district and repeated the cuts. Both worker counts on Jolt
and Godot Physics produced RavenBase then BeaconBase with identical
fragment checksums and 41,636 and 48,632 surviving samples respectively.
The motion matrix passed 60/60 plus all six viewer departures. All 180
primary cut ledgers balanced. The normal and cascade rockfall checks
passed on both backends. Mixed movement, picking, repair and saves
restored 16 bodies and hit 8/8 overlapping rays on each backend.

The 17-step driver passed, including 3,219 Rust tests by default and
3,221 with all features, six ignored in each suite, 202 Python tests
and 21 smoke checks. ThreadSanitizer and the dependency audit were
outside this run. Both fixed-step element checks reported four objects
at shutdown. Both passed without that warning at normal timing.
The separate Jolt single-frame collider check missed its deadline in
the first sweep and one isolated rerun. In three paired repeats both
versions passed once and missed twice. Keep the existing threshold.

## Desktop frame checks

Mac M5 Pro, Godot 4.8, Metal high, fullscreen 3456 × 2104, 60 FPS cap.
One trial per route and build, eight requested seconds plus drain.
Headless checks ran concurrently. Treat these as regression observations.
The performance route fully severs ten supports twice. The video above
uses partial cuts and cannot measure frame pacing.

| Route | Reference FPS | Current FPS | Reference p99 ms | Current p99 ms |
| --- | ---: | ---: | ---: | ---: |
| Flight | 59.99 | 60.00 | 18.60 | 18.61 |
| Wall edits | 60.00 | 60.00 | 20.06 | 20.04 |
| Collapse | 59.98 | 60.00 | 19.20 | 19.17 |

Flight loaded 810 blocks and built 402 meshes in both versions. Wall
edits completed 135 and 136 operations. Median input latency was 33.2
and 33.3 ms. The two waves peaked at 58 and 59 active members. First
movement was 99.0 and 99.1 ms. The 175-part template fixture retained
90 distinct records and 560,187 packed bytes. Preparation took 108.4
and 107.2 ms. No Android timing was collected in this pass.
