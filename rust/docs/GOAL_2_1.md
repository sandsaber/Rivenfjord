# Castle response during world interaction

20 December 2026 · [Plan](DESTRUCTION_PLAN.md) · [Run data](benchmarks/castle-stage2-1.json) · [Protocol](COAST_BENCH.md)

**Mobile work remains open.** The Galaxy A16 took 1.26 s to show
movement after ten simultaneous cuts. The frame p99 fell to 98 ms.
The targets are 500 ms, 50 ms and at least 30 FPS. Keep the 60 Hz
physics step, 64-member pool, 128-shape budget, camera, cut geometry and
display scale fixed while working on those gaps.

## What changed in `d41f0220`

Independent support paths can now publish as soon as their own inputs
are ready. Two piers that can affect the same span stay together.
The district starts its support preview while hidden geometry is being
installed. It rechecks terrain and graph inputs before the physics swap.
The old generation remains visible and collidable until the swap.

Rust workers compute the archive delta, source match, mass, inertia and
contact geometry for staged publications, including the largest retained
piece of an edited moving body. An unchanged whole release can retain its
original mesh. The first subsequent edit regenerates the dirty tiles.
Indexed vertices match all render attributes in the same material slot.
In the simultaneous A16 wave, worker mesh payload fell from 59.24 MB to
14.97 MB and the amount taken by the main thread fell from 33.58 MB to
14.97 MB. These counters measure mesh data, excluding driver allocation
and other working memory.

Viewer bookkeeping happens once per display update. A ground stamp
distinguishes content changes from viewer and save bookkeeping. A
foundation that loses its coarse collider while a finer one becomes
active recaptures its sample. The demo limits Godot to one extra worker
on Android. Rust still independently schedules terrain and destruction.
Jolt remains the default. The standalone engine has no new dependency.

## Method

Compare `ec93f4ee` with release builds of the working tree that became
`d41f0220`. The binaries built before the commit report the base hash.
Use the same extended observation window on both sides. The initial
reference harness tracked the high-water body count. The final harness
tracks cumulative structural publication so a retirement cannot hide a
later release. The fixed-count reference includes the cumulative counter
too. All results below are single rendered trials unless stated otherwise.
They establish a direction and expose failures. Repeat under controlled
thermal conditions before assigning a performance budget.

Use the scripts in [COAST_BENCH.md](COAST_BENCH.md), a fresh save per
trial, smooth mode and an eight-second requested duration. Let the
workload drain for at least three seconds after the last observed release.
First movement is the first sampled member centre more than 1 mm from
its source pose. This includes scheduling latency and precedes display
scanout. Frame p99 covers the entire run. The JSON includes the
active-body frame p99, work counts and elapsed time.

## Galaxy A16 5G

SM-A166B, Mali-G68, Android 17, Godot 4.7.1 with matching Android release
template, arm64, Jolt, 2340 × 1080 viewport, low profile, 0.75 3D
scale. Use `--profile low --seconds 8 --warmup 3 --cooldown 10 --repeats 1`.
The low profile was explicit. This does not characterize auto or medium.

| Route | FPS before → after | Frame p99 ms before → after | First movement ms before → after |
| --- | ---: | ---: | ---: |
| Ten cuts | 19.25 → 27.83 | 218.10 → 98.45 | 4503 → 1261 |
| Staggered cuts and continuous edits | 21.00 → 24.83 | 151.09 → 108.11 | 4968 → 844 |
| Staggered cuts and exactly five edits | 17.81 → 24.49 | 244.46 → 112.59 | 5905 → 808 |
| Explore | 32.39 → 38.19 | 53.58 → 35.93 | — |
| Stream | 34.32 → 42.00 | 64.86 → 34.59 | — |
| Edit | 31.79 → 35.78 | 65.97 → 56.86 | — |
| Save and reload | 29.63 → 30.67 | 63.67 → 59.35 | — |

Both ten-cut trials reached 58 members. Continuous editing accepted 7
and 19 debris edits respectively. The additional `debris5` case accepted
exactly five sequential hits on both builds. Median time to the frame
that observed the completed edit fell from 250.19 to 83.70 ms. The
objects hit can differ. The ordinary wall edit median fell from 250.31
to 112.40 ms.

### Thread contention and startup cost

On an intermediate build with independent release and the default Godot
pool, the simultaneous wave measured 14.09 FPS and 228.27 ms p99.
Changing only the Godot worker limit to two measured 24.84 FPS and
125.79 ms. One worker measured 28.34 FPS and 81.00 ms. Multiple pools
competing on the same cores are a plausible explanation. There is no
CPU scheduling trace proving the exact cause. The Android setting is
local to the demo. This choice needs confirmation on other devices.

Startup in the simultaneous trial increased from 15.19 to 17.95 seconds.
The two-worker probe started in 15.01 seconds. Keep startup in the
comparison when testing a different scheduling policy.

A separate probe kept a collision viewer near the district centre and
dispatched the smallest cold jobs first. It reached 25.97 FPS, 95.01 ms
p99 and 1170 ms to movement. The response difference was small and the
extra residency would affect traversal. Neither change is enabled.

### Battery Saver

The phone remained on USB. Android reported Battery Saver on before
and after both additional trials and off after restoration. The display
size, render scale, engine configuration and input sequence stayed fixed.

| Route | Mode | FPS | Frame p99 ms | First movement ms |
| --- | --- | ---: | ---: | ---: |
| Ten cuts | Normal | 27.83 | 98.45 | 1261 |
| Ten cuts | Saver | 23.16 | 105.69 | 1539 |
| Five edits | Normal | 24.49 | 112.59 | 808 |
| Five edits | Saver | 22.02 | 122.18 | 1294 |

This tests the system power-saving policy. The per-app background policy
was unchanged. The power profiles ran sequentially, so temperature and
order can affect the difference.

## Fullscreen Mac

Apple M5 Pro, Godot 4.8, Metal mobile renderer, high profile, VSync off,
60 FPS cap and two seconds of warm-up. Godot supplied a 3456 × 2168
framebuffer on a 3456 × 2234 panel. Run, for example, from `rust/` with
the release extension installed in the demo and a fresh home directory.

```sh
HOME="$(mktemp -d)" godot --path demo --fullscreen --disable-vsync --max-fps 0 \
    --audio-driver Dummy -- --profile=high --coast-bench --scenario=debris5 \
    --seconds=8 --warmup=2 --fps-cap=60 --mode=smooth --log-report
```

| Route | Jolt p99 ms before → after | First movement ms before → after |
| --- | ---: | ---: |
| Ten cuts | 25.04 → 21.69 | 925 → 100 |
| Continuous edits | 18.59 → 22.35 | 2203 → 184 |
| Exactly five edits | 17.65 → 23.36 | 2210 → 186 |
| Explore | 18.17 → 17.58 | — |
| Stream | 17.87 → 17.86 | — |
| Edit | 21.36 → 20.77 | — |
| Save and reload | 18.80 → 25.27 | — |

The capped averages stayed around 60 FPS. Both simultaneous runs
completed two waves. Continuous editing changed from one wave and
one accepted hit to two waves and 22 hits. Even the five-hit test had a
slower frame p99, while its median edit latency fell from 33.44 to
22.66 ms. The ordinary wall edit stayed near 33 ms. Median load time
in the save workload increased from 66.64 to 83.32 ms. Godot Physics
on the new build measured 19.72 and 20.00 ms p99 for simultaneous and
staggered cuts respectively. A fixed-step movie cannot measure FPS.

The separate Mac recording used `scripts/capture-castle.gd` with
`--fullscreen --fixed-fps 60` and `--high --cold` after the output path.
It contains 720 frames. The phone recording used the same camera and
ten inputs with no support preparation. Android captured 600 frames in
20.88 seconds at 1560 × 720, with a longest frame interval of 99 ms.
This is the recording resolution. The app retained its normal viewport.
Neither recording contributes to the timing tables.

## Interaction while debris is moving

Run the [mixed route](COAST_BENCH.md#interact-with-the-world-during-a-collapse).
Each route checks camera input and ray hits, breaks supports, cuts and
repairs terrain, saves while the district is busy, streams out and back,
and reloads in a new scene. Each recovered all 16 saved bodies. Compare
the time to the changed ground surface separately from the brush call.

| Run | Cut ms | Repair ms | Save ms | Return ms | Hits / overlapping frames | Worst overlap ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| A16 baseline | 67.4 | 113.4 | 178.6 | 2636 | 19 / 19 | 138.7 |
| A16 Jolt | 71.6 | 72.7 | 118.2 | 2701 | 15 / 15 | 62.0 |
| Mac baseline | 20.4 | 23.5 | 49.7 | 417 | 13 / 13 | 19.5 |
| Mac Jolt | 20.2 | 30.3 | 50.0 | 384 | 8 / 8 | 33.7 |
| Mac Godot Physics | 18.7 | 37.7 | 49.3 | 369 | 8 / 8 | 43.2 |

These are short windows of different lengths. Investigate the slower
Mac repair and Android return before treating either as stable.

## Correctness and adverse results

The [motion matrix](DESTRUCTION_PLAN.md#measure-the-castle) uses three
repeats of ten cases per backend and three additional viewer departures
per backend. Peak values across the primary runs are in metres.
Every measured release stayed on a single physics tick. Each support
ledger balanced at the cut. Neither backend lost a body through terrain
in the final matrix.

| Backend | Passed | First step | Unexplained upward step | Rise | Viewer departures |
| --- | ---: | ---: | ---: | ---: | ---: |
| Jolt | 30/30 | 0.08215 | 0.06640 | 0.20160 | 3/3 |
| Godot Physics | 30/30 | 0.04512 | 0.01361 | 0.21186 | 3/3 |

The tolerances remain 0.10, 0.10 and 0.25 m. Repetition matters.

- A preliminary Godot Physics cascade threw a timber post 1.109 m above
  release. Increasing solver iterations from 32 to 48 produced worse
  ejections, including 121 m in one stress run. The change was discarded.
  Exact eight-corner rectangular hulls now use native boxes in the
  Godot Physics structural preset. The box experiment passed ten extra
  cascade runs on that backend. Applying it to Jolt produced a deep
  terrain escape in the ten-cut case. Jolt keeps its original swept hulls.
- A planar collision reduction reduced one test mesh from 1368 to
  610 triangles. A Godot Physics run exceeded the rise gate. That option
  stays off by default. Indexing identical visual vertices is independent
  of this experiment.
- In the separate 516-frame rockfall recording, both ordinary runs and
  the Jolt cascade passed. The Godot Physics cascade sometimes finished
  with no secondary hit, failing its existing gate. Two of four final
  trials passed, compared with three of four on the baseline. In a
  diagnostic replay of the miss, no eligible contact reached the queue.
  Keep this failure visible and replay contact trajectories before
  changing damage thresholds. The 60-case motion suite tests a different
  cascade and does not settle this issue.
- On the initial full-screen baseline a foundation timed out during a
  collision LOD transition. The table uses a completed baseline run.
  Ground and reentry checks cover the new invalidation logic.

The final `scripts/verify.sh --with-godot --with-api` completed all 17
selected steps with Python 3.14. Cargo passed 3202 tests with default
features and 3204 with all features, with six ignored in each run.
The suite includes 200 Python tests, 21 Godot smoke checks, API comparison,
formatting and Clippy. ThreadSanitizer and the dependency advisory audit
were skipped. The standalone `headless_server` example, strict MkDocs
build, 16 demo scenarios and six focused fixtures per backend passed.
The last six cover the contact graph, handoff with one and four workers,
assembly, publication equivalence and ground contact.

## Design references and next experiments

Teardown uses local voxel volumes. Its [creator describes SIMD and
multithreading for collision and destruction](https://80.lv/articles/teardown-developer-breaks-down-multiplayer-and-voxel-destruction-tech)
and [shared indexed material palettes](https://blog.voxagon.se/2020/12/03/spraycan.html).
An independent [RenderDoc analysis](https://acko.net/blog/teardown-frame-teardown/)
found bounding boxes with shader traversal and coarse occupancy levels
for empty space. The [rendering talk](https://www.youtube.com/watch?v=IM1Dr98f3xU)
separates that renderer from the team's later work.

Rivenfjord already has [greedy meshing](https://0fps.net/2012/06/30/meshing-in-a-minecraft-game/)
for cube faces. The smooth terrain and edited surfaces have extra
constraints at seams, contacts and material boundaries. Keep the sparse
voxel world and the existing Jolt integration while measuring the following.

1. Trace the ten cold support jobs on the phone, including wait for
   collision LOD, resource uploads, first accepted preview and first
   motion. Try bounded lookahead only when approaching editable structures.
   Record the cost of crossing the same region without hitting anything.
2. Compare one, two and automatic Godot workers with the same Rust pool
   sizes. Alternate runs on a cooled device and include startup, camera
   input and save latency. Capture physics ticks per displayed frame.
3. Profile broad-phase overlap and box contact counts on the tower and
   bridge. Evaluate coarse occupancy masks for empty regions in object
   queries. Reject any approach that closes a hole or skips a thin wall.
4. Re-run the rockfall cascade with per-contact data, then repeat both
   motion backends, `debris5`, continuous edits and the mixed route.
   Keep the server physics work in stage 7a.
