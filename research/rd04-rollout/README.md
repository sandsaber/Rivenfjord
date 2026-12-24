# Engine defaults after R&D 4.3

The rollout changes how Rivenfjord builds greedy cube meshes, skips
quiet grain steps, sums mass properties and updates bounded palette
grids. Each path still accepts a forced reference. The [earlier
inventory](earlier.md) covers R&D 1–3, the harbour, mine, water and
cellar experiments. The [next study](../rd04-models/hybrid.md) is 4.3a.

## Results

All three devices produced identical quad counts at all twelve stages.
On each device, the automatic and forced builders passed the mesh and
collision checks. The [summary](summary.csv) gives per-path results.
The figures below show reference → default medians in milliseconds.
Positive percentages mean less time. We take the median percentage
within 12 matched pairs, which can differ from comparing column medians.

| Task | Mac M5 Pro | Galaxy A16 | Galaxy S26 Ultra |
| --- | ---: | ---: | ---: |
| Gate build | 1.937 → 0.614 (+68.3%) | 6.365 → 2.381 (+62.5%) | 2.442 → 1.081 (+55.6%) |
| Ore build | 0.102 → 0.090 (+12.6%) | 0.392 → 0.371 (+5.1%) | 0.113 → 0.107 (+4.8%) |
| Shards build | 3.260 → 3.318 (-0.6%) | 14.511 → 14.465 (-1.5%) | 9.080 → 9.200 (-1.1%) |
| 12 installations | 58.914 → 42.758 (+27.4%) | 178.306 → 140.761 (+20.8%) | 65.169 → 48.485 (+25.6%) |
| 12 frame intervals | 99.609 → 99.735 (−0.04%) | 267.457 → 255.172 (+4.9%) | 97.893 → 99.835 (-1.6%) |
| Sand | 4.264 → 1.726 (+59.6%) | 12.000 → 5.008 (+60.9%) | 4.713 → 2.002 (+57.1%) |
| Gravel | 4.057 → 1.683 (+58.4%) | 11.281 → 4.689 (+58.5%) | 4.493 → 1.846 (+58.9%) |
| Mass queries and cuts | 2.404 → 0.325 (+86.7%) | 8.518 → 1.262 (+85.2%) | 2.586 → 0.348 (+86.5%) |
| Palette updates | 9.281 → 6.676 (+28.0%) | 25.167 → 17.855 (+29.5%) | 11.432 → 7.962 (+30.4%) |

The new builder won all 12 installation pairs on each device. It also avoided the larger cost of forcing packed
masks on phone shards. The automatic path still lost 1.5% and 1.1%
against forced scalar on that input. It runs the scalar merge after
sampling. Use the override for known fragmented inputs.

| Device | Frame p95 (ms) | Worst interval (ms) | Installations per CPU second |
| --- | ---: | ---: | ---: |
| Mac | 9.03 → 8.94 | 18.29 → 9.09 | 203.62 → 280.62 |
| A16 | 34.38 → 30.98 | 44.45 → 37.23 | 66.36 → 85.62 |
| S26 | 11.11 → 12.19 | 13.44 → 12.56 | 184.52 → 246.84 |
| RepeatS26 | 11.59 → 12.39 | 16.85 → 12.86 | 193.67 → 257.84 |

On A16 the number of intervals above 16.667 ms fell from 131 to 101
of 144. On S26 the p95 regression persisted in a separate repeat.
Installation saved 24.8% in that repeat, with a 0.06% saving across
the frame intervals. The median S26 interval stayed near 8.33 ms.
The worst interval improved in both runs. These results support a CPU
build saving. They give no evidence of a general FPS improvement.
For an S26 client prioritising p95 over build time, retain the scalar
override and profile display pacing before changing it.

The active queue still beat whole-bed sleep on this particular grain
sequence. Fixed local updates also had lower median costs than the
batch rule on all three devices. The rule bounds work on larger
edits, such as the 65,533 flips in the 4.3 stress test. These controls matter when the caller knows
the workload. The large mass saving applies to repeated queries on
one edited object. It cannot be extrapolated to a complete fracture
and restart.

## What runs by default

### Greedy cubes

A new [CubesMesher](../../rust/voxel-core/src/meshers/builtin.rs)
uses the same [dispatch](../../rust/voxel-core/src/meshers/cubes/greedy.rs)
in Rust, [Godot](../../rust/voxel-gdext/src/meshers.rs), terrain jobs
and the [ore vein](../../rust/demo/mine/vein.gd). For padded dimensions
14–66 on each axis, sample a 4 × 4 × 4 lattice. Compare each sample
with the next cell along each positive axis using the mesher's alpha
classes. More than 48 changes across 192 edges selects scalar traversal.
Otherwise the mesher packs columns. This is a conservative heuristic.
Thin detail between samples can affect speed. Both paths still read
the full halo and use identical material keys, winding and merge order.

The 64³ gate needs up to 172,672 additional bytes of temporary mask
storage per concurrent build. It retains no mask after publication.
Outside the automatic range, use scalar. Simple meshing ignores the
switch. Force either path with `with_packed_face_masks(bool)` in Rust
or `set_packed_face_masks(bool)` on the Godot resource before building.
False selects the scalar reference. True uses the existing packed
builder with its own dimension limits. Create a fresh resource to
return to automatic selection. See [4.2b](../rd04-2b-packed/README.md).

### Dry grains

[Grid::step](../../rust/voxel-core/src/destruction/grains.rs) lets the
whole dense bed sleep after a tick with zero accepted moves. Any valid
proposal produces at least one winner and every grain tries all legal
directions before giving up. A new random starting direction alone
therefore cannot wake a stationary bed. The tick still advances to
preserve tie-breaking after the next real edit. Only changed occupancy
wakes the grid. The new state is one flag. No queue is needed. The
existing cell and winner arrays remain allocated.

Use `step_awake()` in Rust or `step(false)` in [Godot](../../rust/voxel-gdext/src/grains.rs)
on a dense bed to force the original scan. The [4.2a lab](../../rust/demo/tools/grain_lab.gd)
does this explicitly. Active queues remain selectable at construction.
They won the mixed trace here but [cost more during sustained release](../rd04-2a-grains/README.md).
Keep the caller's choice of schedule. Movement bias and wet grains
remain separate research questions.

### Mass queries

The [Godot query](../../rust/voxel-gdext/src/destruction.rs)
`RivenVolume.mass_frame(material, density)` now reuses sums from unchanged
pages. The previous explicit third argument keeps its meaning. Pass
`false` for direct scans, including one-shot queries. The [core API](../../rust/voxel-core/src/destruction/inertia.rs)
continues to require an explicit choice. Direct reads ignore the cache
and do not free an existing one. The repeated-query fixture retains
4,400 bytes for page records. It reads 137,944 samples across twelve
calls instead of 1,212,960. Include the cold fill in the total.

Reuse changes no tensor values. The [4.2d](../rd04-2d-inertia/README.md)
principal-axis handoff changes angular response. Keep existing body
frames until native Jolt, saved motion and replay pass a joint test.
The cache remains private to a volume lineage and starts cold on a crop
or reload. No server, save or wire format changed.

### Bounded palette changes

[Grid::apply](../../rust/voxel-core/src/edition/selection.rs) and
[selection_step](../../rust/voxel-gdext/src/edit_journal.rs) with the
strategy omitted use batch length. Up to one eighth of the grid, update
both outputs locally. At most seven mask cells depend on each row.
Above one eighth, rebuild masks. Above one quarter, rebuild columns
too. The thresholds are heuristics informed by the [4.3 timings](../rd04-3-selection/steps.csv).
Using the submitted length can overestimate changes when rows are
no-ops. It avoids an extra data pass. Finish-only edits still skip
both kernels. The local mask workspace adds 32 KiB at 64³ until the
next active full scan or reset. No fitted model is needed.

Pass 0 for full or 3 for local in Godot, or call `Grid::update` with
the same strategy in Rust. Modes 4 and 5 retain the experimental
[models](../rd04-3-selection/README.md). Their feature cost outweighed
their benefit on A16. This choice applies only to synchronous palette
grids. It leaves terrain streaming and support decisions alone.

## Other R&D 4 decisions

| Study and owner | State and fallback | Reason and follow-up |
| --- | --- | --- |
| [4.0 methods](../rd04-method/README.md) | Test protocol and reference scenes. No runtime allocation. | Keep paired measurements and independent quality checks for 4.3a. |
| [4.1 revisions](../rd04-1-journal/README.md) and [4.2 patch work](../rd04-2-shared/README.md) | Core journal, at most 256 history entries and 65,536 retained changes plus stamps and tickets. Mine patch publication remains under `--edit-journal`. Default mining rebuilds the mesh and shape together. | One avoided collider build saved less than 1% elapsed time. Preserve stale and residency checks. Test asynchronous queues and long backlogs before promotion. |
| [4.1a timber](../rd04-1a-timber/README.md) | Core beam solver with pack profiles and per-part state. Existing material IDs and ordinary timber remain valid. | Species change mechanical output. Calibrate the profiles and test the wet deck in 4.4. |
| [4.2c connectivity](../rd04-2c-room/README.md) | Core destruction. Baked room shares immutable data. Tile components and boundary edges cost additional memory only on request. Full support remains the default. | Four wall cuts cost more with tile repair on all devices. Compare exact boxes and remote anchor changes on a larger building. |
| [4.2e pages](../PURRHASH.md) | Opt-in page sharing in the core. Direct through eight page references, then PurrHash and exact confirmation. Explicit direct and private paths remain. | The 64-panel study retained 19,584 bytes of keys for distinct edits. A fast warm lookup did not repay all cold costs. Test another project before extraction. |

## Measurement details

The [scene](../../rust/demo/tools/rollout_lab.gd) uses new inputs.
Two fresh processes each run all six orders of three paths after
warmup. The launch labels select the order rotation. Each process
times all paths. The film uses separate runs. Each row of
[groups.csv](groups.csv) includes one of the following combinations.

| Label | Mesh | Dense grains | Mass queries | Palette |
| --- | --- | --- | --- | --- |
| scalar | Forced scalar | Always awake | Direct | Full |
| default | Automatic | Whole-bed sleep | Cached | Batch rule |
| control | Forced packed | Active blocks | Cached | Local |

The gate, ore and shards columns time `build_vertex_count` including
dispatch, averaged over 5, 16 and 2 calls respectively. The ore case
uses the playable vein's 28 × 15 × 13 cells with the gate palette
and the same alpha classes. A 32³ checkerboard emits 98,304 quads.
Before timing, compare every surface array, material slot and collision
triangle from all three builders on the twelve gate states and both
controls. The film shows scripted cuts and restoration of the gate.
The remaining masonry stays static. This scene does not run support
failure or rigid-body collapse.

Each publication builds and installs a mesh and static collider from
a prebuilt buffer. The interval ends on the next process frame.
Mac forces a draw with VSync disabled. Android uses normal display
pacing. Neither measures GPU completion. Compare within each device.
[Frames](frames.csv) give individual intervals. [Intervals](intervals.csv)
use the nearest rank over 144 samples per path and aggregate installations
per second of measured build and installation time.

Solver checks are separate from the film. Compare all cells, conflicts
and moves against continuous dense simulation in an untimed replay.
Each material runs 240 ticks on a 64 × 64 × 64 bed, including an
80-tick idle window and a 4 × 4 opening at tick 200. Check every
mass field against a direct scan through four cuts to a 4 × 2 × 2 m
plate at 6.25 cm pitch. Compare both palette outputs and all materials
after each of six scattered edits and their reversals. The palette
timer includes validation and journal writes. Memory figures cover
algorithm data, excluding allocator overhead and total process peaks.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-support/README.md#reproduce).
Build both release extensions first. The captures use Godot 4.8 on Mac
and one Godot 4.7.1 Android APK. We ran the two phones concurrently via
different local ports. These commands reuse a single port sequentially.
Use disposable installs, Pillow and FFmpeg. Keep the movie, logs, ADB
selectors and raw traces local.

```bash
set -e
cargo test --locked -p voxel-core --lib --test dry_grains --test packed_faces
python3 -m unittest discover -s scripts/tests -p test_rollout_lab.py
out=$(mktemp -d)
lab=scripts/physics/rollout_lab.py
capture_rollout() (
    local name="$1"
    shift
    python3 "$lab" "$out/${name}Timing" "$@"
    python3 "$lab" "$out/$name" "$@" --film
)
capture_rollout Mac
python3 "$lab" "$out/rollout.apk" --export --godot "$GODOT_ANDROID"
device_rollout() (
    local device="$2" pkg=org.rivenfjord.rolloutlab
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/rollout.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    capture_rollout "$1" --device "$device"
    if test "$1" = S26; then
        python3 "$lab" "$out/RepeatS26Timing" --device "$device"
    fi
)
device_rollout A16 "$A16_DEVICE"
device_rollout S26 "$S26_DEVICE"
python3 scripts/physics/rollout_report.py "$out" --save "$out/tables" --movie "$out/comparison.mp4"
```
