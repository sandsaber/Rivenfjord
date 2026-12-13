# GPU template baking and the voxelization probe

[compute_probe.gd](../demo/tools/compute_probe.gd) runs an opt-in comparison
between the native CPU preparation path and one local Godot
`RenderingDevice` compute shader. It answers a narrow question. How long
does a small static mesh take to become a signed distance field **back in
CPU memory**, where the current edit, support and mesh code can use it?

The [destruction add-on](../../doc/source/fracture.md) offers the same
kernel for **explicit, synchronous template bakes**. Normal first-hit
preparation and remeshing continue to use CPU workers. No external shader
file or import step is required.

## Bake several resources

For one object, enable **Compute Bake** on `fracture.gd` and click
**Bake source grid**. The actor opens and closes a baker for each call.
Device setup can cost more than a single CPU bake. Use one
[`fracture_compute.gd`](../demo/addons/rivenfjord/fracture_compute.gd)
instance across several meshes during loading or editor processing.
Call it on the main thread. The following helper accepts live source nodes
and returns one prepared resource per source, in the same order. It
returns an empty array if a bake fails.

```gdscript
extends Node

const Baker = preload("res://addons/rivenfjord/fracture_compute.gd")

func bake_batch(sources: Array[MeshInstance3D], pitch: float) -> Array:
    var baker := Baker.new()
    var results := []
    for source in sources:
        var grid := baker.bake_resource(source, pitch, 0, false)
        var report := baker.stats()
        if not grid:
            push_error(report.reason)
            results.clear()
            break
        print(source.name, " ", report.backend, " ", report.total_us, " us ", report.reason)
        results.append(grid)
    baker.close()
    return results
```

Save each returned resource with `ResourceSaver.save` or assign it to
`actor.prepared_resource` before setup. Match the requested pitch,
margin and adaptive setting on that actor. This example uses a zero-cell
margin and disables adaptive resolution. The baker keeps its device,
pipeline and buffers until `close()`. Buffers grow to fit the batch.
Always close the baker before unloading the tool.

`available()` checks the current renderer. Actual device creation can
still fail. Read `stats().backend` after each bake. The values are `gpu`,
`cpu` and `failed`. On a CPU fallback, `reason` explains why the GPU path
was skipped or rejected. A null result means no usable resource was
produced. An ordinary CPU bake remains preferable for a cached template.

### Validation and fallback

The native `plan_gpu()` call starts on an empty `RivenVolume`. It validates
the mesh, resolves geometric seams, builds the source hierarchy and chooses
the grid using the same planning rules as CPU preparation. Both the
binding and the shader wrapper enforce a 640-triangle, 65,536-point and
26,127,360-pair limit. Exceeding any limit selects CPU preparation at the
requested settings.

`finish_gpu()` consumes a plan once. It checks the array length, bounds
and finiteness of the distances and recomputes the winding classification
on the CPU for every sample. For distances below one quantum in magnitude,
the CPU determines the final sign and distance. It also recomputes exact
magnitudes at indices divisible by 257. A magnitude discrepancy above one
quantum on a checked sample, or a sign mismatch outside the ambiguous band,
rejects the result. Unchecked magnitudes are quantized from the device
values. Validation samples the magnitudes, so it cannot establish exact
distance parity for an arbitrary model.

The baker uses a fresh CPU volume on failure, including device, pipeline,
workload and validation failures. The CPU path can still reject an invalid
source or an impossible grid. The same compressed `RVT1` resource format
applies to both backends. Save and reuse the result explicitly. A GPU bake
does not populate the CPU preparation cache.

## Run the experiment

From the repository root on Linux, use the demo launcher and a working
hardware Vulkan device. The launcher checks the release extension in a
source checkout. Record the library revision, engine version, device and
driver with the result.

```sh
bash rust/demo/start.sh --disable-vsync --max-fps 0 \
    --rendering-method mobile --rendering-driver vulkan \
    --script res://tools/compute_probe.gd
bash rust/demo/start.sh --disable-vsync --max-fps 0 \
    --rendering-method mobile --rendering-driver vulkan \
    --script res://tools/compute_check.gd -- --require-gpu
```

For the CPU reference and cache checks alone, run the following command.

```sh
bash rust/demo/start.sh --headless --script res://tools/compute_probe.gd -- --cpu-only
bash rust/demo/start.sh --headless --script res://tools/compute_check.gd
```

Read the single `COMPUTE_PROBE` line as JSON after removing its prefix.
Treat any Godot script error or missing result as a failed run.

| Exit code | Status | Meaning |
|---|---|---|
| 0 | `pass` | Both grids completed and every GPU result passed validation. |
| 0 | `cpu_only` | Explicit CPU-only request. No GPU measurements. |
| 2 | `cpu_only` | No hardware rendering device, headless run or local-device creation failure. The CPU reference still ran. |
| 1 | `failed` | An input, native, shader, allocation or correctness check failed. Inspect `reason`. |

The second command runs [compute_check.gd](../demo/tools/compute_check.gd).
Its `COMPUTE_CHECK` record covers complete resources. It compares all
serialized samples with a CPU bake, requires matching signs and a maximum
distance difference of one quantum, then reloads the template. The cases
include both torus grids, a reflected cylinder, a box, a larger box that
must fall back to CPU and an open plane that must fail. Without
`--require-gpu`, a headless run exercises the CPU fallback. A passing GPU
run requires `hardware: true` and a GPU bake for each in-budget case.

A headless launch cannot measure this GPU path. Use the same release
library across trials. Repeat the command in fresh processes to capture
initial compilation and device costs as well as steady-state transfers.
This experiment never renders the game scene, so its timings cannot
establish gameplay FPS or GPU frame time.

## Workload and accuracy

Godot generates a torus with 24 rings, 12 ring segments and 576 triangles.
The inner and outer radii are 0.4 and 1.08 metres. A nonuniform scale
of `(1, 1.14, 0.93)` exercises the model-space transform. The hole through
the ring gives both interior and exterior samples inside the bounding box.

| Requested pitch | Native X × Y × Z | Samples | Negative samples |
|---|---|---:|---:|
| 0.085 m | 32 × 16 × 30 | 15,360 | 2,696 |
| 0.052 m | 48 × 21 × 45 | 45,360 | 12,018 |

Five source variants change one UV while preserving the geometry. Each
variant must give a cache miss followed by a hit. Each synchronous
`RivenVolume.prepare` uses margin zero and a fixed pitch. The native
implementation validates topology, builds a triangle hierarchy on a miss,
and uses column crossings for the sign. See [the CPU sampler](../voxel-core/src/destruction/source.rs)
and [template cache](../voxel-core/src/destruction/service.rs).

The script reads only the `RVT1` records it just obtained from
`prepared_data()`. A bounded decoder expands the LZ4 block outside the
timed sections. It checks the dimensions, counts negative samples against
`solid_count()` and requires all ten grids to match after the source
fingerprint. The native origin, pitch and dimensions define the shader
sample positions. This keeps grid placement identical across both paths.

The shader uses workgroups of 64 lanes. Each group cooperatively loads
up to 64 triangles at a time into shared memory. Each lane computes an
unsigned point-to-triangle distance with bounding-box rejection and an
oriented crossing count in the XZ projection. A half-open edge rule
prevents two adjacent faces from counting the same shared diagonal twice.
The output contains one 32-bit float per sample in cells, with Y varying
fastest. The script caps input at 640 triangles and 65,536 points. The
larger actual dispatch has 26,127,360 potential sample/triangle pairs.

The CPU stores distances as signed integers in units of 1/256 cell and
forces any negative value that rounds to zero to remain negative. Check
all samples after **each** dispatch, including the first. Every value must
be finite, inside/outside classifications must match exactly, and the
largest absolute-distance error must be at most `1/256 + 0.00005` cells.
The allowance covers the negative rounding rule and a small float margin.
`sign_errors` and `max_error_cells` report the worst pass for each grid.

## Interpret the timers

All fields ending in `_us` are elapsed host microseconds measured with
Godot's monotonic clock. CPU reference extraction, decompression and
sample comparisons are outside the measured sections.

| Field | Includes |
|---|---|
| `cpu_miss_us`, `cpu_hit_us` | Five individual synchronous native calls each, including mesh extraction, cache lookup, preparation as needed and polling. |
| `device_us`, `pipeline_us` | Local-device creation and shader compilation with pipeline creation, once per process. |
| `buffers_us` | Initial buffer allocation or growth, resource bindings and grid constants for the first pass of each grid. |
| `gpu[].pack_upload_us` | Reading mesh faces, applying scale, packing the positions and requesting the upload. Deferred transfer work can complete in the next interval. |
| `gpu[].dispatch_sync_us` | Recording the compute list, submitting it and waiting for completion with `sync()`. Includes host and driver overhead. |
| `gpu[].readback_us` | Reading the entire output buffer and converting the bytes to a packed float array. |
| `gpu[].total_us` | Face extraction and packing, dispatch, synchronization and readback using the allocated buffers. |

Keep `gpu[0]` as the first dispatch on each grid. Compare the median
of `gpu[1:]` with the native miss and hit medians separately. Charge
device, pipeline and buffer setup if a workload creates them for
one use. The synchronized timing intentionally exposes the cost of
returning the field to a CPU consumer. It includes driver waits and
cannot isolate execution time on the GPU itself.

For the integrated check, `cpu_template_us` measures CPU cache misses
including template serialization. Each entry in `bakes` reports `total_us`
for the complete resource path, including any device creation, planning,
dispatch, native verification and serialization. `plan_us`, `verify_us` and
`gpu_total_us` describe individual stages. Comparing or reloading the saved
result is outside these timers.

## Radeon 8060S measurements

Each command ran in three fresh release processes under Xwayland at 1920 × 1080 with
VSync disabled and no FPS cap. The engine reported Godot 4.7.2 on Arch
Linux, Vulkan 1.4.363, Forward Mobile and AMD Radeon 8060S Graphics
(RADV STRIX_HALO). The probe and the add-on used the same shader. All six
runs passed.

### Complete templates

The first small torus took **48.570 ms** on the GPU path including
device creation and compilation, compared with a **12.809 ms** median
for an uncached CPU bake. Reusing the device across a batch changed the
result. On that same small torus, the complete warm GPU path took a median
of **1.266 ms** including source validation, readback, verification and
serialization.

| Model | Samples | CPU miss (ms) | First call per model (ms) | Warm GPU (ms) | CPU miss / warm GPU |
|---|---:|---:|---:|---:|---:|
| Torus, 0.085 m | 15,360 | 12.809 | 48.570 | 1.266 | 10.1× |
| Torus, 0.052 m | 45,360 | 34.637 | 3.465 | 2.451 | 14.1× |
| Reflected cylinder | 5,850 | 3.161 | 1.994 | 0.447 | 7.1× |
| Box | 2,744 | 1.060 | 0.353 | 0.186 | 5.7× |

These are pooled medians. Only the first row starts with a new device.
The first-call column uses three observations per row. CPU and warm GPU
columns use 15 observations per torus size and three per other shape.
The torus check uses five distinct source fingerprints and repeats the
first input once at the end for the GPU. All four cases matched the CPU
at every quantized sample in all runs. The larger, out-of-budget box
used the CPU and the open plane failed as expected.

For a batch estimate, sum the first five calls at each torus resolution
in each process. This keeps the initial setup cost and excludes the
extra repeated input. Median sums across three processes were 238.072 ms
for CPU preparation and 67.668 ms for the compute path. These sums omit
benchmark checks between calls and are specific to ten uncached source
variants. Reusing a previously baked resource avoids the work entirely.

### Kernel probe

The following values are microseconds. The CPU columns and repeated GPU
column use the pooled median of 15 trials per grid. First dispatch uses
three observations, one per process per grid. Allocation and pipeline
setup are separate from both GPU columns.

| Samples | CPU miss | CPU hit | First GPU dispatch with transfers | Repeated GPU with transfers | Largest absolute error in cells | Sign errors |
|---:|---:|---:|---:|---:|---:|---:|
| 15,360 | 12,873 | 698 | 1,399 | 220 | 0.002699 | 0 |
| 45,360 | 34,880 | 757 | 342 | 751 | 0.003140 | 0 |

The larger grid always ran second on the same device. Its first dispatch
already benefited from pipeline reuse. Individual repeated transfers and
dispatches ranged from 196 to 607 µs on the smaller grid and 321 to
1,064 µs on the larger one. Device creation plus pipeline setup cost
45,711–47,941 µs. Including buffers and the first small dispatch raised
the initial cost to 47,061–49,669 µs. Maximum absolute errors are rounded
up to six decimal places in the table.

The standalone GPU timings omit source validation, acceleration structure
construction and native template serialization. Use the complete resource
timers when deciding whether to enable the option. The shader examines
every triangle for each sample while the CPU can prune whole subtrees.
Keep the workload limits and test representative assets. Rendering
contention, device-specific shader precision and frame pacing need
separate gameplay measurements.
