# R&D 1.8 · GPU Compute, memory traffic and readback

**Decision.** Keep CPU ownership for small grids and gameplay that
needs the answer back on the host. For large visual grids, test a
path that consumes the face masks directly on the GPU. A single
resident pass over 128³ cells beat the single-thread CPU reference
in 36 of 36 pairs on Mac, 25 on A16 and 36 on S26 Ultra. Requiring
an immediate return to CPU memory cut those counts to 29, 0 and 1.

This probe finds exposed faces. It leaves mesh construction, rendering
and gameplay scheduling unchanged. The earlier [template experiment](../../rust/docs/COMPUTE_PROBE.md)
measures a different operation, signed distance from a source mesh.

## Results

Median milliseconds per pass across 36 warm samples per row. The
[measurements](measurements.csv) include a separate warm-up row for
each grid in each process. The CPU column includes allocation of the
output. Round trip starts with the same host input and ends with the
same host output. Resident starts with a populated device buffer and
ends when the device has finished. Batch divides the time for nine
ordered resident passes by nine. Each GPU column includes submission
and a blocking wait. The final column counts round trips faster than
the CPU in the same iteration.

| Device | Grid | CPU | Round trip | Resident | Batch | Wins |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 32³ | 0.031 | 0.351 | 0.152 | 0.029 | 0 |
| Mac M5 Pro | 64³ | 0.177 | 0.415 | 0.167 | 0.038 | 0 |
| Mac M5 Pro | 128³ | 1.405 | 1.345 | 0.199 | 0.065 | 29 |
| Galaxy A16 | 32³ | 0.092 | 1.582 | 0.663 | 0.250 | 0 |
| Galaxy A16 | 64³ | 1.081 | 5.653 | 2.005 | 1.360 | 0 |
| Galaxy A16 | 128³ | 7.369 | 24.432 | 6.328 | 5.784 | 0 |
| Galaxy S26 Ultra | 32³ | 0.029 | 0.394 | 0.187 | 0.026 | 0 |
| Galaxy S26 Ultra | 64³ | 0.211 | 0.821 | 0.212 | 0.051 | 0 |
| Galaxy S26 Ultra | 128³ | 2.765 | 5.636 | 0.681 | 0.300 | 1 |

The small Mac win at 128³ depends on latency tolerance. Its median
round trip saved 0.060 ms, but its 95th percentile reached 2.132 ms
(nearest rank). On A16 the median readback alone exceeded the entire
CPU pass. On S26 Ultra the resident pass was about four times as fast
as the CPU, yet the complete round trip took twice as long.

### Where the time went

Individual medians in microseconds at 128³. Each direction carries
8 MiB. Stage medians do not sum to the median of the full interval.

| Device | Pack | Buffer update | Encode and submit | Wait | Read back | Unpack |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 111 | 126.5 | 23 | 654 | 299 | 122 |
| Galaxy A16 | 1,491 | 1,560.5 | 166.5 | 8,360 | 11,173 | 1,578 |
| Galaxy S26 Ultra | 1,315 | 266.5 | 129 | 833.5 | 1,774 | 1,297 |

The host clock surrounds each Godot call. Packing and unpacking
convert between packed integers and bytes. The buffer update may
stage data for a later transfer. The wait includes queued work and
device execution. Readback includes creation of the returned byte
array. These intervals cannot isolate physical bus latency or
shader-only time. The resident and batch passes exclude validation
readback. They still wait for completion. A production renderer might
overlap this work with other tasks or compete with it.

### Effective buffer bandwidth

The [shader](../../rust/scripts/physics/face_masks.comp) has a copy mode.
Nine alternating passes read one buffer and write the other with a
barrier between passes. Logical throughput in decimal GB/s is
`2 × 4 × side³ × 9 / (1000 × elapsed_us)`. The timer includes command
recording, submission and synchronization. Reusing the same two
buffers permits cache hits. These rates describe this workload and can exceed sustained DRAM
bandwidth.

| Device | 128 KiB per buffer | 1 MiB per buffer | 8 MiB per buffer |
| --- | ---: | ---: | ---: |
| Mac M5 Pro | 10.37 | 61.28 | 314.90 |
| Galaxy A16 | 2.47 | 4.72 | 8.88 |
| Galaxy S26 Ultra | 10.33 | 46.09 | 57.33 |

[Startup](startup.csv) records device creation, pipeline setup and
allocation separately. Median device plus pipeline time was 0.826 ms
on Mac, 24.556 ms on A16 and 7.322 ms on S26 Ultra. Driver caches may
already be warm. These are fresh processes on the same installations.

## Protocol and limits

The [scene](../../rust/demo/tools/compute_lab.gd) builds an island
fortress at three resolutions. The 128³ grid contains 475,576 occupied
cells, including 114,372 with a visible face. Each cell has one 32-bit
material. Zero is air. The [Rust reference](../../rust/voxel-core/src/destruction/surface.rs)
and shader both store Y fastest, then X and Z. They write a 32-bit
mask with bits for −Y, +Y, −X, +X, −Z and +Z. Neighbours beyond the grid
are air. This is a standalone volume. A streamed block needs a halo.

- Three independent processes per device visit 32³, 64³ and 128³ in
  that order. Sample 0 warms the buffers. Samples 1–12 are timed.
  The probe toggles an isolated corner cell between iterations to
  expose stale results. The fixed order and reuse of the same field
  favour warm caches. The CPU implementation uses one thread.
- Each iteration runs the CPU reference, a full GPU round trip, nine
  dependent copies, a single resident dispatch and nine repeated face
  passes over the same input. A barrier orders repeated writes. The
  scene checks the complete output of each group against the native
  masks or input bytes, including the last output of each batch.
  The repeats model amortized submission cost on the same working set.
  They do not model nine independent chunks.
- Separate film processes read the masks back once per grid and draw
  one cube for each nonzero mask. Camera motion, MultiMesh setup and
  image capture are outside the timing runs. The [reporter](../../rust/scripts/physics/compute_report.py)
  compares hashes of each final field and mask across devices, timed
  runs and films. Only counts and times enter the CSV files.

The next experiment should compare CPU mesh publication with GPU
geometry generation and drawing while the scene is active. The
[plan](../../rust/docs/DESTRUCTION_PLAN.md#cpu-and-gpu-research) keeps
queue pressure, sustained load and authoritative server behaviour
as separate checks.

## Reproduce

From `rust/`, verify the reference and replay the published medians.

```sh
cargo test --locked -p voxel-core --lib destruction::surface
python3 -m unittest discover -s scripts/tests -p test_compute_report.py
python3 scripts/physics/compute_report.py ../research/rd01-8-compute
```

For new samples use the [release builds](../rd01-1-adaptive/README.md#reproduce)
for both architectures. This run used Godot 4.8 on Mac and the 4.7.1
Android exporter. Put `glslc` on PATH or set `GLSLC`. The runner compiles
SPIR-V for Vulkan 1.1 and inserts it only into disposable projects.
Use the runner to launch the scene. The film needs Pillow, FFmpeg and
Arial or the `RV_FONT` and `RV_BOLD` font paths. Set `GODOT_ANDROID`,
`A16_DEVICE` and `S26_DEVICE` locally and use fresh test installs.

```bash
set -e
out=$(mktemp -d)
lab=scripts/physics/compute_lab.py
run_compute() {
    local folder="$out/$1"
    shift
    for run in t1 t2 t3; do
        python3 "$lab" "$folder/$run" "$@"
    done
    python3 "$lab" "$folder/film" "$@" --film
}
run_compute Mac
python3 "$lab" "$out/probe.apk" --export --godot "$GODOT_ANDROID"
run_phone() (
    set -e
    local device="$2"
    adb -s "$device" install "$out/probe.apk"
    trap 'adb -s "$device" uninstall org.rivenfjord.computelab' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall org.rivenfjord.computelab' EXIT
    run_compute "$1" --device "$device"
)
run_phone A16 "$A16_DEVICE"
run_phone S26 "$S26_DEVICE"
python3 scripts/physics/compute_report.py "$out" --save "$out/tables" \
    --movie "$out/comparison.mp4"
```
