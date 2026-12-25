# D4 · Free digging in the Rust mine

The [free dig mode](../../rust/riven-host/README.md#free-dig) casts
a ray from the camera through the centre of the screen. A player can
cut a single voxel or use a 3 × 3 × 3 brush. It reaches 16 cells
(6.4 m). The first solid stops the ray, including the protected floor.
Crossing into an unloaded chunk stops it too.

![The next layer is visible through a one-cell opening](../../doc/source/images/demos/dig.jpg)

## Results

All three devices selected the same cells and removed **164 voxels
in 12 hits**. A thirteenth input passed through the opening, changed
no cells and wrote no save. The two final save slots matched byte for
byte across devices and runs.

| Device | Edit median | Save median | Total median | Slowest hit |
| --- | ---: | ---: | ---: | ---: |
| Mac M5 Pro, Metal | 0.33 ms | 5.53 ms | 5.86 ms | 9.74 ms |
| Galaxy A16, Vulkan | 1.36 ms | 3.81 ms | 5.24 ms | 6.36 ms |
| Galaxy S26 Ultra, Vulkan | 1.28 ms | 4.25 ms | 5.66 ms | 6.66 ms |

The [samples](strokes.csv) come from one timed pass on each device.
Exclude the miss and take each median separately. Edit time covers the
ray, brush, one simulation tick, meshing and collision. Saving includes
the snapshot, encoding, file sync and rename. Both run on the main thread.
The timer stops before GPU upload and presentation. These short runs
measure the cost of a hit, not sustained FPS or storage throughput.

## Replay and checks

The [driver](../../rust/riven-host/src/aim.rs) replays camera poses
and uses the same picking and editing functions as live input. The
[checker](../../rust/scripts/physics/aim_report.py) verifies the first
solid, removed count, dirty masks, simulation ticks and save timing.
The movie uses separate 1280 × 720 recordings aligned by frame.

| Frames | Expected result |
| --- | --- |
| 16, 27, 32 | Hit Z = 31, then Z = 32 on the same line. A third cast through the gap misses. |
| 40–62 | Widen the opening. The miner fits at frame 51 and the cart at 62. |
| 81, 90 | Cut ordinary rock twice along one ray. The second brush spans X = 16. |
| 121–151 | Open the side gallery. The two clearance tests pass at frames 141 and 151. |
| 189, 225 | All four edited chunks leave the active set. Return and recover the same geometry. |
| 240, 255 | A new recording process reads tick 38, then cuts above the opening at tick 39. |

At 16 checkpoints per device the padded cells and ordered triangles
of chunks 2, 4 and 5, all 17 world records and both clearance probes
in both galleries matched. Frames 225 and 240 were byte-identical
within each recording. The timed pass reloads in process. Separate
adb touch tests on both phones cut a single voxel, restarted, cut
the second layer and checked that a swipe left both saves untouched.

The host test compares the streamed replay with all 16 chunks resident
and continues through tick 49. The [core tests](../../rust/voxel-core/tests/mine_aim.rs)
cover missing neighbours, range limits, negative rays, repeat hits and
rock records. The previous D3 Mac replay retained identical meshes,
probes and world records. After the shader change 163 of 270 JPEG files
differed, with a maximum per-frame mean absolute channel difference
below 0.00043 on a 0–255 scale.

## Save scope

The [core mine](../../rust/voxel-core/src/destruction/mine.rs) keeps
the scripted brush restricted to gates and supports. Free digging
also accepts rock. Pages with rock edits use `RMP2`. Other pages
keep `RMP1` and the common header still binds all pages to one tick.
Older builds cannot read the new rock records. Use the separate
`dig` folder. Each accepted stroke writes the alternate slot and
the reader selects the newest valid one. Camera pose, rails, decorative
timbers and crystals stay outside the editable field. The host checks
clearance with fixed sweeps and renders no rigid collapse or water.

## Reproduce

From `rust/`, follow the [build guide](../../rust/riven-host/README.md)
and set `A16` and `S26` to the adb selectors of unlocked test devices.
Start with the test package absent. The runner uninstalls its own APK.

```bash
OUT="$(mktemp -d)"
cargo test --locked -p voxel-core --test mine_aim --test mine_updates --test streamed_mine
cd riven-host
cargo test --release --locked
cargo build --release --locked
for mode in dig-time dig-record dig-resume; do
    target/release/riven-host "$mode" "$OUT/Mac"
done
bash android.sh
bash capture_android.sh "$OUT/A16" "$A16" dig
bash capture_android.sh "$OUT/S26" "$S26" dig
cd ..
python3 scripts/physics/aim_report.py "$OUT" --save "$OUT/report" --movie "$OUT/three-devices.mp4"
```

Omit `--movie` to skip Pillow and FFmpeg. Keep the recordings local.
