# Performance

The tests use Godot 4.7.2 on Linux x86-64, a Ryzen AI Max+ 395 and a
release GDExtension. Choose the workload closest to your game. Loading a
mesh for the first time, applying a brush to a prepared grid and simulating
a pile of loose masonry stress different parts of the engine.

## Rendering the fortress

The hardware measurements below used the Radeon 8060S, Mesa RADV 26.3.2,
Vulkan Mobile, Xwayland, seed 731 and revision `54b2881f`. The demo kept
five terrain levels and a view distance of 192. VSync and the frame cap were
off. Each row gives the median of two average frame rates and two p99
frame times, plus the slowest rolling second across both runs.

| Workload | Resolution | Average FPS | Worst second | p99 frame time |
| --- | --- | ---: | ---: | ---: |
| Explore the coast | 1920 × 1080 | 678.2 | 486 | 3.02 ms |
| Cut and repair a wall | 1920 × 1080 | 697.1 | 494 | 3.67 ms |
| Collapse, Smooth | 1920 × 1080 | 470.8 | 348 | 5.93 ms |
| Collapse, Blocky | 1920 × 1080 | 460.9 | 363 | 6.00 ms |
| Collapse, Smooth | 2560 × 1440 | 345.6 | 257 | 7.18 ms |
| Collapse, Smooth | 3840 × 2160 | 206.3 | 133 | 12.34 ms |

Exploration covered a 36-second route. The other tests ran for 16 seconds
plus any time needed to drain the queues. The 4K collapse still had 15
frames longer than 16.67 ms over two runs. Its 0.1% low was 50.1 FPS.
The [full report](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/benchmarks/README.md)
includes the frame-time distribution and the cost of adding the fortress.

!!! warning "Limits of the hardware results"
    Three other trials ended in desktop GPU resets. The driver recovered
    each time. The cause remains unknown. The FPS table predates the later
    CPU, material, storage and streaming changes and excludes software Vulkan.

The third interruption occurred during a ten-minute 1080p Smooth test of
the default Linux archive at `98d6c9b2`. About 324 seconds after launching
the test script, AMDGPU reported a graphics queue timeout. The monitor
stopped the test. Godot wrote no final report, so the frame rate and
long-term stability of this build remain unverified on the Radeon.
The [incident record](measurements/radeon-endurance.json) contains the
launch arguments, checksums and kernel timeline. The
[40 host samples](measurements/radeon-endurance.csv) cover only the interval
from 127.2 to 322.3 seconds after launch.

## Preparing an imported mesh

![Elapsed CPU time for uncached preparation of five model and pitch combinations](images/performance/bakes.svg)

The newer sampler shares column batches across workers. At 0.12 m pitch
the median preparation of a 9,216-triangle torus fell from 104.1 to
23.6 ms. The median for a cached copy was 1.5 ms. This separate headless
test timed mesh extraction, worker execution and polling. It excluded
the subsequent mesh rebuild, collider installation and rendering.

Use a [prepared resource](fracture.md#set-resolution-and-bake-a-resource)
for a door or floor that needs to respond immediately. For many identical
objects, keep mesh data, scale and grid settings consistent to share one
bake. Measure the time from the accepted input through the next frame
after publication as well as the frame rate.

## Falling debris

![Time per simulation update for a pile of detached panels](images/performance/physics.svg)

Each trial detached 64 pieces from imported panels, installed 1,536
collision boxes and ran 480 physics steps without rendering. Over five
pairs of runs the median elapsed times were 1,520 ms with Godot Physics
and 310 ms with Jolt. Every body slept by the final step. Godot Physics
reached sleep sooner in the median trace. The two solvers produced
different piles.

For scenes with many simultaneous contacts, start by testing Jolt with
the same [collision budget](physics_collision.md#rigid-debris) as your
game. Use the same backend throughout a saved-world comparison.

## Saving and revisiting a district

![Free memory retained by the allocator during repeated checkpoints](images/performance/memory.svg)

A single writer thread now handles each active save. In a 240-cycle
comparison, median free memory retained by glibc during the final 20
cycles fell from 90.3 to 42.1 MiB. Compare samples at matching points
in the route, including pending jobs, bodies, objects and orphan nodes.
Resident memory alone can fall when the operating system swaps pages out.

A separate ten-minute software Vulkan test found a terrain revision error
on reentry. After the fix, all 20 circuits loaded and unloaded terrain,
rebuilt meshes and completed wall edits. The
[runtime checks](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/benchmarks/runtime/README.md)
include measurements and failure cases. Use the
[benchmark guide](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/COAST_BENCH.md)
to repeat the tests on your target platform.
