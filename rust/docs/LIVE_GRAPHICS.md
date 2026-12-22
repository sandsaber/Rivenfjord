# Stage 10.3 · Mobile graphics in the live castle

[Inspect the six timing runs and the recorded session](benchmarks/graphics-103/runs.zip).

## Profiles

The [quality selector](../demo/quality.gd) recognizes the tested Galaxy
S26 Ultra by both model (SM-S948B) and adapter (Adreno 840). It selects
high in the live castle and the offline demo. The [live client](../demo/tools/castle_client.gd)
previously forced low on every Android device. It keeps low as the fallback
on other Android hardware. Explicit `--profile=low`, `medium` or `high`
takes precedence. Player names have no effect on quality.

| Setting | Mac M5 Pro | Galaxy A16 | Galaxy S26 Ultra |
|---|---:|---:|---:|
| Profile | High | Low | High |
| Viewport | 1280 × 720 | 1560 × 720 | 2340 × 1080 |
| 3D scale | 1 | 0.75 | 1 |
| Screen-space AA | FXAA | Off | FXAA |
| Directional shadows | 2 cascades, 100 m | 1 map, 42 m | 2 cascades, 100 m |
| Terrain levels | 5 | 4 | 5 |
| Flora setting | 100% | 35% | 100% |

Both phones previously used a 1560 × 720 viewport and 0.75 scale. The
high Android viewport expands a 1920 × 1080 base to the phone's aspect
ratio. The S26 Ultra now renders four times as many 3D pixels as it did
at 1170 × 540. The A16 keeps its previous resolution and shading.

### Rendering the cellar

Once the low Android camera reaches the cellar, the client shortens
the far plane from 600 m to 19 m. It hides the sea, vegetation, exterior
fortress and its detached models. Three local masonry boxes close the
exposed edges of the cutaway. The camera returns to its original far
plane on exit. Network updates and poses continue while the exterior
is hidden. The room keeps its own shadows. Occlusion from the exterior
can differ on low. Physics, water and player commands are unchanged.

## Measurements on 22 December 2026

Medians of three runs per setting. Each FPS value comes from a complete
13-second sequence. Frame times use nearest rank within each run.

| Device | Baseline FPS | New FPS | Baseline p95 | New p95 |
|---|---:|---:|---:|---:|
| Mac | 60.0 | 60.0 | 16.99 ms | 17.02 ms |
| Galaxy A16 | 44.9 | 51.2 | 33.30 ms | 23.13 ms |
| Galaxy S26 Ultra | 118.7 | 118.0 | 8.73 ms | 8.65 ms |

The A16 gained 14.0% across the sequence. The median share of frames over
25 ms fell from 15.36% to 3.59%. The exterior remains the slower view.
In the cellar, median visible draws fell from 315 to 74 and shadow draws
from 410 to 70. The control reached 42.5 FPS there. The median of the three
optimized runs was 54.3 FPS.

The three new A16 runs averaged 51.2, 52.0 and 43.3 FPS. The third
fell to 35.2 FPS outside and 47.1 in the cellar. The A16 still misses
60 FPS. One frame during the castle phase took 61.73 ms, up from a
baseline maximum of 38.06 ms. The longest frames across all three runs
on Mac and S26 Ultra were 19.12 and 17.65 ms respectively. The S26
Ultra median p99 interval increased from 13.02 to 14.87 ms.

The [timing probe](../demo/tools/castle_frames.gd) measures completed
draw intervals between the first and last accepted snapshots. The Mac
ran Godot 4.8 on Metal with a 60 FPS cap. The phones ran Godot 4.7.1 on
Vulkan with display synchronization. The 60 Hz Jolt server used the
[stage 10.2 scene](LIVE_DRIFT.md) and sent snapshots at 20 Hz. Players
issued the same scripted actions. Command arrival can vary by several
ticks between runs. Compare checksums within a run.

The first two controls used the stage 10.2 Android APKs. The third used
the new probe with the original settings forced on both phones. Only
this control reports the separate castle and cellar phases. The castle
phase includes the camera transition. The cellar phase starts at the
first draw with a server tick of at least 252. The final candidate ran
three times. These short runs exclude startup and do not control thermal
drift or measure sustained play.

All three clients acknowledged all 261 snapshots within each of the
six timing runs and the recording. The film pairs 428 Mac, 195 A16 and
318 S26 Ultra images by arrival time on the host. The median spread was
6 ticks, including JPEG encoding and USB transfer. The final state
checksum was `f2a6400f`. The 2.5× crops follow the same part of each
view. Performance figures come from the separate runs without capture.

## Reproduce from rust/

Use the [three-device setup](LIVE_DRIFT.md#play-and-reproduce-from-rust)
with the castle fixture unpacked into `$out`, an up-to-date desktop and
Android extension, two unlocked test devices and the listed USB ports.
Use a fresh output directory and test devices without the drift package.
The following commands use the current build for all three controls.
The movie tool needs Pillow, FFmpeg and the fonts listed in the setup.

```sh
build_graphics_pair() {
    local build="$1"
    shift
    for peer in A16 S26; do
        python3 scripts/physics/android_client.py "$out/restart.visual.json" "$out/$build-$peer.apk" \
            --godot "$GODOT_ANDROID" --drift --trio --peer "$peer" --auto-cut "$@" || return 1
    done
    adb -s "$A16" install -r "$out/$build-A16.apk" || return 1
    adb -s "$S26" install -r "$out/$build-S26.apk"
}
measure_graphics() {
    local run="$1"
    shift
    python3 scripts/physics/measure_frames.py "$out" "$out/$run" --device "$A16" \
        --ultra "$S26" --variant drift "$@"
}
build_graphics_pair control --profile low --reference-room
for run in before before2 before3; do measure_graphics "$run" || break; done
build_graphics_pair candidate
for run in after1 after2 after3; do measure_graphics "$run" || break; done
build_graphics_pair film --record
measure_graphics session --record
python3 scripts/physics/graphics_movie.py "$out" "$out/graphics.mp4"
```

Remove the USB mappings and test packages with the cleanup commands
in the setup. For an offline audit of the published measurements, run
`python3 -m unittest discover -s scripts/tests -p test_graphics_session.py`.
