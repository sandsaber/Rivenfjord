# D3 · Predicting the next mine chunks

[Deep Shift in Rust](../../rust/riven-host/README.md#deep-shift) now prepares
the next pair of chunks while the observer moves. The most expensive
travel updates got shorter on all three devices. Redraw intervals barely
changed. The synchronous path remains available as `mine-sync`.

## Cost of travel

| Device | Update p95, sync → prefetch | Sum over 94 updates | Redraw p95 over the full route |
| --- | ---: | ---: | ---: |
| Mac M5 Pro, Metal | 0.52 → 0.23 ms | 5.87 → 6.34 ms | 17.13 → 17.40 ms |
| Galaxy A16, Vulkan | 2.47 → 1.18 ms | 30.40 → 28.36 ms | 17.17 → 17.21 ms |
| Galaxy S26 Ultra, Vulkan | 1.54 → 0.41 ms | 18.62 → 11.85 ms | 16.72 → 16.73 ms |

Each entry averages [two passes](runs.csv) in opposite orders. For
each pass take the 90th smallest of [94 updates](travel.csv) from
frames 131–224. This includes all 14 band crossings, the reversals
and the frames spent preparing buffers between crossings. The interval
starts before the observer moves and ends after the host updates wgpu
buffers. It excludes drawing, worker CPU time and GPU completion.
On Mac the main thread spent more time in total despite shorter peaks.

Each pass used a 1.5 s warmup, a 60 Hz target and a 1280 × 720 render
texture presented in a window. The redraw p95 is the 247th of 260
sorted intervals after the first ten draws. On A16, six intervals
over 18 ms fell to three across 520 intervals per mode. S26 Ultra
went from zero to one. Two short passes cannot establish an FPS gain.
The recorded runs include readback and use a separate fixed clock.

Peak live vertex buffer size rose from 1,301,040 to 1,783,680 bytes
including staged buffers (+37.1%). This excludes CPU meshes, driver
allocations and retired buffers. Each timed route submitted 34 jobs
and reused 26 prepared meshes, collision sets and GPU buffers. On-demand
builds fell from 55 to 29 including restart. The other eight jobs include
one rejected neighbour, unused predictions and work left at restart.
The route includes extra turns, so compare against the synchronous run
here rather than the shorter [D2 route](../d2-stream/README.md).

## Publication and recovery

The [host](../../rust/riven-host/src/stream.rs) predicts one band from
the last direction of travel. The existing [mine worker](../../rust/voxel-core/src/destruction/mine.rs)
fills padded cells and meshes one page at a time. The host drains
results even on reversal, builds collision rectangles and keeps at most
two candidates. The [renderer](../../rust/riven-host/src/gpu.rs) stages
at most one extra upload on a frame without mandatory replacements.

A candidate cannot be drawn, queried or edited until its page enters
the active set. The host validates the ticket just before publishing
the mesh and collider. The renderer reuses only a buffer with that
same ticket. A miss or a stale result triggers synchronous construction.
The budget limits speculative work only. Cuts, checkpoint writes and
fallback builds can still block a frame.

1. The observer retreats while the inspection camera watches the wall.
   At frame 20 the cut at Z = 31 changes only the padding of absent
   chunk 4. The host rejects that prepared chunk but accepts chunk 5.
2. Further cuts open the rail and side crossings. Repeating the wide
   cut at frame 79 changes no geometry. The observer reverses twice
   before reaching the far end, then returns to the rail.
3. At frame 240 a new capture process reopens tick 45 with empty caches.
   The timing run reloads in process. Both cut again at frame 255.

The [checker](../../rust/scripts/physics/prefetch_report.py) matched
810 pairs of JPEG files byte for byte within each device. It also
compared a per-frame CRC32 of all active cells, collision rectangles
and vertex inputs. All 60 state checks matched the [D2 Godot and Jolt
reference](../d2-stream/control.json), including the miner and cart
sweeps. Both save slots matched across all runs. The Mac recording used
a visible Metal window. The optional offscreen mode now hides its window.

## Reproduce

From `rust/`, follow the [build prerequisites](../../rust/riven-host/README.md).
Use an unlocked Mac and two unlocked test phones with the host package
absent. Set `A16` and `S26` to their adb selectors. Run with Bash.

```bash
OUT="$(mktemp -d)"
cd riven-host
cargo test --locked --release
cargo build --locked --release
for mode in sync-time ahead-time sync sync-resume ahead ahead-resume; do
    target/release/riven-host "$mode" "$OUT/Mac"
done
for mode in ahead-time sync-time; do
    target/release/riven-host "$mode" "$OUT/reverse/Mac"
done
bash android.sh
for label in A16 S26; do
    bash capture_android.sh "$OUT/$label" "${!label}" prefetch
    bash capture_android.sh "$OUT/reverse/$label" "${!label}" prefetch-reverse
done
cd ..
python3 scripts/physics/prefetch_report.py "$OUT" --save "$OUT/report" --movie "$OUT/three-devices.mp4"
```

The measured Mac run used the D2 Godot seed in both Mac folders.
Without `seed.0` the host generates the same world as the phones.
The checker requires identical final save slots and a stale candidate
at frame 20. A run that misses the race cannot establish that check.
The Rust test waits for both candidates to exercise it deterministically.
Omit `--movie` to skip Pillow and FFmpeg. Keep captures local.
