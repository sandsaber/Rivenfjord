# Reproducibility, contacts and energy · stage 9.1

Inspect the [rockfall report](benchmarks/physics-91/rockfall.json),
[native replay report](benchmarks/physics-91/native.json) and
[raw traces](benchmarks/physics-91/traces.zip).

**The same native input reproduced every sampled body state on each
device. Across devices the first difference appeared at tick 1.** Keep
the server authoritative. The playable castle also has a separate source
of variation. With the same four initial contacts, it published fragments
on different ticks, even at a fixed worker count.

This is a diagnostic checkpoint. The [release hold and motion thresholds](RELEASE_88.md)
still apply. No solver settings, gameplay impulses or save formats changed.

## Two experiments on 22 December 2026

| | Rockfall in Godot | Standalone Jolt |
|---|---|---|
| Input | Four stones, then either a fifth stone or no further launch | Same [ten-support input](benchmarks/native-physics/fixtures.tar.xz), released together |
| What varies | Rust voxel pool size, device and shot pattern | Jolt concurrency and device |
| Sampling | 516 steps at 60 Hz, 258 JPEGs per filmed run | Initial state and 360 steps at 60 Hz, 25 bodies |
| Compared | First contact per stone, releases, membership and spire motion | Every recorded position, rotation, velocity, sleep flag, key and tick |
| Limits | Asynchronous builds and a changing body graph | Fixed shapes, no game damage callbacks or terrain edits |

The movie aligns the local simulations by tick. The two clients do not
exchange poses. Mac used Godot 4.8 and Metal on an M5 Pro. Galaxy A16
SM-A166B used Godot 4.7.1 and Vulkan on Mali-G68. Both used the low
profile and a 1280 × 720 capture. The first section plays at simulation
speed. The two close-ups play at half speed with the last image held.
Readback, JPEG encoding and USB transfer affect scheduling. Use
[uncaptured frame measurements](FRAMES_AND_SAVES.md) for FPS.

## Where the first difference appears

The [runner](../scripts/physics/rockfall.py) selects one or four voxel
workers in a fresh process. The observer reads the actual fracture pool
count. For each combination of shot pattern and worker count, the Mac
ran three headless trials and one rendered trial. The A16 ran one rendered
trial per combination. The native extension reported `50c77571b` in all
20 runs. The new scene and analysis scripts accompany this report.

The first four contact records matched exactly in all 20 traces. They
include the incoming velocity, contact point, normal, member, shape,
estimated closing speed and reported normal impulse. The stones reached
NorthWall1, Beacon, NorthFoot0 and Raven on ticks 99, 170, 238 and 289.
The first NorthWall1 release occurred at ticks 102–105. The four-worker
films first disagreed on a release at tick 104, then on spire membership
at tick 310. The recorded spire centres differed by at least 1 cm on that
same tick. All 20 release sequences and spire traces had distinct hashes.

[Contact collection](../scripts/physics/rockfall_audit.gd) keeps all points
Godot reports on the first contact callback for each projectile. The
analysis groups them by target, member and shape within that callback.
It sums absolute normal impulses for the primary group and separately
identifies the fastest approach. Each of the 90 callbacks here reported
one point. Only the synthetic test exercises multiple groups. Closing
speed uses the previous sampled motion of the target at the contact
point, including its angular velocity. A sphere's spin adds no normal
speed. The estimate cannot recover every substep. Gameplay still selects
point zero.

### Fifth stone

The fifth contact reached RavenSpire at tick 361 in every five-shot run.
Measure the member's centre relative to tick 360 through 515. A second
measurement retains the original distance from contact to the end of
the capture and any pending work. Controls skip only the last launch.
They still have to complete the four direct fractures, material checks
and cascade checks.

| Filmed run | Offset at tick 391 | Peak offset | Endpoint from contact | Change in spire energy at tick 391 |
|---|---:|---:|---:|---:|
| Mac, 1 worker | 1.460 m | 2.097 m | **0.704 m** | +2.031 MJ |
| Mac, 4 workers | 1.389 m | 2.093 m | 1.984 m | +1.971 MJ |
| A16, 1 worker | 1.300 m | 3.110 m | 3.189 m | +1.849 MJ |
| A16, 4 workers | 1.338 m | 3.059 m | 3.131 m | +1.801 MJ |

All ten four-shot controls stayed within 0.127 m over the observation
window. All ten five-shot runs reached at least 1.725 m. Two failed the
one-metre endpoint check, the Mac recording above and headless repeat
3 with four workers (0.389 m). The [report tool](../scripts/physics/rockfall_report.py)
writes the results and exits with failure for these traces. The peak and
the endpoint describe different behavior. The observation does not
resolve the separate Salt or Raven gallery failures from stage 8.8.

## Energy accounting

- **Closed control.** Before the castle loads, two spinning spheres of
  2 and 1 kg approach at 3 m/s each. Gravity, damping and friction are off.
  All 20 runs gave the same 60 samples. Total kinetic energy fell from
  14.1 to 5.1 J. The control checks separation, longitudinal momentum
  and energy gain from the running minimum. Its numerical tolerances are
  0.001 kg·m/s and 0.001 J. A test injects a gain below the original
  energy to ensure the running minimum matters.
- **Open member.** The spire's mechanical energy includes translation,
  spin about its local principal axes and gravity relative to tick 360.
  A member of an assembly inherits the host's velocity at its own centre.
  The stone and adjacent parts can do work on it. No conservation verdict
  is issued for a single spire.
- **Native castle.** Sum those three terms across all 25 bodies, rotating
  each centre offset into world space and angular velocity into local
  axes. Terrain is fixed. The masses and inertia come from the scene.
  Mechanical energy fell by 11.17 MJ on the Mac and 14.83 MJ on A16
  overall. The largest rises above the running minimum were 0.643 J/kg
  at tick 360 and 0.331 J/kg at tick 11, respectively. These values
  warrant inspection of initial overlap and contact corrections. The
  totals alone cannot identify where the energy came from.

## Native repeatability

The [native checker](../scripts/physics/jolt_repeat.py) runs Jolt 5.7.0
in fresh processes at concurrency 1, 4, 4, 1. Four includes the caller.
It verifies the input digest on the phone and compares the serialized
fields after packing the 13 floating-point components as little-endian
f32 values. Timings and internal solver caches are outside the comparison.

All four runs on each device matched its first run across 9,025 body
samples. A second series gave the same fingerprints. At tick 1 body 5
showed a small velocity difference between platforms while positions
still agreed. Body 69 was the first in scan order to differ in position
by at least 1 cm at tick 24. The maximum separation of corresponding
body origins was 2.601 m. This result applies to this fixture and these
binaries. A cross-device mismatch is reported separately from a failed
repeat on one device.

## Reproduce from rust/

Use a fresh output directory, the [native toolchain](NATIVE_PHYSICS.md)
and [Android build setup](COAST_BENCH.md#android). Keep Ninja on PATH.
The following steps assume a dedicated, unlocked A16, no existing
`org.rivenfjord.probe91`, a free TCP port 42910 and the same release
Godot export templates as the Android editor.

```sh
out=$(mktemp -d)
tar -xf docs/benchmarks/native-physics/fixtures.tar.xz -C "$out"
cargo build --locked --release --manifest-path voxel-jolt/Cargo.toml --bin jolt_server
ANDROID_API=24 bash scripts/android-build.sh --jolt-server --strip
python3 scripts/physics/jolt_repeat.py "$out/inputs" "$out/energy" --device "$ANDROID_SERIAL"
cargo build --locked --release -p voxel-gdext
cp target/release/libvoxel_gdext.dylib demo/bin/
ANDROID_API=24 bash scripts/android-build.sh --strip
python3 scripts/physics/rockfall.py "$out/probe.apk" --export --godot "$GODOT_ANDROID"
adb -s "$ANDROID_SERIAL" install "$out/probe.apk"
adb -s "$ANDROID_SERIAL" reverse --no-rebind tcp:42910 tcp:42910
```

Run the following examples one at a time. Repeat for 1 and 4 workers
and with and without `--control`. Use a new directory per run. Relaunch
the test APK from a stopped process for each device trial. A failed
endpoint leaves its trace and frames intact.

```sh
python3 scripts/physics/rockfall.py "$out/repeat-1-4-hit" --workers 4
python3 scripts/physics/rockfall.py "$out/Mac-4-hit" --workers 4 --film
adb -s "$ANDROID_SERIAL" shell am force-stop org.rivenfjord.probe91
python3 scripts/physics/rockfall.py "$out/A16-4-hit" --workers 4 --film --device "$ANDROID_SERIAL"
```

After the device runs, remove the test port and APK. The movie script
expects all eight folders named `{Mac,A16}-{1,4}-{hit,control}`,
FFmpeg and Pillow. Set `RV_FONT` and `RV_BOLD` to font paths outside macOS.

```sh
adb -s "$ANDROID_SERIAL" reverse --remove tcp:42910
adb -s "$ANDROID_SERIAL" uninstall org.rivenfjord.probe91
python3 scripts/physics/rockfall_movie.py "$out" "$out/comparison.mp4" --native "$out/energy"
python3 scripts/physics/rockfall_report.py "$out"/Mac-* "$out"/A16-* "$out"/repeat-* --out "$out/report.json"
```

To inspect the stored data without a device, extract
[the traces](benchmarks/physics-91/traces.zip) into an empty folder and
run the last command with that folder as `out`. The two failures above
are expected. The archive includes one complete native reference trace
per device. Captured JPEG sequences stay local.

## Next experiment

In a diagnostic build, record the tick when each group becomes ready
and the tick it enters physics. Replay the same publication schedule
with one and four workers. Compare the first differing membership and
centre position, and measure blocking time. A fixed delay could stall
the phone. Keep independent groups free to publish in ordinary play.
See the [Voxel and VoxelPhase study](VOXEL_ENGINE_COMPARISON.md) for the
source of the repeatability and energy checks.
