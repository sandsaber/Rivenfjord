# Stage 10.4 · Harbour town

[Inspect timing runs and the recorded session](benchmarks/town-104/runs.zip).

## The scene

The [town](../demo/tools/harbour_town.gd) follows the fjord terrain around
the castle. There are 33 houses on the ridge, 11 in the west, 63 in the
south and 19 along the quays. Fourteen market sites, two bell towers,
a lighthouse and six sailing boats share the district with 126 houses.
The camera flies in over the harbour, passes the east gate and climbs
above the southern terraces.

The town is static scenery in the opt-in live castle client. The houses
have no playable interiors, colliders or damage state. The Jolt server
still owns the [castle, water and cargo](LIVE_DRIFT.md). The flyover keeps
those systems running, including the wall split initiated by S26 Ultra.
This test measures client rendering under a heavier scene load. Server
body count and network interest do not grow with the number of houses.

## Load test · 22 December 2026

| Device | Castle FPS | Full city FPS | Final FPS | Full city p95 | Final p95 |
|---|---:|---:|---:|---:|---:|
| Mac M5 Pro | 60.0 | 60.0 | 60.0 | 17.29 ms | 17.44 ms |
| Galaxy A16 | 46.1 | 39.9 | 46.5 | 43.64 ms | 32.67 ms |
| Galaxy S26 Ultra | 113.9 | 114.1 | 116.4 | 12.78 ms | 9.80 ms |

On the A16, median FPS rose 16.5% over the full city. The median visible
draw count fell from 802 to 628 and the primitive count fell from
564,311 to 337,350. Across the three A16 runs the count of frames over
50 ms fell from 54 to 5. The slowest frame dropped from 78.45 to
58.52 ms. The A16 still falls short of a steady 60 FPS.

Each mode ran three times without capture. The table gives medians of
the 13-second runs. Frame intervals come from completed draws. Within
each run the p95 uses nearest rank. The runs exclude startup. They do
not measure sustained thermal performance. The Mac hosted the server
and ran Godot 4.8 on Metal with a 60 FPS cap. The phones used Godot 4.7.1
on Vulkan over USB and kept the [stage 10.3 graphics settings](LIVE_GRAPHICS.md).

| Mode | Work |
|---|---|
| `bare` | Same camera and server actions with the original scenery. |
| `full` | One full-detail instance per house plus the shared street mesh. |
| `auto` | The same sites. Low batches houses and castle tiles. High keeps full geometry. |

In a separate trial we grouped houses on all devices with near detail
out to 105 m on high. The S26 Ultra median fell from 114.1 to 108.1 FPS
despite fewer draw calls. Run order and heat can affect these short
samples, so they cannot establish the cause. The final high profile
keeps all trim and lets Godot cull each house independently. Its full
and final columns repeat the same rendering policy. The archive keeps
the three earlier samples under `initial/` outside the final medians.

The first full run preceded a vegetation exclusion around the west quay.
The house layout stayed the same. The controls ran before the final
samples. All runs used the same camera path and input schedule. The server can receive a hit on
slightly different ticks. Compare hashes within a session. The site
signature covers the house positions, orientations and model choices.
It is independent of the physics checksum.

All three clients acknowledged the same 261 snapshots within each run.
The film pairs 428 Mac, 180 A16 and 264 S26 Ultra viewport images by arrival
time on the Mac. At 30 Hz the spread between panels had a median of
6 ticks, p95 of 9 and maximum of 12. This includes capture and USB transfer.
The last shared checksum was `1e428fcf`. The 2.5× crops follow the same
part of each view. Video frame counts are separate from the timing runs.

## Rendering

The generator samples nine terrain heights per inland lot and skips
steep or protected ground. It reserves sites before the first vegetation
pass. Streets, stairs, retaining walls and quay structures share one
static mesh. Twelve [merchant house designs](../demo/tools/town_art.gd)
each have a near and a distant mesh. Distant buildings retain the roof
outline and window openings with simpler trim. On low, distant houses skip
shadow casting. The client updates the two MultiMesh counts for each
design after four metres of camera movement. Near detail extends to
43 m. The 24 batches and shared street mesh replace 127 render nodes.

On low, [the client](../demo/tools/castle_models.gd) combines restored
castle tiles once per moving member, grouping triangle surfaces by
material and vertex format. The original tile bounds still drive picking.
Bodies that might split never share a merged mesh. The client does this
before joining the session. In the A16 recording this combined 111
surfaces into 18 in 192.2 ms. It leaves server collision geometry alone.

## Play and reproduce from rust/

Use the [live setup](LIVE_DRIFT.md#play-and-reproduce-from-rust) with
a fresh world directory and the same district fixture. Run `play-drift`
and add `--town=auto` to each client's game arguments. For manual Android
play add `--town auto` to the export command and omit `--auto-cut`.
Once two players have joined, press Space or tap to start. Drag the top
bar or use Left and Right to select a viewpoint. The server clock keeps
running. Tab or **View cellar** switches to the interior.

For the comparison, set up both devices, ports and extensions as in
stage 10.2. The commands below assume a fresh `$out` with the fixture,
an unlocked pair of test phones and the two ADB serials in `A16` and
`S26`. Use the same cleanup steps as stage 10.2 afterwards.

```sh
run_town() {
    local mode="$1" run="$2"
    shift 2
    for peer in A16 S26; do
        python3 scripts/physics/android_client.py "$out/restart.visual.json" "$out/$run-$peer.apk" \
            --godot "$GODOT_ANDROID" --town "$mode" --trio --peer "$peer" --auto-cut "$@" || return 1
    done
    adb -s "$A16" install -r "$out/$run-A16.apk" || return 1
    adb -s "$S26" install -r "$out/$run-S26.apk" || return 1
    python3 scripts/physics/measure_frames.py "$out" "$out/$run" \
        --device "$A16" --ultra "$S26" --variant drift --town "$mode" "$@"
}
for mode in bare full auto; do
    for index in 1 2 3; do run_town "$mode" "$mode$index" || break 2; done
done
run_town auto session --record
python3 scripts/physics/graphics_movie.py "$out" "$out/town.mp4" --town
```

The layout and archived run checks also work without phones.

```sh
godot --headless --path demo --script res://tools/town_check.gd
python3 -m unittest discover -s scripts/tests -p test_town_session.py
```
