# R&D 1.2 · Shared corner projection

**Decision.** Reuse the geometric lookup at shared corners when
rebuilding coloured surfaces. Keep the final attributes specific to
each face. The bridge and house account for most of the time saved.
There is no consistent benefit on the tower or the solid block.

## Cost of editing and rebuilding

Median CPU milliseconds for 17 edits per structure, including the first
rebuild and final detachment. The combined workload has 68 edits.
Each speedup divides the old median by the new one. These are elapsed
times from local edits through CPU mesh generation. Rendering is excluded.

| Device | Structure | Before (ms) | Cached (ms) | Speedup |
| --- | --- | ---: | ---: | ---: |
| Mac | Tower | 18.046 | 18.419 | 0.98× |
| Mac | Bridge | 315.516 | 144.410 | 2.18× |
| Mac | House | 1,895.582 | 792.859 | 2.39× |
| Mac | Solid | 6.268 | 6.345 | 0.99× |
| Mac | All | 2,236.887 | 962.458 | 2.32× |
| Galaxy A16 | Tower | 75.062 | 88.207 | 0.85× |
| Galaxy A16 | Bridge | 1,180.917 | 553.434 | 2.13× |
| Galaxy A16 | House | 7,965.429 | 3,379.700 | 2.36× |
| Galaxy A16 | Solid | 30.852 | 31.422 | 0.98× |
| Galaxy A16 | All | 9,266.924 | 4,062.956 | 2.28× |
| Galaxy S26 Ultra | Tower | 40.604 | 39.641 | 1.02× |
| Galaxy S26 Ultra | Bridge | 365.897 | 177.747 | 2.06× |
| Galaxy S26 Ultra | House | 2,737.620 | 1,080.344 | 2.53× |
| Galaxy S26 Ultra | Solid | 20.330 | 19.562 | 1.04× |
| Galaxy S26 Ultra | All | 3,173.784 | 1,346.886 | 2.36× |

The mix matters. The house alone still takes about 3.38 s for 17 edits
on A16. The workload combines small strokes with much larger cuts.
This result does not establish a real-time frame budget.

The A16 tower result merits a separate check. Its median rose from
75.06 to 88.21 ms in the main experiment. We repeated just the tower
by limiting the scene loop to Raven, leaving its six forks per process
unchanged. Eight fresh launches in ABBA BAAB order gave 24 sequences
per library. The medians were 73.58 ms before and 73.95 ms after,
with ranges of 64.86–116.74 ms and 64.57–112.12 ms. All tower mesh
signatures matched again. The larger slowdown did not repeat in
isolation. We kept the original result in the main table.

## Visual checks

The material slots and Godot vertex streams matched exactly for every
timed edit. The film uses independent runs. The table counts identical
JPEG files out of 300 pairs per device. The last columns measure the
largest frame mean of absolute differences over decoded 8-bit RGB
channels (scale 0–255). The repeat compares two captures of the old
library on the same phone.

| Device | Before vs cached | Before vs repeat | Worst mean, cached | Worst mean, repeat |
| --- | ---: | ---: | ---: | ---: |
| Mac | 300 | — | 0 | — |
| Galaxy A16 | 295 | 287 | 0.038393 | 0.084942 |
| Galaxy S26 Ultra | 291 | 278 | 0.004213 | 0.114516 |

On both phones, fewer frames differed and the largest mean error was
smaller than between the two controls. The largest single-channel
differences were 24 and 12 for A16 and S26 Ultra respectively, versus
45 and 59 in the controls. This evidence supports unchanged visual
quality on these scenes. The phone captures are not pixel-identical.

## Implementation

[TileProjector](../../rust/voxel-core/src/destruction/source.rs) belongs
to one [tile rebuild](../../rust/voxel-core/src/destruction/mesh.rs) and
borrows one immutable source. The nearest point on that source depends
only on the query position. Repeated corners with identical x, y and z
float bits therefore reuse the same triangle index and barycentric
weights. A hash collision still requires key equality. There is no
coordinate rounding, tolerance or cross-object invalidation.

The face centre and outward direction still select the source chart.
Each triangle computes its own UVs, optional secondary UVs, material
slot and colour-seam decision. Even at an identical position, two
faces can require different colours. The cache holds up to 1,024 hits
and clears on the next lookup. Workers share no mutable projection
state. Uniform-colour sources bypass corner queries and never fill
the map. The map adds temporary worker memory. Its capacity and the
cost of clearing it have not been tuned.

The [seam test](../../rust/voxel-core/tests/destruction_finish.rs)
forces multiple source slots at the same position in one tile, with
different colours and two UV charts. It checks both smooth and cube
meshes after cutting and restoring a corner.

## Method

The [runner](../../rust/scripts/physics/projection_lab.py) pairs
the release extension at `15ddff78f` with the new release extension
using the same [adaptive scenes](../rd01-1-adaptive/README.md).
The Mac uses an M5 Pro and Godot 4.8. Both Android clients use the
Godot 4.7.1 exporter and ARM64 libraries. The clock starts before
the brush and stops after synchronous rebuild and poll. It includes
support, separation and CPU meshing. It excludes GPU upload, hashing,
simulation and drawing. The captures use a fixed simulation clock,
so their duration cannot be used to estimate frame rate.

Each process prepares all four structures in order. Each structure
gets six fresh forks with 17 edits each. Processes run in AB then BA
order, with A the old library. The [CSV](measurements.csv) stores
one row per sequence. `edit_us` is its summed duration in microseconds.
`vertices` includes repeated vertices in remeshed tiles and fragments.
For the total, sum four sequences at the same repeat index within each
process, then take the median over 12 sums. Ratios divide medians.
On the Mac, both
captures preceded the timing series. On Android we recorded the first
control film between A and B while preparing the new build. The devices
ran independently and some sessions overlapped. Repeats
share caches and thermal conditions. These development scenes are
a small sample, with no control of clock frequency.

After timing, [the scene](../../rust/demo/tools/support_lab.gd)
hashes tile counts, coordinates, material slots and all arrays read
back from each Godot mesh surface in order, including detached pieces.
The arrays include positions, normals, tangents, colours and both UV
sets where present. The [reporter](../../rust/scripts/physics/projection_report.py)
compares all 4,896 timed edit states to the corresponding Mac baseline
edit. The 68 reference signatures matched on all builds and devices.
The checks cover the data Godot exposes after upload. The two
libraries are identified by their SHA-256 digests in local traces.

For the film, both builds use the same camera and seed with decorative
surface chips disabled. Each device captures 300 JPEGs per build,
one every other 60 Hz simulation tick. The film plays at half speed
with a short hold after each sequence. It shows median times from
separate runs. The reporter also checks parent and ordered fragment
deltas and support decisions across captures and timed runs.

## Reproduce

Run from `rust/` with the pinned Rust toolchain, Pillow, FFmpeg and the
[Android setup](../../rust/docs/COAST_BENCH.md#android). The movie uses
Arial by default. Override `RV_FONT` and `RV_BOLD` for other fonts.
To recompute the table only, run

```sh
python3 scripts/physics/projection_report.py ../research/rd01-2-projection/measurements.csv
cargo test --locked -p voxel-core --test destruction_finish
python3 -m unittest discover -s scripts/tests -p test_projection_report.py
```

For new captures, set `ndk_bin` to the NDK LLVM bin directory (NDK 30,
API 24 here), `GODOT_ANDROID` to the configured exporter and the two
adb selectors locally. The following Bash example uses a temporary
copy of the baseline and disposable probe packages. Keep each library
with its matching label. The current checkout provides the scripts
for both versions.

```bash
set -e
out=$(mktemp -d)
git -C .. archive 15ddff78f rust | tar -xf - -C "$out"
build_projection() (
    cd "$1"
    cargo build --locked --release -p voxel-gdext
    cp target/release/libvoxel_gdext.dylib "$out/$2.dylib"
    CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk_bin/aarch64-linux-android24-clang" \
    CC_aarch64_linux_android="$ndk_bin/aarch64-linux-android24-clang" \
    AR_aarch64_linux_android="$ndk_bin/llvm-ar" \
    cargo build --locked --release -p voxel-gdext --target aarch64-linux-android
    cp target/aarch64-linux-android/release/libvoxel_gdext.so "$out/$2.so"
)
build_projection "$out/rust" before
build_projection . after
mkdir -p demo/bin
cp "$out/after.dylib" demo/bin/libvoxel_gdext.dylib
lab=scripts/physics/projection_lab.py
for b in before after; do
    python3 "$lab" "$out/$b.apk" "$b" --export --library "$out/$b.so" --godot "$GODOT_ANDROID"
done
projection_trials() {
    local device="$1" pair b
    shift
    for pair in AB/before AB/after BA/after BA/before film/before film/after; do
        b=${pair#*/}
        local opts=("$@")
        if [[ "$device" == Mac ]]; then opts+=(--library "$out/$b.dylib"); fi
        if [[ "$pair" == film/* ]]; then opts+=(--film); fi
        python3 "$lab" "$out/$device/$pair" "$b" "${opts[@]}"
    done
}
projection_trials Mac
projection_phone() {
    for b in before after; do adb -s "$2" install "$out/$b.apk"; done
    adb -s "$2" reverse --no-rebind tcp:42910 tcp:42910
    projection_trials "$1" --device "$2"
    python3 "$lab" "$out/$1/repeat/before" before --device "$2" --film
    adb -s "$2" reverse --remove tcp:42910
    for b in before after; do adb -s "$2" uninstall "org.rivenfjord.projection$b"; done
}
projection_phone A16 "$A16_DEVICE"
projection_phone S26 "$S26_DEVICE"
python3 scripts/physics/projection_report.py "$out" --csv "$out/measurements.csv" \
    --movie "$out/comparison.mp4"
```
