# D6 · Falling roofs and mid-fall recovery

[Free Dig](../../rust/riven-host/README.md#falling-roofs) now draws
two supported spans and uses their current height for walking, picking
and clearance. On Mac M5 Pro, Galaxy A16 and Galaxy S26 Ultra, all 204
world snapshots from the streamed run matched the continuous resident
control. The first frame in the new process matched the last saved
view byte for byte on each device.

![The lower beam is 1.974 m above the track at the checkpoint](../../doc/source/images/demos/roof.jpg)

## What the camera test does

| Frame | Tick | Observation |
| ---: | ---: | --- |
| 18 | 28 | The first post breaks. The other still carries the roof at Z = 48. |
| 58 | 29 | The last support breaks. The bottom of the span starts at 3.2 m. |
| 73 | 44 | The host waits for the background save and exits at 1.974 m. |
| 74 | 44 | A new process reloads the same pose. The control holds one frame for comparison. |
| 75 | 45 | The beam reaches 1.805 m. Both the miner and cart are blocked. |
| 84 | 54 | The first span reaches the floor. |
| 128, 149 | 55, 56 | The camera cuts both posts under the second span at Z = 80. |
| 174 | 81 | The second span lands while both supporting chunks are absent. |
| 203 | 81 | On reentry the track is still blocked. |

The [trace](trace.csv) uses millimetres. Clearance is 1 for open,
0 for blocked and −1 for unavailable. The [checker](../../rust/scripts/physics/roof_report.py)
compares all 17 world records, checks the hit cells, matches checksums
of the loaded pairs against the local resident run, and verifies both
sweeps and the integer height on every frame. Cameras follow a scripted
route, including a fast departure from the second span. The video slows
motion and holds the checkpoint frames. The process restart follows
a confirmed save. In separate live tests on both phones, adb swipes
and taps cut the two posts. After relaunch the two slots still matched
the control one step before landing and at landing. [D5](../d5-saves/README.md) separately covers a torn write.

## Motion and collision

The [core mine](../../rust/voxel-core/src/destruction/mine.rs) tests
six-connected timber paths from foot to head in each 2 × 2 post.
A span releases when both fail. Free Dig removes the remaining timber
of that pair as crushed material. The existing scripted mine keeps
its original edit policy.

The simulation uses the saved world tick and release tick. For elapsed
ticks n, the lower face in millimetres is
`max(0, 3200 − floor(9810 × n² / 1800))`. The time step is 1/30 s.
It takes 25 steps to reach the floor. Loading a save reads the pose
before advancing time. This also handles a span outside the active
window. The [live host](../../rust/riven-host/src/stream.rs) accumulates
elapsed time while either span moves. Additional cuts during the fall
share the next step. The host queues complete generations through the
D5 writer. A normal reload or exit commits any pending cuts first.

The shader offsets the two sections of one immutable vertex buffer.
The matching box is 4 × 2 × 1.6 m. Horizontal clearance follows the
[Godot probes](../../rust/demo/tools/shift_lab.gd) with a 5 mm margin
and 1.92 m upper extent. Both probes cross the same threshold. If a
span closes on the inspection camera, the host moves it to the nearer
edge. This model covers two vertically moving assemblies. It has no
rotation, individual falling stones or character damage.

## Update costs

| Device | Resident median | Streamed median | Streamed p95 | In-process reload update |
| --- | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 0.062 ms | 0.062 ms | 0.221 ms | 3.78 ms |
| Galaxy A16 | 0.453 ms | 0.496 ms | 2.037 ms | 15.20 ms |
| Galaxy S26 Ultra | 0.242 ms | 0.253 ms | 0.739 ms | 10.97 ms |

[One timed pass per mode](runs.csv) sampled 50 falling steps at 30 Hz
after a 1.5 s warmup. The median and nearest-rank p95 cover the host
update through chunk buffer submission, including streaming and
snapshot submission. They exclude the four strikes, rendering, worker
completion and the reload frame. The last column times frame 74 of the
streamed timing run, including the writer drain and rebuilding the
working set. Process startup is outside this measurement. The recordings
use a separate pass with readback and a real restart. The Mac screen
was locked and Metal used a hidden 1280 × 720 render target. Both
Android phones presented through Vulkan.

## Reproduce

From `rust/`, follow the [build guide](../../rust/riven-host/README.md).
Use fresh output and set `A16` and `S26` to unlocked test phones without
the test package installed. Omit the offscreen flag for a visible Mac run.

```bash
OUT="$(mktemp -d)"
cargo test --locked -p voxel-core --test streamed_mine
cd riven-host
cargo test --locked --release
cargo build --locked --release
for mode in roof-full-time roof-time roof-control roof-record roof-resume; do
    RIVEN_HOST_OFFSCREEN=1 target/release/riven-host "$mode" "$OUT/Mac"
done
bash android.sh
bash capture_android.sh "$OUT/A16" "$A16" roof
bash capture_android.sh "$OUT/S26" "$S26" roof
cd ..
python3 scripts/physics/roof_report.py "$OUT" --save "$OUT/report" --movie "$OUT/three-devices.mp4"
```

Omit `--movie` to skip Pillow and FFmpeg. Keep the captures and APKs local.
