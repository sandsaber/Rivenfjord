# Stage 7 · First motion while moving

[Trial data](benchmarks/motion-latency.json) · [Probe](../demo/tools/motion_latency.gd)

## What changed

On the furnished coast the first four frames after cutting RavenBase
were waiting for terrain collision. The worker needs an SDF snapshot
whose revision agrees with the active collider before it can detach
the foundation. The district used to request the extra collision
coverage when the edit entered the queue.

The district now uses the player's existing pick. Holding the same
foundation under the reticle for 100 ms requests one collision-only
viewer even during flight. Changing target or losing the pick clears
this request. It shares the three optional slots with the stationary
Android lookahead. Pending edits and debris keep independent coverage.
Aiming starts no bake and stores no SDF snapshot. The actual edit still
checks the terrain revision before publication and retries stale work.

The first version sometimes waited for both the bake and the mesh in
the input frame. Nine frame intervals exceeded 25 ms in twelve aimed
trials. The longest took 32.0 ms. Coordinated foundations now poll for
a mesh on the frame that started ground sampling. Later frames keep
the normal wait budget. Polling on every frame cost an extra step on
cuts without prior aim, so that variant was dropped.

## Measurements

Godot 4.8, Jolt, Apple M5 Pro, Metal, high profile, 1920 × 1080,
60 FPS cap, default display synchronization. Both projects used the
same release extension built at `e41451b89`. The reference used that
revision's demo and the same probe. Seed 731, layout 3, no template
warmup. The phone was unavailable. These figures apply to this desktop
route only.

Each process ran a fresh world and three district resets. Cold means the
first structural edit after world startup. The root reported a template
miss on every first cut and hits on all repeats. The camera flew for 60
frames before each cut and another 6.02 m over the 60 measured frames.
The aimed route kept the reticle on RavenBase throughout the approach.
The control aimed higher, turning to the base at the cut. Both call the
same scripted support cut at 23% of the foundation height. The test
does not include input device polling or display scanout.

Values are milliseconds from the cut request, median / worst across
three first cuts or nine repeats per build and route. Release is the
first publication callback on the edited foundation. Motion is the first
completed draw with a visible member's interpolated centre displaced
over 1 mm from its source. This checks model transforms, not pixels.
The raw traces also record the physical centre at frame end.

| Approach | Edit | Release before | Release after | Motion before | Motion after |
| --- | --- | ---: | ---: | ---: | ---: |
| Aimed | Cold | 183.1 / 183.3 | 133.0 / 133.3 | 209.4 / 215.5 | 161.2 / 166.0 |
| Aimed | Repeat | 183.4 / 184.3 | 133.9 / 150.1 | 207.3 / 216.1 | 161.3 / 182.3 |
| Turn at cut | Cold | 183.2 / 183.4 | 183.3 / 183.3 | 215.8 / 216.0 | 215.5 / 215.7 |
| Turn at cut | Repeat | 167.0 / 199.7 | 166.3 / 184.3 | 199.5 / 232.3 | 199.0 / 210.7 |

The aimed cold median fell by 48.2 ms (23%). The repeat median fell by
46.0 ms (22%). All twelve aimed cuts went from four draws waiting for
ground to zero. The controls still waited four draws. There is no
meaningful speedup for an immediate turn and cut.

The change moves some work earlier. The worst aimed approach interval
rose from 20.8 to 23.7 ms. The worst interval in the first second after
an aimed cut rose from 20.5 to 24.8 ms. The median of per-trial p95
intervals on repeat aimed cuts stayed at 16.9 ms. No interval in the
48 post-cut windows exceeded 25 ms. This small sample does not settle
the sustained frame target or the Galaxy A16 budget.

All 48 trials released 12 members and produced the same digest of the
sorted source IDs and encoded parent and fragment deltas. The probe
rejects an incomplete save, eviction, failed job, rejected handoff or
split activation tick. Solver poses may differ. The original voxel,
support and collision algorithms remain in place.

Seven Rust stress fixtures passed. Both physics engines passed the
ground and stale-collider checks, one-, six- and ten-support cuts,
viewer departure, seeded stress and atomic handoff with one and four
workers, tower interiors, assembly, load, staged derivatives, world
damage, checkpoint and mixed interaction checks. Jolt also passed the
fracture, impact, coverage, quality and two-process district checks.
The moving plinth produced identical sample and shape counts for
all 24 edits on both builds.

## Reproduce

From `rust/`, build the release extension into `demo/bin` as described
in the [demo instructions](../demo/README.md). Use a separate directory
for the reference and the matching library for the host. On macOS:

```sh
work=$(mktemp -d)
git archive e41451b89 demo | tar -xf - -C "$work"
cp -R demo/bin demo/.godot "$work/demo/"
cp demo/tools/motion_latency.gd "$work/demo/tools/"
for project in demo "$work/demo" "$work/demo" demo demo "$work/demo"; do
    godot --path "$project" --resolution 1920x1080 --max-fps 60 \
        --script res://tools/motion_latency.gd
done
```

Append `-- --snap` for the control. The recorded control runs used
three reference processes and three candidate processes in separate
batches. Check four `LATENCY` lines and a successful shutdown per run.
Compare the ledger and body count before comparing timings.

## Video

The video uses two additional real-time 1600 × 900 runs with framebuffer
readback. Their first movement times were 205 and 158 ms. The comparison
aligns the recorded timestamps at the cut and plays the interval from
50 ms before it to 400 ms after it at 1/20 speed. Between recorded frames
it holds the last completed draw. The soundscape and timing cues are
generated during playback. Use the independent 1080p trials above for
performance comparisons.

```sh
godot --path "$work/demo" --resolution 1600x900 --max-fps 60 \
    --script "$PWD/scripts/capture-latency.gd" -- "$work/before"
godot --path demo --resolution 1600x900 --max-fps 60 \
    --script "$PWD/scripts/capture-latency.gd" -- "$work/after"
godot --path demo --resolution 1600x900 --fixed-fps 60 \
    --write-movie "$work/comparison.avi" --script "$PWD/scripts/compare-latency.gd" \
    -- "$work/before" "$work/after" "$work/frames" > "$work/comparison.log" 2>&1
bash scripts/encode-castle.sh "$work/frames" "$work/comparison.avi" \
    "$work/comparison.log" "$work/comparison.mp4"
```
