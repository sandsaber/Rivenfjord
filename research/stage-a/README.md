# Stage A · Reusing measured optimizations

The [adoption register](../ADOPTION.md) covers the 58 earlier study
directories and this comparison. Each row points to the consumer,
records its scope and retains a decision or a follow-up. For the
next experiments see the [A–D plan](../PLAN.md#delivery-sequence).
No public release is scheduled.

## What changed

- [Static colour-grid tiles](../../rust/demo/addons/rivenfjord/destructible.gd)
  now use the [ore mesher](../ore-updates/README.md) to expand indexed
  CPU triangles without reading back the uploaded mesh. The optional collision pitch scales the
  vertices once before creating the shape. The visual mesh stays in
  voxel units. The cabin inherits this path. Arbitrary imported meshes
  still need their own initial read.
- [Deep Shift](../../rust/voxel-core/src/destruction/mine.rs) opens a
  water column only on a successful removal at y=1. The previous loop
  sampled all 4,096 columns after any successful dig. Restore still
  reconstructs the entire bed and checks the saved values. On an
  immediate reversal the [host](../../rust/demo/mine/shift.gd) checks
  the cached bytes including the halo before building a collider.
- [Underflow](../../rust/voxel-core/src/destruction/mine_levels.rs)
  applies the [resting grain](../rd04-rollout/README.md#dry-grains)
  idea only to a known stationary initial condition. Each flat pool
  wakes at its first withdrawal or arrival. A dry hole alone transfers
  nothing. Every restored pool starts awake because a rounded zero flux
  can coexist with nonzero momentum. No sleep flag enters the archive.
- [grid_state_step](../../rust/voxel-core/src/destruction/flood.rs)
  uses the uniform solver without a flux buffer or final shader output
  pass. Underflow generates surfaces on request. Callers that read
  transfers, including Deep Shift, keep the full step.

## Matched comparisons

Each device ran two fresh processes. Each process warmed both paths,
then alternated their order over six pairs. The second process reversed
the starting order. Both paths use the same release extension. The
reference runs the previous tile readback and dense water calculation.
The measurements exclude recording. Each cell below shows the two
medians in milliseconds and the median of the twelve paired percentage
savings. Each default won all twelve pairs for each listed measure.

| Work per run | Mac M5 Pro | Galaxy A16 | Galaxy S26 Ultra |
| --- | --- | --- | --- |
| 12 tile updates | 95.53 → 18.93 (80.22%) | 539.16 → 91.49 (82.45%) | 172.90 → 53.44 (68.14%) |
| 12 corresponding frame intervals | 111.85 → 99.53 (10.78%) | 570.37 → 232.72 (55.10%) | 183.23 → 105.35 (40.41%) |
| 600 water steps | 5.00 → 2.80 (43.75%) | 22.66 → 10.82 (52.35%) | 17.72 → 9.34 (49.72%) |

The [initial run](initial.csv) used the same extension with a separate
test switch. The table uses the repeat after routing the rendered
water comparison through the [playable scene](../../rust/demo/mine/levels.gd).
Both runs favoured the new paths. Device clocks and concurrent builds on
the Mac can affect absolute times.

[Pairs](pairs.csv) include build and installation on an already loaded
scene. [Totals](summary.csv) count all affected tiles at each of the
twelve gate states, including full initial and final rebuilds. The
[replay](../../rust/demo/tools/consolidation_lab.gd) uses the same
64³ gate, 20 cm pitch, 24-cell tiles, materials, mesher policy and
camera in both runs. The reference reads triangle faces from the
render mesh. The default supplies them from CPU arrays. Both clear
empty tiles. The scene uses scripted removals and repairs, with no
dynamic body simulation on the gate.

The frame timer spans publication to the next process callback.
Mac forces a draw with VSync disabled. Phones use normal display
pacing. These [intervals](frames.csv) include waiting. They do not
measure physical presentation or sustained play. The water timer
covers four strikes and 600 simulation calls including host conversion.
It excludes rendering and combines two changes, skipping initial idle
work and omitting unused outputs. The Deep Shift checks are functional
only. These comparisons do not establish a general FPS improvement.

## Checks and reproduction

One all-features test run reported a world lock in
`lock_taken_by_a_thread_of_the_process_is_waited_for_and_not_refused`.
The isolated rerun and the next all-features run passed. The cause
remains unknown. Stage A leaves region locking unchanged.

The [report](../../rust/scripts/physics/consolidation_report.py)
compares all twelve [gate digests](faces.csv) and every water ledger
across devices and captures. The gate checks collision order and
scaled vertices against the visual mesh. The rendered cascade checks
Jolt ray depths and compares eleven snapshots with the earlier
[Underflow probes](../mine-levels/probes.csv). The 100,800 L total
includes both waterfalls. Captures use fixed simulation positions.
The two scenes run in sequence and have independent state.

From `rust/`, follow the [build and device setup](../rd01-support/README.md#reproduce).
Use the Mac release extension in `demo/bin`, the Android arm64 release
library, Godot 4.8 on Mac and 4.7.1 for Android. Use disposable
installs and supply ADB selectors locally. The movie needs Pillow
and FFmpeg. Use a fresh output directory for each run.

```bash
set -e
cargo test --locked -p voxel-core --test mine_levels --test streamed_mine
godot --headless --path demo --script tools/destructible_check.gd
godot --headless --path demo --script tools/update_policy_check.gd
godot --headless --path demo --script tools/update_policy_check.gd -- --reference-updates
out=$(mktemp -d)
python3 scripts/physics/shift_lab.py "$out/walk" --walk
lab=scripts/physics/consolidation_lab.py
capture_pair() (
    name="$1"
    shift
    python3 "$lab" "$out/${name}Timing" "$@"
    python3 "$lab" "$out/$name" "$@" --film
)
capture_pair Mac
python3 "$lab" "$out/app.apk" --export --godot "$GODOT_ANDROID"
device_pair() (
    pkg=org.rivenfjord.consolidation
    device="$2"
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/app.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    capture_pair "$1" --device "$device"
)
device_pair A16 "$A16_DEVICE"
device_pair S26 "$S26_DEVICE"
python3 scripts/physics/consolidation_report.py "$out" --save "$out/tables" --movie "$out/comparison.mp4"
python3 -m unittest discover -s scripts/tests -p test_consolidation.py
```

The Python tests also recompute the summary from the committed pairs.
The register check catches missing studies and source files. A new
device run is still required to verify rendering or repeat the timings.
