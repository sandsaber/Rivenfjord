# Stage 9.3 · Joint failure on landing

On both devices an intact timber span survived a 35 cm fall. Reducing
only the left joint to 15% strength made that joint fail. At 2.25 m,
intact timber broke in the middle. The previous impact rule detached
both ends on the same drop.

[Inspect the 28 traces](benchmarks/landing-93/traces.zip).

## First impact on 22 December 2026

Four 2 × 1 × 2 m voxel sections fell as one body onto posts 3 m either
side of centre. Each end overhung its post by 1 m. The peak column
reports the largest absolute bending moment as a percentage of the
corresponding joint capacity. A joint breaks above 100%.

| Trial | Gap | Tick | Downward speed | Estimated work | Peak | First break |
|---|---:|---:|---:|---:|---:|---|
| soft · timber | 3 cm | 8 | 0.862 m/s | 3.86 kJ | 6.6% | None |
| mortar · brick | 3 cm | 8 | 0.862 m/s | 10.40 kJ | 65.7% | None |
| timber | 35 cm | 18 | 2.543 m/s | 31.15 kJ | 53.4% | None |
| weak · timber | 35 cm | 18 | 2.543 m/s | 31.15 kJ | 178.0% | Left |
| brick | 35 cm | 18 | 2.543 m/s | 83.87 kJ | 529.7% | Centre |
| hard · timber | 225 cm | 44 | 6.369 m/s | 210.91 kJ | 361.6% | Centre |
| legacy · timber | 225 cm | 44 | 6.369 m/s | 210.91 kJ | Observer only | Both outer joints |

Timber weighed 10,400 kg and masonry 28,000 kg. Changing material
changed both mass and capacity. The weak joint trial isolates strength.

Each device ran seven fresh local Jolt simulations with capture and
seven without it. The Mac used an M5 Pro, Metal and Godot 4.8. The
Galaxy A16 SM-A166B used Vulkan and Godot 4.7.1. Both builds started
from `6ec8b5c6a` with the stage 9.3 changes. Each run covered 210 ticks
at 60 Hz. The film pairs actual 1280 × 720 frames every second tick.
Mac repeats ran headless. Capture changes wall time.

All four runs per case agreed on the first impact tick and the first
separation. During the hard drop, the remaining joints broke on tick
131 on Mac and 130 on A16. All 28 reloads preserved the surviving
connections, mass and 8,192 solid samples. These trials measure local
physics decisions. They do not measure throughput or network sync.

## How a joint fails

The [observer](../demo/addons/rivenfjord/landing.gd) accepts a straight
chain of 2–64 equal, aligned sections of one material. It collects
upward contacts on two distinct static bodies in the same step. Each
bearing uses the midpoint of its contact interval. Contact impulses
are diagnostic. Extra manifold points cannot multiply the work.

The [Rust calculation](../voxel-core/src/destruction/landing.rs) estimates
work from successive downward velocity samples during braking. At an
incoming speed above 0.5 m/s it uses
`0.5 × mass × (before² − max(after, 0)²)`. This counts motion to first
arrest once, even on rebound. Contact can precede braking by one tick.
Two clear steps rearm the observer.

Dividing work by an assumed 0.125 m stopping distance gives the mean
force. The two reactions balance that force and its moment. A uniform
inertial load acts over the whole span, including the overhangs.
Joint capacity is the material strength times `width × depth² / 6`,
scaled by the remaining joint fraction and a factor of 0.20 for
unreinforced masonry. The limits here are 233.3 kN·m for timber,
35.0 kN·m for the weak joint and 63.3 kN·m for brick.

Only the joint with the highest ratio above one is cut. Ties favour
lower X. The pool preserves the motion of the resulting groups.
Subsequent fragments use the existing impact rule. The observer is
opt-in and must be reattached to an intact assembly after reload.
The castle and standalone server keep their existing behaviour.

This gameplay approximation covers near-level landings with little
spin. The samples bracket a solver step. They cannot resolve the
contact pulse, deformation or fatigue. The stopping distance and
strength factors are tuning parameters.

## Reproduce from rust/

```sh
cargo test --locked -p voxel-core --test destruction_landing
bash demo/start.sh --headless --fixed-fps 60 res://tools/landing_check.tscn
bash demo/start.sh --fixed-fps 60 res://tools/landing.tscn
python3 -m unittest discover -s scripts/tests -p test_landing.py
```

Append `-- --weak` or another trial name to the scene command.
The [handoff test](../demo/tools/landing_check.gd) exercises one post,
duplicate requests, a full pool, motion transfer and restore. The
[trace tests](../scripts/tests/test_landing.py) independently recompute
work, reactions, moments and the first split.

Use the [gallery capture setup](GALLERY_LOADS.md#reproduce-from-rust)
with fresh release libraries, a free port and a test device without
`org.rivenfjord.probe93`.

```sh
out=$(mktemp -d)
python3 scripts/physics/landing.py "$out/Mac" --film
python3 scripts/physics/landing.py "$out/repeat-Mac"
python3 scripts/physics/landing.py "$out/landing.apk" --export --godot "$GODOT_ANDROID"
adb -s "$ANDROID_SERIAL" install "$out/landing.apk"
adb -s "$ANDROID_SERIAL" reverse --no-rebind tcp:42910 tcp:42910
python3 scripts/physics/landing.py "$out/A16" --device "$ANDROID_SERIAL" --film
python3 scripts/physics/landing.py "$out/repeat-A16" --device "$ANDROID_SERIAL"
adb -s "$ANDROID_SERIAL" reverse --remove tcp:42910
adb -s "$ANDROID_SERIAL" uninstall org.rivenfjord.probe93
python3 scripts/physics/landing_movie.py "$out" "$out/comparison.mp4"
```
