# Fixed-step destruction publication · stage 9.1a

Inspect the [results](benchmarks/publication-91a/results.json) or
[34 traces](benchmarks/publication-91a/traces.zip).

**A separate deadline for each of the four direct hits reproduced all
40 group activations across ten runs.** Each group matched on commit tick,
ordered members, source IDs, sample counts and fragment counts. Later
contacts and spire trajectories still varied. The schedule belongs to
the replay tool. Ordinary play keeps its existing asynchronous behavior.
The public release remains on hold.

## What changed

The [district](../demo/fortress/district.gd) still prepares hidden tiles
and colliders on the normal path. An optional [publication clock](../demo/fortress/publication_clock.gd)
records the request, first readiness of the surviving plan and actual
commit tick. Early work waits with the old colliders active. At the physics
boundary the district still validates ground, source, reservations and
contact preview before it swaps the entire group and notifies observers.

- **As ready** records the existing behavior.
- **Uniform delay** assigns the same lag to each structural input. A
  connected group takes the latest requested deadline. One district can
  publish one group per tick. The next slot follows the previous commit.
  Input order takes precedence over which worker finished first.
- **Per impact** assigns offsets only to the initial four direct hits.
  The fifth stone hits a moving member. Secondary cuts have no imposed
  wait. A later stroke on a previously targeted actor cannot inherit
  the abandoned target.

Just before a deadline the diagnostic can spend an extra 8 ms per
process frame advancing hidden preparations. It never advances the
physics clock to manufacture a successful result. This is a soft budget.
A single synchronous operation can overrun it. The largest observed
slice took 27.514 ms on A16 with a uniform 12-tick delay. A missed slot
leaves the old generation intact until the new one can publish. The
report records the actual tick and fails the check. It never backdates
a late commit.

## Recorded runs on 22 December 2026

The [9.1 fixture](PHYSICS_REPLAY.md) runs its own local Jolt simulation
on each device. Both use a 60 Hz simulation, low profile and 1280 × 720
capture. Mac ran Godot 4.8 with Metal, Galaxy A16 ran Godot 4.7.1 with
Vulkan. The native revision was `220a0ac1b`. Rust voxel worker counts
were one and four. The Jolt thread configuration stayed unchanged.
The timing variants ran sequentially. USB frame capture affects wall
time, so these results do not establish uncaptured FPS.

The table gives physics commit ticks for the four filmed runs per
mode. Inputs reached the district at ticks 100, 171, 239 and 290.
The rockfall callback labels the preceding sampled frame. For example,
the first hit at frame 99 starts a request on physics tick 100.

| Direct group | As ready | Uniform 12 | Uniform 24 | Per impact | Per-impact lag |
|---|---:|---:|---:|---:|---:|
| NorthWall1 | 103–105 | 112 | 124 | 108 | 8 ticks |
| Beacon | 176–182 | 183 | 195 | 185 | 14 ticks |
| NorthFoot0 | 250–268 | 251–254 | 263 | 273 | 34 ticks |
| Raven | 296–305 | 302 | 314–317 | 312 | 22 ticks |

The 16 films include two platforms and two worker counts per mode.
With 12 ticks, six of 48 groups were late. At 24 ticks, three of 51
were late. All nine misses occurred on Android. The foundation improved
at 24 ticks but another ready group occupied the district before Raven.
On A16 the tower entered at 317 in both runs. Inspect the complete
sequence in each trace's `publications` array.

The per-impact offsets were chosen after those trials. They allow about
133, 233, 567 and 367 ms of simulation time for the four groups. All
four filmed runs and six additional headless Mac runs met the same four
deadlines with zero extra preparation slices. This trades input latency
for repeatable timing in this fixture. It would be a poor default for
a player's first stroke.

The other twelve headless Mac runs exercised normal timing and the
uniform 24-tick policy three times per worker count. All 34 traces have
the same initial four contact records. The overall report still exits
nonzero. Alongside the uniform misses, three runs failed the unchanged
one-metre endpoint test. They ended at 0.393 m (Mac film, as ready),
0.826 m (headless, as ready) and 0.988 m (headless, per impact).
The ten per-impact runs produced different spire traces. Matching the
direct commits cannot guarantee deterministic secondary collisions.

## Reproduce from rust/

Use the [9.1 setup](PHYSICS_REPLAY.md#reproduce-from-rust) with fresh
binaries and the new probe APK. Use the same caller and APK revision.
The following commands show a run with four workers. Use a fresh output
path for each run. Keep failed traces for analysis.

```sh
python3 scripts/physics/rockfall.py "$out/Mac-0-4" --film --workers 4
python3 scripts/physics/rockfall.py "$out/Mac-12-4" --film --workers 4 --delay 12
python3 scripts/physics/rockfall.py "$out/Mac-24-4" --film --workers 4 --delay 24
python3 scripts/physics/rockfall.py "$out/Mac-plan-4" --film --workers 4 --offsets 8 14 34 22
```

Repeat with one worker. For Android, change the name prefix to `A16`,
append `--device "$ANDROID_SERIAL"` and stop the test APK before each
launch. Use the 9.1 cleanup steps. For the movie, preserve the sixteen
folder names above, including the worker suffix, then run
`python3 scripts/physics/publication_movie.py "$out" "$out/comparison.mp4"`.

To repeat the analysis without a phone, extract the trace archive into
an empty directory. The report writes the evidence before returning
failure for missed slots or motion thresholds.

```sh
work=$(mktemp -d)
unzip -q docs/benchmarks/publication-91a/traces.zip -d "$work"
python3 scripts/physics/publication_report.py "$work"/* --out "$work/results.json"
```

Run `demo/tools/handoff_check.gd` under Godot with `--fixed-fps 60`
and `-- --workers=1` or `-- --workers=4`. It checks exclusive ownership
across a delayed tower swap, a repaired input, a deliberately missed
target, cancellation and independent roots. It also checks that a stale
deadline cannot schedule a later cut.
