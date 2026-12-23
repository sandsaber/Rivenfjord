# R&D 1.6 · Live contacts and deferred cut surfaces

A guided punch pushed 23 of 26 pieces completely through the wall on
all three devices with a 15 mm contact inset. With tight boxes, 9 cleared
on Mac and 7 on each phone. Keep the inset available for matching cut
surfaces. Three timber pieces still failed the full clearance test.

Deferring reduction shortened the initial CPU cut by 11–18%. Uploading the
larger mesh consumed most of this saving on the phones. The later visual
replacements raised total measured main-thread time on every device.
Keep deferral opt-in. The next useful measurements are GPU payback on
persistent surfaces and upload latency under a time budget on A16.

## Contact experiment

The [scene](../../rust/demo/tools/punch_lab.gd) uses the [profile
cutter](../rd01-5-slices/README.md) with seeded graph Voronoi pieces,
a 6.375 × 4.5 × 1.5 m panel and a 93.75 mm pitch. Star and diagonal
profiles use cube meshing. The timber zigzag uses smooth meshing.
The two diagonal strokes now sweep along the punch axis. An inclined
sweep can form an undercut that a straight tool cannot clear.

The cut transfers material before impact. A guided 7,000 kg rigid body
starts behind the panel at 8 m/s. Its guide locks rotation and lateral
travel. A damped axial force returns it after the stroke. The pieces
start at rest and respond to gravity and Jolt contacts from the first
physics step. No velocity, collision exception or release timer pushes
them through the panel. The test uses a uniform density of 400 kg/m³
and friction setting of 0.3 for both panel materials. It isolates
extraction. It does not model the energy needed to fracture a stone.

The [contact builder](../../rust/voxel-core/src/destruction/debris.rs)
covers occupied samples with greedy boxes. It rejects a shape above the
requested budget to avoid bridging a gap. Each volume in this test fits
within 512 boxes. The wall and pieces together use up to 777. The inset
retracts exposed faces on both sides, so two opposing faces can leave
30 mm of clearance. Shared faces within a compound stay in place.
This is a contact approximation. Visible geometry, material ownership
and mass moments stay unchanged.

| Device | Tight, inline | Inset, inline | Inset, deferred |
| --- | ---: | ---: | ---: |
| Mac M5 Pro | 9 | 23 | 23 |
| Galaxy A16 | 7 | 23 | 23 |
| Galaxy S26 Ultra | 7 | 23 | 23 |

Each cell sums four cuts in one filmed sequence. A piece counts once
when every transformed visual tile bounding box lies in front of the
wall in the same sample. This conservative test can miss a piece whose
surface has cleared. The inset runs scored 8/8 on the star, 6/6 twice
on the diagonals and 3/6 on timber. The unsupported top panel is separate.
The [36 observations](contacts.csv) also record contacts with the ram
(`hits`), all body-entered events (`contacts`) and final centres in front
of the wall (`escaped`). Events can repeat. The two inset runs agree on
clearance counts despite differences in event counts on Mac.

## Cost of deferral

Median milliseconds per four cuts, from [432 timed observations](measurements.csv).
B and C both use the inset policy in the film. Timed runs omit collider
installation, physics, drawing and readback. The first pair measures
the slice, partition, support and full CPU rebuild through poll. The
second adds creation and attachment of initial visual meshes. The last
column includes all subsequent main-thread polls and replacements in C.
B finishes with its first upload. Each column takes the median of
12 sequence sums.

| Device | B cut | C cut | B with upload | C with upload | C with all replacements |
| --- | ---: | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 13.223 | 10.802 | 19.098 | 17.188 | 19.748 |
| Galaxy A16 | 91.481 | 81.019 | 155.695 | 152.284 | 183.626 |
| Galaxy S26 Ultra | 48.352 | 42.749 | 80.069 | 77.364 | 93.784 |

The [worker input](../../rust/voxel-core/src/destruction/publication.rs)
owns the buffers after initial upload. The film waits 40 ticks after
the last edit and swaps up to four visual tiles per frame. The two
diagonal strokes are 36 ticks apart. The second replaces the first wall
batch while the first set of detached fragments still gets its own pass.
Replacements leave bodies, contacts and materials alone. Timed runs
skip the quiet interval and sleep 0.5 ms between unfinished polls
outside the timer. The worker and main thread can overlap.

| Device | Sum of worker times, median | Slowest main-thread poll | Slowest filmed poll |
| --- | ---: | ---: | ---: |
| Mac M5 Pro | 4.416 | 0.309 | 0.254 |
| Galaxy A16 | 27.384 | 22.014 | 2.095 |
| Galaxy S26 Ultra | 14.730 | 2.306 | 1.890 |

The A16 had two polls over 19 ms. A tile count alone cannot guarantee
a frame budget. The measured main-thread totals rose by 3.4% on Mac,
17.9% on A16 and 17.1% on S26 Ultra. These timings do not establish an
FPS gain. Mac uses headless Godot for the timed runs. Android uses the
exported app. Compare policies within each device.

The worker replaced 80 tiles and removed 7,776 triangles. The timber
case submitted 5,805,696 logical bytes without saving a triangle.
The CSV reports microseconds, submitted bytes, replacement counts,
initial and removed triangles. `interim` counts the superseded wall.
`pump` and `peak` charge each poll to the last stroke in the burst.
The [reporter](../../rust/scripts/physics/punch_report.py) checks every
surviving mesh array hash and every parent and fragment delta hash
across devices and policies before export. Only the superseded wall
mesh is excluded. A separate probe starts reduction, edits again and
checks that the previous ticket cannot return a stale tile. The
[Rust tests](../../rust/voxel-core/tests/destruction_slice.rs) compare
the deferred vertex attributes against inline reduction and check
box separation, exact coverage counts and inertia. On Mac all 72
cut records from a rerun of the R&D 1.5 scene matched the previous
geometry and ownership data with the original call signature.

## Reproduce

From `rust/`, verify the tables and the core changes.

```sh
python3 scripts/physics/punch_report.py ../research/rd01-6-punch
python3 -m unittest discover -s scripts/tests -p test_punch_report.py
cargo test --locked -p voxel-core --test destruction_slice
```

Use the [build setup](../rd01-1-adaptive/README.md#reproduce) for both
release extensions. These runs used Godot 4.8 on Mac and the 4.7.1 Android
exporter. Set `GODOT_ANDROID` and the two local adb selectors. Use devices
without an existing Punch Lab install. The movie needs Pillow, FFmpeg
and Arial or font paths in `RV_FONT` and `RV_BOLD`. It shows every second
60 Hz tick at half speed with brief holds. The labels use independent
per-cut CPU medians. A, B and C run in fresh processes, first in forward
then in reverse order, with six sequences per process.

```bash
set -e
out=$(mktemp -d)
lab=scripts/physics/punch_lab.py
run_punch_trials() {
    local folder="$out/$1"
    shift
    python3 "$lab" "$folder/ABC" "$@"
    for policy in deferred clearance tight; do
        python3 "$lab" "$folder/CBA" "$@" --trial "$policy"
    done
    python3 "$lab" "$folder/film" "$@" --film
}
run_punch_trials Mac
python3 "$lab" "$out/probe.apk" --export --godot "$GODOT_ANDROID"
run_punch_phone() {
    adb -s "$2" install "$out/probe.apk"
    adb -s "$2" reverse --no-rebind tcp:42910 tcp:42910
    run_punch_trials "$1" --device "$2"
    adb -s "$2" reverse --remove tcp:42910
    adb -s "$2" uninstall org.rivenfjord.punchlab
}
run_punch_phone A16 "$A16_DEVICE"
run_punch_phone S26 "$S26_DEVICE"
python3 scripts/physics/punch_report.py "$out" --save "$out/tables" \
    --movie "$out/comparison.mp4"
```
