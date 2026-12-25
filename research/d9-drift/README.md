# D9 · Broken supports in a flooded gallery

Two cuts remove the posts from a timber frame. The remaining beams
fall, float and turn. Both pass through a 4 m opening. At 1.6 m they
lodge against the sides for 56 consecutive ticks (1.87 s), including
a process restart. Cutting away the sides frees them. [Try the scene](../../rust/riven-host/README.md#broken-supports).

![Both beams turning after the opening widens](../../doc/source/images/demos/drift.jpg)

## How much did the timber obstruct the water?

The two routes differ in width, so their volume difference includes
the effect of the walls. To isolate the wood, the [core test](../../rust/voxel-core/src/destruction/mine/drift.rs)
restores the same narrow gallery twice at tick 150. It keeps both walls
intact and removes only the moving pieces in one copy. Both start with
the same water volumes and velocities. The next step recomputes the wet
cross section from the remaining bodies.

| Time after restore | Timber retained | Timber removed |
| --- | ---: | ---: |
| 0.5 s | 1.594481 m³ | 2.006927 m³ |
| 1.0 s | 3.127584 m³ | 4.098536 m³ |

These are changes in stored volume beyond the opening, from row 33
onward. Over the first second, the jam reduced net transfer by **23.7%**
relative to the cleared copy. This is a result for one geometry,
head and impact sequence. The closed grid held 53.76 m³ throughout.

## What moved

The [D8 grille](../d8-timber/README.md) held four guided beams until
pins broke. D9 uses two independent rows of support voxels. After a
cut, a search starts at the feet of each row. Surviving horizontal
runs without a path to either foot become rigid bodies. Each source
cell leaves the static mesh and collision once. The [cut test](../../rust/voxel-core/tests/mine_drift.rs)
also severs a lintel first and checks that only unsupported lengths
fall. The recorded cuts release two 3.2 m beams of 256 kg each.

Each surviving 0.4 m cell samples buoyancy and drag at its moving
centre. Drag acts back on the water. Torque uses the lever arm and
box inertia. Four contact substeps per 30 Hz update resolve a chain
of overlapping spheres against solid cells, the floor and other beams.
The beam axes turn with angular velocity. Submerged lengths reduce
local flow through the grid's existing porous obstruction model.

The contact counter measures a path through the wood between the
opposing sides of the opening. It allows 25 mm of clearance at a wall
and 30 mm between pieces. It never sets a pose, applies a force or
changes the hydraulic grid. The first one-tick contact at tick 111
breaks. The sustained contact starts at tick 114.

| Tick | Narrow route | Water downstream | Wide route |
| ---: | --- | ---: | ---: |
| 1, 2 | Cut the posts and release the beams | 0 m³ | 0 m³ |
| 28, 38 | Open and widen the lake breach | 0 m³ | 0 m³ |
| 150 | Save after 37 consecutive contact steps | 3.037 m³ | 7.111 m³ |
| 169 | Last step before widening | 5.040 m³ | 10.530 m³ |
| 170, 178 | Cut the two sides at track level | 5.757 m³ at 178 | 11.907 m³ at 178 |
| 250 | Both centres have passed the opening | 13.738 m³ | 18.237 m³ |

No second blockage formed through tick 250. The contact detector
observes this opening only. This experiment covers an editable frame
in the first sluice, a single hydraulic surface per column and a
small number of rigid pieces. The rounded contact shape approximates
the rendered beams. The remaining roof spans still use the earlier
vertical fall model. The replay camera follows the wood in the wide
route and stays near the opening for the two extra cuts in the narrow one.

## Recovery and update cost

The `RMH3` checkpoint stores source cells, position, two orientation
axes, linear and angular velocity and contact duration. The reader
rejects overlapping source runs and invalid orientations. Earlier
mine and grille saves retain their own versions. In the narrow capture,
the host drains the writer and exits after frame 172. A new process
restores the same tick before frame 173. The JPEG bytes match across
the restart on each device.

The [checker](../../rust/scripts/physics/drift_report.py) compares all
274 serialized states of the streamed narrow route per device to a
fully resident continuous run on Mac. All matched. The wide runs
matched the separate wide Mac reference. The [trace](trace.csv) includes
the surface checksums, beam centres in millimetres and selected axis
components scaled by 10,000. The render geometry checksum for the first
roof pair differed between Mac and Android. It includes decorative
geometry. Within each device the streamed narrow meshes matched its
resident control. The check makes no cross-device pixel equality claim.

| Device | Wide median | Narrow median | Narrow p95 | Narrow reload |
| --- | ---: | ---: | ---: | ---: |
| Mac M5 Pro, Metal offscreen | 0.205 ms | 0.135 ms | 0.276 ms | 11.44 ms |
| Galaxy A16, Vulkan | 0.692 ms | 0.743 ms | 0.982 ms | 28.29 ms |
| Galaxy S26 Ultra, Vulkan | 0.468 ms | 0.505 ms | 0.738 ms | 20.53 ms |

[One timed pass per route](runs.csv) covers 249 host updates from the
second cut. Timing includes simulation, chunk preparation on the main
thread, save submission and buffer updates. It excludes drawing, GPU
completion and background write completion. The reload column measures
frame 173 separately, including the writer drain and rebuilding the
working set in the same process. Video captures use separate runs
with selected events slowed down. The Mac renders to a Metal texture
and both phones present to a window.

## Reproduce

From `rust/`, follow the [host setup](../../rust/riven-host/README.md).
Use two unlocked test devices without an existing test installation.

```bash
OUT="$(mktemp -d)"
cargo test --locked -p voxel-core --lib destruction::mine::drift -- --nocapture
cargo test --locked -p voxel-core --test mine_drift
cd riven-host
cargo test --locked --release
cargo build --locked --release
for mode in drift-wide-time drift-time drift-wide drift-control drift-record drift-resume; do
    RIVEN_HOST_OFFSCREEN=1 target/release/riven-host "$mode" "$OUT/Mac"
done
bash android.sh
bash capture_android.sh "$OUT/A16" "$A16" drift
bash capture_android.sh "$OUT/S26" "$S26" drift
cd ..
python3 scripts/physics/drift_report.py "$OUT" --save "$OUT/report" --movie "$OUT/three-devices.mp4"
```

Omit `--movie` to skip Pillow and FFmpeg. Keep raw recordings and APKs local.
