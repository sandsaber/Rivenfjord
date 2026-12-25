# Dig and explore in Rust

The host uses wgpu and the Rust core directly. On macOS, install Rust
through rustup and the Xcode command line tools. The commands below start
at the repository root.

## Free dig

![The sight points at the layer behind the first strike](../images/demos/dig.jpg)

```sh
cd rust/riven-host
cargo run --locked --release -- dig
```

Drag to aim at the rail wall. Right-click to remove one cell. The
green outline now marks the next layer. Click or press **Space** to
widen the hole. Walk through with **WASD**, turn toward the rock
beside the tracks and dig there too. The floor stays intact.

On [Android](https://github.com/sandsaber/Rivenfjord/blob/master/rust/riven-host/README.md#android-arm64),
drag to turn. Tap the middle to cut or its upper quarter for a single
voxel. Tap near the right edge to advance and the left edge to back up.

Each successful strike queues a [background save](https://github.com/sandsaber/Rivenfjord/blob/master/research/d5-saves/README.md).
The bar below the sight is amber while writing and green after confirmation.
An abrupt exit can lose unconfirmed cuts. If the bar turns red, check
storage space and permissions before retrying. **R** waits for the save
and returns to the start. **Esc** waits before closing. The
[D4 comparison](https://github.com/sandsaber/Rivenfjord/blob/master/research/d4-aim/README.md)
follows the same rays on three devices.

## Two gaps

![The two beams lodged between roof bearings](../images/demos/twin.jpg)

```sh
cd rust/riven-host
cargo run --locked --release -- twin "$(mktemp -d)"
```

Break the two posts, then open the lake wall near the floor.
Step back through the narrow gap. Widen it at rail level and
watch where the beams turn as they approach the roof bearings.
The [D10 comparison](https://github.com/sandsaber/Rivenfjord/blob/master/research/d10-twin/README.md)
shows how moving one cut by 40 cm changes the result.

## Broken supports

![Beams turning in the current after the gap opens](../images/demos/drift.jpg)

```sh
cd rust/riven-host
cargo run --locked --release -- drift "$(mktemp -d)"
```

Press **Space** to cut the left post. Aim at the right post and cut
it too. Open the lake wall near the floor behind the fallen beams.
Back through the narrow opening to watch the timber turn and lodge
against the sides. Widen the gap at track level to clear the jam.
The [D9 comparison](https://github.com/sandsaber/Rivenfjord/blob/master/research/d9-drift/README.md)
checks how much water the wood holds back.

## Timber jam

![Four beams moving down the flooded track](../images/demos/timber.jpg)

```sh
cd rust/riven-host
cargo run --locked --release -- jam "$(mktemp -d)"
```

Press **Space** to open the lake wall. Aim two cells to the right
and strike again. Watch the beams jam at the grille. Step backwards
to follow the surge. The [D8 comparison](https://github.com/sandsaber/Rivenfjord/blob/master/research/d8-timber/README.md)
shows how much water gets past the same beams with fixed pins.
This scene uses its own save folder.

## Flood the mine

![Water reaching the falling roof above the rails](../images/demos/free-flood.jpg)

```sh
cd rust/riven-host
cargo run --locked --release -- flood "$(mktemp -d)"
```

Press **Space** or tap the middle of the Android screen in `flood` mode.
Water escapes through the lower opening. Turn around and clear the
rail wall down to the floor. Cut both timber posts, then open the side
passage. Water can seep through the rubble and take the alternate route.

The [D7 comparison](https://github.com/sandsaber/Rivenfjord/blob/master/research/d7-flood/README.md)
restarts the application while the roof falls. Flow continues after
the span lands. Water-only changes save once per simulated second.
Use **R** or a normal exit to save the most recent flow.

## Falling roofs

![A timber beam and stone span falling across the rails](../images/demos/roof.jpg)

```sh
cd rust/riven-host
cargo run --locked --release -- roof "$(mktemp -d)"
```

Aim at the middle of one timber post and make a wide cut. The other
post still carries the roof. Cut it too and the beam drops across
the rails. Press **R** during the fall to reload. Turn around and
follow the track to find the second span.

The `roof` shortcut uses the Free Dig save in the selected folder.
On Android, use `roof` as the mode and tap the middle of the screen
for the wide brush. The [D6 comparison](https://github.com/sandsaber/Rivenfjord/blob/master/research/d6-roofs/README.md)
checks the same motion through a full process restart.

## Deep Shift

![A cart enters the rail cut at a chunk boundary](../images/demos/stream.jpg)

```sh
cd rust/riven-host
cargo run --locked --release -- mine
```

1. Press **Space** twice. A miner fits through the opening but the cart
   needs more room. Press again to widen it.
2. Repeat the cut. The host keeps the same mesh. The next two cuts open
   the side passage across a second chunk boundary.
3. Hold **W** to travel down the track. Use **S** to return. The overview
   shows exactly which chunks are loaded. The close views appear at the
   rail and side crossings.
4. Press **R** or reopen the application. Check the rail opening and make
   the final cut above it.

The host prepares up to two chunks ahead of you. Turn back while
the overview is open to see the active area follow the new direction.
Use `mine-sync` in place of `mine` to compare the same save without
[prefetch](https://github.com/sandsaber/Rivenfjord/blob/master/research/d3-prefetch/README.md).

For a new mine, pass a fresh folder after `mine`. The app keeps two
save slots and loads the newest valid one. It restores the edited world
and resets the camera. The [D2 comparison](https://github.com/sandsaber/Rivenfjord/blob/master/research/d2-stream/README.md)
checks both passages against Godot and Jolt. For the full Godot route, open [Deep Shift in Godot](deep-shift.md).

## Haulage 04 in Rust

The rail wall has two layers of stone. Cut through the first and the
cart still stops. Clear the second and it can reach the crystals.

![A cart enters the opening under the 04 sign in the Rust renderer](../images/demos/standalone.jpg)

```sh
cd rust/riven-host
cargo run --locked --release
```

The first run creates a saved wall. Later launches read the same file.
Choose `cargo run --locked --release -- play "$(mktemp -d)"` from that
directory to try a fresh world. For Android, use the
[arm64 test build](https://github.com/sandsaber/Rivenfjord/blob/master/rust/riven-host/README.md#android-arm64).

### Advance the cut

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

### What this checks

The [D1 comparison](https://github.com/sandsaber/Rivenfjord/blob/master/research/d1-host/README.md)
checks the wall against Godot and a Jolt box sweep. The surrounding
timbers, lighting and cart are drawn separately in each renderer.
The Rust scene uses a fixed camera path in recordings and a preset view
for each part of the manual sequence. It loads a single voxel block.

[All demos](index.md) · [Rust without a window](server.md) · [Architecture](../concepts/architecture.md)
