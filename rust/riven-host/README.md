# Haulage 04 · Independent Rust host

This application opens one saved rail wall, meshes it through
`voxel-core`, draws the gallery with wgpu and tests a straight cart
sweep. It has its own Cargo workspace, window, GPU resources, input
and save files. Building and running the application requires no Godot
installation, GDExtension or Jolt library.

![Cart passing through the edited gallery](../../doc/source/images/demos/standalone.jpg)

## Desktop

From `rust/riven-host/` on a Mac with Rust and Xcode command line tools,
run the following commands. Cargo uses the toolchain pinned in `rust/`.

```sh
cargo test --release --locked
cargo run --release --locked
```

Press **Space** or click to advance one edit. The sequence changes one
stone, cuts the front layer, opens the back, repeats the same cut,
then replaces one cell after the cart clears the wall. The next press
restores the intact demo. **R** reloads the save. **Esc** exits.

The first run seeds `.d1/play/wall.rv` and opens it through the same
reader used for subsequent launches. To keep a separate copy use
`cargo run --release --locked -- play /path/to/another/folder`.
The frame buffer is 1280 × 720, fitted to the window. The host requests
FIFO presentation and schedules draws at 60 Hz. Keep the window visible
while recording. The [D1 report](../../research/d1-host/README.md)
explains offscreen capture and the comparison with Godot.

## Android arm64

Install a JDK, Rust's `aarch64-linux-android` target, the Android 36
platform, SDK Build Tools 36.1.0, NDK 30.0.16248370 and `zip`.
Point `ANDROID_HOME` at the SDK. Use `ANDROID_NDK_HOME` and
`BUILD_TOOLS` to override the NDK path and Build Tools version.

```sh
bash android.sh
adb -s "$DEVICE" install --no-streaming target/host.apk
adb -s "$DEVICE" shell am start -n org.rivenfjord.host/android.app.NativeActivity
```

Tap once per edit. Android stores the wall under the app's private
files directory. The APK contains a NativeActivity and an arm64 Rust
library. It is debuggable, uses an ephemeral development key and
requests no network access. Rebuilding generates a different key.
Removing the app deletes its private saves. Keep a test installation
separate from any save you want to preserve.

For automated capture, use an unlocked test device with the package
absent. `bash capture_android.sh "$OUT" "$DEVICE"` installs the test APK,
runs timing and recording in separate processes, restarts for the
last checkpoint, copies the results and uninstalls its own package.

## Code map

- [wall.rs](src/wall.rs) applies validated palette writes and builds
  matching geometry and collision from one voxel buffer. Each edit
  publishes the pair together. A repeated cut advances the event cursor
  without uploading a new mesh.
- [scene.rs](src/scene.rs) supplies the rail, cart, lighting fixtures and
  camera. Only the wall is editable. [gpu.rs](src/gpu.rs) keeps the
  scenery resident, replaces the wall buffer on edits and reads pixels
  back only for recording.
- [lib.rs](src/lib.rs) owns the window lifecycle, interaction and
  replay schedule. The cart follows a scripted path once clearance
  succeeds. The test checks a nonrotating box moving along Z against
  the rectangles emitted by the cube mesher. Arbitrary triangles and
  rigid-body contacts would need a different collision implementation.

The file contains `RFW1`, a one-byte edit cursor, a voxel-core serialized
block and a little-endian CRC32 covering the preceding bytes. The writer
syncs a temporary file before renaming it. The reader limits input to
64 KiB, checks the dimensions, padding and palette, then rebuilds geometry.
This checkpoint covers the field and the cursor. Cart motion, renderer
state, general terrain paging and power-loss recovery are outside D1.
