# Independent Rust host

Choose Free Dig for camera-directed edits, Deep Shift for preset cuts
or Haulage 04 for a single wall.
The application reads a saved world, meshes it through
`voxel-core`, draws the gallery with wgpu and tests a straight cart
sweep. It has its own Cargo workspace, window, GPU resources, input
and save files. Building and running the application requires no Godot
installation, GDExtension or Jolt library.

![Cart passing through the edited gallery](../../doc/source/images/demos/standalone.jpg)

## Free dig

From `rust/riven-host/` on macOS, run `cargo run --locked --release -- dig`.
Drag to aim and release to stop turning. The centre sight turns green
over a diggable voxel within 6.4 m. Click or press **Space** for a
3 × 3 × 3 brush. Right-click for a single cell. Move with **WASD**.
The bar below the sight is amber while saving, green when the current
edit is confirmed and red on a write error. Wait for green before
force-stopping the app. A miss leaves both slots unchanged.

**R** reloads and returns to the starting view. **Esc** exits.
Both wait for the latest save and retry a failed write once. If that
fails, the world stays open. Check free space and write permissions,
then try again. Use `dig-sync` to open the same folder with synchronous
saves. Close the first instance before switching modes.

Use `cargo run --locked --release -- dig "$(mktemp -d)"` to start fresh
without touching `.d1/dig/`. Keep its saves separate from the scripted
mine. The [D4 report](../../research/d4-aim/README.md) covers rock
records and streaming. The [D5 comparison](../../research/d5-saves/README.md)
measures main-thread cost and background completion separately.

## Two gaps

From `rust/riven-host/`, start by the two posts.

```bash
WORLD="$(mktemp -d)"
cargo run --locked --release -- twin "$WORLD"
```

Cut both posts at knee height and breach the lake behind them.
Back through the first gap. Open its sides at rail level and follow
the beams to the bearings under the roof. Where you strike matters.
The [D10 comparison](../../research/d10-twin/README.md) shifts one
cut by a single cell and records two different outcomes. The replay
uses `twin-record` and `twin-resume`. Interactive saves stay in
`twin-play`.

When you press **R**, the host finishes outstanding writes and reads
the newest valid slot. It reuses a mesh and its collision only if the
entire padded page matches. Water and motion come from the save.
Closing and reopening the application starts with empty render caches.

## Broken supports

From `rust/riven-host/`, start with the sight on the left post.

```bash
WORLD="$(mktemp -d)"
cargo run --locked --release -- drift "$WORLD"
```

Press **Space** once, then aim at the other post at the same height
and strike again. The two beams drop onto the rails. Open the lower
part of the lake wall behind them, a little left of centre. Widen
the breach towards the centre and step back through the narrow gap.
Watch the beams float up and turn against the walls. Cut both sides
of the gap at track level to free them.

Use **R** to reload. This scene keeps its own `drift-play` folder.
Use the same `WORLD` to continue after exit. The [D9 comparison](../../research/d9-drift/README.md)
restarts the process during contact and follows the same beams
through a wider opening in a separate run.

## Timber jam

Start in a prepared rail chute with a grille and four loose beams.

```bash
WORLD="$(mktemp -d)"
cargo run --locked --release -- jam "$WORLD"
```

Press **Space** to breach the reservoir, then aim about two cells
to the right at the same height and strike again. Water pushes the
beams against the grille. Back up along the track to follow them
when the pins break. **R** reloads the latest state. Run the same
command with the same `WORLD` to continue after exit.

This mode keeps a separate `jam-play` folder. Contact changes and
release queue saves in addition to the regular water checkpoints.
The [D8 comparison](../../research/d8-timber/README.md) restarts
during the jam and repeats the experiment with fixed pins.

## Flood the mine

From `rust/riven-host/`, start by the reservoir with a fresh save.

```bash
WORLD="$(mktemp -d)"
cargo run --locked --release -- flood "$WORLD"
```

Press **Space** once to breach the wall at floor level. Turn around,
walk through the opening behind you and cut the next rail wall down
to the floor. Follow the tracks to the timber posts. Break both, then
open the side wall near the junction to divert the water. Use **R**
to reload. Reuse `"$WORLD"` to open the same mine on the next launch.
The `flood`, `roof` and `dig` starting views share a save folder.

Water keeps moving at 30 Hz after the breach, including outside the
loaded area. Water-only updates queue a save every simulated second.
The green bar confirms the last submitted generation. An abrupt stop
can lose more recent flow. Normal exit and reload save the latest state.
The [D7 report](../../research/d7-flood/README.md) covers the comparison.

## Falling roofs

Run `cargo run --locked --release -- roof "$(mktemp -d)"` from
`rust/riven-host/` for an intact pair of supports. Drag to aim at the
middle of a timber post and use the wide brush. Break the second post
to release the roof. Turn around and follow the track to the other span.
Press **R** during a fall to reload the latest save.

The `roof` shortcut changes the starting view. It shares the `dig` save
under the selected folder. Use the same folder to return to a saved
mine. A fallen span blocks movement and the aiming ray. The camera
moves clear if caught underneath it. The [D6 report](../../research/d6-roofs/README.md)
covers the 30 Hz simulation, offscreen landing and process restart.

## Deep Shift

From `rust/riven-host/` on macOS, run `cargo run --locked --release -- mine`.
Use **W/S** or **Up/Down** to move four cells along the track. Press
**Space** or click for the next preset cut. The view returns to the
work face. The narrow rail opening admits a miner. Widen it for the
cart, repeat the cut, then open the side tunnel. Leave the area and
come back. Press **R** to reopen the world or **Esc** to exit.

The host alternates between `.d1/mine/shift.0` and `shift.1` and
rebuilds the view from the newest valid save. To start over without
losing the previous mine, run `cargo run --locked --release -- mine "$(mktemp -d)"`.
Only the D2 route at ticks 27–46 is supported. Use a separate test folder.

The default `mine` mode prepares the next two chunks in the direction
of travel. Use `mine-sync` to disable prefetch and reopen the same save.
Both modes build a missing chunk immediately if the player reaches it
before the worker finishes. The [D3 comparison](../../research/d3-prefetch/README.md)
measures the cost of both modes, including extra GPU buffers.

[stream.rs](src/stream.rs) loads dense pages, builds matching render and
collision data and checks two fixed sweeps per tunnel. [checkpoint.rs](src/checkpoint.rs)
reads and writes the Deep Shift record layout. The [D2 comparison](../../research/d2-stream/README.md)
checks both against an all-resident route and a Godot reference.

## Haulage 04 on desktop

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
while recording. Set `RIVEN_HOST_OFFSCREEN=1` for a hidden automated
run without display presentation. The [D1 report](../../research/d1-host/README.md)
explains offscreen capture and the comparison with Godot.

## Android arm64

Install a JDK, Rust's `aarch64-linux-android` target, the Android 36
platform, SDK Build Tools 36.1.0, NDK 30.0.16248370 and `zip`.
Point `ANDROID_HOME` at the SDK. Use `ANDROID_NDK_HOME` and
`BUILD_TOOLS` to override the NDK path and Build Tools version.

```sh
bash android.sh
adb -s "$DEVICE" install --no-streaming target/host.apk
```

The default mode opens Haulage 04. Tap once per edit. To select Free Dig,
run these commands after installation and before launching the activity.

```sh
adb -s "$DEVICE" shell run-as org.rivenfjord.host mkdir -p files
adb -s "$DEVICE" shell "run-as org.rivenfjord.host sh -c 'echo dig > files/mode'"
```

Launch the selected scene.

```sh
adb -s "$DEVICE" shell am start -n org.rivenfjord.host/android.app.NativeActivity
```

Use `roof` in place of `dig` to start near the timber posts or `flood`
to face the reservoir. Select `jam` for the grille, `drift` for the frame or `twin` for two gaps.
In Free Dig, drag to aim. Tap the middle to dig and the upper quarter
of the middle area for a single cell. Tap the outer 18% on the left
to step back or on the right to move forward.

Use `mine` in place of `dig` for Deep Shift. In Deep Shift, tap the left
or right quarter to travel one band. Tap the middle to
advance the cut. Use `play` instead of `mine` to select the wall again.
Android stores the world under the app's private
files directory. The APK contains a NativeActivity and an arm64 Rust
library. It is debuggable, uses an ephemeral development key and
requests no network access. Rebuilding generates a different key.
Removing the app deletes its private saves. Keep a test installation
separate from any save you want to preserve.

For automated capture, use an unlocked test device with the package
absent. `bash capture_android.sh "$OUT" "$DEVICE"` installs the test APK,
runs timing and recording in separate processes, restarts for the
last checkpoint, copies the results and uninstalls its own package.

Append `mine` to the capture command for D2, `dig` for D4, `jam` for D8,
`drift` for D9, `twin` for D10 or `retry` for E2.

## Repeated cuts

Run `retry-control`, `retry-record` and `retry-resume` in order with the
same fresh output directory. The control keeps all pages loaded. The
streamed run stops with one beam in flight. A new process reloads the
save and tries a stale hit and two duplicate cuts. The
[E2 checker](../../research/e2-retry/README.md) compares all world snapshots
and checks that the two beams retain their identities.

## Haulage 04 code map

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
