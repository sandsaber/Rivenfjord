# D10 · The same beams lodge twice

Two 3.2 m beams lodge in an offset 1.6 m opening. After the player cuts
away the sides, the current carries both pieces into a 2.4 m gap between
roof bearings. Both beams form a second blockage. Moving one cut 40 cm
changes that outcome. [Try the scene](../../rust/riven-host/README.md#two-gaps).

![The lower beam turns against the roof bearings during the second jam](../../doc/source/images/demos/twin.jpg)

## How we distinguished the two jams

The [core](../../rust/voxel-core/src/destruction/mine/drift.rs) builds a
contact graph from the moving pieces. For each gap it tracks which
connected components touch both sides and how long a continuous path
has existed. The measurement never applies a force. A mask of 3 means
both original pieces participate. The solver, rounded contact shapes
and tolerances come from [D9](../d9-drift/README.md).

| Tick | Observation on the recorded route |
| ---: | --- |
| 1–38 | Two cuts free the lintels. Two more open the lake. |
| 111–169 | The first gap stays bridged for 59 steps at 30 Hz. |
| 170, 178 | Two cuts widen the opening at rail level. |
| 250 | Both centres lie between the gaps. Neither gap has a contact path. |
| 319 | Both beams span the second gap. |
| 340 | The host saves 22 consecutive steps of contact and exits. |
| 400 | The second contact has lasted 82 steps and still holds. |

The [trace](trace.csv) reports water stored from rows 33 and 49 onward.
These regions overlap. Total volume stayed at 53.76 m³. In the offset
control the left cut hits column 4 instead of 5 at tick 170. Each stroke
removes 18 cells. The first contact lasts eight more ticks and the second
gap has no spanning contact through tick 400. This does not establish that
both beams have passed through it.

The [geometry sweep](sweep.csv) tested seven placements and widths with
four cut pairs each over 510 steps. Counting paths lasting at least 15
steps, four cases bridged both gaps. Three involved both beams at each
gap. The fourth had a single beam at the second gap. We picked a positive
case and a nearby control for the recordings. The sweep does not estimate
how often a random mine will jam.

### Effect of the timber

At each opening we cloned the same saved state, removed only the beams
in one copy and compared net volume transferred over 25 steps. Walls,
initial water and velocities matched within each pair.

| Start tick | Observation region | Beams retained | Beams removed | Reduction |
| ---: | --- | ---: | ---: | ---: |
| 140 | Beyond the first gap | 3.225186 m³ | 3.626631 m³ | 11.1% |
| 340 | Beyond the bearings | 0.829395 m³ | 0.975498 m³ | 15.0% |

## What changed on reload

The [slot reader](../../rust/riven-host/src/checkpoint.rs) used to
decode two entire worlds. It now orders the candidates using the tick
from the first stored page. The newest candidate must still pass all
page, header and world checks. A failure falls back to the other slot.

Previously the host built six chunks at the default spawn and four more
when it moved to the second gap. The [interactive path](../../rust/riven-host/src/stream.rs)
now loads the requested band directly. It compares all 18³ padded cell
bytes of each page before retaining meshes, collision and GPU buffers.
A pending upload remains pending. Speculative buffers, worker tickets
and the water upload cache expire. A regression test truncates the latest
header after a seam edit. Both affected pages rebuild, including the
neighbour whose only change was its halo. The next write preserves the
last valid slot.

### In-process measurements

The [12 paired samples per device](reload.csv) alternate the order of
the original rebuild and the new path. Both use the same two durable
slots at tick 340 and end at the same camera band. The old path builds
ten chunks and the new path retains six and builds zero. Every pair
checks the serialized world, mesh and collision fingerprint after timing.

| Device | Rebuild median | Reuse median | Time saved | One reload with pending save |
| --- | ---: | ---: | ---: | ---: |
| Mac M5 Pro, Metal offscreen | 1.511 ms | 0.554 ms | 63.3% | 9.63 ms |
| Galaxy A16, Vulkan | 4.063 ms | 1.146 ms | 71.8% | 16.41 ms |
| Galaxy S26 Ultra, Vulkan | 3.256 ms | 0.828 ms | 74.6% | 11.46 ms |

Timing includes CPU work through buffer submission. The last column
comes from one separate update per device that also finishes outstanding
save work. It has no paired baseline. [Ordinary updates](runs.csv)
exclude that held frame. On A16 the median was 0.709 ms and p95 was
0.933 ms over 399 updates. GPU completion, display timing and application
startup are outside these measurements.

The [checker](../../rust/scripts/physics/twin_report.py) compared all
424 serialized states per device against a continuous resident run.
All matched. The first image after the process restart matched the last
image before exit within each recording. The new process starts with
empty render caches. The video aligns separate captures by simulation
tick, slows selected events and ends with the paired timings.

## Reproduce

From `rust/`, follow the [host setup](../../rust/riven-host/README.md)
and select two unlocked test devices without an existing installation.

```bash
OUT="$(mktemp -d)"
cargo test --locked -p voxel-core --lib destruction::mine::drift -- --include-ignored --nocapture --test-threads=1
cd riven-host
cargo test --locked --release
cargo build --locked --release
for mode in twin-time twin-offset twin-control twin-record twin-resume; do
    RIVEN_HOST_OFFSCREEN=1 target/release/riven-host "$mode" "$OUT/Mac"
done
bash android.sh
bash capture_android.sh "$OUT/A16" "$A16" twin
bash capture_android.sh "$OUT/S26" "$S26" twin
cd ..
python3 scripts/physics/twin_report.py "$OUT" --save "$OUT/report" --movie "$OUT/three-devices.mp4"
```

The optional sweep test prints one `sweep,` line per case. Drop the
prefix to reproduce the data rows in `sweep.csv`. Omit `--movie` to skip
Pillow and FFmpeg. Keep captures and APKs local.
