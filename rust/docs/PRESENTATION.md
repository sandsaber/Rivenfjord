# Moving fragments and feedback

20 December 2026 · [Plan](DESTRUCTION_PLAN.md) · [Measurements](benchmarks/presentation.json) · [Load model](STRESS.md)

![Slow crop of a crack, a dust burst and a tipping tower](../../doc/source/images/shattered/section-detail.webp)

Eight partial notches at step 45 leave the stone carrying weight. Six
sections fail in this recording and 57 pieces separate. The overlay clears
as the section changes hands. The separate cold-template capture released
61 pieces. Solver timing can change the final contacts.

## Motion and surfaces

The demo enables [Godot interpolation](https://docs.godotengine.org/en/stable/tutorials/physics/interpolation/using_physics_interpolation.html)
for the debris pool. The camera, controls and terrain retain their usual
update paths. Each body gives its tiles and trim one shared visual pose.
A connected group samples its host and applies each member's local offset.
Resetting this pose on reparenting prevents a reused part from showing
up at the previous owner's location. Physical transforms, picking,
material accounting and checkpoints stay on the original timeline.

New interior faces use the substrate or explicit interior override.
Wood has directional relief. Brick and concrete share the aggregate
texture with distinct tints. Source charts, normals, tangents and UV2
pass through the unchanged core. An overload adds a model-space crack
only on published tiles near the estimated failure row. It respects
existing overlays. Its length and width follow strain. It is a warning,
not an exact prediction of the final stepped voxel boundary.

Dust and chips have no collision shapes. A structural break vents
towards the open edge of the notch, with strength derived from the work
of settling one cell. The first hard contact per released member can
generate a spatial cue. The pool keeps one candidate per display frame
and nearby contacts within five metres and eight ticks share a cue.
The district caps its effect nodes at 24 and uses six spatial voices.
These limits do not consume physical debris slots.

## Verification

Run the [pixel fixture](../scripts/check-debris-frames.gd) from `rust/`
with a release extension and a graphical display. For the earlier project
use the same external script, omit `--edit` and append `--reference`.

```sh
for hz in 60 90 120 144; do
    godot --path demo --resolution 640x360 --disable-vsync --fixed-fps "$hz" \
        --script "$PWD/scripts/check-debris-frames.gd" -- "$hz" --edit || exit 1
done
godot --headless --path demo --script res://tools/feedback_check.gd
```

These are controlled render steps with real image readback on Metal,
not measured display refresh rates. At 4 m/s, count repeated screen
positions on a stationary camera for one second after four settling
frames. The original clean-motion trial at `1d442dfe1` repeated 0, 28,
58 and 81 times. With interpolation, a moving edit and a reused body,
all four trials had zero repeats. With the camera moving as well, the
trim and body centres stayed within 0.5 px. Each second contained 60
physics steps. A separate three-member test checks the hidden state,
initial pose, ray-targeted cut and surviving joint. An early per-mesh
implementation diverged by up to 6.5 px at replacement. The shared pose
passed. The fixture also caught a stale transform at assembly entry.

The 60 motion cases, six viewer departures, 180 primary cut ledgers
and zero-tick swaps passed. Jolt and Godot Physics passed the feedback
fixture, normal and cascade rockfalls and 16 demo checks each, including
checkpoint recovery and viewer reentry. Both mixed-world runs recovered
16 bodies with 7/7 hits while moving and editing. A separate input probe
held the brush across two doors at different angles during a tower
impact. Both doors changed and no district job failed.

## Frame timing

Apple M5 Pro, Godot 4.8, Jolt, high profile, 60 FPS cap, VSync off.
One fullscreen trial per build at 3456 × 2104. The comparison uses
`1d442dfe1` and the working tree for `aca2e93f1`. The rendering and
sound work is in the demo. Both use the same Rust library.
Headless regressions overlapped part of the run. Each benchmark used
a fresh home directory and the normal startup warm-up.

| Route | Before p99 ms | Current p99 ms |
| --- | ---: | ---: |
| Flight | 17.70 | 18.33 |
| Wall edits | 20.10 | 19.35 |
| Collapse | 19.96 | 19.84 |
| Moving edits | 19.76 | 19.33 |

Three more 1920 × 1080 runs per route, eight seconds plus drain. Median
p99 was 19.15 ms for collapse and 19.49 ms for moving edits. Worst
p99 reached 21.88 and 23.06 ms respectively. One moving-edit frame
took 68.75 ms, including 64.93 ms between the first physics tick and
process notification. This includes callbacks and waits. The frame
targets were not met on every run. No Android measurements in this pass.

Median wall-edit intervals from request to field update, last tile,
collision installation and first post-draw signal were 0.08, 2.27,
17.85 and 19.68 ms. The existing next-frame metric was 33.30 ms at p50
and 34.28 ms at p95. A post-draw signal does not measure panel scanout.
The cold-template run keeps the normal material warm-up. It does not
isolate driver compilation.

## Capture

Use a fresh output directory and keep the game visible. Godot writes
audio to the AVI. The [encoder](../scripts/encode-castle.sh) uses the
first draw number in the log to align that audio to 720 JPEG frames.

```sh
work=$(mktemp -d)
godot --path demo --resolution 1920x1080 --write-movie "$work/castle.avi" \
    --fixed-fps 60 --script "$PWD/scripts/capture-castle.gd" -- \
    "$work/frames" --high --notches --orbit >"$work/capture.log" 2>&1
bash scripts/encode-castle.sh "$work/frames" "$work/castle.avi" \
    "$work/capture.log" "$work/castle.mp4"
```

Omit `--orbit` for the fixed camera. Append `--cold` to skip advance
preparation of support fields. These are simulation recordings. Use
[the benchmark](COAST_BENCH.md) for machine timings.
