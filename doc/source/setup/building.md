# Building the extension

For a Rust application or server, follow [Use Rust without Godot](standalone.md).

The `voxel-gdext` crate integrates Rivenfjord with Godot 4.7+. If you already
have the add-on ZIP for your operating system and CPU, go straight to
[Loading in Godot](loading_in_godot.md).

For Godot 4.8, rebuild old add-ons with the current lockfile before
opening the project. If startup reports a missing `foldingRange` method,
check for an older copy of the native extension. The
[integration guide](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/INTEGRATION.md#opening-a-47-project-in-godot-48)
explains the binding change. The same build still targets the 4.7 API.

## Prerequisites

- Install Git, Python 3 and [rustup](https://rustup.rs/). Run Cargo from
  `rust/` so rustup reads `rust-toolchain.toml` and selects Rust 1.101.0.
- Install a native linker. Use GCC or Clang on Linux, MSVC Build Tools on
  Windows with the MSVC Rust toolchain, or Xcode Command Line Tools on macOS.
- Put `godot` on your `PATH` or set the `GODOT` environment variable to the
  editor executable. The packager needs the editor even for a headless build.

## Choose the build

- To [run the demos](../demos/index.md#run-from-source) on macOS or Linux,
  use `bash rust/demo/start.sh` from the repository root. Cargo checks
  the extension before each launch. No ZIP is required.
- To use the library in another Godot project, build the desktop add-on
  below. It contains the extension and scripts for the target platform.
- For a server without a renderer, start with the
  [terminal demo](../demos/server.md). That build omits the extension.

## Desktop builds

Clone the [repository](https://github.com/sandsaber/Rivenfjord) and run the
packager on the machine that will run Godot.

```sh
git clone --branch master https://github.com/sandsaber/Rivenfjord.git
cd Rivenfjord/rust
python3 scripts/package-desktop.py
```

On Windows, use `py -3 scripts/package-desktop.py` if you use the Python
launcher. The script accepts Linux, Windows and macOS on x86_64 or arm64.
Keep the architecture of Python, the Rust host and Godot consistent.

The packager builds a release library, extracts the ZIP into a temporary
project and checks native class discovery, graph editor startup, terrain
paging, mesh upload and a voxel edit. On success it prints the archive path
under `rust/target/packages/`. [Install this ZIP](loading_in_godot.md) to
use the extension in your own project.

### Optional features

| What your project needs | Packager option | Cargo feature |
|---|---|---|
| Built-in generators and streams, LZ4 compression, ordinary GDScript calls | Default | Default |
| A generator or stream implemented in GDScript | `--script-callbacks` | `script-callbacks` |
| Worlds using Zstandard compression | `--zstd` | `zstd` |

You can combine both options. Script callbacks add synchronization to every
extension call. Zstandard requires a C compiler. Use the same feature set for
development and export.

```sh
python3 scripts/package-desktop.py --script-callbacks --zstd
```

### Library only

For a [manual installation](loading_in_godot.md#manual-installation), run
one of these commands from `rust/`.

```sh
cargo build --locked -p voxel-gdext --release
cargo build --locked -p voxel-gdext --release --features script-callbacks,zstd
```

| Platform | Default workspace output |
|---|---|
| Linux | `target/release/libvoxel_gdext.so` |
| Windows | `target/release/voxel_gdext.dll` |
| macOS | `target/release/libvoxel_gdext.dylib` |

Omit `--release` for a development build under `target/debug/`. Use the
optimized release build for gameplay, benchmarks and distribution.

## Mobile builds

Android needs the NDK to link the extension. The repository includes a
helper for arm64 and x86_64. iOS requires a macOS host and Xcode. See the
[integration guide](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/INTEGRATION.md#mobile-builds)
for the commands, toolchain details and limits of the mobile checks.

## Verifying the build

Run the Rust tests and static checks from `rust/`.

```sh
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt --check
```

On Linux or macOS, the Bash smoke driver also builds the extension and
runs the bundled Godot scenes. The second command exercises both optional
features, including the script generator and stream.

```sh
./voxel-gdext/smoke_test/run_smoke_test.sh
./voxel-gdext/smoke_test/run_smoke_test.sh --script-callbacks --zstd
```
