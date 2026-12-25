# B1 · Rift water across streamed cave pages

[Rift](../../rust/demo/mine/cave.tscn) cuts a shaft through a rock shelf,
closes it behind a falling column and opens it again. It unloads both
edited pages twice. The upper pool, shaft, lower chamber and isolated
side pool retained **168,125 L** in total. Mac, Galaxy A16 and Galaxy S26
Ultra matched on every one of the [600 ticks](ledger.csv), including a
fresh process starting from tick 64.

## What lives in memory

The [Rust solver](../../rust/voxel-core/src/destruction/cave.rs) accepts
a bounded 3D occupancy field. One 0.5 m voxel holds up to 125,000 ml.
Rock occupies no graph node. A six-face traversal labels every connected
cavity, including dry space. A component label is its first cell index
and can change after a cut. Connected cells can have different water
levels. A wall, corner contact or air gap cannot transmit pressure.

The [host](../../rust/demo/mine/cave.gd) materializes three or four of
six X pages instead of all six. Each spans 16 × 24 × 6 cells. The host
releases padded buffers, render meshes, Jolt shapes and decoration on
eviction. A revisit regenerates them from the current void graph.
A solid face on a seam has one owner. Edits require resident pages and
also rebuild any visible neighbour whose padding changed. The hydraulic
graph, including off-screen volumes, stays resident. Edits use dense
scratch and rebuild connectivity across this bounded domain. No fluid
state is being paged to disk.

Gravity first moves water down one voxel per tick at most. Each
horizontal face transfers up to a quarter voxel using the head of the
full column above it. The sweep reverses on alternate ticks. Each move
reserves destination space immediately. A connected set of full voxels
can also transfer up to a quarter voxel between higher and lower free
surfaces. This lets water rise through a flooded bend. A plug moves
displaced water up its open column or rejects the whole edit.

These integer rules assume vented air. They approximate flow without
solving for velocity, air compression or physical pressure. They can
leave a few millilitres of head difference. The 30 Hz clock and fixed
fall rate are game parameters. The cutaway uses a closed front boundary.
Water drawn in the shaft comes from occupied voxels, including the
water between the two rooms at the interruption.

## Counterexamples and checks

The first lateral-only trial left 4,375.281 L of space in the measured
box. Of that, 1,875.281 L belonged to the connected chamber and 2,500 L
to a pocket behind an intact wall.
Transferring head through saturated cells filled the chamber and left
the pocket dry. The [core tests](../../rust/voxel-core/tests/cave_water.rs)
also exercise a bent channel, two competing inlets, a refused plug,
a Z turn and a shelf sampled from two crossing Fjord SDF passages.
The devices replay the cutaway. The Fjord sample runs as a separate
Rust integration test.

| Tick | Observation |
| --- | --- |
| 30 | A blind cut removes 48 voxels. One layer still separates the two rooms. |
| 60 | Eight more cells open a shaft across the boundary at x=32. The cavity count falls from seven to six. |
| 64 | The driver stops the saved process with 5,000 L in the shaft. The lower chamber is dry. |
| 67 | The first 1,000 L enter the lower chamber. |
| 100–109 | A plug restores the seventh cavity. Water below the plug finishes draining. The upper volume stays constant until the next cut. |
| 180 | The shaft reopens. |
| 280 and 450 | Jolt sees no collider at either probe in the paged run. The resident run still hits the floor. |
| 360 and 528 | Both restored colliders return the same floor height as the resident run. |
| 549–600 | The lower chamber holds its full 58,750 L. The shaft holds 7,000 L and 69,875 L remain above. The separate pool still holds 32,500 L. |

The [driver](../../rust/scripts/physics/cave_lab.py) kills the local
Godot process after it writes a complete save. The checkpoint stores
dimensions, tick, total and ordered air cell IDs with millilitres.
The new process verifies the archive, rebuilds the graph and matches
the [checkpoint digest](recovery.csv) before continuing. This covers
a local process failure after publication. Server ownership, client
reconnection and interruption during a write are separate tests.

## Measured cost

Each entry is resident → streamed from [one uncaptured run per mode](runs.csv).
The solver timer covers two calls through the Godot binding. Intervals
include world updates, edits, state checks, display work and waiting for
the next physics callback. Each [crossing](crossings.csv) uses the same
camera tick in both modes. Nearest-rank p95 over twelve crossings is
the largest interval. These are replay timings, not presentation FPS.

| Device | Median two steps (ms) | Route p95 (ms) | Crossing p95 (ms) | Highest RSS sample (MiB) |
| --- | --- | --- | --- | --- |
| Mac M5 Pro | 0.102 → 0.100 | 7.38 → 7.10 | 7.03 → 7.02 | 468.5 → 293.2 |
| Galaxy A16 | 0.613 → 0.595 | 25.69 → 26.27 | 26.96 → 28.07 | 362.9 → 320.3 |
| Galaxy S26 Ultra | 0.363 → 0.355 | 8.79 → 11.38 | 9.32 → 19.80 | 382.1 → 331.6 |

The driver samples process RSS with `ps` at roughly 150 ms plus command
latency. Shorter peaks may be missed. Sampling includes setup and the
whole Godot process. The resident run always came first. Cache state
and other work on the host may affect these numbers. Page count is a
direct measurement. RSS differences cannot be attributed entirely to
page eviction. On S26 Ultra the worst crossing was page activation at
tick 490. Measure synchronous page creation, shape installation and
scenery separately before adopting prefetch for this scene.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-support/README.md#reproduce).
Place the Mac release extension in `demo/bin` and build Android arm64.
These runs used Godot 4.8 on Mac and 4.7.1 on both phones. Use fresh
directories and disposable installs. Supply device selectors locally.
Pillow and FFmpeg are needed only for the movie. Keep captures and
device logs local.

```bash
set -e
cargo test --locked -p voxel-core --test cave_water
out=$(mktemp -d)
profile=$(cd "$out" && pwd -P)
HOME="$profile" XDG_DATA_HOME="$profile" RV_CAVE_PROFILE="$profile" godot --headless --path demo --fixed-fps 60 --script "$PWD/scripts/physics/cave_check.gd"
lab=scripts/physics/cave_lab.py
capture_pair() (
    name="$1"
    shift
    python3 "$lab" "$out/${name}Timing" "$@"
    python3 "$lab" "$out/$name" "$@" --film
)
capture_pair Mac
python3 "$lab" "$out/app.apk" --export --godot "$GODOT_ANDROID"
device_pair() (
    pkg=org.rivenfjord.rift
    device="$2"
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/app.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    capture_pair "$1" --device "$device"
)
device_pair A16 "$A16_DEVICE"
device_pair S26 "$S26_DEVICE"
python3 scripts/physics/cave_report.py "$out" --save "$out/tables" --movie "$out/comparison.mp4"
python3 -m unittest discover -s scripts/tests -p test_cave_lab.py
```

The movie aligns the uninterrupted resident run with the interrupted
streamed run by tick. The hold marks the stop and omits launch time.
The tests can also check the committed tables without any devices.
