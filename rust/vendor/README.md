# Vendored crates

A crate is copied here when the port needs it to differ from what crates.io
publishes and nothing newer is published. A copy is the published package
exactly, but for what a `PATCH.md` inside it lists.

The core depends on the local copy directly so that other Cargo
workspaces use the same generator. The root manifest excludes the
vendor package from the workspace. Run `cargo fmt --check` from `rust/`.
Adding `--all` would also format local path dependencies, obscuring the
patch with unrelated formatting changes.

| Crate | Published | Why it is here |
|---|---|---|
| `fastnoise-lite` | 1.1.1 | Three sums of its 3D OpenSimplex2 kernel rounded another way than the C++ they were ported from. |

The separate fuzz workspace resolves the same local copy through the core.

To check a copy against what crates.io has: extract the published package (the
registry keeps it under `~/.cargo/registry/src/<index>/fastnoise-lite-1.1.1`)
and diff `src/lib.rs` with the copy here.
