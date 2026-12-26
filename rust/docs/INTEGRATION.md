# Integrating Rivenfjord with Godot

For a standalone application or dedicated server, use
[`voxel-core` directly](HEADLESS.md). This guide covers the Godot 4.7+
integration through `voxel-gdext`. A game project needs a shared
library for its platform and a `.gdextension` descriptor. The desktop
packager creates both. Use the [manual route](#manual-installation) for
development builds or for a project that ships multiple architectures.

## Choose the project to open

To run the [demo scenes](../../doc/source/demos/index.md), use the source
launcher from the repository root. It installs the native library under
`rust/demo/bin`. For a separate game, the desktop package uses the
`addons/` layout described below. Keep one extension descriptor per
project to avoid registering classes twice.

## Opening a 4.7 project in Godot 4.8

Replace the native library before opening a project that still uses
godot-rust 0.5.4. The older extension can log a missing
`GDScriptTextDocument::foldingRange` binding during startup even when
the game scene runs and exits successfully. Rivenfjord keeps the 4.7
GDExtension API target and uses [godot-rust 0.5.6](https://github.com/godot-rust/gdext/blob/v0.5.6/godot-codegen/src/special_cases/special_cases.rs#L80-L83),
which skips the three editor methods removed in Godot 4.8. Rebuild with
the checked-in lockfile. Preserve the existing script-callback and codec
options. This change requires no conversion of voxel resources or saves.

## Desktop quick start

Install Git, [rustup](https://rustup.rs/), Python 3, a native linker and the
Godot editor. Use GCC or Clang on Linux, MSVC Build Tools with the Windows
MSVC Rust toolchain, or Xcode Command Line Tools on macOS. Put the editor
on `PATH` as `godot` or set `GODOT` to the executable path.

From a new checkout, run the following commands. For an existing checkout,
start at `rust/` and run the Python command only. All later build commands
assume this working directory. It selects the [pinned Rust toolchain](../rust-toolchain.toml).

```sh
git clone --branch master https://github.com/sandsaber/Rivenfjord.git
cd Rivenfjord/rust
python3 scripts/package-desktop.py
```

On Windows, the Python launcher can run
`py -3 scripts/package-desktop.py`. The [packager](../scripts/package-desktop.py)
uses the local OS and CPU architecture for the descriptor. Use matching
Python, Rust and Godot architectures. The script accepts Linux, Windows
and macOS on x86_64 or arm64.

1. Find the ZIP at the path printed by the packager, for example
   `target/packages/voxel-linux-x86_64.zip`. The separate
   [Rivenfjord demo](../demo/README.md) archive contains a full project.
2. Close the editor. Extract the add-on ZIP directly beside your project's
   `project.godot`. Check that `addons/voxel/voxel_gdext.gdextension`, the
   library, `CREDITS.md`, `LICENSE.md` and `THIRD_PARTY.txt` share one
   directory.
3. Open the project in Godot and wait for the filesystem scan. Search
   **Add Child Node** for `VoxelTerrain`.
4. Follow the [terrain quickstart](../../doc/source/terrain_setup.md#minimal-setup-in-gdscript)
   to create a scene with a viewer, camera and light.
5. For visual graph editing, enable **VoxelGraphEditor** under **Project →
   Project Settings → Plugins**. The ZIP includes `addons/voxel_graph_editor/`.
   The native terrain classes also work without that plugin.

For [destructible meshes](../../doc/source/fracture.md), keep the
`addons/rivenfjord/` directory next to `addons/voxel/`. The scripts use the
native extension without an editor plugin. See the [file layout and upgrade
notes](#destruction-add-on-and-save-migration) before updating a game.

Before writing the final ZIP, the packager extracts it into a temporary
project. It checks editor discovery, graph plugin initialization, class
registration and the expected presence or absence of script callbacks.
A separate game process must upload a terrain mesh and edit a voxel.
Another creates a destructible wall, verifies collision through a cut,
restores a JSON snapshot and repairs the wall.

The [editor fixture](../voxel-gdext/tests/editor_bake/) also exercises
the **Bake source grid** button in the Inspector, saves a `.res` from the
result and closes the edited scene. A fresh game process reopens the scene
under a rotation, checks the sample count and casts a ray through a new
opening. The test plugin stays in the temporary project.

### Optional features

The default build includes ordinary GDScript access to built-in generators
and streams. LZ4 is the default stream compression format.

| Packager flag | Cargo feature | When to enable it |
|---|---|---|
| `--script-callbacks` | `script-callbacks` | You extend `VoxelGeneratorScript` or `VoxelStreamScript` in GDScript. |
| `--zstd` | `zstd` | You read or write Zstandard-compressed worlds. The build needs a C compiler. |

You can enable both features in one archive.

```sh
python3 scripts/package-desktop.py --script-callbacks --zstd
```

Script callbacks run on paging workers. This enables gdext's
`experimental-threads` feature, adding synchronization to every call into
the extension. Prefer bulk buffer operations for scripted generators.
Use the same features in the editor and every export. All ZIP variants
install to the same paths.

### First headless import

Run these commands from the **Godot project directory**. Letting the
editor initialize before `--import` avoids a first-exit crash observed
with Godot 4.7.2 on Arch Linux. If you use a custom editor path, substitute
it for `godot` in commands that invoke the editor directly.

```sh
godot --headless --editor --quit-after 60
godot --headless --import
```

## Manual installation

### Build the shared library

From `rust/`, select one of the following builds.

```sh
cargo build --locked -p voxel-gdext
cargo build --locked -p voxel-gdext --release
cargo build --locked -p voxel-gdext --release --features script-callbacks,zstd
```

Use the development build in `target/debug/` for debugging. Use release
for gameplay, performance measurements and distribution. The
[release profile](../Cargo.toml) sets optimization level 3, fat LTO,
one codegen unit and panic unwinding.

On Linux the release build prints one warning, from rustc itself:

```text
warning: __cxa_thread_atexit_impl changed binding to STB_WEAK
```

It is expected and benign, and it is not a reason to add linker flags: the
linker has no part in it. godot-ffi 0.5.6 defines that symbol inside the
extension without exporting it, a `global_asm!` trampoline from its
`register_hot_reload_workaround!`. Godot loads an extension with
`RTLD_DEEPBIND`, so a library the extension depends on would otherwise
call the extension's definition of the symbol, and glibc would keep the
extension mapped as long as that library is. The fat LTO of the release
profile brings the definition into one module with the weak declaration of
Rust's standard library, and rustc's assembler, which writes the object
code of that module, reports that the symbol ends with the weak binding.
The library keeps the symbol local and hidden —
`readelf -sW target/release/libvoxel_gdext.so | grep cxa_thread_atexit`
shows `LOCAL HIDDEN` — and in a release build the trampoline forwards to
glibc's function through `dlsym(RTLD_NEXT)`, so thread destruction works
as before. A real link problem is a failing build whose output has
`undefined reference` or `multiple definition` errors, not this one line
beside a finished build.

| Host | Release artifact | Example Godot feature tags |
|---|---|---|
| Linux x86_64 | `target/release/libvoxel_gdext.so` | `linux.x86_64` |
| Windows x86_64 | `target/release/voxel_gdext.dll` | `windows.x86_64` |
| macOS Apple Silicon | `target/release/libvoxel_gdext.dylib` | `macos.arm64` |

An explicit Cargo target adds the target triple before the profile
directory. For a universal macOS library, build both slices on a Mac
and use `lipo`. Use the same feature flags in each build.

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo build --locked -p voxel-gdext --release --target aarch64-apple-darwin
cargo build --locked -p voxel-gdext --release --target x86_64-apple-darwin
lipo -create target/aarch64-apple-darwin/release/libvoxel_gdext.dylib \
    target/x86_64-apple-darwin/release/libvoxel_gdext.dylib \
    -output target/libvoxel_gdext.dylib
```

### Put the library and descriptor in the project

For a Linux x86_64 release, substitute the actual Godot project directory
and run the following commands from `rust/`. For a different platform,
copy the corresponding artifact from the table.

```sh
project="/path/to/your/project"
mkdir -p "$project/addons/voxel"
cp target/release/libvoxel_gdext.so "$project/addons/voxel/"
```

Save this descriptor as `addons/voxel/voxel_gdext.gdextension` inside the
project. Keep one matching entry per shipped binary. For a universal macOS
library, use `macos` as the key. If multiple builds share the same filename,
put them in separate architecture directories and adjust the paths.

```ini
[configuration]
entry_symbol = "gdext_rust_init"
compatibility_minimum = "4.7"
reloadable = false

[libraries]
linux.x86_64 = "res://addons/voxel/libvoxel_gdext.so"
windows.x86_64 = "res://addons/voxel/voxel_gdext.dll"
macos.arm64 = "res://addons/voxel/libvoxel_gdext.dylib"
```

The `#[gdextension]` implementation in [`lib.rs`](../voxel-gdext/src/lib.rs)
provides the `gdext_rust_init` entry point. Every `res://` path starts
beside `project.godot`. The [template](../voxel-gdext/voxel_gdext.gdextension.in)
uses example paths under `res://rust/target/`. If you use it, remove
`.in` and replace those paths with the actual locations inside the project.

Open the project or perform the [headless import](#first-headless-import).
Run the [class registration check](../../doc/source/setup/loading_in_godot.md#quick-sanity-check)
before debugging a scene.

## Destruction add-on and save migration

The desktop ZIP includes the scripts below. For a manual installation copy
the entire [demo add-on directory](../demo/addons/rivenfjord/) to
`res://addons/rivenfjord/`. Keep its filenames together with their relative
paths. A project with the packaged descriptor should have this layout.

```text
project.godot
addons/
  voxel/
    voxel_gdext.gdextension
    libvoxel_gdext.so           # Linux example, use the matching host binary
  rivenfjord/
    fracture.gd                 # Inspector component and public actor methods
    fracture_tiles.gd           # Static visuals and collision
    fracture_effects.gd         # Finishes, dust and chips
    fracture_template.gd        # Prepared grid resource
    fracture_compute.gd         # Optional device baking with CPU fallback
    debris.gd                   # Pool of moving pieces
    debris_body.gd              # Rigid bodies, convex and compound collision
    debris_assembly.gd          # Connected pieces and surviving joints
    debris_state.gd             # Saved body validation and reconstruction
    destructible.gd             # Original colour-grid component
    mesh_stamp.gd               # Original mesh baker
```

Close the editor before replacing the native library. Update the scripts
and library from the same revision and keep a single descriptor for the
extension. The demo's `voxel.gdextension` points into its own `bin/`
directory. A game using the desktop ZIP already has its own descriptor.
After restarting the editor, check `ClassDB.class_exists("RivenVolume")`.
The default build includes this class. Neither optional Cargo feature is
required for the CPU destruction path. The current actor checks for
`rebuild_overload`, `section_stress`, `material_at` and `poll_wait` on `RivenVolume` at setup.
Coordinated actors also require `stage_publication`.

To use [physical impacts](../../doc/source/fracture.md#knock-material-loose),
assign `debris_pool` and a stable `debris_source_id` to the actor. Remove
any existing `fragments_ready` callback that sends the same parts to
`spawn()`. For a brush-only game the manual signal route remains available.
The current add-on reads `RVD1` edits and writes `RVD2` with the
[material manifest and sparse state](MATERIALS.md#standalone-and-save-compatibility).
Back up existing saves before upgrading. An older reader cannot open
the new deltas. The optional boolean `impact_hull` in
version 1 body records defaults to false for older saves. `generation`
and `spent` default to zero and false. Existing pools have secondary
damage off until you assign a positive `chain_depth`. Use a stable,
distinct source ID per static actor. See the [contact and load guide](../../doc/source/fracture.md#chain-impacts-and-overload)
before enabling the feature in an existing scene.

Include `fracture_compute.gd` even when **Compute Bake** is off. The actor
uses its transform helper on every platform. Only an explicit compute bake
requests a local rendering device. See the [batch baking guide](COMPUTE_PROBE.md)
for hardware checks, limits, fallback behaviour and measurements. Ordinary
first-hit edits use the CPU worker path with the default settings.

| Existing data | How to load it |
|---|---|
| [Original colour-grid save](../../doc/source/destructible.md) | Keep the original mesh, pitch and tint. Pass its `cells` dictionary to `destructible.gd` through `build_from_mesh`. |
| Prepared `.res` with an `RVT1` grid | Assign it to `fracture.gd` as `prepared_resource`. Retain the source mesh for projection and identity checks. Re-bake for a new asset or grid definition. |
| Actor snapshot with an `RVD1` delta | Pass the snapshot to `setup(source, saved)` on a fresh actor. Restore the matching pitch, margin, scale and asset revision first. |
| Actor snapshot with an `RVD2` delta | Use the same setup and a matching material catalogue. Keep the pack with your world. A different definition for an existing ID fails validation. |
| Debris records (version 1) | Resolve each stable source ID to its prepared volume, material callback and collision layer. Restore the bodies after the actor jobs finish. |

Keep a backup before changing a world. Legacy palette cells and signed
distance samples have different origins and edit semantics. There is no
automatic conversion. Existing games can continue using the legacy script
and adopt `fracture.gd` for new assets. Keep the original reader and assets
available until a project-specific migration has been verified. Store
terrain records independently of object deltas.

Follow the [first-hit example](../../doc/source/fracture.md#cut-a-wall-on-the-first-hit)
and [checkpoint example](../../doc/source/fracture.md#save-a-wall-and-its-falling-pieces)
for a working scene. Run the [object checks](../../doc/source/fracture.md#measure-and-verify)
with the physics backend and export configuration you intend to ship.

## Mobile builds

### Android

The [Android helper](../scripts/android-build.sh) runs on Linux or macOS.
Install the NDK and set `ANDROID_NDK_HOME` to the directory containing
`toolchains/llvm`. The example assumes an Android SDK under `ANDROID_HOME`
and NDK r30. The helper uses API 21 by default. Override `ANDROID_API` if
your target requires a different API.

```sh
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/30.0.16248370"
rustup target add aarch64-linux-android x86_64-linux-android
./scripts/android-build.sh
./scripts/android-build.sh --target x86_64-linux-android
```

The helper builds the default extension features. It uses NDK Clang for
the Android sysroot and Rust's bundled `lld` for linking. This handles the
LLVM version mismatch between Rust 1.101.0 and NDK r29/r30. Add `--strip`
to strip the output library in place.

| ABI | Release artifact |
|---|---|
| arm64 | `target/aarch64-linux-android/release/libvoxel_gdext.so` |
| x86_64 | `target/x86_64-linux-android/release/libvoxel_gdext.so` |

Keep the desktop entry for the editor. If you copy each Android library
into the corresponding subdirectory, add these entries under `[libraries]`.

```ini
android.arm64 = "res://addons/voxel/android/arm64/libvoxel_gdext.so"
android.x86_64 = "res://addons/voxel/android/x86_64/libvoxel_gdext.so"
```

The cross-build checks the native artifact. Test the exported game on
each target ABI separately. The desktop smoke driver does not run an
Android device or emulator. The demo has an `Android` preset: the
[demo's README](../demo/README.md#run-on-android) has the export, and
[benchmark-android.py](../scripts/benchmark-android.py) runs the demo's
workloads on a device.

The helper also builds a test or a benchmark of the core as a binary for a
device, with the same linker:

```sh
ANDROID_API=24 ./scripts/android-build.sh --test noise_lanes_parity --strip
adb push target/aarch64-linux-android/release/noise_lanes_parity-aarch64 \
    voxel-core/tests/golden/fastnoise_lite_cpp.txt /data/local/tmp/
adb shell 'RV_GOLDEN_FILE=/data/local/tmp/fastnoise_lite_cpp.txt /data/local/tmp/noise_lanes_parity-aarch64'
```

The golden data of a test is not on a device; `noise_lanes_parity` takes
it from `RV_GOLDEN_FILE`. `--bench NAME` gives a criterion binary, which
runs with `--bench`. The [Android report](benchmarks/android-1/README.md)
has what these gave on a phone.

For the default pure Rust core alone,
`cargo build --locked -p voxel-core --target aarch64-linux-android` needs
only the Rust target. The resulting Rust library cannot load as a Godot
extension. A server links the core as a library of its own, with no Godot
in the process: see [HEADLESS.md](HEADLESS.md) for the dependency, the
threads, the saving, the one writer a world allows and a complete example.

### iOS

The following is a build starting point on macOS with Xcode. The binding
declares a `cdylib`. Packaging, embedding and signing it in a Godot iOS
export require a separate Xcode workflow. The repository's Linux checks
cover neither the iOS extension build nor the exported application.

```sh
rustup target add aarch64-apple-ios
cargo build --locked -p voxel-gdext --target aarch64-apple-ios --release
```

## Automated smoke tests

On Linux or macOS, run the [Bash driver](../voxel-gdext/smoke_test/run_smoke_test.sh)
from `rust/`. It builds the extension, copies the native library into the
smoke project and prepares the extension list for headless scene loading.
It assumes Cargo's default `rust/target/` directory.

```sh
./voxel-gdext/smoke_test/run_smoke_test.sh
./voxel-gdext/smoke_test/run_smoke_test.sh --script-callbacks --zstd
./voxel-gdext/smoke_test/run_smoke_test.sh --release --render
```

The default run checks that the two opt-in classes are absent and skips
their scene. The second command exercises both callbacks and the optional
codec. The driver also scans for Rust panics, GDScript errors, failed
shutdown and leaked instances. See the [scene guide](../voxel-gdext/README.md#scene-guide)
to select individual checks.

The `--render` option requires a display and Vulkan. It samples a 320 × 240
Forward+ viewport from five positions on both flat and wavy ground,
at mesh sizes 16 and 32, with both streaming systems. Each position must
show a fade followed by full coverage. The check is limited to those
views and makes no measurement of display FPS.

For Rust-level concurrency changes, see the [ThreadSanitizer instructions](../../AGENTS.md#test-categories).

### Comparing mesh sizes

Run the release driver first to put the optimized library in the smoke
project. Then run the [benchmark](../scripts/bench-mesh-grid.gd).

```sh
./voxel-gdext/smoke_test/run_smoke_test.sh --release
godot --headless --fixed-fps 120 --path voxel-gdext/smoke_test \
    --script "$PWD/scripts/bench-mesh-grid.gd"
```

The benchmark alternates 16³ and 32³ meshes on flat terrain with collisions
and a 64-voxel viewing distance. It measures wall time until all visible
ground meshes arrive and until a one-voxel edit replaces its mesh.
It reports medians over ten samples after two warm-ups. The fixed simulation
step removes frame pacing from the measurement.

## Troubleshooting and distribution

- **Library fails to load.** Check the first editor loader error. Verify
  the descriptor filename, entry point, Godot version, CPU architecture
  and library path. On Windows check runtime DLL dependencies.
- **Classes fail to parse.** Complete editor discovery first. Check for
  duplicate descriptors, a conflicting voxel module or a scene requiring
  script callbacks from a default build.
- **Terrain stays empty.** Put a `VoxelViewer` directly under the terrain
  and assign resources before the terrain enters the tree. Check
  [terrain diagnostics](../../doc/source/terrain_setup.md#diagnostics).
- **Before shipping.** Include a matching release library for each target,
  preserve the applicable license and dependency notices, and run each
  exported game outside the source checkout. Test edits and save/reload
  against a copy of your world.
