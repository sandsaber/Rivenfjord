# Shattered Coast release rehearsal · stage 8.8

**Hold the public release.** The Mac and Galaxy A16 test
shows the two clients resuming a collapse. The [results](benchmarks/release-88.json)
identify the local packages and the checks run on 22 December 2026.
Three motion checks failed intermittently. The mobile frame target and
the second-machine check remain open.

## What ran

The Mac ran Godot 4.8 on Apple silicon. The Galaxy A16 (SM-A166B) ran
Godot 4.7.1 with the low profile on a Mali-G68. Both clients rendered
the world locally. A standalone Rust process on the Mac ran Jolt.
The two desktop ZIPs contain the playable project and a native extension.
Godot, the multiplayer server and the Android test client are separate.

The native binaries report `9090e048163acc5c8220bc60cce4cafaabe4397d`.
Stage 8.8 changes the packaging and regression scripts and updates the
optional Rapier dependency tree. It leaves client and Jolt gameplay code
unchanged. The SHA-256 values identify the exact tested archives. Rebuild
from the chosen release commit and verify its embedded revision before
tagging.

### Multiplayer and recovery

- Eight simulated peers completed 47 rounds in 611 seconds. The server
  checked 72,292 receipts over 36,660 ticks, 141 splits and 47 rejoins.
  Four readers verified all 12,221 snapshots each. Tick work reached
  0.8 ms at p95 and 27.3 ms at worst. One tick exceeded the 16.67 ms
  work budget and three finished over one interval late. The Mac also
  ran builds during this test.
- The Mac, A16 and six reference peers ran for 260 seconds. Each device
  experienced a dropped update, a stall and a broken TCP connection in
  each of 20 rounds. All shared receipts agreed with the reference.
  Both devices reached tick 15,600 with CRC32C `04b2f554`. These faults
  came from a local proxy with USB forwarding.
- The video shows a separate session. After the Mac acknowledged tick 312,
  the driver killed the server with SIGKILL. A new process opened its
  listener 1.25 seconds later, including a deliberate 850 ms pause.
  It restored 27 bodies at tick 300. The next hit split the tower into
  another body. Both clients agreed at all 161 shared updates after
  restart and ended at tick 780 with CRC32C `79d82129`. Recording adds
  readback and transport costs. Use the [uncaptured measurements](FRAMES_AND_SAVES.md)
  for mobile frame times.

### Regression findings

1. A restored tower can fracture again before terrain finishes loading.
   In the Godot Physics trace, 22 bodies appeared on publication. Two of
   them had split by the time the test compared records. The test now
   matches every body by source, delta, generation and hull at publication,
   then checks the ground, wall and live debris when the world is ready.
2. A pending mesh job still reports the preceding mesh duration. The
   stroke check now times the caller's wait and requires exactly one
   publication even if the worker takes longer than its budget.
3. When the yard collapses, the wet post can break without burning.
   One run left 250 samples standing and detached 250 and 20. The check
   counts all 520, watches for fire spreading and requires the dry post
   to lose material. It drops a piece of the west post for the ground
   strike so a falling copper cap cannot replace the projectile.
   The revised probe passed twice each at 24, 30, 45 and 90 FPS caps.
   One earlier 24 FPS run also reached the fire after it had gone out.
   The fixture still depends on reaching the yard before the fire expires.
4. The workspace audit denied nine warnings for `heapless 0.8.0` via
   Rapier → Parry → rstar. Parry 0.31 requires rstar 0.13. The workspace
   pins [the upstream dependency update](https://github.com/georust/rstar/commit/d2fdf356570eb56b4d4614c3e285030a79f74b9f)
   and locks `heapless 0.9.4`. Cargo needs Git access on first fetch.
   Remove the pin once a compatible registry release carries the fix.
   Keep the strict audit enabled.

### Motion checks that still fail

- **Jolt rockfall with secondary impacts.** The first packaging run with the revised checks
  recorded all five hits and 18,334 transferred samples. After the fifth
  hit, the centre of the loose Raven spire ended just 0.666 m from its
  contact position. The check requires 1 m. Five further runs of the
  same script hit the spire at tick 361 each time. Four passed and one
  ended at 0.340 m. The largest displacement was 12.911 m.
  Packaging failed again at 0.600 m during a concurrent headless run.
  A separate packaging run passed at 1.813 m.
  Trace the contact impulse and the spire's full path before changing
  the test or the physics.
- **Jolt, ten supports.** On repetition two, the unexplained upward step
  of `SaltStave0` reached 0.100080 m at tick 733. This exceeded the 0.10 m
  limit by about 0.08 mm. The trace includes contact with `SaltEaves`.
  Preserve the threshold and inspect the contact correction separately
  from the initial fall. Repetitions one and three passed.
- **Godot Physics, six supports.** On repetition three the Raven gallery
  rose 1.032 m above its release point. The limit is 0.25 m. It initially
  fell 0.502 m, with zero early rise. The largest unexplained upward step
  was under 0.5 mm. Inspect contacts and assembly rotation around the
  highest ascent speed at tick 497. The first two runs passed.

All three limits remain in force. A successful retry alone cannot close these
issues. To collect a trace, run the extracted comparison launcher with
`--headless --fixed-fps 60 --script res://tools/castle_motion_check.gd -- --long --trace=/tmp/six.jsonl`.
For Salt, append `--ten` and use the Jolt launcher. For the spire run it with
`--headless --resolution 1280x720 --fixed-fps 60 --script res://tools/rockfall.gd -- --cascade`.

### Archive contents and checks

The Mac add-on loaded in an empty project and passed the editor and
runtime probes. The demo packaging runs passed 32 checks on
Jolt and 30 on Godot Physics. Jolt adds the two rockfall variants. The
extended checker reported 17 of 18 motion passes for each backend. Both
archives passed the three profile routes, the damage test and all 20
district cycles. Both extended checks returned failure because of the
motion limits above.

## Reproduce from a clean checkout

From `rust/`, use the pinned toolchain, Godot on PATH, Python with
`os.waitid` on macOS, cargo-audit and the pinned upstream API objects.
The script reports any skipped checks. A skipped audit needs a separate run.

```sh
scripts/verify.sh --with-godot --with-api --with-audit
cargo fmt --manifest-path voxel-jolt/Cargo.toml --check
cargo clippy --locked --release --manifest-path voxel-jolt/Cargo.toml --all-targets -- -D warnings
cargo test --locked --release --manifest-path voxel-jolt/Cargo.toml
cargo audit --deny warnings --file voxel-jolt/Cargo.lock
out=$(mktemp -d)
cargo run --locked --release -p voxel-core --example headless_server -- "$out/standalone"
python3 scripts/package-desktop.py
python3 scripts/package-fjord.py
python3 scripts/package-fjord.py --godot-physics
base=target/packages/Rivenfjord-macos-arm64
revision=$(git rev-parse HEAD)
python3 scripts/check-castle-package.py "$base.zip" "$out/jolt" --backend jolt --revision "$revision"
python3 scripts/check-castle-package.py "$base-godot-physics.zip" "$out/godot" --backend godot --revision "$revision"
```

Use a trusted archive and its adjacent `.zip.sha256` file. The checker
runs the extracted launcher, isolates saves, validates the binary and
solver, and writes per-case logs and `summary.json`. It runs six motion
cases three times each at 900 ticks, a mixed edit and reload at each
quality level, the yard damage check and 20 rapid district cycles.

For the server use the [stress setup](CASTLE_STRESS.md) with 47 server
rounds and `--profile storm --rounds 20` on the two devices. Validate the
runs with `summary` and `endurance` in [stress_report.py](../scripts/physics/stress_report.py).
Use the [crash recording procedure](CASTLE_RECOVERY.md) for the video.
Build both APKs before forwarding ports because export may restart ADB.

## Rendered checks

Run the following command after all other Godot processes exit. Repeat
on an unlocked desktop before comparing frame times with the targets.

```sh
python3.14 scripts/benchmark-coast.py --demo "$base.zip" \
  --scenarios edit,collapse,debris,save --resolutions 1920x1080 \
  --seconds 6 --warmup 1 --repeats 3 --frame-cap 60 --output "$out/render" --keep-going
```

The runner stopped before the first launch while the primary display
was asleep. After wake, the Mac rendered the project on the M5 Pro
using the medium profile. The desktop was locked at the first trial.
All 12 trials passed the rendering checks. Treat these short runs as
functional checks only. The results file
keeps the individual timings for diagnosis.

## Coverage and open checks

The workspace gate completed 19 steps, including Clippy with warnings
denied, release and debug builds, 205 Python tests, 21 Godot smoke scenes
and strict audits of the workspace and fuzz lockfiles. The workspace
passed 3,230 tests with its default features and 3,232 with all features.
Each run ignored six tests. The standalone Jolt workspace passed 22 tests
and its separate audit. The standalone terrain example, cold restart,
late join, live edit and edited-world recovery probes passed.

The API check found zero differing declarations among present members.
The upstream comparison still lists 19 missing methods, 36 properties,
one signal and 22 constants. See the [class manifest](../voxel-gdext/api/port_status.json)
for compatibility by class.

Before publishing, repeat the [full matrix](DESTRUCTION_PLAN.md#measurement-protocol)
on a second machine from a clean checkout and run Linux ThreadSanitizer.
The headless profile checks exercise gameplay and persistence. They leave
the cold and warm rendered combinations across both solvers and mobile
profiles open. The A16 used the networked scene on low. Stage 8.7 measured
45.7 FPS on that route without capture. Recheck local first motion and
long mobile frames separately. At all three camera positions the low
and medium terrain meshes each used 77.4% of the high profile's vertices.
The respective targets are 50% and 75%.

The live server still uses the [castle fixture](CASTLE_EDITS.md).
Arbitrary distributed terrain edits, a second physical host and an
uncontrolled internet connection fall outside this rehearsal.
