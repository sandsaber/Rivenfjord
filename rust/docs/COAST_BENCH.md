# Shattered Coast benchmark

Run these commands from `rust/` on a Linux desktop with a Vulkan-capable GPU,
Python 3.10+ and Godot 4.7+. The harness uses the Python standard library.
Use a release GDExtension, keep the desktop visible and avoid competing GPU
jobs. Record driver, power profile, compositor and cooling conditions with
published numbers. Confirm the adapter and the actual viewport in every report.

Read the [Radeon incident report](benchmarks/README.md#device-interruptions)
before running on a shared desktop. A private compositor still uses the
same physical GPU. Investigate any system resets before applying more
load to the affected machine.

On macOS use Python 3.14 with `os.waitid` and a checkout build or native demo ZIP. The runner
loads the release `.dylib`, checks process groups with `ps`, and gives Godot
a fresh home directory per trial. Keep the primary display awake. Each rendered
trial checks the display before launch, during the run and after exit. On
this Mac, Metal continued to report GPU frames when the display slept and
the resulting FPS was inflated. Omit the Linux display and AMDGPU flags.
The same Python version on PATH as `python3` runs `scripts/verify.sh`.

## Check for other Godot workloads

Use the following preflight on Linux. It exits without building the
library, opening the project or launching a renderer.

```sh
python3 scripts/benchmark-coast.py --check-host --watch-amdgpu
```

Both runners check for other Godot processes by default. They inspect
visible Linux process names and groups before launch, about every two
seconds during a trial and after exit. A conflict stops the batch even
with `--keep-going`. The runner terminates only its own trial group.
It does not record other applications' names, arguments or project paths.
Wait for the other session to finish before starting a new batch.

Exported games can have a different process name. Pass
`--exclude-process ExampleGame` to either runner to include that name
in the checks. The option accepts a Linux process name prefix of up to
15 bytes and can be repeated. The report records only the number of
additional checks. Use identical filters for both builds.

These checks can miss short overlaps, processes in another PID namespace
and games with unrecognised names. Other applications can also share the
GPU. Reserve the host for comparisons and keep the software and power
settings fixed. A successful preflight says nothing about driver health.
For intentional shared-load experiments, `--allow-shared-godot` disables
the process check and records `run.godot_process_check = false`. Device
loss and timeout handling stay active.

## Run a matrix

A checkout invocation builds the locked release library once. The harness
copies the demo to a temporary directory, runs a fresh process for every trial
and isolates `XDG_DATA_HOME`. The demo also uses a separate test save. Existing
result files are never overwritten by the runner.

```sh
python3 scripts/benchmark-coast.py --output target/measure/current --watch-amdgpu \
    --adapter-contains 8060S --scenarios legacy,explore,stream,voxelize,edit,collapse,debris,save,endurance \
    --resolutions 1920x1080,2560x1440,3840x2160 --repeats 2 \
    --seconds 30 --warmup 2 --legacy-seconds 60 --endurance-seconds 600

python3 scripts/benchmark-coast.py --output target/measure/blocky --watch-amdgpu \
    --mode blocky --scenarios edit,voxelize,save --resolutions 1920x1080
```

The packaged demo can run without Cargo. Pass `--demo /path/to/Rivenfjord` or
`--demo /path/to/Rivenfjord-linux-x86_64.zip` and use a trusted release.
The runner executes the included launcher. `--library /path/to/libvoxel_gdext.so`
overrides the packaged library and skips the build. The report records hashes
of the native library and demo source. Never mix debug and release builds in
one comparison.

`--env NAME=VALUE` gives the process of every trial an environment
variable, as `MALLOC_ARENA_MAX=2` in the
[arena limit](#the-arena-limit-by-the-protocol-of-the-goals); repeat it for
more. Each report names the variables under `run.env`, and so does the first
record of its trace, so a trial that ran with one cannot be mistaken for a
trial that did not. The runner keeps `XDG_DATA_HOME` and `GODOT` to itself.
The plotter does not read the variables: one that changes what a trial
measures belongs to a batch of its own and an output folder of its own.

For a short functional check use `--repeats 1 --seconds 6 --endurance-seconds 35`
and a single resolution. Reserve longer runs for thermal, memory and
long-session testing. The runner defaults to 30 seconds for ordinary workloads
and 600 seconds for endurance. Use `--endurance-seconds 3600` for one hour.
The old stress route accepts 45–600 seconds. A direct run also works:

```sh
bash demo/start.sh --resolution 1920x1080 --disable-vsync --max-fps 0 \
    -- --coast-bench --scenario=edit --seconds=30 --warmup=2 --mode=smooth
```

The direct run prints the path of `user://coast-edit.json`. Copy it before
rerunning the same workload. The Python harness retains a JSON report and
console log per trial. It verifies the process exit, the completion marker,
runtime errors, the selected viewport, the duration, frame counts and GPU
samples. A report that fails validation gets a `.failed.json` suffix.
With `--keep-going`, ordinary validation failures allow the next trial to
start. Any failure sets a nonzero final exit status. Device loss, abnormal
termination, timeouts and I/O errors stop the matrix even with that option.

## Monitor AMDGPU on Linux

On a host with a readable systemd kernel journal, add `--watch-amdgpu`.
The runner checks for new AMDGPU timeouts, resets and memory faults before
each launch, about every two seconds during the trial and after exit.
This covers all AMD GPUs on the host. A matching event or an unavailable
journal stops the batch. The monitor can stop further work once the driver
reports trouble. It cannot prevent a reset. The console log is checked
for device loss even when journal monitoring is off.

With both `--check-host` and `--watch-amdgpu`, preflight also warns about
earlier faults in this boot. The warning can appear even on a successful
check. Investigate it before scheduling another run.

For monitored runs, keep these files alongside the console log.

| Suffix | Contents |
|---|---|
| `.trace.jsonl` | One flushed record before launch with the workload, build hashes and requested settings. A second record on exit gives the outcome, sample count and sensor status. A detected kernel fault can include its UTC timestamp, category and ring. |
| `.host.csv` | Device readings roughly once per second, flushed as they arrive. Columns include UTC, elapsed seconds, DRM card, GPU busy percentage, VRAM and GTT usage in bytes and edge temperature in thousandths of a degree Celsius. |

Elapsed time starts before the trial's host check. Sampling starts when
the launcher starts and can cover warm-up, shutdown and report validation.
These [memory counters](https://docs.kernel.org/gpu/amdgpu/driver-misc.html)
and [temperature readings](https://docs.kernel.org/gpu/amdgpu/thermal.html)
cover the whole card. Other applications can affect them. Missing readings
stay blank. If several AMD cards are present, specify `--gpu-card card1`
with the appropriate node. Without a unique match the runner skips the CSV.
The option selects counters only. Verify the rendering device separately
with `--adapter-contains`.

The supervisor stops its trial group independently of the sensor reader.
A stalled reader stops subsequent trials. A hard interruption may leave
only the first trace record and some samples. A `validated` outcome means
the Godot report passed validation. Publication can still fail, so use only
the final result JSON for performance comparisons. Keep the `COAST STOP`
line from the log when available and inspect the kernel journal before
retrying. The trace omits raw kernel messages and process names.

Run the guard tests from `rust/` without a display or GPU using
`python3 -m unittest discover -s scripts/tests -v`.

A custom Linux display harness can be supplied as `--runner /path/to/display.sh`.
It receives `WIDTH HEIGHT DEMO` followed by all Godot arguments. It must start
the real renderer, forward the arguments to `bash "$DEMO/start.sh"`, preserve
the exit code and stdout, and keep the printed JSON path available until the
runner has copied it. Keep child processes in the launcher's process
group so cancellation also stops the renderer. Exit 75 requests an
immediate batch stop, even if the wrapper has no log message. Do not
pass an FPS cap other than `--frame-cap`, a fixed timestep or Godot's
`--headless` flag. A compositor with no physical output still needs a real
GPU-backed viewport and timing samples to produce a valid result.

On a desktop in use, the compositor presents a window at the refresh rate of
its display. The game then draws only that many frames and every trial fails
the drawn-frame check, whatever the machine could do.
[gamescope-display.sh](../scripts/gamescope-display.sh) is a harness for that
case: a private headless gamescope draws on the real GPU, presents every
frame and opens no window. It needs gamescope 3.14 or later.

```sh
python3 scripts/benchmark-coast.py --runner scripts/gamescope-display.sh \
    --display-driver x11 --audio-driver Dummy --adapter-contains 8060S \
    --scenarios edit --resolutions 1920x1080 --repeats 1 --seconds 6 --output target/measure/display-check
```

`--frame-cap 60` holds the game at 60 frames per second, as a display of that
rate holds a game with VSync on. Use it for latency: `edit_to_next_frame`
then counts the frames a cut takes to appear, and a publication spread over
twelve frames shows as a fifth of a second. The frame rate is the cap and
says nothing about the machine. The plotter keeps capped trials in a lane
of their own and refuses to average them with uncapped ones. Without a cap
the same publication takes a few frames of about a millisecond each and
hides. The legacy route takes no cap: the harness refuses the combination.

### Measure template preparation

Run `godot --headless --path demo --script res://tools/template_bench.gd`
in a fresh process with a release extension. The test visits the ten
benchmark supports first and then the rest of the castle. It checks
serialized identity after cache reuse and after loading the saved field.
Times exclude graph setup, serialization and disk I/O. The sample and
joinery counters count packed arrays only. They exclude geometry trees,
resource objects, transient copies and GPU memory.

Both runners accept `--warm-templates`. The demo also accepts the same
switch after Godot's `--` separator. This opt-in experiment schedules
up to four field preparations at a time during the normal loading screen.
It does not wait for them before starting play. Check
`template_warmup.attempted`, `ready` and `outstanding` at scene entry.
`ready` counts completed requests, including cache hits. An empty object
means the option was off. Compare startup, cold cuts, steady play and
the route without any damage. Keep both output folders.

### Compare full surface rebuilds

Use the [surface fixture](../demo/tools/surface_bench.gd) in a fresh
process with the release library. Keep the same authored meshes, pitch,
worker count and engine version on both sides.

```sh
godot --headless --path demo --script res://tools/surface_bench.gd
```

Each of eleven local-space castle meshes receives a horizontal cut at
23% of its height. A fresh branch invalidates all tiles before each cut.
The timed call includes support, detachment and synchronous remeshing
of the parent and separated pieces. Edits and Godot mesh uploads are
outside the interval. Discard one warm-up, then take 25 measurements
per model. The `SURFACE_BENCH` record lists the number of detached
pieces, remaining solid samples across all pieces and emitted vertices,
then p50, p95, p99, p99.9 and maximum milliseconds. Compare counts
before summing per-model medians. Check UV seams and material identity
separately. This fixture measures CPU work and cannot establish frame rate.

### Compare the same 24 moving edits

Run `godot --headless --path demo --fixed-fps 60 --script res://tools/reinstall_bench.gd`
from `rust/` with the release extension in place. Copy the same fixture
to both builds. The plinth moves in an otherwise empty physics space.
The 24 strokes follow two rings in model coordinates to avoid changes
in the target from steering or contact timing.

Check `sample_and_shape_counts` at every step before comparing timings.
`prepare_ms` covers the staged synchronous rebuild and `install_ms` the
owner's call to install the result. The ordinary brush edit, the archive
comparison and the shape checks are outside these timers. Each output
array reports p50, p95, p99, p99.9 and maximum. With 24 observations the
last three coincide. Use the rendered `debris` and `debris5` workloads
separately for end-to-end effects on play.

### First motion during flight

The [moving cut probe](MOTION_LATENCY.md) follows RavenBase for 60 frames
before and after each cut. Run it at a 60 FPS cap with a display, then
append `-- --snap` to turn to the footing only at the cut. Compare cold
and repeated releases, rendered movement, the frame tails and the saved
deltas separately.

### Motion window for collapse and debris

The `physics_windows.by_steps` entries group measured frame intervals
by the number of physics ticks in each. Sum `frames` to check coverage
and `frame_us` to check elapsed time. The `over_50_ms` entry covers only
intervals strictly longer than 50 ms and is empty when there are none.
In each group, `physics_window_us` sums wall time from the first
`physics_frame` signal to the following `process_frame` signal. Frames
with no ticks contribute zero. This includes callbacks, solver work and
waiting. The GPU and render timers can overlap this window. Adding those
timers to the window would double-count time. The two maximum fields
can come from different frames.

The driver measures at least three seconds after the last observed
structural release, including during drain. Copy the same workload to
both builds. Report wave, support cut and accepted debris edit counts.
An earlier release gives the continuous workload more time to edit
moving objects. Use the additional `debris5` case to control that count.

- `timings_ms.first_release` runs from the first cut request to the first
  observed body publication. Independent supports can release separately.
- `first_motion` ends at the first sampled displacement over 1 mm of a
  member centre relative to its original source pose. This samples game
  transforms before presentation. It excludes display scanout latency.
- `last_release` uses the district's cumulative fragment count. This
  includes secondary structural releases even if other members retired.
- `timings_ms.active_debris_frame` contains frame intervals while the
  district has active bodies. It includes bodies that have gone to sleep.
- `collapse_to_idle` tracks completion of the edit pipeline. Rigid bodies
  may still be falling after the queue empties.
- `fortress.handoff.max_swap_us` times the collider swap and bookkeeping.
  Later notifications, the physics step and rendering are excluded.
  Keep the end-to-end frame timings beside it.

### Interact with the world during a collapse

Use the real demo, an isolated save and a rendered viewport for timings.
The route walks, aims, cuts terrain, breaks supports, repairs terrain
while fragments move, requests a save during publication, travels out
of range and returns. It checks the reloaded state in a new scene.

```sh
godot --path demo --fullscreen --max-fps 60 --script res://tools/world_interaction_check.gd -- --profile=high
python3 scripts/check-android-world.py --keystore ~/.android/debug.keystore \
    --profile low --output target/measure/android-world
```

The desktop script prints `WORLD_INTERACTION_JSON`. The Android runner
exports a temporary package, verifies the complete report from the log,
writes `world.json` and removes that package. Supply `--godot`, `--template`,
`--library` and `--serial` as needed. Check `metrics.busy_and_moving` for
overlap. The camera can point away from the test ground during travel.
Compare the number of hits in the same interval on both builds.

## Android

`scripts/benchmark-android.py` runs the workloads on an arm64 device. It
needs adb, Godot's export templates of the editor's version, a keystore (a
debug keystore serves a measurement) and the device awake and unlocked;
`--check-host` says what is missing and what the device is. The workloads
are exported with the release template and signed with the keystore given:

```sh
python3 scripts/benchmark-android.py --check-host --keystore ~/.local/share/godot/keystores/debug.keystore
python3 scripts/benchmark-android.py --keystore ~/.local/share/godot/keystores/debug.keystore \
    --output target/measure/android --scenarios explore,edit,collapse --repeats 2 --seconds 30
```

A device takes no command line. The runner copies the demo, puts the arm64
library of `scripts/android-build.sh` (or of `--library`) beside it, bakes
the arguments of a workload into the APK of the demo's `Android` preset and
exports once per trial. Each trial uses
`org.rivenfjord.benchmark` by default, installs the APK and clears only
the benchmark package's data. The runner refuses the main demo's package.
An explicit `--template /absolute/path/android_release.apk` overrides the
platform template and exports source scripts. Match the editor version
to the template. An older runtime may reject newer project data. The device keeps the log of
the engine while the trial runs; the report comes back through it in pieces
(`--log-report` of the bench). Each result holds the readings of the device
before and after the trial, the battery and the temperatures among them,
and one reading of the app's memory from within it. `--profile` takes
`low`, `medium` or `high`; `auto` is what the demo picks for the device,
which reports no memory to the game. `--cooldown` is the wait between two
trials, 45 seconds by default. The runner refuses a device that is asleep,
locked, or has another app in front of it, and keeps its screen on while
the batch runs.

The runner takes the demo's project settings. Since 26 December 2026 they
fix the [frame pacing mode](../../doc/source/performance.md#frame-pacing-on-android).
Do not compare frame times on the Galaxy A16 across that day.

Check `run.before` and `run.after` for `low_power` (the setting) and
`battery_saver` (the live policy where the device reports it). An empty
value means unknown. Keep power-saving and normal trials separate.
The runner does not switch power profiles.

The display of a device keeps its VSync on whatever the run asks. The frame
times are multiples of the interval of the display and there is no uncapped
series: `gpu_ms` is the measure of the render load and `frame_ms` of what the
display makes of it. `--frame-cap` holds the game under that rate, for
latency. The report says what the viewport settled on (`vsync_settled`)
beside what the run asked (`vsync_requested`) and what it had at the end
(`vsync_mode`), and a run fails when the mode changes under way. The desktop
runner refuses a report whose viewport ran with VSync on, as before.

## Check district persistence without rendering

From `rust/`, isolate the test data and use the Linux release launcher.

```sh
data=$(mktemp -d)
XDG_DATA_HOME="$data" bash demo/start.sh --headless \
    --script "$PWD/scripts/check-world-soak.gd" -- --seconds=600
cat "$data/godot/app_userdata/Rivenfjord/district-soak.json"
```

The extracted demo's `start.sh` also works with the absolute script path.
Each cycle alternates wall cuts and repairs, removes two bridge supports,
requests a save during the collapse, reads the committed debris from disk,
flies out of range, returns and checks the streamed wall and the restored
generation. The test switches mesh mode between cycles. It samples RSS,
nodes, objects, terrain blocks and district queues after draining the pool.
When the loaded library exposes `RivenVolume.worker_stats()`, every reset
also requires an empty object queue, no outstanding input or mesh bytes,
and balanced job and geometry counters. It finishes the last cycle even
if that takes longer than the requested duration. Check for `SOAK PASS`, a zero exit status and an empty JSON error.
Keep this result separate from the rendered endurance workload.

For a quick real terrain regression, run
`bash demo/start.sh --headless --script res://tools/coverage_check.gd`.
This moves a viewer over two irregular circuits and then teleports it to
another district. Require `COVERAGE PASS` and a clean engine log. The
test checks active visual and collision coverage at the destination.

For a fixed number of district transitions, replace `--seconds=600` with
`--rapid-cycles=80`. This option shortens the wall edit window to 120 ms,
the trip away to 700 ms and the post-reset wait to 450 ms. It keeps the
same checks on committed data and returning geometry. A cycle can end
after a single wall cut. Use the longer test to exercise repeated repairs.
For a Linux allocator comparison, repeat with a fresh data directory and
prefix only that process with `MALLOC_ARENA_MAX=2 MALLOC_TRIM_THRESHOLD_=131072`.
Keep the allocator fixed for performance comparisons.

## Probe the paging without rendering

The [stream probe](../demo/tools/stream_probe.gd) measures the streaming a
player waits for. It prints a `PROBE` line for the arrival of a viewer, one
for a teleport to another district, one for a flight of 4 voxels a frame
for five seconds and one for a step of 64 voxels back the way the flight
went. Each gives the time to calm, which is an empty pool and no new mesh
for half a second, counted from the arrival, the teleport, the last frame of
the flight or the step; the worst frame; the frames over 18 and 25 ms; and
the threads of the machine and of the pool. The step back brings into demand
again the blocks the flight passed: those that left are meshed again by any
terrain, and those that stayed resident are too by one that keeps no
geometry of their meshes, see `retain_mesh_geometry` below. With `--edit` it
adds a line per
stroke of the demo's brush, five at rest with an empty pool and five in
flight, with the frames and milliseconds from the stroke until one of the 27
mesh blocks around it has another mesh. A stroke the terrain cannot take is
`editable=0` and counted in `outside`; `left=1` is a stroke the flight
outran, whose block left the finest level before any mesh changed. Each line
also gives what the updates of the phase spent publishing, which is reducing
their events, building the meshes and applying the colliders that are due:
`publish_usec_max`, the worst update of the phase, `publish_usec_sum`, the
phase, `render_ops` and `render_uploads`, the render operations it applied
and the meshes among them, and `publish_usec_op` and `publish_usec_upload`,
all of it per operation and the uploads per upload. A terrain measures these
only while a script reads its statistics, which the probe does every frame.
A line ends with the two byte counts of the calm terrain:
`resident_mesh_bytes` is the capacity the meshes its resident blocks reserve,
and `retained_mesh_bytes` the capacity its pool of mesh buffers keeps for
reuse. The pool keeps at most 128 buffers and 8 MiB of their capacity, and
drops a buffer past either: a block that leaves hands its buffer to it, and
one that takes a mesh takes a buffer from it. Every line ends with what the
stream waited since the terrain began: `stream_starved_updates` is how many
updates published no event of the stream while one waited behind the meshes
edits asked for, and `longest_stream_starved_run` the most that came in a
row. Both are 0 without a budget of time, and wherever the meshes of the
edits leave the stream room in it; a line of a stroke gives them as they
stand once its mesh is shown.
The probe costs a frame what `probe_us` says. `--budget=N` is the budget in
meshes, `--budget-msec=N` the budget in milliseconds
(`mesh_upload_time_budget_usec`) and `--threads=N` the threads of the pool,
zero for none or for the automatic count; without them it takes what the demo
does, no budget in meshes, eight milliseconds and its automatic count.
`hardware_threads` is what the machine gives the process, within its CPU
affinity and cgroup quota, and `pool_threads` the count the pool has.
`--profile=low`, `medium`, `high` or `auto` is the profile of the demo,
`demo/quality.gd`. What a probe line shows of it is its levels of detail, its
view distance and the levels with colliders: the flora a profile asks for is
not in a probe that plants nothing, and the scale of its viewport in none
that renders nothing. That view distance is the setting, not the reach of the
terrain: the paragraphs on the profiles below have what each one streams.
`auto` is the profile the machine picks for itself
from its hardware threads, its memory and its adapter, and the default:
within the scope below, which gives the process one thread, it is `low`.
`profile` in a line is the one the probe ran with. The base K and the table
below were taken before the profiles existed, with what is now `high`: pass
`--profile=high` to compare with them on a machine whose `auto` is lower.

Before any probe of the demo that is started with `godot` directly, build
the library and copy it where the demo loads it from, as `demo/start.sh`
does before it launches the game, then make sure no source is newer than
the copy. From `rust/`:

```sh
cargo build --locked --release -p voxel-gdext
install -m 755 target/release/libvoxel_gdext.so demo/bin/libvoxel_gdext.so
find voxel-core/src voxel-gdext/src -newer demo/bin/libvoxel_gdext.so | wc -l
```

The last command prints 0.

The probe runs under `--max-fps 60` and exits with an error under any other
cap: a count of frames is a time only there. Start it from the root of the
repository with a private data folder. The scope below gives the process one
CPU on two cores, which is a weak machine.

```sh
d=$(mktemp -d)
timeout 240 env XDG_DATA_HOME="$d" systemd-run --user --scope --quiet \
    -p CPUQuota=100% -p MemoryMax=2G taskset -c 0-1 \
    godot --headless --max-fps 60 --path rust/demo \
    --script tools/stream_probe.gd -- --budget=0 --threads=1 --edit
rm -rf "$d"
```

It passes when the exit status is 0 and the log has a `PROBE` line each for
`arrival`, `teleport`, `flight` and `back` with `max_fps=60`, ten `PROBE
edit` lines, and neither `SCRIPT ERROR` nor `ERROR`. A terrain that does not
calm down in
60 seconds fails the probe with a `PROBE stalled` line naming what its pool
kept running, and the probe ends the process itself, since the shutdown of
such a terrain waits for its pool: the status is 137 then. One thread cannot
show the stall of the first save described below, and neither can a run
without `--edit`, which saves no block: run the probe with `--edit`,
`--threads=8` and without the scope too before trusting a build. `--fps-cap`
is an argument of `coast_bench.gd`: given to Godot it is ignored and
`Engine.max_fps` stays 0.

The base K, taken under `--max-fps 60` before this probe existed: without a
budget the arrival took 167–184 ms and the teleport 167 ms, with a worst
frame of 26.5–31.7 ms; with a budget of 6 they took 700–717 and 550 ms, with
a worst frame of 16.8–17.1 ms. A stroke took two frames at rest and one to
two in flight without a budget, and six to twelve in flight with a budget
of 6.

The two byte counts, Godot 4.8 on 32 hardware threads, `high` with its
automatic count of sixteen pool threads, `--edit` and no scope, six runs
a row: `resident_mesh_bytes` is 9 985 280 after the arrival in each, from
11 918 080 to 12 087 040 after the teleport and from 32 040 320 to
32 756 736 after the flight. `retained_mesh_bytes` is 0 after every phase
but one, 57 344 after the third flight: the buffers the leaving blocks
returned, the blocks that came took back before the terrain calmed down. The
pool does fill in between, 5 756 928 bytes on the third frame of a teleport
that printed every thirtieth, with 40 blocks between the 527 it left and the
534 it came to. A viewer that leaves takes its blocks with it, and then the
pool keeps theirs within its 8 MiB: 3 187 200 bytes in 94 buffers in one run
with the 192 blocks of a `VoxelTerrainCore` of three levels and a waves
generator, which the terrain tests of the core compare with the sum of what
their buffers reserve. A change of the mesh grid takes every mesh out of the
count at once: a `VoxelTerrain` of sixteen blocks holding 786 432 bytes
counts none after `set_mesh_block_size(32)` and keeps 786 432 in the pool,
and a `VoxelLodTerrain` of 277 blocks holding 11 874 304 counts none and
keeps 7 602 176. Within
the scope below, where `auto` is `low`, the three phases reserve 7 785 728,
10 201 856 and 28 626 944 bytes and keep none, and calm as the rows of the
table do: 150.6, 132.5 and 0 ms.

`retain_mesh_geometry` of both terrains, on by default, says whether a
resident block keeps the arrays of the mesh Godot took; `--retain-geometry=0`
turns it off, and each line of the probe names what it ran with. Godot 4.8
on one CPU within the scope below, `low` with one pool thread,
`--budget=0 --threads=1 --edit`, three runs a row of the build before the
switch (465d00050), six of this build with the switch on and six with it off,
one day: the range over the runs and one number where they agree. The build
before has no line for the step back: the probe had no step then. The rows
of this build with the switch on are those of the build before: the switch
costs nothing where it is on.

| Build | Time to calm in ms: arrival, teleport, flight, step back | Worst frame in ms: arrival, teleport, flight, step back | Frames over 18 ms, over 25 ms | `publish_usec_max` in µs: arrival, teleport, flight, step back | A stroke in frames: at rest, in flight |
|---|---|---|---|---|---|
| before the switch | 100–117, 115–116, 0, — | 17.1–17.7 | 0, 0 | 7815–7945, 7982–8052, 9015–9369, — | 2, 2 |
| this build, on | 100–118, 83–117, 0, 66 | 17.0–17.7 | 0, 0 | 7849–7972, 7985–8522, 8784–9364, 5560–5893 | 2, 2 |
| this build, off | 100–118, 116–117, 0, 82–83 | 17.0–17.8 | 0, 0 | 7279–8215, 8054–8471, 8948–9198, 9030–9055 | 2, 2 |

| Build | `resident_mesh_bytes` after the arrival, the teleport, the flight, the step back | `retained_mesh_bytes` after the arrival, the teleport, the flight, the step back |
|---|---|---|
| before the switch | 7 785 728, 10 201 856, 28 626 944, — | 0, 0, 0, — |
| this build, on | 7 785 728, 10 201 856, 28 626 944, 28 626 944 | 0, 0, 0, 0 |
| this build, off | 0, 0, 0, 0 | 6 453 760–6 640 384, 6 917 632–7 323 904, 8 382 464–8 387 584, 8 351 744–8 372 224 |

Off, no resident block holds the arrays of its mesh. What the terrain holds
is not all of that saved: as Godot takes each mesh its buffers go to the pool
of mesh buffers, which keeps them within its 8 MiB, where with the switch on
a block hands its buffers in when it leaves or takes another mesh and the
pool ends the phase empty. Both counts together are 15–17 per cent less
after the arrival, 28–32 after the teleport and 71 after the flight.

The price of that is paid wherever a block is asked for its meshes again
after it stayed resident without them: a viewer that walks back over ground
it left, or one that turns `requires_visuals` off and on. The step back of
the probe, 64 voxels after the flight, publishes 61 meshes with the switch
off and 8 with it on, takes 82–83 ms to calm against 66, spends 20.2–20.5 ms
publishing against 6.2–6.5, and has a worst update of 9030–9055 µs against
5560–5893. No frame went over 18 ms either way. The arrival, the teleport,
the flight and a stroke are as they were, since the viewer of the probe
asks for nothing again in them. In the core, a viewer of a terrain of three
levels that goes 16 voxels to the right three times, 16 back three times,
then 48 forward, 48 back and 48 forward has 432 meshes built with the
geometry retained and 586 without, 36 per cent more: the first step back
costs nothing, as the blocks it brings back had left, and each later one
builds 38 or 39 meshes more. A viewer that asks for colliders alone and then
for meshes again makes a terrain of fixed LOD build the 12 meshes of its 12
shown blocks again, and a `VoxelLodTerrain` of two levels the 110 of its 110
(runtime correctness). A world the player walks back through pays that on
every such step. The switch is for a terrain whose viewers do not come back
to what they leave, or where the memory is worth the meshes.

The probe on build bce631b00 with Godot 4.8 on 32 hardware threads, three
runs a row with the machine reserved and nine for the rows with eight
threads, the range over the runs and one number where they agree. The runs
that stalled, below, are in no number:

| Machine | Budget, threads | Time to calm in ms: arrival, teleport, flight | Worst frame in ms: arrival, teleport, flight | Frames over 18 ms, over 25 ms | A stroke in frames: at rest, in flight |
|---|---|---|---|---|---|
| one CPU on two cores | 0, 1 | 169–181, 133, 0 | 34.8–46.8, 30.1–30.9, 25.5–25.7 | 16–17, 3 | 2, 2 |
| one CPU on two cores | 6, 1 | 684, 515–517, 67 | 17.5–17.8 | 0, 0 | 2, 2–6 |
| one CPU on two cores | 6, 8 | 656–675, 482–483, 66.3–66.9 | 20.0–66.4, 17.3–26.5, 17.4–17.9 | 1–3, 0–2 | 2, 2–6 |
| no limit | 0, 8 | 79–95, 72–83, 0 | 28.5–41.9, 22.2–34.0, 19.5–27.5 | 4–16, 1–4 | 2, 2 |
| no limit | 6, 8 | 617, 466, 66.1–66.5 | 17.2–17.9 | 0, 0 | 2, 2–7 |

A budget of 6 holds every frame under 18 ms with one thread or with no
limit, and makes the arrival and the teleport take four times as long on one
CPU and six or seven with no limit. Without it hundreds of meshes are
applied in one frame and up to four frames of the three phases go over
25 ms. The flight leaves the pool nothing to finish: its calm is 0 ms without
a budget and 66 ms with one. Eight pool threads on one CPU lose to the
quota: a frame of the arrival ran to 66.4 ms. A stroke takes two frames at
rest in every row, the least there is between a stroke made before the
update of its frame and the frame after the one that applies it. The probe
costs a frame at most 0.52 ms in every row but the one with eight threads on
one CPU, where the main thread shares the two cores with the pool and one
call of it measured 6.0 ms.

The probe with the automatic count, the demo's own since it stopped setting
eight: Godot 4.8, two runs a row and a budget of 6. `hardware_threads` gives 1
on one CPU, where the operating system counts 32, and 32 with no limit, so the
pool has one thread there and 16 here.

| Machine | Budget, threads | Time to calm in ms: arrival, teleport, flight | Worst frame in ms: arrival, teleport, flight | Frames over 18 ms, over 25 ms |
|---|---|---|---|---|
| one CPU on two cores | 6, 1 automatic | 684–701, 516, 66–67 | 17.3–17.8 | 0, 0 |
| no limit | 6, 16 automatic | 617–618, 466, 67 | 17.2–17.8 | 0, 0 |

The calm is that of the rows above with one thread set on one CPU and with
eight and no limit. Taken the same way on build bce631b00, before the change
and once each, eight threads on one CPU calmed in 650 and 483 ms, against 684
and 516 with one, and cost a frame of 30.0 ms; with no limit eight gave 617
and 466 ms. On that build the probe printed `hardware_threads=32` on one CPU.

The profiles of `demo/quality.gd` on build ea5755a13 with the budget of eight
milliseconds, `--threads=8` on 32 hardware threads and `--threads=1` in the
scope, three runs a row with the machine reserved: the range over the runs
and one number where they agree. `high` is the terrain of every row above.
`medium` keeps its five levels and leaves colliders on LOD 0 only; `low` has
four levels, colliders on LOD 0 only and the viewer's distance at 80 voxels,
which is below one chunk of its last level and streams what 128 does. Within
the scope `auto` picks `low`, and a run without `--profile` there gave the
row of it, once. Publication is `publish_usec_sum` of the phase.

| Machine | Profile | Time to calm in ms: arrival, teleport, flight | Publication in ms: arrival, flight | Worst frame in ms: arrival, teleport, flight | Frames over 18 ms, over 25 ms |
|---|---|---|---|---|---|
| one CPU on two cores | low | 150, 133, 0 | 15.0–15.2, 373–374 | 16.8–17.0, 16.8, 17.1–17.4 | 0, 0 |
| one CPU on two cores | medium | 167–184, 150, 0 | 17.4–28.7, 372–374 | 16.8, 16.8, 16.8–17.1 | 0, 0 |
| one CPU on two cores | high | 217–234, 166, 0 | 42.5–43.9, 557–567 | 16.7–17.1, 16.8–16.9, 16.8–17.1 | 0, 0 |
| no limit | low | 84, 100, 0 | 14.3–15.8, 368–390 | 16.8–17.0, 16.7–17.1, 16.8–17.1 | 0, 0 |
| no limit | medium | 100, 100, 0 | 16.7–18.2, 373–382 | 16.7–16.8, 16.7–16.8, 16.8–16.9 | 0, 0 |
| no limit | high | 150, 116–133, 0 | 43.3–45.8, 580–596 | 16.8–16.9, 16.8–16.9, 17.3–18.9 | 0–1, 0 |

What a profile saves is the colliders: `medium` publishes the 200 meshes of
the arrival that `high` does in 36–68 per cent of the time, and `low` 152 of
them in 31–36. Against `high`, `low` shortens the arrival by a third in the
scope and by 44 per cent with no limit, and `medium` by 22 and by 33. No
frame went over 25 ms in any run.

On build 3b25a233f, with the flora and the viewport of the demo also by
profile, three runs a row for each of `low` and `medium` in the scope with
`--threads=1`, the budget of eight milliseconds and none in meshes, taken
twice: the range over the six runs of each. The probe plants nothing and
renders nothing, so the two are not in its lines, and the rows agree with
those above.

| Machine | Profile | Time to calm in ms: arrival, teleport, flight | Publication in ms: arrival, flight | Worst frame in ms: arrival, teleport, flight | Frames over 18 ms, over 25 ms |
|---|---|---|---|---|---|
| one CPU on two cores | low | 150, 116–133, 0 | 14.3–15.5, 375–381 | 16.7–17.5, 16.7–17.2, 17.0–17.7 | 0, 0 |
| one CPU on two cores | medium | 167, 149–150, 0 | 16.4–17.6, 367–386 | 16.7–17.3, 16.8–18.2, 17.0–17.9 | 0–1, 0 |

No frame went over 25 ms in any of the twelve runs; one teleport on `medium`
went over 18 ms, at 18.2.

On the build after 1019568f8 `medium` went from five levels to the four of
`low`, and the viewer's distance of both is 128 voxels, one chunk of their
last level: what they stream, where the `low` of the rows above had 80 and
streamed the same. What a profile decides for the terrain is its count of
levels. A level takes at least one chunk of distance, 16 voxels:
`compute_lod_clipboxes` in `voxel-core/src/terrain/lod_clipbox.rs` rounds
`lod_distance` and `secondary_lod_distance` down to chunks and takes one
chunk where fewer are given, and the view distance of the viewer only widens
the last level, from its one chunk up. Five levels stream the same at 64, 128
and 192 voxels, so the `medium` of the rows above streamed the terrain of
`high` and differed from it in colliders only. A level fills four to six
chunks a side once its box is rounded to even sizes and merged with the
padded parent of the finer level: at the opening pose the boxes of LOD 0 to 4
are 4×4×4, 4×6×6, 4×6×6, 4×4×6 and 4×2×5 chunks, 64, 144, 144, 96 and 40
positions, of which 14, 52, 47, 47 and 40 carry a mesh.

The quality check, `demo/tools/quality_check.gd`, counts the meshes and the
vertices of a terrain arriving fresh at each of three poses, the first,
second and fifth of the explore route. Before is 1019568f8, after is this
build; the share is of the vertices of `high` at the pose.

| Pose | `high`: meshes, vertices | `low`, before and after | `medium`, before | `medium`, after |
|---|---|---|---|---|
| (11, 24, 20) | 200, 127 480 | 152, 98 664 (77.4 per cent) | 200, 127 480 (100) | 152, 98 664 (77.4) |
| (7, 9, −23) | 213, 128 962 | 165, 99 775 (77.4) | 213, 128 962 (100) | 165, 99 775 (77.4) |
| (−84, 36, −77) | 282, 194 396 | 210, 150 388 (77.4) | 282, 194 396 (100) | 210, 150 388 (77.4) |

The probe on this build for `medium`, three runs a row in the scope with
`--threads=1` and with no limit and `--threads=8`, taken twice, the budget of
eight milliseconds and none in meshes, the machine reserved: the range over
the six runs of each and one number where they agree. The probe plants
nothing and renders nothing. The rows agree with those of `low` above:
`medium` streams its terrain, where the five levels of its rows above calmed
in 167–184 and 149–150 in the scope and in 100 and 100 with no limit.

| Machine | Profile | Time to calm in ms: arrival, teleport, flight | Publication in ms: arrival, flight | Worst frame in ms: arrival, teleport, flight | Frames over 18 ms, over 25 ms |
|---|---|---|---|---|---|
| one CPU on two cores | medium | 117–167, 116–134, 0 | 11.2–17.6, 371–385 | 17.1–17.4, 17.1–17.4, 17.4–17.7 | 0, 0 |
| no limit | medium | 84, 99–100, 0 | 13.9–15.3, 385–396 | 17.1–17.8, 17.1–17.4, 17.4–17.9 | 0, 0 |

No frame went over 18 ms in any of the twelve runs.

The last level of `high`, of 16-voxel cells, reaches 501 to 750 voxels each
way over the nine poses of the route, past the fog, which closes at 342
(`demo/art/atmosphere.gd`). The last level of `low` and `medium`, of 8-voxel
cells, reaches 245 to 366, most of the way into it.

Half for `low` and three quarters for `medium` are not to be had from the
settings of a terrain. A level's distance is in whole chunks, one at least,
and the 24 voxels of the demo is that one chunk. A level's box is four to six
chunks a side: one chunk each way is three, the rounding to even sizes makes
four, and the rule that keeps a chunk of a level between the levels below and
above it adds the padded parent of the finer level's box, up to six. At the
opening pose the five levels carry 6, 22, 28, 25 and 19 per cent of the
vertices, about a quarter each but the finest, and dropping the fifth level
takes 22.6, no more: the fourth then becomes the last and loses the rounding,
and 47 meshes become 39. So over the nine poses, a fresh terrain at each,
four levels are 69.6 to 77.4 per cent of the five of `high` in vertices, and
77.4 at the three poses of the check. Three levels with the viewer at 128
voxels are 36 to 56 per cent, 70 408 vertices and 55.2 per cent at the
opening pose, and end the terrain 131 to 189 voxels from the viewer, where
the fog, which runs from 48 to 342, is less than half way closed; at 64
voxels they are 29 to 52 per cent, 64 809 and 50.8, and end it 115 to 174
voxels from the viewer.

So `low` and `medium` keep four levels. The quality check holds the terrain
of both to four fifths of `high` and the flora to half and three quarters,
and prints at each pose that the terrain of neither has reached the half and
the three quarters asked of it. What remains is for the core and for the look
of `low`: three levels for `low` only together with a fog by profile, since
at 131 to 189 voxels the edge of the world is in sight. That is a decision on
how `low` looks, and the user's to make.

With eight pool threads the flight after the strokes used to stall, whatever
the row: the pool kept seven loads and a save running and none finished, some
4,830 tasks waited, the viewer's blocks of the two finest levels never loaded
and every stroke was refused as not editable. On build bce631b00, over nine
runs a row, it stalled in four with a budget of 6 and no limit, in one with a
budget of 6 on one CPU and in none without a budget. The cause was the first
save into a directory that did not exist when the loads began, as the stacks
of the threads, taken under `gdb` in a stalled run, showed: `ensure_meta_loaded`
held the meta mutex of the region stream and asked for its forest lock, which
`persist_meta_from_block` held while it asked for the meta mutex. The demo
has the same condition: `archive.gd` makes the folder of the save and the
first save makes the folder of the terrain. Only `--edit` can show it: a
stroke is what makes the terrain save, and without the strokes the probe
writes no block. The region stream now takes its forest before its meta on
both paths. A test of `voxel-core` sets seven loads against a first save into
a directory that does not exist, a hundred times under a deadline of ten
seconds each; with the load taking its meta before its forest, as before, it
fails at that deadline in every run, in a debug and in a release build, and
the stacks of its threads under `gdb` are the two above. On 16251a059 without
the change, with `--budget=6 --threads=8 --edit` on 32 hardware threads and
no limit, the probe stalled in two of nine runs. With the change it stalled
in none of nine with `--edit` and of nine without, the arrival calming in
616.8–617.5 ms, the teleport in 465.5–466.9 and the flight in 66.1–67.4,
with a worst frame of 17.0–17.9 ms, no frame over 18 ms and a stroke in the
frames of the table. On one CPU, in the scope of the table, nine runs with
`--edit` stalled neither without the change nor with it; after it the
arrival calmed in 634–676 ms, the teleport in 482–483 and the flight in
66.4–67.3, with a worst frame of 58.0 ms, as in that row. A row with one
thread cannot show such a stall, and the locks do not depend on the budget,
so run the probe with `--edit` and eight threads, without the scope too,
before trusting a build.

What a publication costs, on the working tree of 2c68408d2 with Godot 4.8 on
32 hardware threads, the automatic count and no scope, each run once a row
with the machine reserved. An upload is the mesh of a block, and its collider
on the two levels that have one; the other operations change an activity or a
transition mask or remove a block.

| Run | Phase | Publication in ms: worst update, the phase | Operations, uploads | In µs: an operation, an upload |
|---|---|---|---|---|
| budget 6 | arrival | 5.2, 54.3 | 842, 200 | 65, 246 |
| budget 6 | teleport | 5.6, 42.3 | 1288, 147 | 33, 261 |
| budget 6 | flight | 7.2, 656.6 | 9100, 1063 | 72, 576 |
| budget 6, `--edit` | arrival | 5.2, 55.7 | 864, 200 | 65, 250 |
| budget 6, `--edit` | teleport | 4.3, 40.6 | 1302, 147 | 31, 252 |
| budget 6, `--edit` | flight | 6.8, 645.4 | 9081, 1063 | 71, 567 |
| budget 0, `--edit` | arrival | 39.9, 40.4 | 792, 200 | 51, 187 |
| budget 0, `--edit` | teleport | 31.1, 32.3 | 1257, 147 | 26, 206 |
| budget 0, `--edit` | flight | 25.7, 563.6 | 8808, 1063 | 64, 492 |

An upload took 190–260 µs while the viewer stood still and 490–580 µs in
the flight, whose uploads are mostly the two levels with a collider, and the
other operations 2–9 µs each. The worst update published 4.3–7.2 ms with a
budget of 6. Without one, one update of the arrival published 200 meshes and
592 other operations in 39.9 ms, in a frame of 40.6 ms, and fourteen frames
of the flight went over 18 ms. The timers cost the idle update of a terrain
about 0.23 µs while its statistics are read, 645 ns against 417 ns in the
`3-LOD converged` bench of `variable_lod_bench`, and nothing a run can tell
from the noise when none reads them: in 38 rounds alternated with the build of
2c68408d2, on one core and unpinned, the update after them took 1.5 ns more at
the median and 0.1 ns at the mean, a single round from 12.5 ns less to
17.5 ns more.

The time budget of the publication, on the working tree of f74745838 with the
gate in it, with Godot 4.8 on one CPU shared by two cores under `--max-fps
60`, the automatic count, which is one thread there, three runs a
configuration. `mesh_upload_time_budget_usec` holds the mesh events an update
reports to a time: one is published whatever it costs and the rest in the
updates after, the oldest first. The probe takes it as `--budget-msec=N`. A
time budget of 8000 µs is what the demo sets, with no budget in meshes. The
rows of six meshes and of no budget were taken with `--budget-msec=0`, since
the probe takes the demo's eight milliseconds without the argument.

| Budget | Time to calm in ms: arrival, teleport, flight | Worst frame in ms: arrival, teleport, flight | The worst update's publication in ms: arrival, teleport, flight |
|---|---|---|---|
| 6 meshes | 667–684, 499–517, 66–67 | 17.2–17.4, 17.2–17.3, 17.4–17.9 | 3.9–5.3, 4.1–5.5, 6.9–7.0 |
| none | 166–169, 133–135, 0 | 29.2–33.6, 30.3–35.2, 25.5–26.6 | 29–33, 30–35, 25–26 |
| 2000 µs | 500–518, 382–399, 117–133 | 17.2–17.4, 17.2–17.4, 17.6–17.8 | 2.9–3.4, 2.8–2.9, 3.8–4.1 |
| 4000 µs | 300–318, 249, 33 | 17.3–17.4, 17.1–17.3, 17.5–17.7 | 4.6–5.0, 4.6–4.7, 5.9–6.0 |
| 6000 µs | 234–251, 200, 0 | 17.2–17.5, 17.1–17.3, 17.5–17.6 | 6.7–6.8, 6.6–6.7, 7.5–8.0 |
| 8000 µs | 217, 166–167, 0 | 17.1–17.3, 17.1–17.3, 17.3–17.9 | 8.7–9.5, 8.6–8.8, 9.1–10.4 |

No frame of a time budget went over 18 or 25 ms, as with six meshes. The
publication of an update ends a mesh over its budget, which is the one that
always comes: 0.6–2.4 ms past it at 8000 µs. Six meshes an update calmed the
arrival in 667–684 ms and the teleport in 499–517; 8000 µs in 217 and
166–167, and no budget in 166–169 and 133–135. The time budget is thus
3.0–3.2 times quicker than the count on one CPU, and 1.2–1.3 times slower
than no budget, whose frames ran to 36 ms. A budget of 2000 µs is 1.3–1.4
times quicker than the count; the calm shrinks with the budget from 4000 µs
on, 300–318, 234–251 and 217 ms on the arrival and 249, 200 and 166–167 ms
on the teleport, while the worst frame stays within 0.3 ms of the count's.

The four other times of the statistics were taken by a probe outside the
repository, on the terrain of this probe over 600 frames under `--max-fps 60`,
twice with the machine reserved: telling the blocks apart and committing took
302–305 ms, making the tasks to load 10.1–10.3 and those to mesh 17.7–18.7,
and taking back what the workers finished 108–111. The planner makes the
tasks of both kinds inside its commit, and the time of each is in the key of
its request, not in the first; until it was, the tasks to load showed
0.25–0.27 ms for the same frames.

The mesh of an edit goes ahead of the stream, on the working tree of 9f9edb966
with the change in it, with Godot 4.8 on one CPU shared by two cores under
`--max-fps 60`, the automatic count and `--edit`. A stroke of the brush used
to wait behind the meshes the stream had finished: the core applied the
completions in the order they came and the gate gave the events in the order
they were reported, so under a budget a stroke took the first slot after all
of them. The snapshot of a mesh now says whether an edit asked for it. The
core moves those results to the front of its inbox before it takes the prefix
the budget in meshes allows, and the gate gives such an event first in a
batch of the time budget, unless an event of the same block waits before it;
everything else keeps its order. Three runs a row for each library, with the
machine reserved; the rows without a time budget were taken with
`--budget-msec=0` and those with six meshes with `--budget=6`. The strokes
in flight are the five of a run, the range over the runs where they differ.

| Budget | Library | A stroke in flight, in frames | At rest | Time to calm in ms: arrival, teleport, flight | Worst frame in ms: arrival, teleport, flight |
|---|---|---|---|---|---|
| 6 meshes | 9f9edb966 | 6, 5, 2, 2, 2 | 2 | 683.7–684.8, 516.0–516.7, 66.2–67.4 | 17.3–17.4, 17.2–17.3, 17.4–17.8 |
| 6 meshes | the change | 2, 2, 2, 2, 2 | 2 | 666.9–667.0, 483.0–483.1, 66.6–66.7 | 16.8–17.3, 16.7, 16.8–17.2 |
| 8000 µs | 9f9edb966 | 2, 3, 2, 2, 2 | 2 | 216.9–217.6, 165.3–166.7, 0 | 17.2–17.7, 17.3–17.6, 17.5–17.6 |
| 8000 µs | the change | 2, 2, 2, 2, 2 | 2 | 166.9, 132.9–133.1, 0 | 16.8–17.0, 16.8, 16.8–18.1 |
| 6000 µs | 9f9edb966 | 2, 3–4, 2, 1, 2 | 2 | 233.7–250.5, 199.5–199.8, 0 | 17.2–17.3, 17.2–17.6, 17.4–17.8 |
| 6000 µs | the change | 2, 2, 2–3, 2, 2 | 2 | 183.5–183.6, 133.1–149.7, 0 | 16.8, 16.7–16.8, 16.8–16.9 |
| none | 9f9edb966 | 2, 2, 2, 2, 2 | 2 | 165.6–175.8, 132.0–132.7, 0 | 25.6–42.3, 30.1–31.0, 25.3–25.9 |
| none | the change | 2, 2, 2, 2, 2 | 2 | 133.5–134.2, 99.6–103.2, 0 | 28.3–32.6, 16.7–20.3, 18.3–20.3 |

With six meshes an update a stroke in flight took 99.0–99.7 ms in 6 frames
and 83.0–83.8 in 5 before the change, and 33.1–33.6 ms in 2 after it, the
least there is and what no budget gives; at rest it takes 2 in every row.
The two series did not see the same machine: the row without a budget, which
the change does not touch, calmed the arrival in 165.6–175.8 ms before and in
133.5–134.2 after, and its flight had 13–14 frames over 18 ms before and 1–2
after. So a budget is compared with the row without one of its own series:
8000 µs took 1.23–1.31 times as long as no budget on the arrival and
1.25–1.26 on the teleport before the change, and 1.24–1.25 and 1.29–1.34
after. No frame of a budget went over 25 ms in either series, and none over
18 ms but one flight of the 8000 µs row after the change. The two libraries
ran in two series, not in turn in one; a run that compares their calm is to
interleave them.

The meshes of edits keep the first place in every batch, and the gate counts
what the stream waits, on the working tree of 3a04dea9c with the change in it.
A batch gives every mesh an edit asked for ahead of the events of the
stream, in their order, each taking the place of the older meshes of its
block the stream had waiting, and
looks for each from the place of the one before, not from the front of the
queue each time. Where the meshes of the edits an update reports cost as
much as the budget of time, no event of the stream fits behind them: the
stream waits for as long as the edits keep coming, as it did before the
change, and what a player made is not made to wait for it. The statistics
say when that happens, and the stream probe prints it. The numbers here are
of the sequences the tests of the gate run, on a clock a test moves that
reads one millisecond each time, so that a budget of as many milliseconds
fits as many events; the gate before the change and the change ran under the
same clock, and none is a number of a run in Godot.

| What each of 400 updates reports | What a batch fits | Meshes of edits published, the longest an edit waited in updates, events of the stream published | The stream waited: updates, the most in a row |
|---|---|---|---|
| 8 edits and 8 of the stream | 8 events | 3200, 0, 0 | 400, 400 |
| 8 edits and 1 of the stream | 8 events | 3200, 0, 0 | 400, 400 |
| 8 edits and 8 of the stream | 12 events | 3200, 0, 1600 | 0, 0 |
| 4 edits and 8 of the stream | 8 events | 1600, 0, 1600 | 0, 0 |
| An edit in every other update, and 1 of the stream in each | 1 event | 200, 0, 200 | 200, 1 |

The gate before the change and the change publish the same in every row:
where the stream reports other blocks than the edits do, the change adds the
two counts and nothing else to what comes out. In the first
two rows the edits fill the batch, and the stream gets nothing in 400 updates;
over 6400 updates of one edit and one of the stream under one event it gets
nothing either, and both counts are 6400. In the third and fourth the budget
leaves the stream four events an update, and it does not wait for one. In
the last row every edit comes out in the update that reports it, and each
of the 200 updates that holds one counts, none in a row with another. A
stroke shows as many of its meshes as the budget fits in an update, the
oldest first and with nothing of the stream between: 27 meshes take four
updates of 8, 8, 8 and 3 under a budget of 8 events, and 14 updates under
one of 2, where the stream waits 3 and 13 updates, as before the change.

The stream probe, on the working tree with the change, with Godot 4.8 on a
machine that gives the process 32 threads, `--edit` and one run per set of
arguments, without the scope: these are not measurements under the protocol.
With the demo's budget of 8000 µs and one thread in the pool every line
gives 0 and 0, and a stroke shows in 2 frames at rest and in flight. With
`--budget-msec=1` the strokes at rest give 0 and 0 in 2 frames. In flight,
with one thread, they give 1, 7, 12, 14 and 21 updates, the most in a row
1, 3, 4, 4 and 6, in 24, 54, 92, 129 and 164 frames; with eight threads,
2, 6, 11, 16 and 22, the most in a row 1, 2, 5, 5 and 5, in 23, 51, 89,
130 and 163 frames. So the meshes of a stroke in flight fill that budget
for a few updates each, and the stream sees it. The publication of a stroke
takes those few updates, and its latency does not change with the threads of
the pool: most of it is elsewhere, and where is not decided by this probe.
The committed library, built from 3a04dea9c, gives under the same arguments
28, 57, 93, 133 and 167 frames with one thread and 24, 52, 85, 125 and 154
with eight, and 2 frames with the demo's budget: one run each, and the
change moves none of it beyond a few frames either way.
The latency of a stroke where one mesh costs the budget on a weak machine is
measured under the scope in the next paragraph.

The release gate on `858322359`, the build the hardening ends with, on the
library that names it: every line of these runs begins
`PROBE build=858322359`. Godot 4.8 on one CPU shared by two cores under
`--max-fps 60`, the automatic count, which is one thread there, and the
profile `auto` picks there, `low`. Three runs a row for each row of the
tables, another session sharing the machine, the range over the runs and one
number where they agree.

| Budget | Time to calm in ms: arrival, teleport, flight, step back | Worst frame in ms | Frames over 18 ms, over 25 ms | The worst update's publication in µs: arrival, teleport, flight, step back |
|---|---|---|---|---|
| 8000 µs | 100.2, 83.0–83.1, 0, 66.3–66.5 | 16.8–17.4 | 0, 0 | 7897–7938, 8045–8396, 8358–8382, 3846–4199 |
| none | 100.2–100.3, 83.0–83.1, 0, 66.4–66.5 | 16.7–17.1 | 0, 0 | 9112–9418, 9409–9868, 10387–10607, 3968–4489 |

| Budget, `--edit` | Time to calm in ms: arrival, teleport, flight, step back | Worst frame in ms | A stroke in flight | At rest |
|---|---|---|---|---|
| 8000 µs | 100.2, 82.5–83.2, 0, 66.4–66.5 | 16.7–17.2 | 2 frames, 33.0–33.3 ms | 2 frames, 32.8–33.3 ms |
| none | 100.2, 82.9–83.1, 0, 66.4–66.5 | 16.7–17.2 | 2 frames, 33.0–33.2 ms | 2 frames, 33.0–33.2 ms |

On this build the budget of eight milliseconds costs no time on K in `low`:
the arrival and the teleport calm as they do without one, no frame goes over
18 ms either way, and every stroke of the fifteen in flight and the fifteen
at rest shows in 2 frames under either budget, none refused and none
outrun, the stream waiting no update. The worst update is under the budget
at the arrival and up to 0.43 ms over it at the teleport; no frame of the
profiles below went over 25 ms either.

The costliest operation of a publication on K. The probe prints averages
and takes no budget under a millisecond, so this was read by a throwaway
copy of it, outside the repository: the same phases with the budget at one
microsecond, where the gate gives an update one mesh event, and a line with
what each update published. No update uploaded more than one mesh. Three
runs without strokes and one with, the range over the three and the one with
strokes in parentheses.

| Phase | The costliest upload alone in µs | The publication of its update in µs | An update of other operations, at most in µs |
|---|---|---|---|
| arrival | 970–1422 (807) | 990–1437 (857) | 0 |
| teleport | 1411–1859 (1665) | 1424–1873 (1682) | 303–331 (310) |
| flight, 60 frames | 1441–1479 (1567) | 1455–1494 (1587) | 112–149 (125) |
| step back | 838–1491 (1337) | 849–1505 (1355) | 322–338 (324) |

So a mesh with its collider costs up to 1.86 ms on one CPU, and the worst
update under the demo's budget, at most 0.43 ms over it at the teleport and
1.16 in a flight with strokes, is inside one operation. The same copy under
the demo's budget, three runs without strokes and three with, calmed as the
table above and showed every stroke in 2 frames. The count budget of six
meshes, `--budget=6 --budget-msec=0`, calms in 500.2–500.3 and 383.0–383.2
ms, 83.0–83.5 in the flight and 83.0–83.2 after the step, with a worst
frame of 17.5 ms and none over 18: the demo's budget is 5 and 4.6 times
quicker at the arrival and the teleport.

| Profile, the demo's budget | Time to calm in ms: arrival, teleport, flight, step back | Worst frame in ms | Frames over 18 ms, over 25 ms |
|---|---|---|---|
| `low` | 100.2, 83.0–83.1, 0, 66.3–66.5 | 16.8–17.4 | 0, 0 |
| `medium` | 100.2–100.3, 83.1–83.2, 0, 66.3–66.5 | 16.7–17.5 | 0, 0 |
| `high` | 133.6, 99.8–99.9, 0, 65.8–66.5 | 16.7–17.2 | 0, 0 |

`medium` streams the terrain of `low`, as above, and calms as it does;
`high` takes 133.6 and 99.8–99.9 ms and publishes the 200 meshes of its
arrival in 29.4–30.8 ms, where `low` publishes its 152 in 10.7–11.1.

With `--retain-geometry=0`, three runs a row, the same budget and profile:

| Build | `resident_mesh_bytes` after the arrival, the teleport, the flight, the step back | `retained_mesh_bytes` after the four | Time to calm in ms: arrival, teleport, flight, step back |
|---|---|---|---|
| `858322359`, off | 0, 0, 0, 0 | 6 547 968–6 598 144, 7 184 384–7 199 744, 8 371 200–8 388 608, 8 335 360–8 380 416 | 100.2–100.3, 83.0–83.1, 0, 66.4 |

The step back of these runs calms in 66.4 ms with 61 meshes and 14.0–14.6 ms
of publication, where the table above has 82–83 ms for it: on this build the
step costs nothing in time to calm with the arrays released, and the arrival,
the teleport and the flight are as they are with the switch on. No frame went
over 18 ms. [RELEASE_GATE.md](RELEASE_GATE.md) reads these numbers against
the criteria of the plan.

## Profile edit snapshots

The [volume probe](../scripts/bench-volume-edits.gd) runs entirely on
the CPU. From `rust/`, [compare two trusted demo ZIPs](../scripts/compare-volume-edits.py)
with a Godot version supported by both. Use a fresh output directory.

```sh
GODOT=/path/to/godot python3 scripts/compare-volume-edits.py \
    --before /path/to/old/Rivenfjord-linux-x86_64.zip \
    --after target/packages/Rivenfjord-linux-x86_64.zip \
    --pairs 6 --output target/measure/object-edits
```

The script alternates build order, isolates user data per process and
compares all non-timing rows, including geometry and save checksums.
It writes one JSON file per process and a `timings.csv` with medians and
nearest-rank p95 values across the individual operations. To inspect one
extracted build manually, use the commands below.

```sh
demo=/path/to/Rivenfjord
data=$(mktemp -d)
XDG_DATA_HOME="$data" bash "$demo/start.sh" --headless \
    --script "$PWD/scripts/bench-volume-edits.gd"
cp "$data/godot/app_userdata/Rivenfjord/volume-edits.json" "$data/local.json"
XDG_DATA_HOME="$data" bash "$demo/start.sh" --headless \
    --script "$PWD/scripts/bench-volume-edits.gd" -- --split
cp "$data/godot/app_userdata/Rivenfjord/volume-edits.json" "$data/split.json"
XDG_DATA_HOME="$data" bash "$demo/start.sh" --headless \
    --script "$PWD/scripts/bench-volume-edits.gd" -- --remesh
cp "$data/godot/app_userdata/Rivenfjord/volume-edits.json" "$data/remesh.json"
```

Require `VOLUME EDITS PASS`, a clean exit and matching sample counts,
hashes and work counters between builds. Each process excludes the bake
and one warm-up cycle per grid. Alternate the order of the two builds
across pairs. The local workload keeps an undo snapshot through each
cut, build and restore. It times the snapshot and brush, synchronous
remesh and draining of tile meshes and faces, delta encoding and replay.
The split workload releases the top of a box after a horizontal cut.
It times support and meshing together, then computes compound boxes,
encodes both objects and reloads them. The final dense edit removes
a fresh box without a support pass or mesh rebuild. The remesh workload
cuts once, then rebuilds every tile in Smooth and Blocky. It times the
native rebuild and the creation of Godot meshes and face arrays separately.
All timers use microseconds. The probe does not install collision nodes
or render frames.

Run `cargo test --locked -p voxel-core --test destruction_allocation_guard -- --nocapture`
to measure allocation requests separately. The test counts the full size
of a reallocation request. Its totals differ from live memory and RSS.

## Compare physical fragments

The [physics probe](../scripts/bench-debris-physics.gd) perforates and
severs 64 imported Blender panels. It waits for the debris pool, resets
the initial poses and velocities, then measures wall time across 480
physics callbacks. Run from `rust/` with each extracted demo's launcher.

```sh
data=$(mktemp -d)
XDG_DATA_HOME="$data" bash /path/to/Rivenfjord/start.sh --headless \
    --disable-vsync --fixed-fps 60 --script "$PWD/scripts/bench-debris-physics.gd" \
    -- "$PWD/voxel-gdext/tests/fixtures/panel.glb"
cat "$data/godot/app_userdata/Rivenfjord/physics.json"
```

Use the standard Jolt archive and the comparison build from
`python3 scripts/package-fjord.py --godot-physics`. Confirm that `backend` differs.
The fixed simulation step makes each trial cover eight seconds of
simulation. The elapsed intervals include scene processing and data
collection. Never convert these numbers into a graphics benchmark.

## Workloads

| Name | Operation and evidence |
|---|---|
| `legacy` | Runs the unchanged `--stress` route in `tools/expedition.gd` with its original checks and one-second warm-up. Includes the cabin, cave, terrain edits, save and distant flight. Use this same route for pre-change comparisons. |
| `explore` | A 36-second loop past the house, shoreline, bridge, court and high overlook. Requires travel and meshed terrain. |
| `stream` | A circular flight at 120 m/s horizontal speed over a 2 km diameter. Requires both new blocks and unloads. |
| `voxelize` | First hits on 9,216-triangle torus meshes in pairs. Each pair gets a distinct scale and shares a bake. Requires real cache hits and misses, fewer solid samples after cutting and publication of updated geometry. |
| `edit` | Repeated cuts and restorations at the centre of NorthWall1. Requests run at up to 20 Hz and wait for the actor's changed signal and a subsequent frame. Each cut must remove material and each restoration must recover the initial solid count. |
| `collapse` | Issues ten structural cuts in the same frame against tower, bridge and curtain foundations. Measures the first second of impact separately from settling and can repeat after the live queues drain and the fortress resets. Requires structural loss and rigid body motion. |
| `debris` | Staggers the same cuts by 140 ms, then raycasts and cuts live fragments. Checks secondary hits, motion and at least 24 active fragments, or the configured pool limit if lower. A support that is still rebuilding the impact of an earlier fragment is waited for, for at most two seconds in all. |
| `debris5` | Opt-in comparison. Staggers the ten supports as above, requires exactly five sequential debris edits in one wave, and keeps the same minimum active load. `debris_edit_to_next_frame` measures acceptance to the frame that observes the end of the pending edit, including retirement. Target geometry and trajectories can vary. |
| `save` | Cuts a wall and calls the normal terrain and sidecar save. Clears the fortress, reopens the committed sidecar from disk, reloads the fortress and checks the wall's remaining solid count and mesh mode. Requires two complete cycles. This measures a live fortress reload. Use the separate restart checks for terrain persistence across processes. |
| `endurance` | Loops between six seconds of edits and a 24-second flight that crosses the streaming boundary and returns. Requires edits, repairs, travel and terrain unloads. Compare memory, object counts and queues at matching points in successive loops; [endurance-growth.py](../scripts/endurance-growth.py) judges a report. |

`--mode` selects Smooth or Blocky for strokes sent by the benchmark. Ambient
world objects retain their normal setup. The legacy route has no mode switch.
Warm-up starts once the playable world has loaded. The timed interval includes
work submission, updates, resets and completion of outstanding jobs. The
`drain` phase can extend a run past its requested duration. Every completed
30-second endurance circuit must include cuts, repairs, loads, unloads and
mesh builds. Keep the process log even when a JSON file was written.
A software Vulkan viewport writes a separate `coast-software-*.json`
report with `software_renderer` enabled. The GPU runner and plotter reject
these reports. The software run can still exercise the actual scene.
A success marker
means the workload and measurement checks passed. Compare FPS to the product
goals separately, including the worst rolling second under collapse.

## Product goals

The goals are numbers for a scene of the Teardown class: a streamed world
whose terrain and every object cut, collapse and persist as voxels. They are
this project's reading of that class, not measurements of the game. Each is
a field of the reports at 1920 × 1080 in Smooth mode on the reference machine
of the protocol. A release meets a goal when every repeat of its workload
meets it; a single trial is one observation, not a verdict.

| Goal | Workload | Measure | Target |
|---|---|---|---|
| No second drops | every workload, uncapped | worst rolling second | at least 60 FPS |
| A cut is seen at once | `edit`, `save`, `voxelize` at `--frame-cap 60` | next frame p50, then p95 | within two frames of the cap (33.3 ms at 60), then within three (50 ms) |
| A collapse costs no long frame | `collapse`, `debris` at `--frame-cap 60` | frame time p99, then maximum | at most 20 ms, then 50 ms |
| Objects are ready at load | `voxelize` | `prepare_execution` p95 of a 9,216-triangle model | at most 50 ms |
| Damage persists | `save` | the checks of the workload | pass |
| Nothing accumulates | `endurance` | resident memory and object counts at one point of successive loops | no rise after the first three loops |

Exploration also has a comfort goal of 144 FPS uncapped and editing one of
120 FPS. The capped frame time carries the jitter of the cap, so its p99
may exceed one frame, 16.7 ms at 60, by about a fifth. The newest
measurement is the newest report under [benchmarks](benchmarks/): it
records the build it names.

A trial gets a private data folder, so the engine compiles the shaders and
pipelines that the first cut of a fortress uses anew in every process. It
was the longest frame of such a trial at a cap: 41–46 ms in the
[first goal measurement](benchmarks/teardown/README.md), which belongs to
the first launch of a game (the same trial run again on the same folder
had no frame above 18 ms). The demo draws the materials of a publication
while it loads now, and the longest frame of `edit` and `save` is 16.9–17.6 ms
in the [second](benchmarks/teardown-2/README.md), 16.9–17.2 ms in the
[third](benchmarks/teardown-3/README.md) and 17.1–17.6 ms in the
[fourth](benchmarks/teardown-4/README.md). A game that does not
draw them pays the compilation in its first cut: the maximum of a capped
trial measures what the measured build does about it, and a report should
say which of the two it shows.

The `endurance` workload is judged by
[endurance-growth.py](../scripts/endurance-growth.py). One circuit is 30
seconds: six of cuts and repairs on the wall, then a flight that crosses
the streaming boundary and returns; 600 seconds give twenty. The script
takes the level of each completed circuit at the same point of it, the
start of its cuts, and compares every circuit after the third with the
third. A metric rises when a later circuit is above the third by more
than its tolerance: 16 MiB and 1% of the third for resident and for video
memory, two blocks, four objects, two orphan nodes and 5%, and two bodies
in the physics server. The exit code is 0 when nothing rises, 1 when
something does, and 2 when the report cannot be judged: fewer than four
circuits, a trial that failed, a software viewport, or a run without the
process check. Where a matching point carries the memory probes, the
script judges resident memory without the meter's storage and prints, over
loops 3..N, the slopes of RSS, of that storage, of what Godot accounts and
of each without the meter.

The [third goal measurement](benchmarks/teardown-3/README.md#nothing-accumulates)
is the first with this workload on the GPU. Its twenty circuits pass the
rule, and its resident memory rose 1.3 MiB a circuit without one fall:
the tolerance admits that for twenty-three circuits. A pass is the rule
met in the circuits a trial ran; read the RSS column of the table before
calling the goal met. Where that rise is, the next section says.

The [fourth goal measurement](benchmarks/teardown-4/README.md) stands on
the final build of the third part, `1ea637414`. Its twenty circuits pass the
rule with the probes of the meter: resident memory without
the storage of the measurement rose 2.7 MiB from the third loop to the
twentieth, 0.12 MiB a loop, and the threads of the process stood at 67 from
the second loop on. `endurance` ran at 867 FPS, the worst rolling second of
the seven uncapped workloads is 289 FPS, and the longest frame of `edit` and
`save` at a cap is 17.1–17.6 ms. The record also ran the build of the third
measurement on the same day: the rows that differ between the two records
differ with the day or were the tail of a trial, by as much as 22% of the
frame rate of `voxelize`, and none of them is shown to come from the build.
Read the difference between two records made on two days as the day's until
two builds have run on one. Its five series ran one trial after another,
which the rule of a quiet host does not allow: the record names it and holds
the repeat of its three lanes, 24 trials each launched after the load average
had fallen to 1.5 or less, which give the tables their numbers and bring down
the three tails that stood out in the first series.

### Where the rise of the third measurement is

A sample of a current build divides RSS. `static_bytes` is what Godot's
allocator accounts; `meter_bytes` is the storage the measurement keeps for
itself, its three timing arrays and its sampler rows, 8,806 bytes a row in
Godot's accounting in these trials; `threads` is the threads of the
process. The meter's bytes are part of what Godot accounts. What is in
neither is outside Godot's accounting: the Rust heap, the C libraries, the
stacks and what the C allocator keeps after a free. Four trials of 180
seconds ran one after another on the machine and under the protocol of
the third measurement. Their slopes are the least-squares rise a loop over
loops 3–6, in MiB:

| Trial | FPS | RSS | The meter's storage | What Godot accounts | RSS without the meter | RSS at loop 3 |
|---|---:|---:|---:|---:|---:|---:|
| As is | 866.0 | 1.34 | 0.80 | 0.85 | 0.54 | 944.8 MiB |
| As is, repeated | 870.7 | 1.20 | 0.80 | 0.92 | 0.40 | 932.2 MiB |
| Timing arrays capped at 20,000 frames | 863.4 | 1.03 | 0.50 | 0.57 | 0.53 | 923.5 MiB |
| `MALLOC_ARENA_MAX=2` in the launch environment | 861.1 | 0.01 | 0.80 | 0.85 | -0.79 | 779.5 MiB |

The capped trial is a copy of the demo whose three timing arrays stop
growing; its report fails the frame check on purpose, and its samples are
what it ran for. Each trial ran 67 threads from its second loop on, and in
each the file-backed 138 MiB and the shared 10 MiB of RSS stayed where
they were: all of the rise is anonymous memory.

The rise has two owners, and neither is the engine or the core. The
measurement keeps 0.80 MiB a loop, 0.5 in sampler rows and 0.3 in timing
arrays at 12 bytes a frame, and in the default allocator RSS follows
those bytes one to one: capping the arrays takes 0.2 to 0.3 off the
slope. The rest, 0.4 to 0.5 MiB a loop, is the C allocator's retention.
With glibc's default arenas the threads that allocate get arenas of their
own, up to eight a core, and a free leaves the memory in its arena, so a
flight leaves behind what no later loop reuses: RSS rises in the flight
and never falls. With two arenas every thread shares the free memory, and
RSS stands at 779.5 MiB through loops 3–6, the meter's storage included,
which then lands where a free left room.

Nothing live grows. What Godot accounts less the meter is 99.9 to 100.7
MiB at the least of every circuit, in all four trials. A headless trial of
600 seconds with a diagnostic library that counts the Rust heap had it at
65.6 MiB in the second loop, 68.1 in the fourth and 67.2 to 68.5 from the
fifth to the twentieth, with 8,790 live allocations in the second and
8,818 in the last: the first loops are the mesh buffers the core pools for
reuse growing to their largest mesh and keeping the capacity. Read so,
the third measurement's 22.0 MiB are 5.3 of timing arrays for 466,700
frames and about 8 each of its 1,020 sampler rows and of the allocator's
retention.

The script judges RSS without the meter's storage, which is known and is
no object of the goal. The retention is for the host to remove: a server
that runs for days on glibc can set `MALLOC_ARENA_MAX=2`, which in these
trials took 153 to 165 MiB off RSS and, in single trials, cost p99 4.75
against 5.03 ms and 871 against 861 FPS. The extension leaves the arena
count to its host. What the limit costs with two trials to a side, by the
protocol of the goals, is the next section.

### The arena limit by the protocol of the goals

A record of 50 trials stands after the single trials above. Forty-five
ran on `2afef62dd`, on 19 December 2026: the limit against no limit, in
one day, with two trials to a side of each workload in the lanes without
a cap and at a cap, which were completed, and the lane of endurance,
which a GPU reset stopped. The five trials of that lane that remained ran
on 20 December 2026, on a later build. Every trial
ran in a new process on a private headless gamescope, 1920 × 1080 in
Smooth mode, with two seconds of warm-up and a private data folder,
through the runner, with `--env MALLOC_ARENA_MAX=2` on one side. The
sides alternated for each workload in turn. The
[record](benchmarks/arena-limit/README.md) holds every trial, the
verdicts and what each ran against on the host.

**The host was not reserved, and the rule of a quiet host was not
met.** The desktop was in use, and its own programs took 0.9 to 1.3
cores in 37 of the 45 trials, 1.4 to 1.6 in six and 2.5 to 2.6 in the
first two. The one-minute load average before the launches was 1.07 to
2.56, above 1.5 in 16 trials, and none of the 16 was repeated: a
repetition would have run under the same desktop, which kept its load
all through the record. The rule is therefore unmet in this record,
and closing it takes the sixteen again on a host whose load average
stays at 1.5 or less. No pair of the record ran on a quiet host. The
other half of the rule holds: no recorded trial ran while a Godot of
another session existed, and the runner stopped two trials at one, 2
and 12 seconds into them, neither with a report. The differences
between the sides therefore rest on the alternation, which gives both
sides much the same background, and not on a reserved machine; the
record's `trials.csv` has the background of every trial. Whether that
background changes the cost is not established. Of the ten pairs
without a cap one ran under 2.5 cores of other programs, the first
pair of `edit`, and shows +2.3% of p99, inside the -0.5% to +11.2% of
the nine that ran under 1.0 to 1.6 cores: one pair under a heavy
background cannot say whether the limit costs more there. The levels
are this day's on that desktop and are not
compared with the third measurement's: `voxelize` ran at 362 to 377 FPS
without the limit where that record had 459 to 463, for 367 to 369
models in the 16 seconds against 377.

**On 20 December the desktop was locked, and the rule was met at the
five launches and in three of the five trials.** Their load averages
before the launches were 1.39, 1.48, 0.24, 1.22 and 1.07. Other programs
took 0.15 to 0.36 cores on average in the three trials after 02:00 and
2.2 in the first two, while the browser was still open; no sampler of
that night names a program, and the record says so.

#### Nothing accumulates

| Trial | Loops | Verdict | RSS MiB, third loop | last loop | Rise a loop | FPS | p99 ms |
|---|---:|---|---:|---:|---:|---:|---:|
| Without the limit, 180 s, 19 December | 6 | pass | 939.3 | 942.5 | 1.03 | 865.9 | 4.62 |
| Without the limit, 600 s, 19 December | 20 | pass | 942.2 | 963.5 | 1.17 | 861.6 | 4.71 |
| With the limit, 180 s, 19 December | 6 | pass | 772.5 | 772.6 | 0.01 | 858.9 | 4.95 |
| With the limit, 600 s, 19 December | — | stopped at 131 s | — | — | — | — | — |
| With the limit, 600 s, 20 December | 20 | pass | 752.2 | 764.6 | 0.71 | 886.2 | 4.67 |
| Without the limit, 180 s, 20 December | 6 | pass | 925.1 | 930.3 | 1.67 | 892.3 | 4.40 |
| Without the limit, 600 s, 20 December | 20 | pass | 916.7 | 939.9 | 1.29 | 864.7 | 4.78 |
| With the limit, 180 s, 20 December | 6 | pass | 768.5 | 768.6 | 0.01 | 858.0 | 4.86 |
| With the limit, 600 s, 20 December | 20 | pass | 768.2 | 769.7 | 0.03 | 861.3 | 4.98 |

"Rise a loop" is the least-squares rise of RSS over loops 3..N as
[endurance-growth.py](../scripts/endurance-growth.py) gives it; without
the meter's storage it is 0.24, 0.37 and -0.79 MiB in the three of 19
December and -0.10, 0.86, 0.49, -0.79 and -0.77 in the five of 20
December, in the order of the table. The eight verdicts are beside the
reports in the record.

Without the limit RSS rose 21.3 MiB from the third loop to the twentieth
of the 600 s trial of 19 December, 1.25 a loop, where the third
measurement rose 22.0 over the same seventeen loops, 916.0 to 938.0, and
23.2 MiB in the trial of 20 December, 916.7 to 939.9. With the limit it
stood at 772.5 and 772.6 MiB at the third and the sixth loop of 19
December and at 768.2 and 769.7 at the third and the twentieth loop of
20 December: 1.5 MiB in seventeen loops, and 0.03 a loop by the slope of
the table, the flat RSS that the stopped trial was to show. In the other
trial with the limit, of the first pair, RSS rose from 752.2 to 764.6
MiB, 0.71 a loop, all of it the storage of the meter, 0.81 a loop:
without it −0.10. With the limit RSS stood 148.5 to 166.8 MiB under the
trial without it at the third loop of each pair that ran in a day.

Two pairs give the price in the frame, one to a day. On 19 December the
pair of 180 s: the limit cost 0.8% of the FPS, 865.9 to 858.9, and 0.34
ms of p99, 4.62 to 4.95. On 20 December the second pair: 3.8% of the FPS
in the trial of 180 s, 892.3 to 858.0, with 0.46 ms of p99, 4.40 to 4.86,
and 0.4% in the trial of 600 s, 864.7 to 861.3, with 0.20 ms, 4.78 to
4.98. The trial without the limit of that pair of 180 s is one of the two
that ran under 2.2 cores of other programs, and its partner under 0.36;
the pair of 600 s ran under 0.15 and 0.31. The trial of 600 s with the
limit of the first pair ran a day after its partner and is not compared
with it.

**A GPU reset ended the lane.** At 16:01:44 EET, 131 seconds into the
first trial of 600 seconds with the limit, `gfx_0.0.0` timed out under
the game's process, the first line of the driver in the journal of that
trial; the reset of the ring failed and a MODE2 reset of the device
succeeded at 16:01:50. The compositor of the desktop lost its pageflip
for 4.4 seconds and its OpenGL context with it. The GPU was at 60 °C and
no Godot of another session existed. The
[incident report](benchmarks/README.md#interrupted-arena-limit-trial)
has the timeline. The runner stopped the trial and the batch, and the
record stops there, as its plan said it would: the trial of 600 seconds
with the limit of the first pair and the second pair of each side were
not run, five trials. On 20 December 2026 the owner decided that they run
once, at an hour the desktop is not in use, and they ran that night,
from 01:21 to 02:25 EET, on the locked desktop, without a reset: the GPU
was at 65 °C at most and 64 to 71% busy on average in the five. A
flat RSS over twenty loops with the limit is in the record since, here
and above over the four loops of a 180 s trial.

#### Without a cap

Two trials to a side for 16 seconds; `save` has four without the limit
and two with it, its two batches. A cell gives its trials in the order
they ran. Cost is the mean with the limit against the mean without it,
and a positive value is worse in every column. Two trials to a side
differ by at most 2.6% of p99 in the first three workloads and by 3.6%
in `voxelize`; the record has the spread.

| Workload | p50 ms, without | with | Cost | p95 ms, without | with | Cost | p99 ms, without | with | Cost | FPS, without | with | Cost |
|---|---|---|---:|---|---|---:|---|---|---:|---|---|---:|
| `edit` | 1.15 / 1.21 | 1.17 / 1.20 | +0.3% | 2.34 / 2.33 | 2.35 / 2.32 | +0.3% | 7.24 / 7.15 | 7.41 / 7.44 | +3.2% | 712.2 / 692.8 | 698.7 / 692.3 | +1.0% |
| `collapse` | 1.34 / 1.35 | 1.35 / 1.36 | +0.7% | 4.24 / 4.16 | 4.27 / 4.17 | +0.4% | 5.93 / 5.89 | 6.07 / 5.92 | +1.5% | 548.2 / 553.4 | 543.1 / 543.9 | +1.3% |
| `debris` | 1.35 / 1.35 | 1.35 / 1.35 | +0.4% | 3.93 / 3.83 | 3.99 / 4.11 | +4.3% | 5.30 / 5.33 | 5.59 / 5.54 | +4.8% | 570.7 / 574.4 | 563.3 / 558.7 | +2.0% |
| `save` | 1.23 / 1.25 / 1.25 / 1.26 | 1.26 / 1.24 | +0.5% | 2.46 / 2.52 / 2.57 / 2.61 | 2.54 / 2.59 | +1.0% | 7.57 / 7.77 / 7.70 / 7.85 | 7.96 / 7.81 | +2.1% | 712.7 / 693.2 / 694.2 / 680.2 | 686.4 / 687.5 | +1.2% |
| `voxelize` | 1.51 / 1.45 | 1.57 / 1.72 | +11.1% | 8.55 / 8.49 | 8.62 / 8.83 | +2.4% | 10.05 / 9.98 | 10.72 / 11.10 | +8.9% | 361.9 / 376.5 | 354.6 / 332.6 | +6.9% |

| Workload | p99.9 ms, without | with | Cost | Longest frame ms, without | with | Cost | Worst second FPS, without | with | Cost |
|---|---|---|---:|---|---|---:|---|---|---:|
| `edit` | 8.95 / 8.17 | 8.83 / 9.03 | +4.3% | 10.96 / 10.21 | 11.02 / 10.18 | +0.2% | 648 / 616 | 626 / 671 | -2.6% |
| `collapse` | 12.40 / 11.77 | 12.88 / 12.55 | +5.2% | 19.54 / 20.33 | 14.58 / 15.74 | -24.0% | 424 / 465 | 444 / 453 | -0.9% |
| `debris` | 11.03 / 10.90 | 10.24 / 10.03 | -7.6% | 14.80 / 13.80 | 15.44 / 14.84 | +5.9% | 497 / 494 | 478 / 492 | +2.1% |
| `save` | 9.12 / 9.58 / 9.87 / 9.65 | 9.65 / 9.78 | +1.7% | 10.62 / 15.27 / 11.55 / 10.67 | 12.34 / 13.36 | +6.9% | 665 / 598 / 610 / 577 | 637 / 630 | -3.4% |
| `voxelize` | 14.40 / 13.69 | 14.93 / 14.82 | +5.9% | 14.85 / 15.10 | 16.12 / 15.54 | +5.7% | 309 / 339 | 286 / 285 | +11.9% |

The limit leaves the median where it was, except the p50 of `voxelize`,
and costs 1.0 to 2.0% of the FPS in four workloads. It costs the tail:
p99 is higher with it in both trials of `edit`, `debris` and `voxelize`,
and `voxelize` lost 6.9% of its FPS and 8.9% of its p99. Where the loss
is made is the section on the jobs below.

#### At a cap of 60

Two trials to a side, on a copy of the demo whose meter counts the frames
over 18 and 25 ms as well; the library is the same, and the record holds
the patch of the copy (`capped/meter.patch`, five lines of
`tools/coast_bench_metrics.gd`) and the demo hash it gives, which is the
one in these reports. Settle is `collapse_to_idle`: ten cuts to idle in
`collapse`, the staggered cuts and the fragments to idle in `debris`.

| Workload | Settle p50 ms, without | with | Cost | Settle p95 ms, without | with | Cost | Frames over 18 ms, without | with | Frames over 25 ms, without | with | p99 ms, without | with | Cost | Longest frame ms, without | with |
|---|---|---:|---:|---|---:|---:|---|---:|---|---:|---|---:|---:|---|---:|
| `edit` | — | — | — | — | — | — | 1 / 0 | 1 / 1 | 0 / 0 | 0 / 0 | 17.07 / 16.99 | 16.92 / 16.92 | -0.6% | 18.49 / 17.17 | 18.01 / 18.30 |
| `collapse` | 768.27 / 768.44 | 784.92 / 785.98 | +2.2% | 835.66 / 801.41 | 801.34 / 801.72 | -2.1% | 10 / 6 | 13 / 17 | 0 / 0 | 0 / 0 | 18.11 / 17.89 | 18.12 / 18.26 | +1.1% | 24.74 / 22.91 | 22.92 / 23.93 |
| `debris` | 1368.21 / 1368.06 | 1351.29 / 1351.40 | -1.2% | 1368.28 / 1385.93 | 1352.72 / 1384.95 | -0.6% | 9 / 13 | 12 / 15 | 0 / 0 | 0 / 0 | 18.00 / 18.08 | 18.25 / 18.12 | +0.8% | 23.37 / 19.81 | 21.71 / 22.61 |
| `save` | — | — | — | — | — | — | 1 / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 16.93 / 16.93 | 16.99 / 16.93 | +0.1% | 19.35 / 17.36 | 17.95 / 17.20 |
| `voxelize` | — | — | — | — | — | — | 110 / 134 | 135 / 140 | 0 / 0 | 0 / 0 | 19.14 / 19.32 | 19.29 / 19.26 | +0.2% | 20.19 / 19.76 | 20.03 / 20.35 |

Settle is within 2.2% in both workloads that have one, and a cut is seen
as soon as before: its latency at the 95th percentile is within 0.7% of
the base in `edit`, `save` and `voxelize`. No trial had a frame over
25 ms, so none lost a refresh of a 60 Hz display. The frames over 18 ms
are more with the limit in `collapse` in both trials, 8 against 15 a
trial on average, in `voxelize` in both, 122 against 138, and in `debris`
in one of two, 11 against 14.

#### The jobs on the workers

A server sells none of the frame. What it does with the core is the work
its viewers and its players ask: blocks loaded and meshed, cuts meshed,
models baked, the world saved. The reports time that work on the worker
threads. Without a cap where the row does not say otherwise; `save` has
four trials without the limit and two with it.

| Workload | Measure | Without the limit | With the limit | Cost of the limit |
|---|---|---|---|---:|
| `voxelize` | Models cut in 16 s | 367 / 369 | 357 / 352 | -3.7% |
| `voxelize` | Mesh job of a cut, p50 ms | 3.17 / 3.28 | 3.76 / 3.73 | +16.0% |
| `voxelize` | Bake of a model, p95 ms | 32.82 / 32.87 | 33.90 / 33.55 | +2.7% |
| `voxelize` | Models cut in 16 s, at a cap of 60 | 352 / 338 | 330 / 333 | -3.9% |
| `voxelize` | Mesh job of a cut, p50 ms, at a cap of 60 | 2.57 / 2.71 | 3.08 / 2.97 | +14.5% |
| `collapse` | Mean job, ms | 1.061 / 1.027 | 1.167 / 1.171 | +12.0% |
| `collapse` | Mean job, ms, at a cap of 60 | 0.969 / 0.940 | 1.049 / 1.006 | +7.7% |
| `debris` | Mean job, ms | 1.151 / 1.174 | 1.209 / 1.264 | +6.4% |
| `debris` | Mean job, ms, at a cap of 60 | 1.035 / 1.050 | 1.077 / 1.090 | +3.9% |
| `save` | A save, p50 ms | 2.59 / 2.73 / 2.72 / 2.77 | 2.86 / 2.82 | +5.3% |
| `save` | A reload, p50 ms | 13.25 / 13.90 / 14.10 / 14.36 | 13.93 / 14.66 | +2.8% |
| `save` | Save and reload cycles in 16 s | 119 / 117 / 116 / 116 | 117 / 116 | -0.4% |
| `edit` | Mesh job of a cut, p50 ms | 5.03 / 5.23 | 4.97 / 5.33 | +0.3% |
| `edit` | Cuts in 16 s | 158 / 158 | 158 / 158 | +0.0% |

"Mesh job of a cut" is `mesh_execution`, "bake of a model"
`prepare_execution`, and "mean job" the `mean_execution_us` of the
destruction queue over the trial. The work that a clock paces is the
same with the limit: `edit` cut 158 times and meshed a cut as fast,
and `endurance`, in each of its pairs of 180 s trials, cut 357 times in
its six circuits on every side; in the pair of 19 December it loaded
74,234 blocks, built 37,182 meshes and ran a job 5.16 ms on average. The
work that goes as fast as the actors
are free did less: `voxelize` cut 3.7% fewer models. What the limit
slows is the work of the workloads that keep the most threads busy, 4.7
cores of the process at the median in `voxelize` and 2.3 in the collapses
against 1.1 in `edit` and `save`: the mesh job of a cut in `voxelize` by
16%, the jobs of a collapse by 12% and those of debris by 6%.

#### Verdict

The criterion set for the measurement: the limit is fit if, without a
cap, the p99 of every workload is within 3% of the base, and, at a cap,
no workload loses more than 10% of its settle or of its frames, read as
the frames over 18 and 25 ms.

It is not fit. Without a cap p99 is above the base by 3.2% in `edit`,
4.8% in `debris` and 8.9% in `voxelize`; `collapse`, +1.5%, and `save`,
+2.1%, are within it. At a cap the settle is kept, and the frames over
18 ms are more by 87.5% in `collapse`, 22.7% in `debris` and 12.7% in
`voxelize`. What the limit buys is a flat RSS 166.8 MiB lower. Every
difference here was measured under the load of that desktop, much the
same for both sides of a pair; the rule of the quiet host was not met,
and the record says what each trial ran against. The endurance lane is
eight trials of the eight planned since 20 December 2026: two pairs to a
side, every verdict passing, and the RSS with the limit flat over twenty
loops in both trials of 600 seconds. Its five trials of that day were
launched on a locked desktop at load averages of 1.5 or less; the
sixteen of 19 December were not repeated.

#### Recommendation

The owner chose on 20 December 2026: nothing changes in the demo or in the
extension. The numbers say:

- **The demo: no limit.** Its frame is what it shows, and the limit costs
  1.0 to 2.0% of the FPS of four workloads and 6.9% of the fifth, 1.5 to
  8.9% of p99, and more frames over 18 ms at a cap; in the endurance
  trials of 20 December 0.4 to 3.8% of the FPS and 0.20 to 0.46 ms of
  p99.
- **The extension: no `mallopt`.** `M_ARENA_MAX` is a setting of the whole
  process, Godot's threads included, and what a game would pay for it is
  above. The extension leaves the arena count to its host, as it did.
- **A server on glibc: the limit in its own environment if its memory
  is worth the jobs of the table above.** A server sells no frame, and
  what it pays is on the workers: the mesh job of a cut in `voxelize`
  16% longer and 3.7% fewer models in the time, the jobs of a collapse
  12% longer, those of debris 6%, a save 5%; the paging and the cuts
  that a clock paces are unchanged. What it buys is 148.5 to 166.8 MiB at
  the third loop and a flat RSS, shown over twenty loops in both trials
  of 600 seconds with the limit and over six in both of 180 seconds, and
  over loops 3 to 6 of the trial with the limit in the attribution
  above. A run of days with the limit was not measured.
- **Not measured:** arena counts between 2 and the default, 4 or 8 among
  them, which may keep most of the saving with less contention; the
  limit for longer than the 600 seconds of a trial; and any of it on a
  reserved host.

## Read and compare

```sh
python3 scripts/plot-coast.py --after target/measure/current target/measure/blocky \
    --output target/measure/charts

# For an older release run the legacy lane at the same duration and resolution.
python3 scripts/benchmark-coast.py --demo /path/to/old/Rivenfjord \
    --scenarios legacy --legacy-seconds 60 --output target/measure/before
python3 scripts/plot-coast.py --before target/measure/before \
    --after target/measure/current --output target/measure/comparison
```

The plotter accepts individual raw reports or directories. It refuses to
mix checked and unchecked trials, even across a before/after comparison.
Use `--require-process-check` to reject all unchecked reports. Older
reports without this field count as unchecked. The plotter writes
`report.md`, `runs.csv`, `throughput.svg` and `latency.svg`. It keeps each
scenario, mode, resolution, requested duration and warm-up separate. The
reported change is the percentage change in median trial FPS between matching
rows. Whiskers span the observed repeat range. The worst second and worst
impact use the minimum across all repeats to keep short stalls visible.
A legacy JSON file has fewer counters. Missing measurements stay blank or
appear as dashes. The plotter refuses failed runs, mismatched GPU or Godot
versions, mixed source or binary hashes within one input set, different
numbers of extra process filters, and an incomplete batch when metadata
is available. A raw JSON file cannot prove the driver's settings. Retain the
run log and launch arguments.

The tables of the README of a measurement come from
[benchmark_tables.py](../scripts/benchmark_tables.py), which reads the
reports of a measurement with the log and the trace of every trial and
prints them from the archives alone: the frame time and the latency at the
cap, the workloads against a baseline's and the levels of the endurance
trial at the point of the loops named. It refuses a trial whose trace says
the check for a competing Godot process was off or whose outcome is not
`validated`. A latency row gives each trial; the other rows give the median
of the trials, and the worst second is the lowest. A table of a measurement
against a baseline says where each build stands: as the
[fourth measurement](benchmarks/teardown-4/README.md#the-rows-that-moved-the-days-or-a-tails)
shows, what differs between two days is not what the build changed.

- `frame_ms_p50_p95_p99_p999_max` uses nearest-rank percentiles and the
  maximum wall interval between consecutive updates. Average FPS divides
  intervals by total measured wall time. The 1% and 0.1% lows use 1,000 divided
  by the mean milliseconds of the slowest corresponding fraction of frames,
  rounded up to a whole frame. The rolling minimum counts presentations in
  the preceding second, including long gaps. Rendering checks require drawn
  frames and positive GPU timings for at least 90% of intervals.
- `gpu_ms_p50_p95_p99_p999_max` and `render_cpu_ms_p50_p95_p99_p999_max`
  sample the viewport every frame. Rendering telemetry can lag submission.
  Viewport CPU time covers rendering work only. `timings_ms` includes the
  actor's mesh, apply and collider costs where available. `edit_to_publish`
  ends at the changed signal, when the tiles of the cut are installed.
  `edit_to_next_frame` extends through the next update, when the cut is on
  screen, and does not measure monitor scan-out latency. A stroke shows its
  tiles before their colliders are built and builds them in what the frame
  of the publication has left and in the steps after: `edit_to_collider`
  ends at the first update with the actor at rest, its collider built, and
  `collider` is the time of that work, counted apart from `apply` wherever
  in the frame it ran. A publication that is not a stroke installs each
  tile with its collider, inside `apply`.
- `samples` captures the start, half-second intervals and the tail. Inspect
  resident and meshed blocks, task and worker counts, draw calls, visible and
  shadow primitives, physics activity, pending work, objects and orphan nodes.
  The scene uses triangle meshes, so the 3D primitive counters track submitted
  triangles by pass. They do not measure post-clipping rasterized pixels.
- On Linux, `cpu_pct` uses aggregate CPU ticks excluding idle and I/O wait.
  `process_core_pct` counts process CPU time in single-core equivalents, so
  values can exceed 100. `gpu_pct` reads the DRM device's
  `gpu_busy_percent` and includes other clients. Pass `--gpu-card card1`
  when several DRM devices expose this file. Unavailable device or process
  counters stay absent. RSS comes from `/proc/self/status`, with its split
  into anonymous (`rss_anon_bytes`), file-backed (`rss_file_bytes`) and
  shared (`rss_shmem_bytes`). Godot video
  memory accounts for renderer allocations. On a shared-memory GPU the two
  figures can overlap and should never be summed. The measurement process
  retains three 32-bit timing arrays, up to 12 bytes per frame before
  allocation overhead, plus the half-second samples, 8.8 KB a row in Godot's
  accounting. Every sample carries that storage in `meter_bytes`, what
  Godot's allocator accounts in `static_bytes` and the threads of the
  process in `threads`, and the endurance script judges RSS without the
  meter's bytes: [where the rise of the third measurement
  is](#where-the-rise-of-the-third-measurement-is).

## Interpreting the worker counters

`loads_per_second` and `meshes_per_second` use changes in completed terrain
block and mesh counts over the measured interval. The `tasks` and `workers`
values in each sample cover the terrain runner. Brief bursts can occur
between samples. For object work, `fortress.peak_queued` tracks the highest
sum of scheduled actors and pending structural releases at enqueue time.
An actor can be waiting for a worker or for a main-thread upload. Debris
activation and secondary edits have separate queue counts.

The `destruction` object records the native object pool independently
of terrain. `start` and `end` are snapshots, and `delta` subtracts their
cumulative counters. Each half-second sample also includes a snapshot.
The worker count and peaks cover the process lifetime, including warm-up.
Use the deltas for the timed window.

| Measurement | Scope |
| --- | --- |
| `jobs_per_second` | Asynchronous jobs that returned during the window divided by wall seconds. Includes results with application errors or an abandoned receiver. |
| `mean_queue_wait_us` | Average time from admission to worker start for jobs that ended during the window. Null without observations. |
| `mean_execution_us` | Average wall time inside those jobs. Parallel jobs overlap. This includes any wait for a shared template. |
| `mesh_bytes_per_second` | Logical vertex and UV2 payload handed to Godot's upload code per second, including synchronous rebuilds. |
| `queued`, `running`, `input_bytes` | Waiting jobs, executing jobs and their combined declared input bytes. |
| `peak_queued`, `peak_running`, `peak_input_bytes` | High-water marks captured at admission and dispatch, including bursts between samples. |
| `pending_mesh_bytes`, `peak_pending_mesh_bytes` | Completed mesh data waiting for consumption across parents, fragments and unpolled results. |

For a queue snapshot, `submitted = queued + running + completed + panicked`.
For a mesh snapshot, `produced_mesh_bytes = pending_mesh_bytes + taken_mesh_bytes + discarded_mesh_bytes`.
The two snapshots are read independently. A job can publish tiles while
another thread reads the counters. The payload excludes buffer capacity,
voxel fields, collision copies, engine resources and device memory.
A discarded result can come from cancellation or a failed batch.
The workload rejects worker or delivery panics and either admission
failure counter (`rejected_full` or `rejected_bytes`).

In `timings_ms`, the `prepare_dispatch_wait` and `mesh_dispatch_wait`
series start slightly earlier than native queue admission. They include
pool initialization and the dispatch lock. The corresponding
`prepare_execution` and `mesh_execution` series subtract that delay
from each request before computing percentiles. They exclude the delay
until Godot polls the result.

Run the [object queue check](../demo/tools/workers_check.gd) in a fresh
process from `rust/` to verify the counters without rendering.

```sh
bash demo/start.sh --headless --script res://tools/workers_check.gd
```

It submits 12 simultaneous first hits, verifies four pieces per wall,
recounts the uploaded vertices and UV2 channels, then drops a synchronous
result before consumption. Its window includes upload and verification
overhead. Use it to check byte accounting. It runs without a graphics device.

The [plotter](../scripts/plot-coast.py) adds a destruction table and CSV
columns when an input has worker measurements. Older inputs retain blank
cells when compared with newer builds. The [window validator](../scripts/coast_workers.py)
checks both accounting identities, the deltas and the rates before
accepting the new measurements. Historical reports remain readable.

The frame table reports the single longest interval across repeats.
Slow frames sum all intervals above 16.67 ms. The throughput table compares
only identical route, resolution, mode, duration and warm-up combinations.
For the interaction latency measurements the clock starts at the accepted
scripted brush request, after any player input or repeat delay.
