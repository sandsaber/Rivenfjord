# Contributing to Rivenfjord

Small fixes, regression tests, clearer examples and engine improvements
are welcome. Check the [feature matrix](doc/source/status.md) and
[roadmap](ROADMAP.md) if you are choosing where to start.

## Start a change

1. Fork [sandsaber/Rivenfjord](https://github.com/sandsaber/Rivenfjord)
   and clone your fork. If you have write access, you can work in a branch
   of the main repository.
2. Create a branch from the latest `master`. Keep unrelated changes separate.
3. For a bug, reproduce it first. A small failing test or Godot scene makes
   a useful first contribution even if you have yet to find the fix.

For a design change, open a draft pull request early. Describe the use case
and how the change would affect existing scenes, scripts or saved worlds.

## Choose where to work

| Area | Where to start | What to check |
| --- | --- | --- |
| Generation, storage, meshing, paging and brushes | [voxel-core](rust/voxel-core/src/) | Add a Rust test that runs without Godot. Keep the default core build independent of Godot. |
| Godot classes and scene integration | [Binding map](rust/voxel-gdext/README.md#where-to-make-a-change) | Keep engine logic in the core. Cover script-visible behaviour in the [smoke project](rust/voxel-gdext/smoke_test/). |
| Demo and destructible objects | [Demo project](rust/demo/) | Run the relevant [play, save or collision checks](rust/demo/README.md#reproduce-the-checks). |
| Documentation | [Handbook sources](doc/source/) | Try the example as written and [build the site in strict mode](doc/source/contributing.md#build-the-documentation). |

If the public API changes, check the [compatibility manifest](rust/voxel-gdext/api/port_status.json)
and [regenerate the class reference](doc/source/contributing.md#regenerate-the-class-reference)
from Godot. The [architecture guide](doc/source/concepts/architecture.md)
explains how the core and bindings fit together.

## Verify the change

For Rust changes, install [rustup](https://rustup.rs/) and a native linker.
Run Cargo from `rust/` so it uses the [pinned toolchain](rust/rust-toolchain.toml).

```sh
cd rust
cargo fmt --all -- --check
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
```

For bindings, run the [Godot 4.7+ smoke tests](doc/source/contributing.md#check-a-change).
That guide also covers optional features. For performance work, compare
release builds on the same hardware and workload. The
[demo benchmark](rust/docs/RIVENFJORD.md#reproduction) provides a repeatable route.

## Send a pull request

Target [`sandsaber/Rivenfjord` on `master`](https://github.com/sandsaber/Rivenfjord/pulls).
Use English for commits, documentation and the pull request. Include enough
detail for a reviewer to reproduce the result.

- Explain the problem, what changed and how to try it.
- List the commands you ran, their results and any checks you skipped.
  GitHub Actions workflows are currently disabled, so local results matter.
- Mention compatibility or migration steps for existing projects.
- For visual changes, include a screenshot. For benchmarks, include the
  hardware, build options, resolution and before-and-after measurements.

Keep generated binaries, local saves and benchmark logs out of the patch.
If you include third-party material, identify its source and license and
preserve the applicable notices. See [LICENSE.md](LICENSE.md) and
[CREDITS.md](CREDITS.md).
