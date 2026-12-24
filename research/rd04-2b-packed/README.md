# R&D 4.2b · Packed face masks in the mine

**Keep the scalar default.** Packed masks cut the time to build a 64³
mine arch on all three devices. Both phones spent less time editing and
installing meshes but took about as long to reach the final draw.
Fragmented geometry can erase the saving. Choose a policy on held-out
scenes in [4.3](../adaptive-cost-model.md#surface-selection).

## Results

Each cell gives the scalar and packed medians in milliseconds. The first
column times one build of the final arch. The other columns cover a
sequence of seven edits to the same wall.

| Device | Arch build | Edit, build and install | First edit through final draw |
| --- | ---: | ---: | ---: |
| Mac M5 Pro | 4.478 → 0.358 | 38.324 → 7.546 | 40.315 → 10.146 |
| Galaxy A16 | 6.164 → 1.455 | 76.924 → 46.994 | 180.747 → 182.758 |
| Galaxy S26 Ultra | 3.356 → 0.708 | 36.353 → 23.300 | 68.799 → 69.804 |

The packed arch build won all 12 pairs per device. The complete sequence
won 12, 5 and 6 pairs respectively. The phones wait for physics and frame
boundaries. On A16 the median time from the fourth edit to a clear Jolt
sweep stayed at 22.2 ms. The timers cannot isolate GPU cost or establish
an FPS gain. The Mac ran with VSync disabled. A preliminary Mac run during
other work showed much smaller elapsed gains, so compare paired runs
within a session.

The isolated 16³ shards produced 12,288 quads. Packed builds won only
6, 5 and 3 of 12 pairs on Mac, A16 and S26 Ultra. Many neighbouring
cells differ here, so most faces still need individual work. In contrast,
the three solid cubes (16³, 32³ and 64³) each emitted six quads. Packed
builds won every pair at every size.

## What changed

We adapted the bitwise visibility test from
[Binary Greedy Meshing](https://github.com/cgerikj/binary-greedy-meshing).
The [core](../../rust/voxel-core/src/meshers/cubes/packed.rs) packs
contiguous Y columns into two bit planes for nonzero and full alpha.
XOR on each plane and OR of the results identify changes between empty,
translucent and opaque cells. A shift carries Y neighbours across word
boundaries. The halo supplies neighbours at the tile edges. Candidate
faces enter the existing greedy merge in its original order, with raw
colour keys, side and winding intact.

Call `CubesMesher::with_packed_face_masks(true)` in Rust or
`VoxelMesherCubes.set_packed_face_masks(true)` at runtime in Godot.
Simple meshing ignores the switch. Any padded dimension outside 3–130
selects scalar greedy. Masks are rebuilt on every call. For a 64³
interior, the extra column words occupy 139,392 bytes and one axis of
candidate bits occupies 33,280 bytes, excluding allocation overhead.
Persistent masks and incremental maintenance remain open.

[Core tests](../../rust/voxel-core/tests/packed_faces.rs) enumerate all
6,561 assignments of three opacity classes to a 2³ interior. Other
tests cover random halos, partial alpha, colour aliases, 64-bit seams,
fallback and the area of unmerged faces. The [gallery](../../rust/demo/tools/packed_lab.gd)
compares both mesh arrays, material bindings and collider triangles
on each fixture and at [nine wall states](states.csv). The first cut
uncovers a checkerboard. Six widening cuts open the arch. The cart path
clears on edit four and closes after restoration. Jolt sweeps a
1.09 × 1.16 × 0.43 m box through the opening. The cart in the film
follows an animated path with its own collisions disabled.
All 148 captured JPEG
pairs per device matched byte for byte within that device.

## Measurements

Two fresh processes per device each ran one warm-up and six paired
groups per case. The first path alternates within a launch and reverses
in the second launch. The [groups](groups.csv) name the launch by its
audit path. Both paths run in each launch. The [summary](summary.csv)
reports marginal medians and the median of the paired savings
$100(1-t_{packed}/t_{scalar})$. These statistics can have opposite
signs when timings vary. A tie counts as zero wins.

- `build` times the Godot call that constructs the Rust mesh and returns
  the vertex count, including input conversion.
- `collision_pair` follows that call and independently rebuilds the mesh
  and Godot collision shape. Do not add these two timers.
- `owner` sums edits, builds and assignments to scene nodes. `clear`
  measures edit four through the first successful sweep. `elapsed` spans
  edit one through the post-draw signal after edit seven, including the
  physics waits. Setup, restoration, equality audits and capture are
  outside those timers. The separate film replays the same edits at
  fixed ticks, moves the camera and shows the cart at half speed.

## Boundary cost

The [native probe](../../rust/voxel-core/examples/face_probe.rs) counts
$D_F=6m-2E$ for a sorted square of $m$ unique removals with $E$ shared
faces. The sparse path uses binary searches. The packed path fills and
clears touched columns in a reusable 32 KiB grid plus an index list.
The following medians in nanoseconds include that work. They exclude
initial allocation and sorting. See [all 12 groups per size](probes.csv).

| Device | 1 cell, sparse → packed | 4 cells | 36 cells |
| --- | ---: | ---: | ---: |
| Mac | 0.97 → 2.98 | 7.83 → 5.64 | 212.50 → 29.62 |
| A16 | 6.79 → 22.99 | 49.87 → 31.14 | 1038.92 → 117.47 |
| S26 Ultra | 4.91 → 14.68 | 31.69 → 22.42 | 783.91 → 109.92 |

A single edit favoured the list. Four adjacent edits favoured masks.
Other shapes and mixed additions and removals need separate controls.
The flat and checkerboard recesses each remove 36 cells with $D_F=96$,
yet produce 14 and 49 quads. Boundary counts alone cannot predict
colour splits. The probe runs independently of the mesher.

## Should we hash blocks?

We tested [MurmurHash3](https://github.com/aappleby/smhasher/wiki/MurmurHash3)
using the [x86 32-bit variant](https://github.com/aappleby/smhasher/blob/master/src/MurmurHash3.cpp),
seed zero, with the [existing mixer](../../rust/voxel-core/src/hash.rs),
1,024 little-endian words, byte length and finalization. Every query is
exactly 4 KiB. No tail handling or 128-bit variant was tested.

| Device | 1 candidate | 8 candidates | 64 candidates |
| --- | ---: | ---: | ---: |
| Mac | 79 / 715 / 1181 | 475 / 726 / 1190 | 3126 / 737 / 1201 |
| A16 | 159 / 1391 / 1798 | 971 / 1400 / 1806 | 6465 / 1410 / 1816 |
| S26 Ultra | 56 / 977 / 1361 | 268 / 907 / 1284 | 1798 / 808 / 1130 |

Cells show median ns per query for direct byte search, Rust
`DefaultHasher` and MurmurHash3 respectively. Half of 64 repeated
queries hit. At 64 candidates the hits use the first 32 slots. All
blocks share the first 4,095 bytes, making direct misses expensive.
Each indexed search includes hashing the query, searching sorted keys
and comparing candidate bytes exactly. Index construction is excluded.
A forced equal-key test checks that different bytes cannot match.

Direct search won at one and eight candidates. At 64, both indexes
won and the Rust standard hasher was faster on every device. Keep
MurmurHash3 in the experiment. Before indexing a real cache, measure
candidate counts, early mismatches, hit rates and update costs.
Block identity, saves and networking remain unchanged.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-support/README.md#reproduce)
for both release extensions, the Android NDK and the film dependencies.
We used Godot 4.8 on Mac and one Godot 4.7.1 APK for both phones.
The phones used separate connections. These commands reuse one port
sequentially and keep local captures and device identifiers out of Git.

```bash
set -e
cargo test --locked -p voxel-core --test packed_faces --test edit_models
cargo test --locked -p voxel-core --example face_probe
python3 -m unittest discover -s scripts/tests -p test_packed_report.py
cargo build --locked --release -p voxel-core --example face_probe
CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk_bin/aarch64-linux-android24-clang" \
CC_aarch64_linux_android="$ndk_bin/aarch64-linux-android24-clang" \
AR_aarch64_linux_android="$ndk_bin/llvm-ar" \
cargo build --locked --release -p voxel-core --example face_probe --target aarch64-linux-android
out=$(mktemp -d)
lab=scripts/physics/packed_lab.py
capture_wall() (
    local name="$1"
    shift
    python3 "$lab" "$out/${name}Timing" "$@"
    python3 "$lab" "$out/$name" "$@" --film
)
capture_wall Mac
target/release/examples/face_probe > "$out/MacKeys.csv"
python3 "$lab" "$out/packed.apk" --export --godot "$GODOT_ANDROID"
device_wall() (
    local device="$2" pkg=org.rivenfjord.packedlab
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$out/packed.apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    capture_wall "$1" --device "$device"
    (
        remote=$(adb -s "$device" shell -T mktemp /data/local/tmp/riven-face.XXXXXXXX)
        [[ "$remote" =~ ^/data/local/tmp/riven-face\.[A-Za-z0-9]{8}$ ]]
        trap 'adb -s "$device" shell rm -f "$remote"' EXIT
        adb -s "$device" push target/aarch64-linux-android/release/examples/face_probe "$remote"
        adb -s "$device" shell chmod 700 "$remote"
        adb -s "$device" shell -T "$remote" > "$out/${1}Keys.csv"
    )
)
device_wall A16 "$A16_DEVICE"
device_wall S26 "$S26_DEVICE"
python3 scripts/physics/packed_report.py "$out" --save "$out/tables" --movie "$out/comparison.mp4"
```
