# Connected collapse and handoff · 20 December 2026

[Stage 2](DESTRUCTION_PLAN.md#2-structural-groups-and-stable-activation)
is in `b3ffe97e3`. The [stage 1 investigation](CASTLE_CONTACT.md) recorded
five late-rise failures in 60 trials. All 60 passed in the stage 2
desktop matrix. **Mobile responsiveness regressed in the simultaneous
collapse.** The Galaxy A16 measurements below make this a priority
before a mobile release.

The [machine-readable results](benchmarks/castle-stage2.json) include
every primary run, six viewer departures and 18 rendered workloads.
`safeJ` denotes Jolt and `safeG` denotes Godot Physics. These are run
names. Neither implies a guarantee of stable trajectories.

## What changes during a cut

1. The district keeps the committed fields, visuals and collision while
   the workers prepare proposed edits. Rust measures connected contact
   patches at the surviving material interface. A patch records its world
   centroid, normal, area and material on each side. The initial graph
   uses source surfaces and avoids preparing 175 complete voxel fields.
   The 0.25 m sampling pitch can miss thin contacts. Eight authored
   hall-roof links had negligible measured area, with alternative load
   paths supporting all the parts.
2. A private graph preview revisits affected edges under a frame budget.
   It covers every unsupported wave. A new brush operation invalidates
   the proposal. Detached pieces can stay together across a surviving
   joint. For a severed foundation the projected bearing must cover at
   least three quarters of the larger footprint. A side contact between
   unlike materials can slide. The coverage rule is a gameplay heuristic.
3. The pool reserves every member before replacing the static actors.
   A compound has one physical body with principal inertia axes and
   individually addressable voxel members. All members count against the
   64 slots. Marked pieces from a strike remain independent. Hidden
   shapes are prepared incrementally before a physics callback activates
   the new bodies and removes the old colliders. Notification handlers
   run after the entire swap.
4. Saved records carry optional assembly membership. A sufficiently
   energetic hit or a successful member edit can separate the group.
   Members inherit the velocity at their own centres, including the
   rotational term. Selective failure of individual joints remains open.
   The comparison backend additionally sweeps an occupied member centre
   against live terrain after native CCD. A centre sweep does not cover
   every tip of a rotating shape.

The contact geometry is independent of mass. On a cropped 12-sided
plinth, fitting the boxes to certified original planes cut excess volume
from 4.712434 to 0.393508 m³ while trimming 4.699205 m³ inside the original
envelope. The shape count stayed at 17 at both budgets of 128 and 256.
Painted and constructed fields bypass this fit. Reduced box budgets of
32 and 64 produced unacceptable release motion in exploratory checks.

## Fixed-step checks

The [reproduction commands](DESTRUCTION_PLAN.md#measure-the-castle) run at
60 Hz with the original 23% cuts, a fixed physics viewer and at least
900 ticks after the last work or activation. The matrix used Godot 4.8
stable, medium profile, an Apple M5 Pro and the same release library for
both physics backends. Each configuration ran three times. Figures are
maxima over the three trials in metres.

| Backend | Configuration | First step | Unexplained upward step | Rise | Passes |
| --- | --- | ---: | ---: | ---: | ---: |
| Jolt | Six supports | 0.0474 | 0.0321 | 0.0742 | 3/3 |
| Jolt | Ten supports | 0.0845 | 0.0687 | 0.2037 | 3/3 |
| Jolt | Secondary impacts | 0.0474 | 0.0317 | 0.0771 | 3/3 |
| Godot Physics | Six supports | 0.0054 | 0.0094 | 0.0957 | 3/3 |
| Godot Physics | Ten supports | 0.0054 | 0.0156 | 0.1861 | 3/3 |
| Godot Physics | Secondary impacts | 0.0054 | 0.0110 | 0.0973 | 3/3 |

The 42 local cases covered NorthFoot1, RavenBase, two bridge piers
and the four tower-neighbour omissions on each backend. The remaining
18 cases are shown above. No sampled release exceeded the 0.10 / 0.10 /
0.25 m limits. There were no sustained terrain escapes or evictions.
Six additional trials moved the viewer 180 m after release. Earlier
development builds showed both escapes and late rises. Three repetitions
cannot exclude rare failures.

The [transaction test](../demo/tools/handoff_check.gd) filled all 64
reservations, tried a group larger than the available capacity, freed
a staged member, repaired a cut before activation and submitted a new
admissible cut. One and four workers produced the same eight-member
upper tower and separate cut base. Both backends observed zero frames
with missing or duplicate ownership in this fixture. All recorded
handoffs had zero activation skew. The [assembly fixture](../demo/tools/assembly_check.gd)
covers mass and inertia, angular and linear momentum, collision shape
routing, reuse, save and restore, cancellation and separation on impact.

## Real-time rendering on macOS

Three eight-second collapse trials per backend, 1920 × 1080, medium
profile, Metal mobile renderer, VSync off, 60 FPS cap and two seconds
of warm-up. Medians use each run's own statistic. Worst frame is the
maximum across all three runs.

| Backend | FPS | Frame p99 | Worst frame | First publication | Max swap |
| --- | ---: | ---: | ---: | ---: | ---: |
| Jolt | 60.00 | 19.18 ms | 42.98 ms | 875 ms | 2.31 ms |
| Godot Physics | 59.98 | 19.36 ms | 37.05 ms | 866 ms | 5.82 ms |

All six full-run p99 values were below 20 ms. One Godot Physics trial
measured 20.042 ms p99 in the narrower active-body window. The ten-cut
wait includes preparation and reservations. The swap timer excludes
callbacks, simulation and rendering. The fixed-step capture uses a
preparation pass and cannot measure real-time throughput.

## Galaxy A16 5G

The SM-A166B ran Android 17, Mali-G68, 3,532,880 KiB reported memory,
2340 × 1080 display and the low profile at 0.75 3D scale. The editor and
Android release template both used Godot 4.7.1. The source checkout's
4.8 editor produced a pack-version error with this older template, so
those exploratory runs are excluded.

The reference uses `5ec9b7a98` with Jolt selected. Both versions use the
same extended motion observation window. Run each with the
[Android benchmark driver](COAST_BENCH.md#android), the matching arm64
library, `--profile low --scenarios collapse,debris --seconds 8 --warmup 3
--cooldown 15 --repeats 3`. Use a dedicated test package on the same
device. Each trial completed one ten-support wave. Time spent draining
a wave extends the elapsed measurement beyond eight seconds. Different
fracture trajectories and hit counts make these end-to-end comparisons.

| Workload | Version | Median FPS | Frame p99 | First publication | Queue idle |
| --- | --- | ---: | ---: | ---: | ---: |
| Simultaneous cuts | Reference | 24.28 | 127.86 ms | 1.03 s | 21.11 s |
| Simultaneous cuts | Stage 2 | 20.19 | 250.69 ms | 4.88 s | 5.14 s |
| Staggered cuts and debris edits | Reference | 15.10 | 207.78 ms | 1.56 s | 29.71 s |
| Staggered cuts and debris edits | Stage 2 | 18.60 | 223.84 ms | 6.06 s | 8.01 s |

The reference could publish one fragment early. Stage 2 waits for the
coordinated set. The phone cleared the queue sooner but displayed the
first moving pieces later. The slowest frames reached 263.45 ms during
the simultaneous wave and 363.36 ms with staggered edits. In the
active-body window, median frame p99 reached 263.13 and 349.96 ms.
The recorded swap itself took at most 12.01 ms. Profiles also showed
several catch-up physics steps in one displayed frame. Separate staging,
solver, collision, rendering and input time before trying further changes.
The next experiment should prepare independent load paths concurrently
and reduce contention in dense resting contacts. Keep the physics gates,
pool cap, display scale and observation window for comparison.

A separate device recording used the desktop capture camera, prepared
the ten actors and ran at the phone's own speed. It is excluded from
the timed runs. The benchmark app was isolated from the installed game.

## Verification

The matrix, recordings and benchmarks used release libraries built on
`5ffee6295` with the stage 2 implementation in the working tree. Library
hashes are in the results file. A subsequent desktop release build
reported `b3ffe97e3` and passed five additional long Jolt cases for the
footing, tower, six cuts, ten cuts and secondary damage.

The default Rust workspace ran 3,195 passing tests, and all features ran
3,197. Each ignored six diagnostic or timing tests. The standalone
server example, formatting, Clippy, API comparison, 191 Python tests,
all 21 Godot smoke scenes and 16 demo scenarios per backend passed.
Both backends passed both five-stone runs. The existing five-stone
cascade driver uses its own 128-body stress preset. The castle matrix
retained 64. ThreadSanitizer, dependency audit, a Linux package build
and a long mobile endurance run remain untested here.
