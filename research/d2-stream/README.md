# D2 · Streamed cuts and world recovery in Rust

[Deep Shift in Rust](../../rust/riven-host/README.md#deep-shift) kept
4–6 of 16 chunks loaded. On the same route this reduced peak live
vertex buffer size by **61.3%**. It also took **42 chunk builds instead
of 28**, including six to reopen the world. The rail and side passages
survived eviction, reentry and a new process on all three devices.

![Cart in the widened opening on Metal](../../doc/source/images/demos/stream.jpg)

## What moves in and out of memory

The [core mine](../../rust/voxel-core/src/destruction/mine.rs) owns
a 32 × 16 × 128 cell world at 40 cm per cell. Sparse edits and the
hydraulic state stay in memory. The [host](../../rust/riven-host/src/stream.rs)
loads two 16³ chunks per band and includes one band on either side of
the observer where available. Each chunk gets an 18³ padded cell array,
a greedy mesh, collision rectangles and a wgpu vertex buffer including
its scenery. A boundary edit invalidates the neighbour even when only
its padding changes. Both chunks update before the next draw.

| Rust route | Peak vertex bytes | Initial builds | Edit builds | Travel builds | Restart builds | Evictions |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| All chunks | 3,357,840 | 16 | 12 | 0 | 0 | 0 |
| Stream | 1,301,040 | 6 | 12 | 18 | 6 | 18 |

These counts agree across devices. The streamed route built 36 chunks
before restart, eight more than the all-resident route. The byte total sums the current
wgpu chunk buffers after each update. It excludes buffers awaiting GPU
retirement, textures, driver allocations and CPU data. The wider view
intentionally exposes the loading boundary. Distant scenery can also
differ through an open tunnel.

## Verification

The [Godot control](../../rust/scripts/physics/stream_control.gd)
ran on Mac with all chunks and Jolt. It checked the installed
collision triangles against the rendered mesh. Each Rust route on
each device matched [the reference](control.json) at ten points,
**60 checks in total**. Each check covers padded cells and ordered
triangles for chunks 2, 4 and 5, all 17 world records, and four
horizontal sweeps across the two seams. Both applications use the
same core mesher. Jolt provides the independent clearance check.

| Replay frames | Tick | Change | Rail at Z = 32 | Side at X = 16 |
| --- | ---: | --- | --- | --- |
| 0 | 27 | Load the mine | Blocked | Blocked |
| 20 | 29 | Remove one layer by the rail | Blocked | Blocked |
| 40 | 30 | Pierce the second layer | Miner | Blocked |
| 64 | 42 | Widen the gap | Miner and cart | Blocked |
| 79 | 43 | Repeat without a rebuild | Miner and cart | Blocked |
| 106 | 44 | Remove one side layer | Miner and cart | Blocked |
| 125, 225, 240 | 45 | Open, return, restart | Miner and cart | Miner and cart |
| 255 | 46 | Raise the rail opening | Miner and cart | Miner and cart |

The observer reaches Z = 116. Both queries return unavailable when
the required chunks are absent. On return, frames 225 and 240 have
identical JPEG bytes within each streamed recording. The streaming
process exits after frame 239. Its successor reloads tick 45 and makes
a fresh edit at tick 46. The all-resident control runs continuously.
Godot supplied the Mac seed at tick 27 and read the Rust checkpoint at
tick 45, then reproduced tick 46. Both phones generated their own
seed. All final slot pairs matched byte for byte.

The [reader](../../rust/riven-host/src/checkpoint.rs) selects the newest
valid slot. Tests cover a corrupt or truncated newest slot, refusal to
overwrite two invalid slots, unloaded edits and a change confined to a
neighbour's padding. The demo supports this fixed cut sequence and
axis-aligned sweeps. It omits free digging, rigid motion, water rendering
and power-loss guarantees. Camera and cart animation follow the replay.

## Timing

| Device | Redraw p95, all → stream | Slowest streaming crossing | Slowest streaming edit |
| --- | ---: | ---: | ---: |
| Mac M5 Pro, Metal offscreen | 18.30 → 18.21 ms | 0.72 ms | 7.51 ms |
| Galaxy A16, Vulkan | 16.95 → 17.19 ms | 4.13 ms | 8.99 ms |
| Galaxy S26 Ultra, Vulkan | 16.71 → 16.73 ms | 2.56 ms | 10.14 ms |

[One timed pass per mode and device](runs.csv) used 1.5 s of warmup,
60 Hz scheduling and 260 redraw intervals after ten frames. The timed
stream reopens the save in process. Crossing and edit times cover CPU
work through buffer submission, including synchronous saves on edits.
They exclude drawing, GPU completion and presentation. The Mac screen
was locked, so Metal drew to the 1280 × 720 texture without presenting.
The phones presented through Vulkan. These samples cannot establish a
display FPS gain. Recordings use separate runs and slow the flyover.

## Reproduce

From `rust/`, build the [native host](../../rust/riven-host/README.md).
Only the reference needs Godot with the release extension in `demo/bin`.
Use a fresh absolute output path. Omit the offscreen flag for a visible
Mac window.

```bash
OUT="$(mktemp -d)"
mkdir "$OUT/reference" "$OUT/Mac"
control="$PWD/scripts/physics/stream_control.gd"
godot --headless --path demo --script "$control" -- "$OUT/reference"
cp "$OUT/reference/seed.0" "$OUT/Mac/"
cd riven-host
cargo test --locked --release
cargo build --locked --release
for mode in resident-time mine-time resident mine-record mine-resume; do
    RIVEN_HOST_OFFSCREEN=1 target/release/riven-host "$mode" "$OUT/Mac"
done
bash android.sh
cd ..
godot --headless --path demo --script "$control" -- "$OUT/reference" "$OUT/Mac/stream/shift.0"
```

Set `A16` and `S26` to the respective adb selectors. Both test phones
must be unlocked and have the test package absent. The runner removes
its own installation after collecting the files. Pillow and FFmpeg are
only needed for the local comparison movie.

```bash
bash riven-host/capture_android.sh "$OUT/A16" "$A16" mine
bash riven-host/capture_android.sh "$OUT/S26" "$S26" mine
python3 scripts/physics/stream_report.py "$OUT" --save "$OUT/report" --movie "$OUT/three-devices.mp4"
```
