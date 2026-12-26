# Contributing to Rivenfjord

For your first patch, see [how to contribute](https://github.com/sandsaber/Rivenfjord/blob/master/CONTRIBUTING.md)
for branch setup and pull request guidance. This page covers local development
and verification.

Start with the [architecture](concepts/architecture.md) and
[feature matrix](status.md). The repository's
[development guide](https://github.com/sandsaber/Rivenfjord/blob/master/AGENTS.md)
covers the build, threading rules and Godot-specific conventions.

## Choose the right layer

- Put algorithms, storage, paging and hot paths in `voxel-core`. Keep the
  default build independent of Godot. Keep production code safe Rust.
- Use `voxel-gdext` for Godot type conversion, resource lifetimes and scene
  integration. Validate inputs before passing them to the core. Return a
  result or a documented default on invalid input. Keep panics inside Rust.
- Register canonical Godot class names with `#[class(rename = …)]`. Rust
  wrappers keep their `GD` suffix internally. The canonical
  `ZN_FastNoiseLite` and `ZN_SpotNoise` names avoid builtin conflicts.
  `ZN_Curve` is a separate Rivenfjord helper.
- Add a test next to the behaviour it covers. Keep GDScript smoke scenes
  in `rust/voxel-gdext/smoke_test/` and register them in the driver.
  Update the compatibility manifest when a class gains coverage.

## Check a change

Run Cargo in `rust/` for the pinned toolchain.

```sh
cd rust
cargo fmt -p voxel-core -p voxel-gdext -p voxel-rapier -p riven-crowd -p tsan --check
cargo fmt --manifest-path standalone-world/Cargo.toml --check
cargo test --locked --manifest-path standalone-world/Cargo.toml
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace --all-features
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
```

Run `scripts/verify.sh` for the full gate, including the independent host
and Jolt packages. On macOS put Python 3.14 on PATH for the process tests
that use `os.waitid`. The host needs loopback TCP for the Jolt tests.

With Godot 4.7+ on PATH, run the binding tests from the same directory.
Use the second command to exercise the two optional GDScript classes.
A Vulkan desktop can also run the driver with `--render`.

```sh
./voxel-gdext/smoke_test/run_smoke_test.sh
./voxel-gdext/smoke_test/run_smoke_test.sh --script-callbacks
```

See the [fuzz targets](https://github.com/sandsaber/Rivenfjord/blob/master/rust/fuzz/README.md)
for byte-level parsers. For terrain or persistence changes, also run the
[demo save round trip](demo.md#saves-and-repeatable-checks).

## Regenerate the class reference

The API tools read a pinned Git object from Zylann's original repository.
Fetch the revision once using the
[reference instructions](https://github.com/sandsaber/Rivenfjord/blob/master/rust/cpp-baseline/README.md#get-the-pinned-sources).
The `godot-smoke` job of the workflow fetches it the same way before it
compares the API. Regular builds and tests use the fixtures already checked
into Rivenfjord.

Run the following from the repository root in a Bash shell. The smoke
driver builds and installs the matching extension. The last step replaces
the generated page only after the renderer succeeds.

```bash
set -e
tmp=$(mktemp -d)
cd rust
./voxel-gdext/smoke_test/run_smoke_test.sh --script-callbacks
cd voxel-gdext/smoke_test
godot --headless --path . --script api_dump.gd -- "$tmp/api.json"
godot --headless --path . --script class_dump.gd -- "$tmp/classes.json"
python3 ../api/compare_upstream.py "$tmp/api.json"
python3 ../api/render_class_reference.py "$tmp/classes.json" > "$tmp/reference.md"
cp "$tmp/reference.md" ../../../doc/source/api/class_reference.md
```

Review the differences against the [class reference](api/class_reference.md).
The comparison reports known gaps. `--fail-on-differ` fails where a present
member is declared otherwise than upstream, and allows what is missing, which
`port_status.json` records; `--strict` also fails on the gaps. The `godot-smoke`
job of the workflow runs the first on dumps of a build with the two script
classes, so a declaration that drifts from upstream fails that job. Change the
renderer or registered surface to correct generated text.
Regenerate numeric reference fixtures from C++ using the reference harnesses.

## Add a demo or performance result

Keep a scene guide in `doc/source/demos/`. Give the reader a command
from the repository root, an action and a visible result. State whether
relaunching the scene restores a save. Link the page from the
[gallery](demos/index.md) and `doc/mkdocs.yml`. A gallery entry uses an
image link, one category in italics, a bold title link and a short description.
The list also works without JavaScript.

Keep benchmark runs separate from recordings. Link the measured revision,
device, workload and raw table. To regenerate the C6 figure from the
checked-in samples, run `python3 rust/scripts/physics/rollin_chart.py`
from the repository root. Keep intermediate footage, device logs and
private paths out of the documentation.

## Build the documentation

From the repository root, install the two documentation dependencies in an
isolated environment. The strict build checks links and section anchors.

```sh
python3 -m venv rust/target/docs-env
. rust/target/docs-env/bin/activate
python3 -m pip install -r doc/requirements.txt
mkdocs build --strict -f doc/mkdocs.yml
mkdocs serve -f doc/mkdocs.yml
```

The static site is in `rust/target/voxel-docs/`. Open `index.html` to browse locally.
Use the server for full-text search. The development server
previews changes at `http://127.0.0.1:8000/`. On Windows, activate the
environment with `rust\target\docs-env\Scripts\Activate.ps1` in PowerShell.
