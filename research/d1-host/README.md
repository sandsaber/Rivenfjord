# D1 · A graphical voxel host without Godot

[Haulage 04](../../rust/riven-host/README.md) runs on the Rust voxel
core, winit and wgpu. It rendered a saved wall, cut through both layers,
updated collision and reopened the repaired wall in another process
on Mac M5 Pro, Galaxy A16 and Galaxy S26 Ultra. All 21 checkpoints
matched the Godot control on palette cells, ordered triangle positions
and cart clearance.

![The independent Rust renderer looking through the rail wall](../../doc/source/images/demos/standalone.jpg)

## Comparison

The [Godot driver](../../rust/demo/tools/host_control.gd) uses the
[4.1 rail wall](../../rust/demo/tools/journal_wall.gd) with Jolt. It
publishes the shallow cut immediately to expose the rear layer. The
original journal experiment deliberately withheld this update.
Both drivers use 20 cm cells, a 16 × 12 × 2 wall with one cell of
padding, the same camera path and a straight sweep along Z.

| State | Solid cells | Triangles | Exposed unit faces | Cart |
| --- | ---: | ---: | ---: | --- |
| Load | 384 | 992 | 496 | Blocked |
| Recolour | 384 | 992 | 496 | Blocked |
| Remove front layer | 348 | 1,016 | 508 | Blocked |
| Cut through | 328 | 956 | 478 | Clear |
| Repeat | 328 | 956 | 478 | Clear |
| Restore one cell | 329 | 968 | 484 | Blocked |
| Reopen | 329 | 968 | 484 | Blocked |

The [checker](../../rust/scripts/physics/host_report.py) compares all
1,008 palette bytes and the triangle positions from the Godot mesh
and collider with the Rust index stream. Both hosts use the same cube
mesher. To check for shared errors, it also enumerates visible faces
from the six neighbours of every solid cell. Each pair of mesh triangles
must share a rectangle diagonal. Expanding those rectangles must yield
the same faces, including multiplicity. See [all devices](states.csv).

A 0.78 × 0.98 × 0.30 m box travels 2.4 m along Z, starting at
(0, 0.5, −1.2) m. Rust intersects its swept volume with axis-aligned
wall rectangles. Godot tests the installed concave shape using Jolt.
The visible cart follows a scripted route. The result establishes
clearance for that query only. Lighting, surrounding geometry, material
shading and cart art differ by renderer.

The Rust capture process exits after frame 179. A new process reads
the saved voxel block and edit cursor, rebuilds the mesh and collider,
and draws frames 180–199. Godot restores its cell bytes in the same
process. Both controls agree with the state immediately after repair.
In a separate Android test, five taps advanced the saved cursor from
zero through five on both phones. After a force-stop and relaunch the
cursor was still five. The checkpoint omits the camera and moving cart. The capture schedule
positions them for the final view.

## Timing scope

| Device | Final Rust path | Median redraw interval | p95 |
| --- | --- | ---: | ---: |
| Mac M5 Pro | Metal, offscreen | 16.661 ms | 18.263 ms |
| Galaxy A16 | Vulkan, window | 16.666 ms | 16.924 ms |
| Galaxy S26 Ultra | Vulkan, window | 16.666 ms | 16.748 ms |

[Timing samples](timing.csv) cover one launch per device, a 1.5 s
warmup and 190 intervals after the first ten draws. The application
schedules a draw every 1/60 s and drops missed deadlines. The interval
includes application work, waiting and any intervening edits and writes.
The timed run reloads in process. Readback and JPEG encoding run only
in the separate recording. These intervals describe the application
loop. They cannot establish actual display FPS, GPU time or a performance
advantage over Godot.

An earlier Metal build presented the scene in a desktop window.
The Mac screen locked before the final wgpu 29 capture. We ran that
build with `RIVEN_HOST_OFFSCREEN=1` to render to the same 1280 × 720
colour texture, skipping swapchain acquisition and presentation.
Both phones presented the final build in a NativeActivity. Each of the
six recordings contains 200 frames. The comparison movie slows selected
events and aligns by edit frame.

## Reproduce

Run from `rust/` with the [desktop prerequisites](../../rust/riven-host/README.md).
The test output directory must be fresh. For unattended Mac capture,
set `RIVEN_HOST_OFFSCREEN=1` for the three Rust invocations only. The
window system still needs a desktop session. Leave it unset to test display.

```bash
OUT="$(mktemp -d)"
cd riven-host
cargo build --release --locked
for mode in time record resume; do
    target/release/riven-host "$mode" "$OUT/Mac"
done
cd ..
```

Only the reference needs Godot. Use a graphical session, Godot 4.8
on Mac and the 4.7.1 Android editor and templates for the reference APK.
Install the release extension in `demo/bin` first. The Android reference
also needs the arm64 extension under Cargo's release target directory.

```bash
python3 scripts/physics/host_control.py "$OUT/Mac" --film
python3 scripts/physics/host_control.py "$OUT/control.apk" --export --godot "$ANDROID_GODOT"
bash riven-host/android.sh
```

Set `DEVICE` to a test device selector and `LABEL` to A16 or S26. Run
once for each unlocked test phone. Start with both test packages absent.

```bash
adb -s "$DEVICE" install --no-streaming "$OUT/control.apk"
adb -s "$DEVICE" reverse --no-rebind tcp:42910 tcp:42910
python3 scripts/physics/host_control.py "$OUT/$LABEL" --device "$DEVICE" --film
adb -s "$DEVICE" reverse --remove tcp:42910
adb -s "$DEVICE" uninstall org.rivenfjord.hostcontrol
bash riven-host/capture_android.sh "$OUT/$LABEL" "$DEVICE"
```

Finally, run `python3 scripts/physics/host_report.py "$OUT" --save "$OUT/report" --movie "$OUT/three-devices.mp4"`
with Pillow and FFmpeg. Keep captures and APKs local. The
[next proposed test](../PLAN.md#next-goal) crosses a streamed page
boundary and checks smaller and larger clearance probes after reentry.
