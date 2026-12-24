# R&D 4.3a · A doorway in a baked room

The hybrid opened the same doorway as the dense grid by expanding
1,920 of 20,448 cells. The cart crossed on Mac, A16 and S26 Ultra.
The joint-only control kept its solid wall and stopped the cart.
Keep the hybrid experimental. On A16, a faster support calculation
did not produce a consistent reduction in elapsed time.

## Device results

The [scene](../../rust/demo/tools/hybrid_room_lab.gd) runs three
representations in local Godot Jolt. Each device ran three fresh
timing processes. Each process warmed all paths, then ran all six
orders with new instances. The 18 comparisons on each device share
three process starts. Film captures use separate processes.

Each pair below gives the voxel and hybrid medians in milliseconds.
Savings use paired installation times. The three common seams on
their own took 0.017, 0.220 and 0.0285 ms respectively in authored
mode, compared with 0.017, 0.216 and 0.027 ms in hybrid mode.

| Device | Solve, 10 commands | Install, 10 commands | Installation saving | Wins | Elapsed, 10 intervals |
| --- | ---: | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 1.155 → 0.140 | 5.446 → 4.424 | 19.0% | 18/18 | 83.17 → 83.40 |
| Galaxy A16 | 8.471 → 1.162 | 42.324 → 37.708 | 6.0% | 12/18 | 205.75 → 206.17 |
| Galaxy S26 Ultra | 3.333 → 0.421 | 9.655 → 6.481 | 22.1% | 16/18 | 114.79 → 112.08 |

The [summary](summary.csv) reports separate medians in microseconds
and the median percentage saved within matched pairs. Rankings can
differ between those two statistics. The [group rows](groups.csv)
preserve order and launch. The [events](events.csv) include ownership,
contact counts and raw timers. The three common seams are the only
equal-input comparison that includes the authored control. Its six
unsupported voxel commands have a miss flag. The final seam follows
different geometry, so it also stays out of that comparison.

* **Solve** times the Godot call into Rust, including cell changes,
  collider box partitioning, connectivity, journal and response.
* **Install** includes that call, building replacement visual and
  collision resources, checking the publication ticket, replacing
  shapes, updating wall mass and triggering releases. Preparation
  and construction of the initial scene run before the sequence.
* **Interval** starts before dispatch and ends on the next physics
  frame after the passage checks where applicable. The opening and
  reopening rows include the body sweep and rays. Other bodies can
  keep moving during the interval. These are elapsed update intervals,
  including engine pacing, without a GPU fence. The first interval
  also follows creation of a fresh stage. They cannot establish FPS.

| Device | First hole, install | Door usable | Door usable again | Interval p95 | Worst interval |
| --- | ---: | ---: | ---: | ---: | ---: |
| Mac | 1.14 → 1.03 | 8.71 → 8.64 | 8.66 → 8.57 | 9.35 → 9.27 | 9.42 → 9.33 |
| A16 | 8.88 → 8.81 | 17.97 → 18.46 | 20.39 → 21.96 | 65.68 → 61.49 | 69.89 → 72.12 |
| S26 Ultra | 1.92 → 1.74 | 8.33 → 8.33 | 8.30 → 8.31 | 25.00 → 25.15 | 31.17 → 31.14 |

[Tails](tails.csv) pool 180 intervals per device and editable path,
using the nearest rank for p95. Each passage-specific p95 has only
18 samples and therefore equals the maximum. Capture mode spaces
the events over 438 ticks. Timing mode submits the next edit every
physics tick. Compare timing arms against each other, not against
the playback duration.

## What changes at a hit

The local [4.2c bake](../../rust/demo/tools/room_bake.gd) supplies ten
axis-aligned members on a 12.5 cm grid. The [core](../../rust/voxel-core/src/destruction/hybrid.rs)
takes integer minimum and exclusive maximum corners in room space.
The first four entries are the front, east, back and west bearings.
The fifth is the deck. Four upper walls and the cap complete the
assembly. The roof and trim are visual. The existing RVT1 template
still opens and supplies the occupied-count control. This prototype
derives its cuboids and contact pairs from the member manifest.

1. Bake and share the non-overlapping stock boxes and every pair of
   cells on a common face. Keep ground availability and severed seams
   on each instance. An untouched twin must retain its full partition.
2. In the authored arm, contract each member to one graph node and
   break only authored seams. In the voxel arm, allocate all cells
   and resolve six-neighbour connectivity. In the hybrid, keep intact
   cuboids contracted. A box or sphere expands a member on the first
   changed sample. Read adjacent faces through the baked border pairs.
   Restoring every sample contracts the member again.
3. Rebuild disjoint boxes for dirty members only in both editable arms.
   Re-evaluate the surviving interfaces and propagate connectivity
   through the whole graph. The contact columns in the report count
   surviving wall/deck face pairs. A nonzero contact area alone does
   not establish a path to ground.
4. The [binding](../../rust/voxel-gdext/src/hybrid.rs) issues a ticket
   against an assembly-wide journal stamp. Each job inherits the
   unpublished shape mask. The [scene owner](../../rust/demo/tools/hybrid_room_stage.gd)
   constructs replacements off-tree, accepts the latest ticket once
   and swaps shapes without a physics step in between. The old wall
   remains solid while the next job waits. A delayed or duplicate
   result cannot reinstall a stale shape. The test deliberately
   reorders completions on the owner thread.

The controls compare component labels at every original sample,
anchored counts, active member masks, remaining contact sections and
front collider boxes. [Rust tests](../../rust/voxel-core/tests/hybrid_room.rs)
also cover a horizontal split through the last wall, edits spanning
the deck and a bearing, 100 mixed commands, malformed bounds, all
four last walls, stale jobs and withdrawal of terrain support.

## Replay API

Call `RivenHybridRoom.bake_bounds` on a new instance with six integers
per member (minimum XYZ followed by exclusive maximum XYZ). Bounds must
be non-overlapping, with four feet at Y = 0. The limits are 5–24
members and 65,536 cells of stock. Call `instance(0)`, `instance(1)`
or `instance(2)` for authored, voxel or hybrid. The returned object
shares the template and owns its changes.

Call `change(revision, command)` starting at revision zero. Commands use
integer room coordinates. Each accepted command advances the revision
once, including a no-op or a reported capability miss. A malformed or
stale request returns an empty result without advancing.

| Command | Effect |
| --- | --- |
| `[0, wall]` | Sever the bearing from its neighbours and ground. |
| `[1, x, y, z, u, v, w]` | Remove cells in a half-open box. |
| `[2, x, y, z, u, v, w]` | Restore original stock inside that box. |
| `[3, mask]` | Set live ground availability, one bit per wall. |
| `[4, x, y, z, r]` | Remove samples within an integer radius of 1–128 cells. |
| `[5, wall]` | Rejoin a bearing still at its original pose. The caller must enforce that precondition. |

The result contains the publication token, miss flag, pending geometry
mask, total and anchored cells, members with any unanchored cells,
materialised bytes, graph nodes and four deck contact counts.
Read `member_boxes(index)` for each changed member and check
`accept(token)` immediately before installation. Use `partition()` to
audit signed component labels. Positive labels have a ground path,
negative labels are detached, and zero means air. The member mask
alone cannot identify sub-pieces inside a partly detached wall.

## Physical checks

The comparison uses the [11.3](../../rust/docs/ROOM_COLLAPSE.md)
last-support rule throughout. The east, back and west seams break
first. The front bearing stays anchored during a round cut, a doorway,
a partial refill, reopening and a notch that reduces its deck contact
from 96 to 78 cells. The opening is 1.5 m wide and 2 m high before
allowing for the overlapping round cut. Jolt sweeps a 0.88 × 1.50 ×
0.35 m box through the centre and into a surviving pier. Independent
rays check both locations. A moving character body carries the cart
through the opening in the film. In the authored run it stops at
the original wall.

The fourth seam frees the 1,500 kg upper compound at tick 312 of the
film. The front wall starts at 250 kg. The editable arms retain
172.396 kg at release and 162.109 kg after the second strike in motion.
Removed material leaves the fixture. The second strike uses local
cell coordinates and an explicit impulse. The scene allows at most
four released wall bodies and one upper body. As in 4.2c they collide
with the quay. The [recorded descent](motion.csv) is sampled every
three ticks. The upper compound settled 2.516 m below its initial
position in all nine recordings. The stationary copy has independent bodies.

The [bond controls](bonds.md) hold the patches fixed and compare
binary reachability with analytical and iterative capacity. The
[device rows](bonds.csv) include shear, eccentricity, strength loss,
repair, loss of terrain contact and solver residuals. The static game
parameters are illustrative. They do not drive the filmed release.

## Preparation, state and server cost

The serialized room source occupies 12,876 bytes. The additional
bounds and contact-pair payload uses 9,456 bytes shared by the
instances. The dense instance uses 20,448 occupancy bytes and
20,448 graph nodes. The hybrid starts with zero occupancy bytes and
ten nodes, then uses 1,920 bytes and 1,929 nodes after the first cut.
Each node uses a machine-word parent and a ground flag. These figures
exclude vector capacity, journal entries, box lists, engine resources
and transient scratch. The part masks fit in a 32-bit word each.

[Setup samples](setup.csv) include the initial bake and reopen, contact
preparation, a 256-sweep idle test and a replay after partial repair.
Shared launch costs repeat on each representation row. The checkpoint
stores six local commands in 156 bytes. Each subsequent seam command
contains two 32-bit words, a sphere five and a box seven, before any
framing. A fresh instance replays the prefix, checks occupancy and
collider boxes and then finishes the trace. The final partition must
match uninterrupted execution. The restore timer ends after replay
of the prefix, before checking the result or installing Jolt bodies.

A separate [native probe](../../rust/voxel-jolt/examples/hybrid_room.rs)
runs in the server workspace on Mac with single-threaded Oxijolt.
It updates room connectivity and the static front collider and casts
two rays after each of the first eight commands. The [12 groups](server.csv)
took a median of 885.5 µs for dense voxels and 97.3 µs for hybrid.
The first three seams took 4.15 µs for authored, 317.0 µs for dense
and 4.13 µs for hybrid. The probe excludes the final release, dynamic
bodies, rendering, networking and the live server tick. It isolates
the cost of applying cuts to one server-side collision proxy.

## Decision and limits

Keep the existing castle server and game defaults. The dense and
hybrid algorithms agree on this fixture, including the cut made in
motion. The graph handles internal splits, but the demo binds the
four bearing bodies and upper compound to this particular room.
Arbitrary new rigid bodies for every disconnected sub-piece, live
stress redistribution over irregular cut sections, general mesh
decomposition and restart with pending impulses remain open. No
network or persistent archive format changed. Time the cost of
retaining unaffected visual and collision resources on A16 before
promoting the hybrid. The [next experiment](../rd04-plan.md#granular-experiment)
couples solids and water.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-support/README.md#reproduce).
Build both release extensions first. The captures use Godot 4.8 on Mac
and one Godot 4.7.1 Android APK. We ran the two phones concurrently via
different local ports. These commands reuse a single port sequentially.
Use disposable installs, Pillow and FFmpeg. Keep the movie, logs, ADB
selectors and raw traces local.

```bash
set -e
cargo test --locked -p voxel-core --lib --test hybrid_room
python3 -m unittest discover -s scripts/tests -p test_hybrid_room.py
out=$(mktemp -d)
cargo run --locked --release --manifest-path voxel-jolt/Cargo.toml --example hybrid_room > "$out/server.csv"
lab=scripts/physics/hybrid_room_lab.py
capture_hybrid_room() (
    local name="$1"
    shift
    python3 "$lab" "$out/${name}Timing" "$@"
    python3 "$lab" "$out/$name" "$@" --film
)
capture_hybrid_room Mac
python3 "$lab" "$out/hybrid_room.apk" --export --godot "$GODOT_ANDROID"
device_hybrid_room() (
    local device="$2" pkg=org.rivenfjord.hybridroom
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/hybrid_room.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    capture_hybrid_room "$1" --device "$device"
)
device_hybrid_room A16 "$A16_DEVICE"
device_hybrid_room S26 "$S26_DEVICE"
python3 scripts/physics/hybrid_room_report.py "$out" --save "$out/tables" --movie "$out/comparison.mp4"
```
