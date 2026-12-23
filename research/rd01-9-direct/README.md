# R&D 1.9 · Direct GPU surface generation and drawing

**Decision.** Keep this as an opt-in research scene. The direct path
eliminated the round trip for generated geometry and reduced main-thread
work on all devices. Frame intervals improved on the S26 Ultra at 128³.
The A16 improved at 64³ but slowed at 128³. The Mac stayed near 8.33 ms.
Use the full frame interval and data location as inputs to the
[scheduler experiment](../../rust/docs/DESTRUCTION_PLAN.md#cpu-and-gpu-research).

## What changed

[R&D 1.8](../rd01-8-compute/README.md) read the face masks back and
displayed a whole cube for each surface cell. Here both paths emit one
unit quad per exposed face. The [Rust reference](../../rust/voxel-core/src/destruction/surface.rs)
builds transforms and custom attributes on one CPU thread and publishes
them to a MultiMesh. The [compute shader](../../rust/scripts/physics/direct_faces.comp)
runs on Godot's main rendering device. Three dispatches share a command
list with a barrier between phases.

1. Reset a device counter.
2. Check six neighbours. Each surface cell reserves a contiguous range
   with one atomic addition and writes its faces to the instance buffer.
3. Write the count into the indirect draw command for the quad surface.

The [render thread](../../rust/demo/tools/direct_surface.gd) borrows both
MultiMesh buffers and owns the input grid, counter, shader, pipeline and
uniform set. No synchronous readback of geometry, count or masks is
required to draw. The device reads its own draw count. The input grid
still originates on the CPU. The three timed paths are **CPU**, **upload**
(full grid copied for every rebuild), and **resident** (same grid reused
after the initial upload).

The shader writes three transform rows and four custom floats per face.
The custom values identify the cell, direction, material and side length.
The shared material reconstructs the same colour variation for both paths.
This covers isolated cubic grids up to 128³. Smooth surfaces, neighbour
halos for streamed chunks, collision and authoritative edits are outside
this experiment.

## Results

Median milliseconds from [1,296 measured frames](measurements.csv).
Each cell covers 48 frames. The intact fortress is rebuilt and drawn
every frame. Mac display pacing and Android VSync can limit the measured
rate. Compare paths within each device.

| Device | Side | Main CPU | Main upload | Main resident | Frame CPU | Frame upload | Frame resident |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 32 | 0.132 | 0.026 | 0.013 | 8.33 | 8.33 | 8.33 |
| Mac M5 Pro | 64 | 0.693 | 0.096 | 0.036 | 8.33 | 8.33 | 8.34 |
| Mac M5 Pro | 128 | 3.278 | 0.456 | 0.037 | 8.33 | 8.32 | 8.33 |
| Galaxy A16 | 32 | 2.344 | 0.254 | 0.141 | 21.94 | 22.00 | 21.98 |
| Galaxy A16 | 64 | 8.478 | 0.799 | 0.143 | 32.69 | 22.60 | 22.41 |
| Galaxy A16 | 128 | 18.785 | 4.822 | 0.135 | 29.52 | 33.32 | 33.12 |
| Galaxy S26 Ultra | 32 | 0.494 | 0.051 | 0.029 | 8.39 | 8.31 | 8.35 |
| Galaxy S26 Ultra | 64 | 4.045 | 0.270 | 0.046 | 8.34 | 8.28 | 8.33 |
| Galaxy S26 Ultra | 128 | 8.866 | 3.803 | 0.047 | 9.17 | 8.38 | 8.33 |

**Main** measures the caller through submission. CPU includes the Rust
build, conversion and buffer handoff. Upload includes packing the grid
and queuing the render callback. Resident queues work on existing data.
The GPU paths continue asynchronously. **Frame** measures wall time
between successive `frame_post_draw` signals, including pacing and
other scene work. It does not measure display scanout. The columns
overlap and must not be added.

The [probe](../../rust/demo/tools/surface_lab.gd) runs in two processes,
CPU first and GPU first. Each path gets two blocks of eight warm-up
frames and twelve measured frames per grid. GPU blocks alternate upload
and resident order. On A16 the 64³ CPU medians were 33.20 and 27.54 ms
and the resident medians were 27.77 and 22.27 ms. The pooled difference
is larger than either within-process difference. At 128³ both orders
favoured CPU for frame interval. These are short trials and do not
establish a thermal or sustained FPS advantage.

The CSV includes viewport time from Godot (`draw_ms`), timestamp
differences around the compute commands (`gpu_ns`) and matched viewport
timestamps (`viewport_ns`). Marker fields are zero for the CPU path.
The reporter checks viewport timestamp scale against Godot's meter.
Treat compute markers as diagnostics. On the A16 the resident marker
changed little from 32³ to 128³ despite a 64-fold change in grid size.
It cannot establish the isolated execution time of the kernel.

## Geometry and failure checks

| Side | Intact | Tower breach | Cutaway | Reserved faces | Grid + instance buffers |
| --- | ---: | ---: | ---: | ---: | ---: |
| 32 | 8,896 | 8,318 | 7,588 | 24,576 | 1.625 MiB |
| 64 | 35,316 | 33,020 | 30,200 | 98,304 | 7 MiB |
| 128 | 145,380 | 136,310 | 124,310 | 393,216 | 32 MiB |

Each GPU record costs 64 bytes. The table counts a 4-byte grid per cell
and space for 24 × side² records. It excludes driver allocations, staging,
the shared quad and audit copies. This capacity is a fixture budget.
A separate post-timing audit fills alternating rows, producing more
faces than fit. Writes stop at capacity and the command publishes zero
instances. The audit checks that count and then restores the intact
surface. A production path needs chunking or a fallback for overflow.

The audit reads the records only after timing the GPU path. Workgroup
order varies, so it matches by cell and direction, rejects duplicates
and compares all 16 floats per record with Rust. Both process orders on
all three devices passed all states and recovery. The [film checks](geometry.csv)
compare separate CPU and direct GPU captures at 1280 × 720. The breach
and cutaway are scripted grid edits at ticks 32 and 62. The film uses
full input uploads on edits. The view moves independently of the timed
runs. There is no rigid-body simulation in this scene.

Every second tick is recorded. Camera interpolation can carry the last
pose into sample zero, so the comparison and movie skip that sample for
each view. That leaves 423 pairs including the first captured frame of
both edits in each view. Maximum mean absolute channel error over the
central 420 × 380 crop was 0.885 on a 0–255 scale. Animated water and
JPEG compression can change pixels. These observations check visible
publication at the sampled ticks. They cannot resolve sub-frame latency.

The first optimized SPIR-V variant passed offline validation and worked
on Metal. Vulkan pipeline creation failed on the A16 and crashed the
test app inside the S26 driver. On A16 a reduced loop compiled with
`glslc -O0` and failed with `-O`. The final comparison uses one shader
compiled with `-O0` for every device. The native extension is built in
release mode. No driver setting or project-wide optimization was changed.

## Reproduce

From `rust/`, check the Rust reference and replay the published tables.

```sh
cargo test --locked -p voxel-core --lib destruction::surface
python3 -m unittest discover -s scripts/tests -p test_surface_report.py
python3 scripts/physics/surface_report.py ../research/rd01-9-direct
```

For fresh captures, follow the [build setup](../rd01-1-adaptive/README.md#reproduce)
for both release extensions. Use the runner to inject SPIR-V in a
disposable project. The run used Godot 4.8 on Mac, the 4.7.1 Android
exporter, `glslc`, Pillow, FFmpeg and Arial (or `RV_FONT` and `RV_BOLD`).
Keep the Mac display awake. We discarded a suspect Mac run and checked
`coast_process.mac_display_awake()` every 250 ms throughout the repeat.
Set the two adb selectors and `GODOT_ANDROID` locally. Use fresh installs.

```bash
set -e
out=$(mktemp -d)
lab=scripts/physics/surface_lab.py
surface_trials() {
    local folder="$out/$1"
    shift
    for order in cpu_first gpu_first; do
        python3 "$lab" "$folder/$order" "$@" --trial "$order"
    done
    python3 "$lab" "$folder/film" "$@" --trial cpu_first --film
}
surface_trials Mac
python3 "$lab" "$out/probe.apk" --export --godot "$GODOT_ANDROID"
surface_phone() (
    set -e
    local device="$2"
    adb -s "$device" install "$out/probe.apk"
    trap 'adb -s "$device" uninstall org.rivenfjord.surfacelab' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall org.rivenfjord.surfacelab' EXIT
    surface_trials "$1" --device "$device"
)
surface_phone A16 "$A16_DEVICE"
surface_phone S26 "$S26_DEVICE"
python3 scripts/physics/surface_report.py "$out" --save "$out/tables" \
    --movie "$out/comparison.mp4"
```
