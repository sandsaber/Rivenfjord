# Galaxy A16 frame time and asynchronous Jolt saves · stage 8.7

Inspect the [per-run measurements](benchmarks/frames-87.json).
The top row uses the stage 8.6 server and original rendering. The bottom
row uses the new writer and mobile rendering. Mac is on the left and
Galaxy A16 on the right. The footer summarizes separate runs without
video capture.

## Results on 22 December 2026

Three runs per build used the same furnished castle, 60 members, 25
initial hosts, three changes of ownership and 28 final hosts. Both
Godot clients acknowledged all 261 snapshots in every run. The server
ran on an M5 Pro at 60 Hz. The Mac used Godot 4.8, Metal, high quality,
1280 × 720 and a 60 FPS cap. The phone used Godot 4.7.1, Vulkan on
Mali-G68, low quality, a 1560 × 720 viewport and 0.75 3D scale. The
connection used ADB reverse over USB.

Values are medians of three runs unless marked worst. The
[probe](../demo/tools/castle_frames.gd) times intervals between
`frame_post_draw` callbacks from the first accepted snapshot to the
last. It measures engine frame delivery, excluding startup and display
scanout. FPS is the interval count divided by elapsed time. Each
percentile uses nearest rank within a run.

| Measurement | Before | After |
|---|---:|---:|
| A16 FPS | 39.4 | 45.7 |
| A16 frames over 25 ms | 28.0% | 12.2% |
| A16 frames over 33.34 ms | 17.3% | 3.9% |
| A16 frames over 50 ms, total across runs | 10 | 4 |
| A16 p95 / p99 interval, ms | 34.17 / 44.54 | 33.13 / 44.32 |
| A16 worst interval, ms | 78.22 | 64.07 |
| Mac FPS | 60.0 | 60.0 |
| Mac worst interval, ms | 18.42 | 22.88 |
| A16 longest interval between accepted updates, ms | 202.75 | 91.60 |
| Mac longest interval between accepted updates, ms | 183.53 | 67.98 |
| Server time on the simulation thread for ten saves, ms | 1,275.56 | 50.08 |
| Wall time for 13 seconds of simulation, ms | 14,276 | 13,051 |

Long frames remain on Android. The p99 interval barely changed and
the A16 still misses the 60 FPS goal. The Mac kept its frame rate but
its slowest frame increased. Redrawing a held pose can sustain FPS
while the server pauses, so the snapshot interval matters separately.

The phone started each collapse. The Mac sent hits on the wall,
gallery and spire at client ticks 60, 216 and 330. Receipt at the
server varied by up to one tick. Each pair agreed throughout its own
run. The trajectories can differ between runs. Reference runs came
before the final candidate runs, with two intermediate shadow trials
between reference runs. This sample does not control thermal drift
or measure first motion after a local voxel edit.

## Rendering

In a fixed A16 view the original two cascades at 100 m took 614 shadow
draw calls. Reducing the 3D scale
from 0.75 to 0.5 changed the median interval from 22.87 to 22.21 ms. Turning shadows off
lowered p95 from 34.14 to 22.71 ms. Restoring the original settings
gave 33.75 ms. The diagnostic uses short 1.7-second windows.

Android low and medium now render one 1024² 16-bit directional shadow
map with hard filtering out to 42 m. This reduces distant shadows and
sharpens the edges of nearby shadows. The sea retains its ripple shader
with a coarser displacement grid, 96 subdivisions across 768 m. The
plane still reaches past the 342 m fog boundary even at the edge of a
32 m snap. Median shadow draw calls fell from 603 to 86. Median visible
primitive count fell from 329,575 to 282,416. Android high and desktop
keep the previous settings. Only Android low was timed.

## Saving and recovery

[F2](../../research/f2-castle/README.md) adds an initial state and command
journal to new persistent castle sessions. The sizes and timings below
describe the original 8.7 writer.

The [world store](../voxel-jolt/src/bin/castle_server/world.rs) prepares
two independent static files before listening. Each stores the exact
district art and bounded terrain collision geometry. The two alternating
dynamic files retain their own ownership maps, body and member
generations, velocities, damage and contact history. A typical dynamic
write shrank from 29,392,058 to 165,961 bytes. Total storage still
includes two static files of about 28 MiB each. Time to write those
files is outside the simulated run.

One background thread serializes, checksums, syncs and atomically
publishes an owned snapshot. Jolt handles stay on the owner thread.
At most one save is outstanding. A busy writer skips a periodic request
and logs it. First-tick, ownership and final saves wait for durable
completion. The server publishes a changed group only after that wait.
Errors propagate to the live session. It drains the writer on exit.

No saves were skipped in the measured runs. Median simulation-thread
cost was 0.05 ms for a periodic save and 10.19 ms for a required save.
The longest required save cost 12.19 ms. The old synchronous write took
127.24 ms at the median. These numbers include both the layout change
and moving work off the simulation thread.

Existing [8.6 worlds](CASTLE_RECOVERY.md) load directly and migrate on
subsequent commits. Each static file belongs with its matching slot.
Keep the directory together. Recovery checks both static and dynamic
data, and moves a rejected slot aside before repairing its static file
so a second crash cannot resurrect that slot. Changing the live terrain
after preparation aborts the save. This optimization assumes immutable
castle terrain and art during play. Standalone full checkpoints still
support terrain changes.

## Reproduce from rust/

Use the [live prerequisites](CASTLE_EDITS.md#reproduce-from-rust) and
[Android environment](CASTLE_NETWORK.md#reproduce-from-rust). Build the
8.6 binary from revision `5c5d4aa11` in a separate checkout and set
`SERVER_86` to its absolute path. Run Bash with an unlocked test device,
the test package absent and free ports 42821–42823.

```sh
out=$(mktemp -d)
tar -xf docs/benchmarks/live-castle/castle.tar.xz -C "$out"
cargo build --locked --release --manifest-path voxel-jolt/Cargo.toml --bin castle_server
cargo test --locked --release --manifest-path voxel-jolt/Cargo.toml
python3 scripts/physics/check_world.py "$out"
for variant in before after; do
    for kind in play film; do
        flags=()
        if [ "$kind" = film ]; then flags+=(--record); fi
        python3 scripts/physics/android_client.py "$out/restart.visual.json" "$out/$variant-$kind.apk" \
            --godot "$GODOT_ANDROID" --frame-probe "$variant" --edit --auto-cut "${flags[@]}"
    done
done
(
    set -e
    adb install "$out/before-play.apk"
    ports=()
    cleanup() {
        for port in "${ports[@]}"; do adb reverse --remove "tcp:$port"; done
        adb uninstall org.rivenfjord.castle.live82
    }
    trap cleanup EXIT
    for port in 42821 42822; do
        adb reverse --no-rebind "tcp:$port" "tcp:$port"
        ports+=("$port")
    done
    for variant in before after; do
        server=voxel-jolt/target/release/castle_server
        if [ "$variant" = before ]; then server="$SERVER_86"; fi
        run=(python3 scripts/physics/measure_frames.py "$out" --device "$ANDROID_SERIAL"
             --variant "$variant" --server "$server")
        adb install -r "$out/$variant-play.apk"
        for i in 1 2 3; do "${run[@]}" "$out/$variant$i"; done
        adb install -r "$out/$variant-film.apk"
        "${run[@]}" "$out/$variant-film" --record
    done
)
python3 scripts/physics/compare_frames.py "$out"/{before,after}{1..3} \
    --report "$out/report.json" --films "$out/before-film" "$out/after-film" --movie "$out/comparison.mp4"
```

Use `--frame-probe scan` on the APK and `--variant scan` in the
measurement runner for the fixed-view diagnostic. Inspect `CASTLE SCAN`
lines in the A16 log.

The recording samples actual JPEGs by arrival time relative to the
first Mac image of each run. The faster row holds its last image until
the slower row ends. Max gap in the image is the longest observed
interval between accepted updates during that capture. Phone readback
and JPEG compression limited the recordings to 12.3 and 12.8 FPS and
produced a 223 ms gap in the second take. The table and footer exclude
both recordings.
