# Deep Shift · Frame presentation during a first-person walk

Galaxy A16 showed **43.00 fps** on its 90 Hz display. Most frames
lasted two refreshes. The 33.34 ms p95 describes the slower end of
the distribution. In the [activation test](../mine-activation/README.md)
we measured the time between accelerated physics batches. This test
uses operating-system presentation timestamps and the live player.

## Results

[Presentation measurements](pacing.csv) cover the middle 6.8 seconds
of each eight-second walk. GPU times are medians for the main viewport.

| Device | Display | Full scale | Half scale | GPU at full → half | Interval p95 at full → half |
| --- | ---: | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 120 Hz | 120.00 fps | 120.00 fps | 1.52 → 0.88 ms | 8.33 → 8.33 ms |
| Galaxy A16 | 90 Hz | 43.00 fps | 59.70 fps | 21.36 → 13.72 ms | 33.34 → 22.29 ms |
| Galaxy S26 Ultra | 120 Hz | 119.26 fps | 119.71 fps | 5.54 → 3.33 ms | 8.33 → 8.33 ms |

The lab renders a 1280 × 720 game viewport. The label `native` in the
tables means full 3D scale in that viewport. The half-scale control
renders 3D at 640 × 360, with one quarter as many pixels. It retains
the same output dimensions, simulation, lamps, shadows and controls.
The game defaults remain unchanged.

On A16, 256 of 291 intervals at full scale lasted two refreshes,
31 lasted three and four lasted one. At half scale 200 of 406 intervals
lasted one refresh and 206 lasted two. Even near 60 fps, the 90 Hz
display alternated short and long intervals. The full-scale repeat
reached 43.01 fps. With Perfetto disabled and SurfaceFlinger polling
retained, the two scales reached 43.44 and 59.75 fps. One half-scale
interval in that control lasted 44.45 ms.

[Controller samples](route.csv) cover the entire walk. On A16 the
five updates loading chunks peaked at 6.21 ms in the full-scale run.
The remaining 475 updates peaked at 16.35 ms and include work staged
ahead of a crossing. With the player standing still, the scene already
ran at 42.63 fps. The resolution control and the similar idle rate point
to GPU load as the main limit in this scene. The data cannot isolate a
specific shader, shadow pass or bandwidth limit.

## VSync and GPU waits

| A16 control | VSync readback | Presented fps | Median buffer ready to presentation |
| --- | --- | ---: | ---: |
| Full scale | Enabled | 43.00 | 19.97 ms |
| Request VSync off | Enabled | 43.08 | 19.79 ms |
| Half scale | Enabled | 59.70 | 13.97 ms |
| Separate APK without Swappy | Enabled | 43.38 | 43.41 ms |
| Same APK, request VSync off | Enabled | 43.37 | 44.97 ms |

Godot read back enabled after the off request on both phones. This
leaves the effect of genuinely unsynchronized presentation on Android
unresolved. Mac read back disabled and still presented about 120 fps.
The median Mac drawable acquisition took 7.58 ms with VSync enabled
and 7.55 ms after the off request. That call includes waiting for an
available drawable. It cannot identify GPU work by itself.

[Perfetto slices](waits.csv) from the A16 game process distinguish
several overlapping intervals. At full scale, Swappy spent a median
17.11 ms inside its present call, including 15.26 ms in nested
`waitUntil` calls per present. A separate thread waited for GPU
completion for a median 15.89 ms. At half scale these three medians
were 13.82, 12.73 and 9.17 ms. Adding these durations would count
overlapping work twice. They do not measure main-thread GPU stalls.

With Swappy disabled at export, the median Vulkan `QueuePresentKHR`
slice rose from 1.37 to 17.58 ms. Presentation throughput changed little
and ready buffers waited longer. Keep Swappy enabled. The buffer delay
omits input handling, rendering before readiness and physical scanout.

## Method and checks

- The [walk](../../rust/demo/tools/present_lab.gd) opens two gates and
  the reservoir before the trial. It uses the playable controller,
  physics at 60 Hz, water at 30 Hz, streaming, the headlamp and saves
  in an isolated profile. No fixed FPS argument or frame cap is active.
  The player stands for three simulated seconds, walks past the roof
  supports, sidesteps two carts and finishes at 46.219 m along the rails.
  The [report](../../rust/scripts/physics/present_report.py) checks all
  660 controller samples, including millimetre positions, chunk masks,
  world ticks and the final world digest, across devices and captures.
- Idle statistics use the middle 1.5 seconds of the last two seconds
  standing still. Walking statistics omit 0.6 seconds at each end for
  asynchronous collection. FPS is the reciprocal of the mean interval
  between distinct presentation times. Percentiles use nearest ranks.
  Refresh counts round intervals to the nearest display period.
- Android uses the game's own SurfaceView layer. The [collector](../../rust/scripts/physics/present_lab.py)
  polls SurfaceFlinger approximately every 550 ms and checks that the
  histories overlap. It removes duplicates, zeroes and pending fences,
  then maps actual presentation times to the game clock using Java
  `System.nanoTime`. The [Android frame tracker](https://android.googlesource.com/platform/frameworks/native/+/refs/heads/main/services/surfaceflinger/FrameTracker.cpp)
  defines the desired, actual and ready columns. FrameTimeline alone
  lacked the game's SurfaceView rows on A16.
- Android GPU and pacing analysis uses the game process's graphics
  slices from a [Perfetto trace](../../rust/scripts/physics/present.pbtxt)
  and an elapsed-realtime clock anchor. The A16 trace covers the
  measurement window. The report excludes S26 trace slices because
  some recordings lost the start of the walk. Its presentation and
  viewport samples are complete. A disconnected S26 repeat was rerun.
- A [test-only Metal extension](../../rust/scripts/physics/present_metal.m)
  wraps drawable acquisition in the disposable Mac process, records
  [presentedTime](https://developer.apple.com/documentation/metal/mtldrawable/presentedtime)
  and restores the original method at shutdown. It aligns the two
  clocks through a wall-time anchor. Godot's [viewport timer](https://docs.godotengine.org/en/stable/classes/class_renderingserver.html#class-renderingserver-method-viewport-get-measured-render-time-gpu)
  reports GPU duration. The callback stream and the display stream
  use the same time window without assuming a one-to-one frame match.
- Each device ran full scale, requested VSync off, half scale and
  full scale again in fresh processes. These short trials do not
  measure sustained thermal behaviour. The comparison video uses
  separate captures every third physics tick and half-speed playback.
  It shows the matched route and image quality. Its labels come from
  uncaptured runs.

## Reproduce

From `rust/`, follow the [build and device setup](../rd01-support/README.md#reproduce).
Use Godot 4.8 and Clang on Mac, the Godot 4.7.1 Android exporter,
ADB, Perfetto trace processor with `-Q` support, Pillow and FFmpeg.
The standard APK and the no-Swappy APK use the same disposable package.
Only install them on authorized test devices. Keep all raw output
private, including system traces, which can contain unrelated process names.

```bash
set -e
out=$(mktemp -d)
lab=scripts/physics/present_lab.py
python3 -m unittest discover -s scripts/tests -p test_present_lab.py
python3 "$lab" "$out/game.apk" --export --godot "$GODOT_ANDROID"
python3 "$lab" "$out/raw.apk" --export --godot "$GODOT_ANDROID" --without-swappy
python3 "$lab" "$out/MacTiming"
for mode in native half; do
    python3 "$lab" "$out/Mac" --film --trial "$mode"
done
measure_phone() (
    local label="$1" device="$2" apk="$3" pkg=org.rivenfjord.pacing
    test -z "$(adb -s "$device" shell pm path "$pkg")"
    adb -s "$device" install --no-streaming "$apk"
    trap 'adb -s "$device" uninstall "$pkg"' EXIT
    adb -s "$device" reverse --no-rebind tcp:42910 tcp:42910
    trap 'adb -s "$device" reverse --remove tcp:42910
          adb -s "$device" uninstall "$pkg"' EXIT
    if test "$label" = A16Raw; then
        for mode in native off; do
            RV_PERFETTO=1 python3 "$lab" "$out/A16Raw" --device "$device" --trial "$mode"
        done
    else
        RV_PERFETTO=1 python3 "$lab" "$out/${label}Timing" --device "$device"
        for mode in native half; do
            python3 "$lab" "$out/$label" --device "$device" --trial "$mode" --film
            if test "$label" = A16; then
                RV_PERFETTO=0 python3 "$lab" "$out/A16Clean" --device "$device" --trial "$mode"
            fi
        done
    fi
)
measure_phone A16 "$A16_DEVICE" "$out/game.apk"
measure_phone S26 "$S26_DEVICE" "$out/game.apk"
measure_phone A16Raw "$A16_DEVICE" "$out/raw.apk"
python3 scripts/physics/present_report.py "$out" --tool "$TRACE_PROCESSOR" --save "$out/tables" --movie "$out/comparison.mp4"
```
