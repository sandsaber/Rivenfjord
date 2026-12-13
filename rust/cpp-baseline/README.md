# C++ reference data

Rivenfjord ships the generated fixtures in
[`voxel-core/tests/golden`](../voxel-core/tests/golden/). Ordinary Cargo
tests read those files locally. Rebuilding the fixtures requires Git and
a C++17 compiler. The harnesses compile small parts of Zylann's original
engine separately from the Rust runtime.

## Get the pinned sources

Run these commands from `rust/`. The API comparison and the three C++
harnesses share the [same reference revision](../voxel-gdext/api/port_status.json).
A Rivenfjord clone may lack that Git object. Fetch it once into a local
reference without switching branches or adding a remote.

```sh
pin=$(python3 -c 'import json; print(json.load(open("voxel-gdext/api/port_status.json"))["upstream"]["commit"])')
git fetch --no-tags https://github.com/Zylann/godot_voxel.git "$pin:refs/rivenfjord/reference/$pin"
git cat-file -t "$pin"
```

The last command should print `commit`. When the pin changes, update the
three scripts together and review the regenerated fixtures.

## Regenerate and compare

```sh
./cpp-baseline/build.sh
./cpp-baseline/build_mesh.sh --regenerate
./cpp-baseline/build_noise.sh
git diff -- voxel-core/tests/golden
cargo test --locked -p voxel-core --test transvoxel_tables_parity --test transvoxel_parity --test fastnoise_parity
```

Run the scripts sequentially. Set `CXX=clang++` to override the default
`g++`. Only commit fixture changes after identifying their cause.

| Harness | What the test compares |
| --- | --- |
| `dump_tables.cpp` | Regular-cell Transvoxel tables byte for byte, using a stub for the assertions header. |
| `dump_mesh.cpp` | Regular sphere meshes at sizes 16 and 32. Counts, masks and indices must match. Floating-point arrays allow small rounding differences. |
| `dump_noise.cpp` | FastNoiseLite samples in 2D and 3D across noise, fractal, cellular, rotation and domain warp settings. Every sample must agree bit for bit. |

The mesh harness extracts the inner regular-cell template with lightweight
Godot type stubs. It omits the transition mesher and the full buffer
dispatcher. Running `./cpp-baseline/build_mesh.sh` without `--regenerate`
prints the smaller sphere and a local timing sample. This measures the
isolated routine only.

For noise, the exact order of the three OpenSimplex2 sums matters at
kernel seams. See the [vendored crate patch](../vendor/fastnoise-lite/PATCH.md)
before updating the dependency.
