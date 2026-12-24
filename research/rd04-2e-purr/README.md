# R&D 4.2e · PurrHash and shared edit pages

**Keep PurrHash opt-in inside Rivenfjord.** Five matching carvings
needed three physical edit pages instead of fifteen. Direct byte
comparison recovered the same duplicates. On the phones, PurrHash
won some repeat lookups against XXH3, but index construction, editing
and the additional copies on write can outweigh that saving.

Consider a standalone Rust crate after the full cost beats the best
alternative on representative workloads and a second project reproduces
the benefit with its own change tracking. The current module uses
Rivenfjord's field pages, brush writer and copy-on-write snapshots.
The [4.3 rollout](../rd04-plan.md#engine-rollout-after-43) should
evaluate when to skip sharing altogether.

[Follow-up in 4.3](../PURRHASH.md) records the default strategy,
the separate crate proposal and the remaining tests.

## What the recording shows

Five 4 × 4 × 0.5 m panels share a prepared cube template. Each starts
with 4,096 solid cells. The [gallery](../../rust/demo/tools/purr_lab.gd)
cuts the same backlit crest into one, three and then five panels. A
sphere cuts the middle panel and a metal patch fills part of the cut.
The outer four retain their original crests. Restoring and recutting
the middle panel reunites it with the others. A final reset releases
all edit pages.

| State | Private payload | Shared payload | Retained key allocations |
| --- | ---: | ---: | ---: |
| Five matching crests | 60 KiB | 12 KiB | 432 B |
| One additional cut | 68 KiB | 32 KiB | 1,152 B |
| One painted patch | 74 KiB | 38 KiB | 1,152 B |
| Restored crests | 60 KiB | 12 KiB | 432 B |
| Original stone | 0 | 0 | 0 |

[Panel counts](panels.csv) matched across devices. The 80% saving
applies to distance and paint bytes only. Counting retained key
allocations gives 79.3% on the matching crests. The temporary index
and candidate vector used another 496 bytes during that lookup.
These numbers exclude the source template, page tables, object headers,
the optional pointer in each page, allocator overhead, rendering,
snapshots outside the cohort and audit controls. They do not measure
total process memory.

The film compares private pages with the adaptive policy. Each state
checks the serialized edits against an independent unshared replay
and reloads each delta. There were 152 JPEG pairs per device. All
matched on Mac. A16 differed at frame 1 and S26 Ultra at frames 1
and 2, before the first edit at frame 13. The camera moves at fixed
ticks and the film plays at half speed.

## Lookup costs

Median microseconds for one warm query after a second brush on 64
panels at distinct positions. Lower is better. The query includes
Godot argument handling, building the candidate index, comparing
matches, replacing pages and dropping the index.

| Method | Mac M5 Pro | Galaxy A16 | Galaxy S26 Ultra |
| --- | ---: | ---: | ---: |
| Direct bytes | 75 | 261.5 | 64 |
| Rust DefaultHasher | 106.5 | 265 | 136 |
| MurmurHash3 x86 32 | 172 | 320 | 176 |
| XXH3 64 | 22 | 130 | 29 |
| PurrHash scalar source | 22 | 111 | 32 |
| PurrHash four lanes | 25 | 106.5 | 26 |
| Adaptive | 24.5 | 107.5 | 26 |

The four-lane path beat XXH3 in 0, 10 and 12 of 12 pairs respectively.
It read 89,344 of 557,056 payload bytes. **No pages matched** in
this case. All 136 pages remained distinct, so retaining 19,584 bytes
of keys bought no memory saving. At the first query XXH3 was faster
on all three devices. An unchanged PurrHash query read no payload
bytes for hashing but still had to process references.

The same case, now including both rounds of editing and both queries,
gave these median microseconds. The private control pays no sharing
cost. Each total is a median of sums.

| Method | Mac | A16 | S26 Ultra |
| --- | ---: | ---: | ---: |
| Private | 303 | 1,358 | 378.5 |
| Direct bytes | 463 | 1,881 | 509 |
| XXH3 64 | 349.5 | 1,675.5 | 430 |
| PurrHash four lanes | 406 | 1,689 | 446.5 |

On **64 identical cuts** only three distinct pages survived.
Private payload fell from 768 KiB to 12 KiB with any sharing method.
Direct lookup took 31.5 / 194.5 / 37.5 µs on Mac / A16 / S26, compared
with 48 / 261 / 51.5 µs for PurrHash. The initial adaptive rule uses
direct comparison for at most eight live page references. It chose
hashing for 192 references even though only three candidates mattered.
Use the [adaptive model](../adaptive-cost-model.md#page-sharing) to
test a distinct-count estimate and an option to skip indexing.

For ten successive radius changes per panel, deferring lookup to the
last change reduced PurrHash input from 928,768 to 122,880 bytes.
Including the first edit and query, median total time moved from
2,009.5 to 1,789 µs on Mac, 10,129 to 9,147.5 µs on A16 and 2,496.5
to 2,263 µs on S26. Deferral is only equivalent when no intermediate
result is required.

## Implementation and limits

The [page pool](../../rust/voxel-core/src/destruction/field/purr.rs)
operates on independent edits. The existing immutable template
dictionary stays unchanged. Call `purr::share` in Rust or
`RivenVolume.share_edit_pages(fields, strategy)` in Godot with
distinct, idle handles. The opt-in call accepts at most 256 volumes
and 8,192 materialized page references. An empty Godot result
indicates rejection. The temporary pool releases its references
on return. There is no global registry.

- A page contains up to 2,048 signed distances and optional paint.
  Sixteen leaves each cover 128 samples. The writer marks changed
  leaves and discards the old layout on initial paint allocation.
  The next lookup refreshes dirty leaves and folds the ordered keys.
  Shared pages without warm keys use temporary calculations to avoid
  copying their payload just to populate metadata.
- PurrHash uses four wrapping 32-bit lanes with XOR, multiplication
  and rotation. An ordered 64-bit fold combines lanes and leaves.
  The explicit SIMD path uses `wide::u32x4`. The compiler can also
  vectorize the scalar source. These process-local fingerprints
  are unsuitable for persistent identity or security decisions.
- The index uses linear probing. Equal keys still require equal
  change counts, distances and paint, or the exact same allocation.
  The writer detaches a shared page on change. No key enters a
  network message or a save. The [tests](../../rust/voxel-core/tests/purr_sharing.rs)
  cover material differences, repeated writes, snapshots, reload,
  recovery and isolation. Internal controls force a common key and
  compare full and incremental results for short tails.
- The reference methods hash distances and optional paint separately.
  The Murmur control uses the existing 32-bit mixer with tail handling.
  The `purr-lab` feature enables XXH3 via the workspace's `twox-hash`
  dependency. The [official MeowHash implementation](https://github.com/cmuratori/meow_hash)
  targets x64 AES-NI. All three native targets here are ARM64.

## Protocol

Two fresh processes per device each run six groups after a separate
correctness pass. Each group rotates the starting method and the
second process reverses the order. The first pass compares every
method with the private serialized result and direct distinct count.
The timed passes use fresh forks and exclude preparation, snapshots
for validation, storage accounting, meshing, rendering and capture.
These are scripted edits through the actual volume API. They do not
establish a real game's hit distribution or FPS.

The [timings](timings.csv) contain cold, edit and idle phases. Small
uses one panel. Twins, mixed and varied use 64 panels at 1, 32 and 64
distinct brush positions. Burst and eager replay the same ten local
changes at 64 positions, querying once or after every stroke. All
methods follow the same schedule within a case. Microsecond readings
of zero are below timer resolution. The private control measures the
empty dispatch. Only sharing methods perform a lookup.

The [summary](summary.csv) reports independent medians, strict paired
query wins and edit-phase counters. Ignore the private control's
win counts when comparing lookup algorithms. The two-phase total
excludes idle. [Work counters](work.csv) were identical across runs
and devices. For repeated queries the hashed byte, comparison and
merge counts are cumulative within the phase. Key and scratch bytes
refer to the last query. The [4.2b probe](../rd04-2b-packed/README.md#should-we-hash-blocks)
used a prebuilt index with late misses and is a separate control.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-support/README.md#reproduce).
Use the optional `purr-lab` feature for the XXH3 comparison. The captures use Godot 4.8 on Mac
and one Godot 4.7.1 Android APK. We ran the two phones concurrently via
different local ports. These commands reuse a single port sequentially.
Use disposable installs, Pillow and FFmpeg. Keep the movie, logs, ADB
selectors and raw traces local.

```bash
set -e
cargo test --locked -p voxel-core --features purr-lab --lib purr
cargo test --locked -p voxel-core --features purr-lab --test purr_sharing
cargo build --locked --release -p voxel-gdext --features purr-lab
mkdir -p demo/bin
cp target/release/libvoxel_gdext.dylib demo/bin/
CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk_bin/aarch64-linux-android24-clang" \
CC_aarch64_linux_android="$ndk_bin/aarch64-linux-android24-clang" \
AR_aarch64_linux_android="$ndk_bin/llvm-ar" \
cargo build --locked --release -p voxel-gdext --features purr-lab --target aarch64-linux-android
python3 -m unittest discover -s scripts/tests -p test_purr_report.py
out=$(mktemp -d)
lab=scripts/physics/purr_lab.py
capture_purr() (
    local name="$1"
    shift
    python3 "$lab" "$out/${name}Timing" "$@"
    python3 "$lab" "$out/$name" "$@" --film
)
capture_purr Mac
python3 "$lab" "$out/purr.apk" --export --godot "$GODOT_ANDROID"
device_purr() (
    local device="$2" pkg=org.rivenfjord.purrlab
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/purr.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    capture_purr "$1" --device "$device"
)
device_purr A16 "$A16_DEVICE"
device_purr S26 "$S26_DEVICE"
python3 scripts/physics/purr_report.py "$out" --save "$out/tables" --movie "$out/comparison.mp4"
```
