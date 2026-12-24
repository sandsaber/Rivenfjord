# R&D 4.2c · Hierarchical support and a baked harbour room

**Keep the tile graph optional.** All four methods agreed on which
samples belonged to each body. The graph saved some support time on
a small notch, where parent repair was faster still. Releasing four
complete walls cost more than a full traversal on every device.

## Measurements

Median support time in milliseconds for the four cuts, including
extraction on the final cut. The initial support pass is separate.

| Device | Full scan | Tile graph | Path repair | Exact boxes |
| --- | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 0.660 | 1.044 | 1.251 | 0.653 |
| Galaxy A16 | 2.159 | 3.434 | 4.754 | 1.911 |
| Galaxy S26 Ultra | 0.803 | 1.233 | 1.798 | 0.808 |

The tile graph beat the full scan in 0, 0 and 1 of 12 pairs respectively.
Median paired support cost increased by 58%, 58% and 52%. Including
edits and synchronous mesh rebuilds, the medians moved from 8.86 to
9.26 ms on Mac, 46.62 to 49.84 ms on A16 and 18.69 to 19.60 ms on S26.
Exact boxes won all 12 support pairs on A16. Keep that control for the
next comparison.

Median support time in microseconds for one 12-sample notch after warm-up.

| Device | Full scan | Tile graph | Path repair | Exact boxes |
| --- | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 93 | 86 | 11 | 95 |
| Galaxy A16 | 329 | 294 | 71 | 251 |
| Galaxy S26 Ultra | 115 | 88 | 17 | 115 |

Path repair beat the full scan in all 36 notch pairs. These results
cover a single layout and cut order. A dispatcher should account for
initial construction and extraction as well as local repair.

The serialized assembly used 12,876 bytes and each intact instance
delta used 514 bytes. Across two launches per device, preparing the
assembly took 5.94–5.99 ms on Mac, 46.41–83.61 ms on A16 and
13.55–16.82 ms on S26. Reopening it took 1.60–1.61, 3.69–8.19 and
1.48–1.52 ms respectively. These are startup observations, with too
few samples to estimate tail latency.

The [position traces](motion.csv) agree across all six recordings
at 148 ticks sampled every third physics step. The upper compound
settled 2.516 m below its initial pose. Mac and A16 each had 148
byte-identical JPEG pairs. S26 had none. The mean absolute channel
difference on S26 was 0.028 on a 0–255 scale. Sampled difference
images showed changes mainly on the water, which uses a
[time-dependent shader](../../rust/demo/art/tide.gdshader).
The recordings compare independent local runs at half speed.

## Baked room

The [fixture](../../rust/demo/tools/room_bake.gd) follows the
[11.3 bearing rule](../../rust/docs/ROOM_COLLAPSE.md#physics). Four
ground walls carry a hollow upper room. A deck, four upper walls and
a cap form one compound. A 12.5 cm grid samples the structure. Each
closed source shell is inset 5 mm from its nominal faces to avoid
coincident triangles while keeping the same occupied cell centres.

The bake contains ten keyed members and twelve candidate joints.
Member records give the parent, room-local pose, box proxy, source
reference and material. A joint records its endpoints, contact patch,
local frame, area, rectangular section moduli and synthetic intact
limits. The schema, source key, pack, scale and pitch travel with the
prepared RVT1 field. Loading checks the expected records and RVT1
source identity. A mismatched schema must fail. The lab serializes
and reopens its own bytes in memory. An editor importer for arbitrary
rooms remains open. The existing editor bake and save codecs are unchanged.

Each launch forks two volumes from the reopened grid. The intact twin
and the source must keep their original delta bytes. Only one instance
loses walls. Ground contacts come from four explicit boxes at runtime,
with automatic face anchors disabled. The demo uses binary connectivity.
The strength parameters are inputs for [4.3a](../rd04-models/hybrid.md),
and do not govern this release.

## What the graph maintains

Enable `Volume::set_hierarchical_support(true)` in Rust or
`RivenVolume.set_hierarchical_support(true)` in Godot. This selects the
[tile graph](../../rust/voxel-core/src/destruction/support/hierarchy.rs)
in place of other optional support caches. The standard path remains
the run flood. The graph uses the existing per-volume occupancy change
list. It does not depend on a renderer or a global journal.

1. Label six-connected samples in each 16³ tile and record whether
   each component touches an anchor. Forks share unchanged tiles.
2. Relabel tiles with sign changes. Rebuild all labels after a change
   to anchors, face policy or padding, or after journal overflow.
3. Check matching cells on neighbouring faces and deduplicate the
   resulting component links. Traverse the entire graph, even if an
   interior edit left boundary occupancy untouched.
4. Sort unsupported sample indices in storage order and feed them to
   the existing island flood and fragment budget. Queue their tiles for
   the next pass. Skip the graph for moving fragments and terrain
   contact resolution. Excess nodes or links fall back to the full flood.

The 54 × 48 × 46 grid has 119,232 samples. On the first build the
graph stores 238,503 bytes of labels and root flags, versus 119,232
bytes of parent directions. These are payload sizes. Neither counts
allocator overhead, shared pointers, temporary edges or extraction
scratch. The notch touches a single 16 × 16 × 14 edge tile. Rebuilding
links still checks 15,496 seam pairs. Measure incremental seam updates
and larger structures before adopting this path.

## Correctness

- The [bridge regression](../../rust/voxel-core/tests/destruction_incremental.rs)
  removes one cell inside a bypass and one beyond it in separate forks.
  Seam occupancy stays unchanged. The first retains 60 samples, the
  second retains 24 and releases 36. Tests also cover all 65,536
  transitions of a 2³ grid, randomized cuts, changed anchors, budgets,
  reloads and repeat detachment.
- In the [gallery](../../rust/demo/tools/room_lab.gd), the first three
  cuts leave 18,528, 17,088 and 15,168 samples anchored. The last cut
  releases all 13,728 upper samples as one island. The four paths
  compare parent and child deltas byte for byte within each audit.
  A fork reopened after cut two must reproduce both remaining cuts.
- A separate run removes all four ground contacts without a brush.
  All 20,448 samples detach together. A third run cuts 12 samples
  from the front wall and restores the original delta exactly.
- The [Jolt scene](../../rust/demo/tools/room_stage.gd) uses the authored
  box proxies. Each cut sends a wall outwards. A detached upper room
  starts falling under gravity. Bodies collide with the quay only.
  The film uses the authored visuals, including decorative roofs and
  windows. It compares release and motion, without testing collisions
  between the released members or rendering arbitrary holes.

## Timing protocol

Two fresh processes per device each run all four solvers in six groups
after a separate correctness pass. The starting solver rotates through
the four positions. Each solver starts a fresh fork in each group.
The [timings](timings.csv) separate the cold pass, each wall cut,
anchor withdrawal, the notch and restoration. The last two controls
start from separate warmed intact forks. The [summary](summary.csv)
takes the median after summing each group's selected steps. Paired
saving is the median of $100(1-t/t_{full})$ within groups. Strict wins
exclude ties. No capture runs contribute to timing.

Support time includes fragment extraction. Rebuild time includes the
brush, support and synchronous mesh rebuild through polling, excluding
tile drain, delta comparisons, scene installation, Jolt integration
and rendering. It is not a frame time. Affected samples and checks
describe relabelled cells and seam pairs for the tree, affected cells
and neighbour visits for path repair. Zero counters for the full scan
and box graph mean those counters are unavailable. [Bake timings](bake.csv)
include source construction and serialization. Reload uses an existing
source mesh and checks the prepared field. The byte counts measure
serialized data, not resident memory.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-support/README.md#reproduce).
Build both release extensions first. The captures use Godot 4.8 on Mac
and one Godot 4.7.1 Android APK. We ran the two phones concurrently via
different local ports. These commands reuse a single port sequentially.
Use disposable installs, Pillow and FFmpeg. Keep the movie, logs, ADB
selectors and raw traces local.

```bash
set -e
cargo test --locked -p voxel-core --test destruction_incremental
python3 -m unittest discover -s scripts/tests -p test_room_report.py
out=$(mktemp -d)
lab=scripts/physics/room_lab.py
capture_room() (
    local name="$1"
    shift
    python3 "$lab" "$out/${name}Timing" "$@"
    python3 "$lab" "$out/$name" "$@" --film
)
capture_room Mac
python3 "$lab" "$out/room.apk" --export --godot "$GODOT_ANDROID"
device_room() (
    local device="$2" pkg=org.rivenfjord.roomlab
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/room.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    capture_room "$1" --device "$device"
)
device_room A16 "$A16_DEVICE"
device_room S26 "$S26_DEVICE"
python3 scripts/physics/room_report.py "$out" --save "$out/tables" --movie "$out/comparison.mp4"
```
