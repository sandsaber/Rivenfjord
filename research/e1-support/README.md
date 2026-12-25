# E1 · Structural support across three hosts

After a cut, which parts still have a path to a surviving foundation?
The mine, castle and harbour house now answer that question through
[`SupportLayout`](../../rust/voxel-core/src/destruction/support/graph.rs).
The [standalone example](../../rust/voxel-core/examples/support_paths.rs)
needs only Rust. The public [guide](../../doc/source/setup/standalone.md#trace-structural-support)
covers construction, query limits and a complete removal sequence.

## Portability audit

| Concern | Mine | Castle | Harbour town | Decision |
| --- | --- | --- | --- | --- |
| Edit identity | A brush removes cells from padded pages | A source ID and a proposed generation identify an edit | A lot, wall and tick enter the server queue | Keep validation and duplicate handling with the host. Map members to local indices. |
| Source of contact | Intact face neighbours | Surviving contact patches between authored members | Four ground walls can each carry the upper storey | Share directed reachability. Add reverse edges for reciprocal contacts only. |
| Loss of support | A disconnected pier head or a loose timber run | Ordered waves of unsupported members, including cycles | Newly released wall and upper panels | Return support decisions. Preserve each host's scheduling and body grouping. |
| Motion | Guided roofs and rotating timber | Mesh fragments and moving assemblies | Jolt compound or individual panels | Keep colliders, wake rules, mass and impulses with their current owners. |
| Recovery | Cut pages, flow and fragment poses in two slots | District generations and owner records | Wall queue, bearing mask and body state in the castle world | Recompute connectivity from restored inputs. Keep save versions and ownership checks intact. |

### What changed

- [Mine piers](../../rust/voxel-core/src/destruction/mine.rs) use a
  2 × 2 × 8 grid. The low four bits are feet and the high four bits
  are heads. Any surviving route to a head supports the span. Each
  [timber row](../../rust/voxel-core/src/destruction/mine/drift.rs)
  uses an 8 × 4 grid with the two feet as roots. Extraction still
  visits x before y so existing body order and contacts survive.
- The [citadel](../../rust/demo/fortress/structure.gd) already used the
  Rust collapse solver. The [Godot binding](../../rust/voxel-gdext/src/destruction.rs)
  now builds a layout from the current links and requests waves.
  The original `support_graph` function remains available to Rust callers.
  A new set of active patches requires new edges. Unsupported cycles
  still release as one unit.
- [Jolt rooms](../../rust/voxel-jolt/src/town/rooms.rs) map each ground
  wall to its own node. Node 4 represents all upper panels. The difference
  between the supported sets before and after a cut selects bodies to
  release. Validation on reload uses the same mapping. A previously
  released wall cannot receive its initial kick again from a later cut.

The small layouts are built once. Mask queries use a fixed stack and
return a bit set. Larger layouts use dynamically sized storage. Both
paths use the same search. Only the wave query needs component ordering.
The layout itself contains no voxels, world coordinates, material laws,
render resources or physics handles. Rebuild the layout if an edge
changes without either endpoint disappearing.

### Boundaries

The mine still knows where its piers are and which frame rows are
independent. The castle chooses contact thresholds and when to publish
a replacement. The town still has four wall slots and a separate policy
for waking resting piles. Reusing the reachability query does not make
these inputs interchangeable. It also does not determine whether a
surviving support is strong enough. Load sharing, bond failure and
collision response remain separate calculations.

## Device comparison

We built the D10 control from `5d0a1ed5b` and E1 with the same compiler
settings. The same [capture driver](../../rust/demo/tools/portability.gd)
ran four cuts in each scene on a Mac M5 Pro, Galaxy A16 and Galaxy S26
Ultra. Each device rendered its own 1280 × 720 frames. We captured
every other physics step over 240 steps. Cuts occur at sample indices
15, 33, 51 and 69. The first positive vertical displacement was at
sample 70 in every run.

| Scene | Last bearing lost | Final drop on both builds | Largest paired difference |
| --- | --- | ---: | ---: |
| Deep Shift | Second half of the right pier, mine tick 70 | 3.200 m | 0 mm |
| Raven tower | Fourth post, then eaves and spire in separate waves | 4.030 m | 0 mm |
| Harbour house | Fourth ground-floor wall | 2.516 m | 0 mm |

The [nine comparisons](comparisons.csv) cover [1,080 paired samples](motion.csv)
rounded to millimetres. The event lists and the final mine snapshot
digest matched. Displacement equality at that precision does not establish
pixel equality, identical floating-point trajectories or a speedup.

The tower uses the full 189-member castle and 199 active links from
209 authored links. Two proxy shapes isolate the fall of the roof and
spire. The harbour recording uses the existing local Godot room stage
with a five-node support graph and Jolt motion. It shows the wall rule
on each device. The native server runs separately on the Mac.

## Additional checks

- The [API tests](../../rust/voxel-core/tests/support_layout.rs) compare
  4,096 combinations of roots and removed nodes with independent link
  relaxation. A directed counterexample checks that a surviving roof
  cannot hold a detached wall up. Boundary cases include a 64th bit,
  larger layouts, deleted anchors, row boundaries and disconnected cycles.
- The 28 cases in the [D10 sweep](../d10-twin/sweep.csv) reproduced
  their contact durations and participating member masks.
- The native town tests check all 16 bearing masks for compound and
  loose rooms. The [server test](../../rust/scripts/physics/check_rooms.py)
  recovered at ticks 564 and 600, accepted late joins at 573 and 630
  and measured 2.55 m of travel in its own fixture. Its geometry and
  measurement interval differ from the local harbour recording.

## Reproduce

From `rust/`, build the extension for macOS and arm64 Android in
both checkouts following the [integration guide](../../rust/docs/INTEGRATION.md).
Place the Mac library in each checkout's `demo/bin` and leave the
Android library in `target/aarch64-linux-android/release`. Set `BASE`
to the absolute path of the D10 checkout's `rust` directory. Run the
following from the E1 checkout. We used Godot 4.8 on Mac and 4.7.1 with
matching Android export templates. Set `ANDROID_EDITOR` accordingly.

```bash
cargo run --locked -p voxel-core --example support_paths
cargo test --locked -p voxel-core --test support_layout --test mine_drift --test destruction_support
cargo test --locked -p voxel-core --lib passage_sweep -- --ignored --nocapture
cargo test --locked --release --manifest-path voxel-jolt/Cargo.toml
godot --headless --path demo --script res://tools/contact_graph_check.gd
python3 scripts/physics/check_rooms.py "$CASTLE_FIXTURE"

OUT="$(mktemp -d)"
for build in before after; do
    mkdir -p "$OUT/$build"
    unset RIVEN_BASE_RUST
    if [ "$build" = before ]; then export RIVEN_BASE_RUST="$BASE"; fi
    python3 scripts/physics/portability_lab.py "$OUT/$build/Mac" --film
    python3 scripts/physics/portability_lab.py "$OUT/$build/paths.apk" --export --godot "$ANDROID_EDITOR"
done
unset RIVEN_BASE_RUST
```

Use the extracted [castle fixture](../../rust/docs/LIVE_CASTLE.md)
for `CASTLE_FIXTURE`. For each build and device, install the matching
APK on an unlocked test device with `org.rivenfjord.paths` absent.
Reverse device TCP port 42910 to a free local port, then run the
driver with `--device`, `--listen-port` and `--film`. Use output
directories `$OUT/$build/A16` and `$OUT/$build/S26`. Remove the test
package and port mapping afterwards.

```bash
python3 scripts/physics/portability_report.py "$OUT" --save "$OUT/report" --movie "$OUT/three-devices.mp4"
```

Omit `--movie` to skip Pillow and FFmpeg. Recordings, APKs and device
logs stay local.
