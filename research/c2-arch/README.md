# C2 · A stepped arch in a baked wall

Cutting through the last bearing left **72 of 96 contact cells** under
the deck. All three devices kept the loft supported until the final
cut removed the shoulders. The [hybrid graph](../../rust/voxel-core/src/destruction/hybrid.rs)
expanded 1,920 cells in one member. The dense graph expanded 20,448.
The two graphs agreed on ownership at every cell, grounding, the four
contact sections and the front wall's collision boxes after each command.

## What the replay checks

The [scene](../../rust/demo/tools/member_cut.gd) uses the [baked room](../rd04-3a-hybrid/README.md)
at 12.5 cm pitch. Three horizontal bands describe the arch to the
assembly. A separate twelve-point polygon sweeps the same 37.5 cm
wall in the editable volume. The seven fragments' exact boxes cover
all 744 removed cells once. The graph retains 1.125 m² of contact
after the arch opens. The [last cut](support.csv) leaves 540 cells
grounded and releases the upper assembly.

The oblique split and six-neighbour Voronoi split with seed 731 had
different [piece inventories](fragments.csv) and identical surviving
volume deltas. Reloading the baked source and repeating the slice
reproduced every fragment delta. Reloading each piece's delta reproduced
the center, mass and central inertia tensor. Recombining all components
with the parallel-axis theorem recovered the reference mass of
25,959.375 kg. Center error stayed below 0.000001 m and relative tensor
error stayed below 0.000001. These numbers use the test material model.

The structure reload replays the accepted commands before the final
cut. The previous Jolt bodies keep moving during that reload. This checks
graph reconstruction and saved volumes. A process restart with moving
bodies remains a separate [recovery test](../rift-eviction/README.md).

## Passage and cost

The sweep on tick 156 reported a clear central lane in all cases. The
cart entered on tick 160. In the short-throw control its movement query
hit a fragment and the cart stopped. With a stronger sideways throw it
passed under the same arch for both splits. The short-throw case uses the
hybrid graph, as does the Voronoi case. The middle film row uses the
dense graph. All runs check the two graph outputs independently.
The [run table](runs.csv) records actual crossing and drop separately
from the early sweep. Keep collision checks active while debris moves.

| Device | Dense graph | Hybrid graph | Paired wins | Voronoi slice and drain |
| --- | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 0.752 ms | 0.058 ms | 18/18 | 5.830 ms |
| Galaxy A16 | 2.808 ms | 0.1885 ms | 18/18 | 61.644 ms |
| Galaxy S26 Ultra | 1.4665 ms | 0.078 ms | 18/18 | 17.378 ms |

The [graph samples](graph.csv) are medians over three launches with
six alternating pairs per launch after warm-up. Each sequence changes
the supports, opens the arch and removes the shoulders in seven commands.
The timer covers change and acceptance. It excludes instance creation,
visuals, collision installation and motion. The last column is a single
synchronous slice including output collection. Keep this path experimental.
On A16 the graph saving is small next to the cost of making fragments.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-support/README.md#reproduce).
Use the Mac release extension and Android arm64 build. The runs used
Godot 4.8 and Android 4.7.1. Use fresh directories, local device selectors
and disposable installs. The local movie plays the three scenarios at
half speed and requires Pillow and FFmpeg.

```bash
set -e
cargo test --locked -p voxel-core --test hybrid_room --test destruction_slice
out=$(mktemp -d)
lab=scripts/physics/member_cut.py
capture_pair() (
    name="$1"
    shift
    python3 "$lab" "$out/${name}Timing" "$@"
    python3 "$lab" "$out/$name" "$@" --film
)
capture_pair Mac
python3 "$lab" "$out/app.apk" --export --godot "$GODOT_ANDROID"
device_pair() (
    pkg=org.rivenfjord.arch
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
python3 scripts/physics/member_cut_report.py "$out" --save "$out/tables" --movie "$out/comparison.mp4"
python3 -m unittest discover -s scripts/tests -p test_member_cut.py
```
