# D7 · Flooding and roof recovery in Free Dig

The [Rust host](../../rust/riven-host/README.md#flood-the-mine) now
draws the mine's hydraulic surface. The camera opens a reservoir, cuts
through the rail wall, removes two posts and diverts water into the side
gallery. The roof falls while water is moving. A new process restores
both on the same tick.

![Water under the falling span at tick 299](../../doc/source/images/demos/free-flood.jpg)

## Where the water went

The closed mine held **53.76 m³** throughout the test. A separate
[core experiment](../../rust/voxel-core/tests/streamed_mine.rs) repeated
the same strokes and skipped only the last support cut in the control.
The side opening was the same in both runs. At tick 873 the collapse
left 2.37 m³ more water in the side gallery and 5.49 m³ less downstream.

| Region | Last post intact | Fallen span |
| --- | ---: | ---: |
| Lake | 12.997 m³ | 13.712 m³ |
| Approach to the span | 20.171 m³ | 22.569 m³ |
| Main gallery past the span | 13.153 m³ | 7.667 m³ |
| Side gallery | 7.439 m³ | 9.812 m³ |

These are regional volumes at one instant. The test measures the
combined effect of removing the last support and dropping the roof.
The [grid solver](../../rust/voxel-core/src/destruction/flood.rs) uses
one water level per XZ cell. The existing rubble model leaves 8% of the
submerged face open below the crest. Water above it can pass freely.
Only openings at bed level change hydraulic connectivity. The demo has
no stacked pools, airborne spray or floating bodies.

## Recovery and comparison

The [trace](trace.csv) partitions the 32 × 128 grid into the lake
(Z < 15), the side gallery (remaining X ≥ 16) and the main gallery
split at Z = 48. All volumes are in millilitres. The simulation runs
at 30 Hz. The camera replay samples one to four steps per frame after
the breach and holds the restart pose for comparison.

| Frame | Tick | Check |
| ---: | ---: | --- |
| 16 | 28 | The wide brush opens the reservoir at Z = 16. |
| 71 | 138 | The rail opening reaches the floor. |
| 144 | 284 | The last post broke on tick 283. The roof is moving. |
| 159, 160 | 299 | Save and restart at a lower-face height of 1.805 m. |
| 169 | 308 | The span lands. Flow continues through the rubble. |
| 194 | 405 | The first side cut reaches the bed. Water enters the bypass. |
| 252–261 | 637–673 | The span is outside the loaded chunks. The side volume rises. |
| 311 | 873 | The camera returns to the flooded, blocked track. |

The resident control kept all 16 chunks throughout. The streamed host
kept four to six and exited after confirming tick 299. On Mac M5 Pro,
Galaxy A16 and Galaxy S26 Ultra, the [checker](../../rust/scripts/physics/free_flood_report.py)
matched all 312 serialized world states per recording to the Mac
resident reference. Surface checksums include elevation, depth and two
face velocities. The frame before restart and the first frame after it
had identical JPEG bytes within each recording. The following tick
changed the surface.

The reader used to leave the surface blank until the next simulation
step. It now projects the saved volumes and velocities directly.
The core test compares every surface component before taking a step
after reload at ticks 299, 308 and 589. Separate live tests on both
phones used one tap, a force-stop and a relaunch. The newest saved tick
advanced from 88 to 148 on both, with 11,927,742 then 20,835,289 ml
outside the reservoir.

## Update cost

| Device | Resident median | Streamed median | Streamed p95 | In-process reload update |
| --- | ---: | ---: | ---: | ---: |
| Mac M5 Pro, Metal | 0.157 ms | 0.211 ms | 0.439 ms | 12.07 ms |
| Galaxy A16, Vulkan | 0.720 ms | 0.885 ms | 2.270 ms | 25.23 ms |
| Galaxy S26 Ultra, Vulkan | 0.528 ms | 0.602 ms | 1.591 ms | 13.66 ms |

[One timed pass per mode](runs.csv) used 295 host updates from the
breach onward, excluding the held reload frame. Each update includes
the scheduled physics steps, chunk work, save submission and the
64 KiB surface upload when the tick changes. It excludes drawing,
GPU completion and background write completion. The last column times
frame 160 separately, including the writer drain and rebuilding the
working set. The process restart in the recordings has no startup
timing claim. All three devices presented the scene in a window.
The movie uses separate captures and slows selected events.

## Reproduce

From `rust/`, follow the [build guide](../../rust/riven-host/README.md).
Use a fresh output directory and set `A16` and `S26` to unlocked test
devices without the test package installed.

```bash
OUT="$(mktemp -d)"
cargo test --locked -p voxel-core --test streamed_mine flood_keeps -- --nocapture
cd riven-host
cargo test --locked --release
cargo build --locked --release
for mode in flood-full-time flood-time flood-control flood-record flood-resume; do
    target/release/riven-host "$mode" "$OUT/Mac"
done
bash android.sh
bash capture_android.sh "$OUT/A16" "$A16" flood
bash capture_android.sh "$OUT/S26" "$S26" flood
cd ..
python3 scripts/physics/free_flood_report.py "$OUT" --save "$OUT/report" --movie "$OUT/three-devices.mp4"
```

Omit `--movie` to skip Pillow and FFmpeg. Keep captures and APKs local.
