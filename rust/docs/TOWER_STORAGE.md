# Stage 9.5 · Shared voxel data in five towers

Raven, Beacon, Crown, Salt and Watch retained 1,086,024 fewer bytes of
voxel data on both Mac and Galaxy A16. The saving persisted after two
impacts and a reload. The other four towers kept their original fields.

[Inspect the inventory and eight traces](benchmarks/towers-95/traces.zip).

## What was duplicated

The control keeps the existing template cache. The [scene](../demo/tools/tower_storage.gd)
loads all 55 destructible tower parts at the district pitch of 0.25 m,
with a two-cell build margin. The normal district loads fields on demand.
The 55 dense arrays would take 2,619,688 bytes if allocated separately.
The cache already saves 33 bakes, leaving 22 source arrays and 1,775,044 bytes.

Before changing storage, we unpacked the RVT1 records from those bakes.
The 22 unique arrays contained 444 distinct 4 KiB pages, including their
short tails. None repeated. Shorter sequences recur throughout the stone
footings, galleries and roofs. With eight signed distances per block,
the [compact representation](../voxel-core/src/destruction/samples.rs)
uses 402,336 bytes of distinct blocks, 212,628 bytes of 16-bit indices
and 74,056 bytes of dense data. Dictionaries belong to individual
templates. Matching instances share the entire template.

The builder compares exact blocks and pads only the final partial block.
It drops the temporary lookup table after baking. Fewer than 2,048 samples,
more than 65,536 distinct blocks or savings below one eighth keep the
source dense. Each edited page still owns up to 2,048 distances plus
optional paint. Loading a prepared resource uses the same selection rule.
RVT1 and delta archives retain their original linear sample order.

## Retained bytes on 22 December 2026

| Stage | Dense | Shared | Reduction | Wall samples | Pieces |
|---|---:|---:|---:|---:|---:|
| Intact | 1,775,044 | 689,020 | 61.2% | 4,760 | 0 |
| First hit and save | 1,802,062 | 716,038 | 60.3% | 4,637 | 6 |
| Second hit with first snapshot | 1,822,728 | 736,704 | 59.6% | 4,366 | 12 |
| First save reloaded with old snapshot | 1,822,734 | 736,710 | 59.6% | 4,637 | 6 |

[FieldStorage](../voxel-core/src/destruction/field.rs) counts unique
allocations for source arrays, dictionaries, indices, override tables,
distance and paint buffers in the supplied volumes. The table includes
Raven’s debris and a retained in-memory copy of the first damaged wall.
Keeping that copy costs zero extra buffer bytes at the first hit and
8,384 bytes after the second. Reload reconstructs the saved overrides
independently. Releasing the old snapshot leaves 716,038 shared bytes.

These are retained field buffers at four points in time. They exclude
allocation headers, engine objects, meshes, collision shapes, file data
and transient work. Baking temporarily needs the dense grid and a lookup
table. Process RSS and peak allocation during construction were not
measured. The template cache still charges its conservative dense budget.

The control and compact runs matched on both devices, with and without
recording. Each preserved 4,760 samples across Raven’s wall and pieces.
The scene checks every source against its initial prepared bytes and
delta, keeps the first damaged snapshot across the second hit, then
rebuilds the wall and fragments from disk. The [Rust test](../voxel-core/tests/destruction_storage.rs)
also compares vertex attributes and archives after cutting and building
in both mesh modes.

## Timing observations

These are single uncaptured runs except for the median of 32 brush edits.
The scene drains each impact synchronously to align the recordings. The
first impact includes cold effects. The Mac used Metal for recording and
headless Godot 4.8 for repeats. The Galaxy A16 SM-A166B used Godot 4.7.1
and Vulkan throughout. Both builds started from `d7d4a5b6d` with these changes.

| Milliseconds | Mac dense | Mac shared | A16 dense | A16 shared |
|---|---:|---:|---:|---:|
| Prepare 55 parts | 35.80 | 38.20 | 420.91 | 440.06 |
| First impact at 35 m | 7.48 | 7.73 | 88.52 | 86.17 |
| Second impact at 10 m | 4.98 | 4.85 | 29.08 | 27.80 |
| Save first breach | 0.47 | 0.54 | 0.50 | 6.49 |
| Reload first breach | 7.31 | 7.34 | 37.46 | 47.48 |
| Median brush edit | 0.025 | 0.027 | 0.501 | 0.129 |

The A16 shared save took 0.49 ms during recording. The spread across
runs makes a speed claim premature. At 35 m the Mac emitted six cosmetic
chips in each mode. On A16 the first dust burst exhausted the 10 ms
effect budget in both modes. Effect setup took 11.13 and 11.26 ms in
the repeats and skipped the distant chips. At 10 m both devices emitted
12 chips. The physical fragment counts matched throughout.

## Reproduce from rust/

Use the [Android capture setup](PHYSICS_REPLAY.md#reproduce-from-rust)
with fresh release libraries, Pillow, FFmpeg and a test phone without
`org.rivenfjord.probe95`. The two scene modes use fresh processes.

```sh
cargo test --locked -p voxel-core --test destruction_storage
bash demo/start.sh --fixed-fps 60 res://tools/tower_storage.tscn
bash demo/start.sh --fixed-fps 60 res://tools/tower_storage.tscn -- --dense
python3 -m unittest discover -s scripts/tests -p test_tower_storage.py
out=$(mktemp -d)
python3 scripts/physics/tower_storage.py "$out/Mac" --film
python3 scripts/physics/tower_storage.py "$out/repeat-Mac"
python3 scripts/physics/tower_storage.py "$out/probe.apk" --export --godot "$GODOT_ANDROID"
adb -s "$ANDROID_SERIAL" install "$out/probe.apk"
adb -s "$ANDROID_SERIAL" reverse --no-rebind tcp:42910 tcp:42910
python3 scripts/physics/tower_storage.py "$out/A16" --device "$ANDROID_SERIAL" --film
python3 scripts/physics/tower_storage.py "$out/repeat-A16" --device "$ANDROID_SERIAL"
adb -s "$ANDROID_SERIAL" reverse --remove tcp:42910
adb -s "$ANDROID_SERIAL" uninstall org.rivenfjord.probe95
python3 scripts/physics/tower_storage_movie.py "$out" "$out/comparison.mp4"
```
