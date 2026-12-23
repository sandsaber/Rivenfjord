# R&D 1 · Repairing anchor paths after voxel edits

**Question.** How many edits does it take to recover the cost of storing
an anchor path for each solid sample? We tested a hollow tower wall on
three devices and included a cut designed to invalidate most paths.

**Decision.** Keep the [index](../../rust/voxel-core/src/destruction/support/incremental.rs)
optional. On this tower it paid for itself after five to eight edits.
A wide cut through a dense block made repair 8.3 times slower than a
full scan on the Mac. This is an engineering experiment. Priority for
the method or combination of techniques has not been established.

## Results

Each pair shows full scan → incremental repair. The primary metric is
the median of 12 per-run support totals for all 17 edits, including the
first index build. Speedup divides the two medians.

| Device | First support pass (µs) | Later passes (µs) | Support total (ms) | Speedup | Edit + rebuild total (ms) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Mac, Apple M5 Pro | 157.46 → 612.46 | 144.92 → 25.00 | 2.535 → 1.095 | 2.31× | 18.994 → 17.564 |
| Galaxy A16 | 448.94 → 2395.10 | 414.00 → 105.23 | 7.278 → 4.532 | 1.61× | 67.034 → 63.989 |
| Galaxy S26 Ultra | 165.60 → 778.65 | 151.09 → 34.69 | 2.633 → 1.437 | 1.83× | 20.895 → 19.637 |

The first column takes the median of 12 first edits. The next pools
192 later edits, including the final separation. For each prefix of
the sequence we also summed the support times within each run and
compared medians. The first cheaper prefix ended at edit 5 on Mac,
8 on A16 and 7 on S26 Ultra. These crossings depend on the edit order.

The wider timer fell by 7.5%, 4.5% and 6.0% respectively. It starts
before the brush and ends after synchronous rebuild and poll, including
CPU meshing. It excludes draining tiles, GPU upload, digest checks,
rigid-body simulation and drawing. The support timer spans
`detach_with_ground`, including fragment extraction. Brush bookkeeping
is outside that timer. Neither timer measures frame rate.

## Workload and checks

The [scene](../../rust/demo/tools/support_lab.gd) prepares Raven at
0.125 m pitch with 239,580 samples, 37,442 initially solid. Its lower
face anchors the wall. Twelve spherical cuts follow the curve, one
stroke restores material and four box cuts isolate a panel. The final
cut changes occupancy at 265 samples, invalidates or adds 2,212
samples in total and releases 1,865. The parent ends with 32,607
solid samples. Warm repair regions range from 68 to 3,743 samples.

Each device runs both algorithms locally. Each timed process makes six
fresh forks of the same prepared field. The order of processes is
full, incremental, incremental, full. Mac timings use headless Godot.
Android runs in the app. A separate pair of visual runs per device
records every other tick at 60 fixed steps per second. The film plays
at half speed with short holds. Overlays use per-edit medians from
the timed runs. Timing and visual strokes use the same local-to-world
round trip to preserve floating-point rounding.

The [reporter](../../rust/scripts/physics/support_report.py) compares
all 1,224 timed observations and 102 recorded states against a full
Mac sequence. Parent delta hashes, solid counts and ordered fragment
delta hashes matched at each edit. Captures contain the accumulated
list of bodies, while timed runs emit newly released pieces. The
comparison covers voxel ownership. It makes no claim about pixel or
rigid-body determinism.

[Core checks](../../rust/voxel-core/tests/destruction_incremental.rs)
compare retained samples with an independent bitset traversal on a
2×2×2 grid with opposite corners anchored. All 256 starting masks
cross all 256 destination masks. The first detach removes unsupported
cells, so some starts reduce to the same state. Additional tests compare
parent and fragment deltas through 180 seeded batches, changed anchors,
fragment budgets, a severed block, repair, forks, reload, reverted
changes and journal overflow.

## What changes after a cut

The [reference](../../rust/voxel-core/src/destruction/support.rs)
materializes the occupancy mask and floods overlapping vertical runs.
The alternative uses an implicit graph with six neighbours per sample.

1. Seed a breadth-first traversal at occupied anchors. A byte encodes
   air, an unresolved sample, a root or a direction to a parent.
2. Journal sign changes of the distance field. Compare the final sign
   with the index once a batch ends. A cut followed by its exact repair
   leaves no net change.
3. Invalidate descendants whose stored parent disappeared. Test those
   survivors and new solids for anchors or a path into the intact
   forest. Propagate from the successful attachments.
4. Sort unresolved samples in grid order and seed the existing run
   flood with them. Reuse its fragment budgets, ordering and extraction.

**Why this works.** With fixed anchors, any old path that crosses
a deletion lies in its descendant set. Every path outside that set
still reaches a root. Repair attaches a cell only to a root or an
already supported cell, so each new path is valid. Every surviving
connection to an anchor either stays inside the repair region until
it reaches a root or crosses its boundary into the intact forest.
Propagation covers both cases. Unreached solids can therefore detach.

**Cost.** The persistent payload is one byte per sample (about 234 KiB
here), with 4 KiB copy-on-write pages. Forks can also copy the page
directory. The journal holds at most 65,536 indices. Overflow or anchor
changes trigger a cold build. A cold traversal needs a mask and queue.
Warm work includes journal entries, descendants, boundary visits,
anchor tests and sorting disconnected samples. Fragment extraction
still allocates a grid-sized scratch mask and copies cropped fields.
Moving objects that retain their largest component and ground contact
use the full path. The index is absent from save data.

**Counterexample.** The manual release test cuts across a block with
18,432 solid samples in a grid of 34,200. A narrow alternate path holds
the upper block. No piece separates, yet 15,312 samples need repair.
Across 32 pairs of fresh forks, alternating which ran first, median
detach time was 31.750 µs full and 263.062 µs incremental on the Mac.
The test times the cut's support pass after initial setup. Its numbers
are separate from the tower series.

## Relation to existing work

[Hanauer, Henzinger and Schulz](https://eprints.cs.univie.ac.at/6200/1/FullyDynamicSingle-SourceReachability.pdf#page=5)
study dynamic reachability using a tree and recovery of invalidated
subtrees. Our anchors can be viewed as neighbours of one virtual root.
[Divided Voxels](https://pmc.ncbi.nlm.nih.gov/articles/PMC8133368/)
also tracks connectivity during cutting in a different deformation
model. Here the engineering choices are implicit grid edges, batched
occupancy changes, shared parent pages and deterministic fragment
extraction. These precedents rule out treating tree repair itself as
a new result.

For a systems paper, test whether a small budget of neighbour visits
predicts when to abandon repair. Charge the failed partial traversal
and the next cold build. Compare against full scans, unbounded repair
and a block connectivity graph on held-out buildings, spans and dense
blocks. Sweep resolution, edit locality, anchor placement and update
frequency. Report peak memory, tail latency, failed predictions and
uncertainty across separately randomized sessions. This pilot has one
tower trajectory and one device of each type. Repeats within a process
share caches and thermal conditions.

## Reproduce

Run from `rust/`. The [numeric table](measurements.csv) is enough to
recompute the timing summaries. Each row identifies the device, order
pair, algorithm, zero-based fork and tick. `changed` counts brush
changes. `affected` is the region processed (the entire occupancy grid
on a full scan or cold build). `flips` counts net occupancy changes on
warm passes. `checks` counts neighbour visits, including repeats and
boundary probes. `detached` counts released samples. Empty entries are
unavailable counters. The first build has no journal and reports zero
flips. `ns` and `rebuild_us` are the two timers described above.

```sh
python3 scripts/physics/support_report.py ../research/rd01-support/measurements.csv
cargo test --locked --release -p voxel-core --test destruction_incremental
cargo test --locked --release -p voxel-core --test destruction_incremental \
    wide_cut_with_an_alternate_path -- --ignored --nocapture
```

For fresh data, use the pinned Rust toolchain, Godot 4.8 stable, the
[Android setup](../../rust/docs/COAST_BENCH.md#android) and a fresh
output directory. Build the release extension for macOS and Android
arm64 first. Set `ndk_bin` to the NDK LLVM bin directory (NDK 30,
API 24 here), `GODOT_ANDROID` to the configured exporter and
`A16_DEVICE` and `S26_DEVICE` to the local adb selectors. Run each
device separately with other builds stopped. Use a disposable test
install of the probe. The movie needs Pillow, FFmpeg and Arial or
`RV_FONT` and `RV_BOLD` paths.

```bash
set -e
cargo build --locked --release -p voxel-gdext
mkdir -p demo/bin
cp target/release/libvoxel_gdext.dylib demo/bin/
CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk_bin/aarch64-linux-android24-clang" \
CC_aarch64_linux_android="$ndk_bin/aarch64-linux-android24-clang" \
AR_aarch64_linux_android="$ndk_bin/llvm-ar" \
cargo build --locked --release -p voxel-gdext --target aarch64-linux-android
out=$(mktemp -d)
lab=scripts/physics/support_lab.py
run_support_trials() {
    local folder="$out/$1"
    shift
    python3 "$lab" "$folder/film" "$@" --film
    python3 "$lab" "$folder/AB" "$@"
    python3 "$lab" "$folder/BA" "$@" --trial incremental
    python3 "$lab" "$folder/BA" "$@" --trial full
}
run_support_trials Mac
python3 "$lab" "$out/probe.apk" --export --godot "$GODOT_ANDROID"
run_support_phone() {
    adb -s "$2" install "$out/probe.apk"
    adb -s "$2" reverse --no-rebind tcp:42910 tcp:42910
    run_support_trials "$1" --device "$2"
    adb -s "$2" reverse --remove tcp:42910
    adb -s "$2" uninstall org.rivenfjord.supportlab
}
run_support_phone A16 "$A16_DEVICE"
run_support_phone S26 "$S26_DEVICE"
python3 scripts/physics/support_report.py "$out" --csv "$out/measurements.csv" \
    --movie "$out/comparison.mp4"
```
