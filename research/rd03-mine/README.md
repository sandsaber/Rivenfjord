# R&D 3 · Crossing mine passages

The [Rust experiment](../../rust/voxel-core/examples/mine_routes.rs)
carves two levels into a 96 × 48 × 96 rock field. The entrance, rail
corridor and crossing stay fixed. A seed varies chamber widths.
Each 16³ block tests only cuts whose bounds overlap it. Empty blocks
skip the voxel loop. Building the candidate lists counts toward the
time. The control checks the full list at each cell.

## Generation time

Median of 12 release runs per method, alternating order, seed 42,
26 rectangular cuts and 442,368 cells. [Sorted times](timings.csv)
are in microseconds. The columns are ranked independently.

| Device | Full scan | Block candidates | Speedup |
| --- | ---: | ---: | ---: |
| Mac M5 Pro | 3.821 ms | 0.441 ms | 8.67× |
| Galaxy A16 | 8.792 ms | 1.267 ms | 6.94× |
| Galaxy S26 Ultra | 4.621 ms | 0.669 ms | 6.91× |

Both methods produced identical cells for seeds 1, 17, 42 and 99
on each device. These timings cover an isolated CPU carving pass.
They exclude meshing, gameplay, persistence and display. An existing
generator that already skips empty blocks could see a smaller gain.

## Edit checks

1. A three-cell-wide, four-cell-high cart lane fits below the crossing.
   A blind shaft leaves one layer intact. Drilling through the last
   layer lets water reach the lower tunnel from the upper gallery.
2. Mining the seam beside the pillar leaves the roof connected.
   Removing the pillar releases a single 256-cell slab according to
   the engine's six-neighbour support analysis. A vertical sweep
   drops it eight cells to the floor.
3. At water level 15 the slab blocks the lower tunnel. At 16 water
   can cross above the slab. Digging around it restores a path at 15.
   The test serializes and decodes the voxel block after the breach,
   fall and bypass. It compares all cells and queries the restored rock.

Water here means reachable voids below a fixed level. The check gives
no flow rate or time to flood. The slab follows a prescribed vertical
sweep. A playable mine still needs terrain integration, moving bodies,
a water solver, lighting and a cart route.

## Reproduce

Run from `rust/`. The example prints the sorted timing samples after
the route and persistence checks. For Android, use the project's NDK
linker settings and run the cross-built example on each device.

```sh
cargo test --locked -p voxel-core --example mine_routes
cargo run --locked --release -p voxel-core --example mine_routes
cargo build --locked --release -p voxel-core --example mine_routes --target aarch64-linux-android
```
