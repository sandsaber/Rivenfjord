# Haulage 04 in Rust

The rail wall has two layers of stone. Cut through the first and the
cart still stops. Clear the second and it can reach the crystals.
This small scene runs directly on the Rust voxel core with a wgpu
renderer. There is no Godot runtime in the application.

![A cart enters the opening under the 04 sign in the Rust renderer](../images/demos/standalone.jpg)

## Open the gallery

On macOS, install Rust through rustup and the Xcode command line tools.
From the repository root, run

```sh
cd rust/riven-host
cargo run --locked --release
```

The first run creates a saved wall. Later launches read the same file.
Choose `cargo run --locked --release -- play "$(mktemp -d)"` from that
directory to try a fresh world. For Android, use the
[arm64 test build](https://github.com/sandsaber/Rivenfjord/blob/master/rust/riven-host/README.md#android-arm64).

## Advance the cut

Click, press **Space**, or tap on Android. Each input advances a fixed
sequence, so you can compare the exact same cuts across devices.

| Action | Occupied cells | What to look for |
| --- | ---: | --- |
| Load | 384 | Both layers close the passage. |
| Recolour | 384 | One face turns turquoise. The collision surface stays in place. |
| Cut the front | 348 | The opening ends at the rear wall. |
| Cut through | 328 | The cart moves past the opening. |
| Repeat the cut | 328 | No more stone disappears. |
| Repair | 329 | A single gold block obstructs the next cart. |

Wait until the cart passes before repairing. **R** reloads on desktop.
Close the application and open it again to see the last edit.
Advance once more after the repair to start over.

## What this checks

The [D1 comparison](https://github.com/sandsaber/Rivenfjord/blob/master/research/d1-host/README.md)
checks the wall against Godot and a Jolt box sweep. The surrounding
timbers, lighting and cart are drawn separately in each renderer.
The Rust scene uses a fixed camera path in recordings and a preset view
for each part of the manual sequence. It loads a single voxel block.
For a larger streamed scene, try [Deep Shift](deep-shift.md).

[All demos](index.md) · [Rust without a window](server.md) · [Architecture](../concepts/architecture.md)
