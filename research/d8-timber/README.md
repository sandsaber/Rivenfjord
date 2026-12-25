# D8 · A timber jam in the Rust mine

Four loose beams float against a grille. With fixed pins, the jam holds.
With breakable pins, the same inflow tears the grille open. At tick 204
the gallery downstream held **19.620 m³** after release and **11.695 m³**
with fixed pins. The difference was 7.924 m³ before rounding. Both mines
held **53.76 m³** throughout. [Try the scene](../../rust/riven-host/README.md#timber-jam).

![Floating beams moving into the gallery after the pins fail](../../doc/source/images/demos/timber.jpg)

## What caused the break

The [mine](../../rust/voxel-core/src/destruction/mine/timber.rs) starts
with a clear chute between the reservoir wall and the first roof.
Two aimed cuts open the lake at ticks 28 and 38. Both runs use the
same four moving beams. The control disables only pin failure.

Each beam weighs 55 kg and measures 1.44 × 0.28 × 0.28 m. Four samples
per beam read water depth and velocity. The [coupling step](../../rust/voxel-core/src/destruction/flood.rs)
applies buoyancy and drag to the beam and returns the opposite
horizontal impulse to the water. Guides constrain motion to travel
along the track and vertical flotation. The guides absorb transverse
forces. Beam contacts stop overlap along the track.

Each beam touching the grille or a stopped neighbour adds 0.28 m to
the effective barrier height. The grid leaves 8% of the submerged face
open below the crest and allows overflow above it. For each of four
0.36 m strips, the force on one side at depth `d` is
`9810 × 0.36 × w × (d − w/2)` newtons, where `w = min(d, crest)`.
The solver subtracts the downstream forces from the upstream forces
and clamps the sum at zero. At 30 Hz, the filter adds one eighth of
the difference between current and filtered loads, truncating towards
zero in whole newtons. At least two beams must jam and both loads must
exceed 5,500 N. Failure removes the obstruction before that water step
and applies one step of pressure impulse to the caught beams.

| Tick | Event | Load | Filtered |
| ---: | --- | ---: | ---: |
| 67 | Two beams stop | 2,054 N | 256 N |
| 71 | All four stop | 5,375 N | 1,891 N |
| 74 | Save, close and restore | 8,470 N | 3,765 N |
| 76 | Pins still hold | 10,224 N | 5,186 N |
| 77 | Pins fail | 10,907 N | 5,901 N |

After failure the [trace](trace.csv) retains the last loads. Downstream
volume sums the cells from row 23 onwards at that instant. The increase
on tick 77 was 107.715 L with release and 12.961 L with fixed pins.
The pressure unit test applies equal levels with a single pressure pulse
over 200 steps. The pins hold. A [separate core test](../../rust/voxel-core/tests/mine_timber.rs)
removes the timber and detects a changed flow before any grille contact.

This model uses a single water surface per column, guided beams and a
single breakable grille. The effective crest approximates blockage.
Beams cannot rotate, pile freely or break into smaller pieces. The
threshold is a scene parameter. The test does not calibrate material
strength or model a general rigid body solver.

## Recovery and comparison

The streamed run keeps six of sixteen chunks. At frame 60 the host
flushes tick 74 and exits. A new process opens the same slots at frame
61 before advancing time. The `RMH2` header adds beam positions and
velocities, contact count, pin mode, load history and release tick.
Worlds without a grille retain `RMH1`. The grille leaves the loaded
area during travel. Flow continues through the return.

The [checker](../../rust/scripts/physics/rack_report.py) matched all
192 serialized states per device to a continuous, fully resident Mac
run. The two checkpoint images also matched byte for byte within
each recording. The fixed control matched its own Mac reference.
The first build produced different surface checksums from frame 42
on macOS and Android despite matching beam motion and regional water
volumes. Computing drag speed with squared double-precision components
and a square root in place of platform `hypotf` removed the discrepancy
in the repeat runs. This result covers the recorded inputs and builds.

## CPU update cost

| Device | Fixed median | Release median | Release p95 | Release reload |
| --- | ---: | ---: | ---: | ---: |
| Mac M5 Pro, Metal offscreen | 0.107 ms | 0.160 ms | 0.208 ms | 11.56 ms |
| Galaxy A16, Vulkan | 0.539 ms | 0.545 ms | 0.976 ms | 25.36 ms |
| Galaxy S26 Ultra, Vulkan | 0.369 ms | 0.369 ms | 0.775 ms | 18.70 ms |

[One timed pass per mode](runs.csv) measures 177 updates starting
at the first cut. Each includes simulation, chunk work, save submission
and GPU buffer updates. Drawing, GPU completion and background write
completion are outside the interval. Frame 61 times the in-process
reload separately in both timed passes. It includes the writer drain
and working set rebuild. The recordings use separate runs. The Mac
window timed out on the repeat pass, so Metal rendered to a texture.
The phones presented to a window. The movie aligns simulation ticks
and slows the release. These measurements cannot establish display FPS
or process startup time.

## Reproduce

From `rust/`, follow the [host setup](../../rust/riven-host/README.md).
Use two unlocked test devices without an existing installation.

```bash
OUT="$(mktemp -d)"
cargo test --locked -p voxel-core --lib destruction::mine::timber
cargo test --locked -p voxel-core --test mine_timber
cd riven-host
cargo test --locked --release
cargo build --locked --release
for mode in jam-fixed-time jam-time jam-fixed jam-control jam-record jam-resume; do
    RIVEN_HOST_OFFSCREEN=1 target/release/riven-host "$mode" "$OUT/Mac"
done
bash android.sh
bash capture_android.sh "$OUT/A16" "$A16" jam
bash capture_android.sh "$OUT/S26" "$S26" jam
cd ..
python3 scripts/physics/rack_report.py "$OUT" --save "$OUT/report" --movie "$OUT/three-devices.mp4"
```

Omit `--movie` to skip Pillow and FFmpeg. Keep raw recordings and APKs local.
