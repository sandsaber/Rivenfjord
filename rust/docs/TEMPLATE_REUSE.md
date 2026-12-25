# Reusing geometry before an impact

20 December 2026 · [Stage 2.1](GOAL_2_1.md) · [Measurements](benchmarks/template-reuse.json) · [Protocol](COAST_BENCH.md#measure-template-preparation)

**Keep the timing of the break live.** The same initial wall can have
different supports, a repaired hole or a tunnel underneath it when the
next strike lands. Only its initial geometry is safe to share directly.
The [next experiment](DESTRUCTION_PLAN.md#4-loads-stress-and-fracture-paths)
would vary local bond strength by instance and persist the seed.
No prerecorded trajectories or random damage were added.

## What the demo reuses

- The contact graph already extracts the scaled model. A cold actor can
  now fork a new editable field from this immutable input. The original
  identity includes the mesh before topology cleanup. Secondary UVs,
  requested pitch, margin and adaptive mode remain part of the template
  cache decision. A sheet uses the requested bake pitch. A replacement
  mesh, a changed scale or a mesh change notification invalidates reuse.
- Joinery retains 2,559,040 bytes of CPU vertex and index channels for
  the castle. A split shares the vertex channels and replaces indices on
  a private array. The repeated ownership test swaps the two recipients
  and checks that every index and material survives reset.
- Optional `--warm-templates` schedules up to four preparations together
  during the existing loading screen. There is no new loading barrier.
  Leave it off by default until the gain repeats across devices. The
  normal path still reuses contact geometry and joinery arrays.

## How much can be prepared

Three fresh headless release processes on Apple M5 Pro, Godot 4.8.
Each visits the ten supports first. The full row includes those supports.
Run `godot --headless --path demo --script res://tools/template_bench.gd`
from `rust/`. Times are medians, in milliseconds.

| Set | Parts | Distinct records | Packed bytes | Sample bytes | First pass | Reuse | Load from memory |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Cut supports | 10 | 10 | 55,291 | 1,405,280 | 17.52 | 0.008 | 2.73 |
| Castle | 175 | 90 | 560,187 | 5,987,958 | 134.73 | 0.124 | 15.90 |

This is the synchronous preparation cost after graph setup. The first
pass already had 85 cache hits. The second pass and the in-memory load
both reproduced every serialized template byte for byte. Sample bytes
exclude the model, tree and runtime allocations. In-memory loading excludes
disk access and can require a mesh readback on a rendered device.

## Matched trials

Start from `de35fcc5d`. All native libraries for the follow-up were
built from the modified tree before commit and report that base revision.
The Android build used NDK 28.2, Godot 4.7.1, the release template,
Jolt, the low profile and a 2340 × 1080 viewport. The Mac used 3456 × 2168
fullscreen Metal at high quality, capped at 60 FPS. Both used eight
requested seconds plus drain. Use three seconds of Android warm-up
and two on Mac. The Android trials ran sequentially at different
temperatures. Only compare matching routes. Single runs are noisy.

In the A16 `debris5` diagnostic, eight requests for trim arrays included
five foundation reads costing 15.87–40.30 ms each. The corresponding
reads with CPU arrays took 2–6 µs each. The five-hit runs below each
reached 58 active members. Maximum commit includes notifications.

| A16 five edits | FPS | Frame p99 ms | First movement ms | Median edit ms | Max commit ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| Original with read logging | 24.92 | 97.90 | 747 | 82 | 44.87 |
| Joinery only with read logging | 27.68 | 81.96 | 701 | 57 | 10.68 |
| Both sources reused | 28.43 | 66.41 | 533 | 95 | 8.10 |
| Both and optional warmup | 29.17 | 70.74 | 516 | 59 | 9.20 |

All 175 requests were ready at play entry in the warm five-hit trial.
Startup took 18.03 s versus 18.01 s with normal reuse. The earlier warmup
prototype achieved 438 ms to movement. The packaged option did not repeat
that result. On Mac the paired five-hit runs took 201 and 184 ms to first
movement. Median edit latency went from 27.5 to 33.2 ms. Neither machine
establishes a universal benefit from eager preparation.

On the A16 the normal ten-cut trial and the option each completed one
wave. Warmup reduced time to motion from 1049 to 595 ms and raised the
average from 25.34 to 26.48 FPS. Frames over 50 ms fell from 35/203
to 20/212, but the frame p99 increased from 81.97 to 98.40 ms.
An earlier prototype reached 30.74 FPS over two waves. It is not a
matched one-wave baseline. On Mac the paired runs both took 99 ms to
first movement and remained near the 60 FPS cap.

The separate Android video used the usual capture camera, the warm
option and no pre-applied damage. All 175 fields were ready. The first
release was observed at 1539 ms while recording, substantially later
than in the benchmark. The camera, capture and ground demand differ.
All 624 presentation timestamps were preserved in the 20.86 s video.
The longest gap was 67 ms. The Mac video shows 720 fixed steps at
3456 × 2168 with optional warmup off. Neither recording enters the tables.

| Normal reuse | A16 FPS | A16 p99 ms | Mac FPS | Mac p99 ms |
| --- | ---: | ---: | ---: | ---: |
| Ten cuts | 25.34 | 81.97 | 60.00 | 19.86 |
| Continuous debris edits | 25.20 | 98.53 | 60.00 | 19.64 |
| Five edits | 28.43 | 66.41 | 60.00 | 19.36 |
| Explore | 37.57 | 39.81 | 60.00 | 17.71 |
| Stream | 40.99 | 38.97 | 59.99 | 17.73 |
| Wall edits | 39.04 | 44.09 | 60.00 | 19.15 |
| Save and reload | 39.21 | 39.82 | 60.00 | 17.56 |

Exploration still loaded 724 blocks and built 340 meshes on the phone.
The mixed route hit the ground in all 17 overlapping frames. Cut and
repair appeared in 50 and 66 ms. Saving took 117 ms, and returning took
2.28 s. Both Mac backends and the phone recovered all 16 saved bodies.

The normal A16 ten-cut run had 35 frames over 50 ms out of 203.
They averaged 63.1 ms, including 31.0 ms from the first physics tick
to the next process signal. This includes callbacks and waits. The
separate rendering-thread experiment logged two texture update errors.
It was discarded. Keep tracing the remaining spikes and the first visible
handoff. The 30 FPS, 50 ms and 500 ms targets are still open.

## Motion evidence

The initial and last 60-case matrices passed. The intervening matrix
failed once on Godot Physics when SaltBase rose 0.3313 m. All three
sets passed the six additional viewer departures. The last matrix
kept zero swap skew and the cut sample ledgers balanced. The maximum
first step, unexplained upward step and rise were 0.08229, 0.06651
and 0.20579 m on Jolt and 0.00544, 0.01214 and 0.23712 m on Godot Physics.

Six additional Godot Physics ten-cut traces passed. A second six-run
set failed twice. The fixture now retains the fastest ascent and apex,
separately from the largest unexplained solver step. SaltBase rose
0.266 m with a peak upward velocity of 0.37 m/s during contact with
the falling tower. RavenStave0 rose 0.774 m after reaching 8.43 m/s
against another post. Keep the 0.25 m limit. Investigate rolling and
compression separately. The JSON includes every trial and error.

All four ordinary and cascade rockfall checks passed. In one concurrent
build and demo run the uncapped fracture fixture had installed 14 of
16 colliders on the publication frame. Three isolated reruns and the
repeated full demo suite passed. The driver requires an uncapped clock
for this fixture. A diagnostic fixed-step invocation timed out before
the asynchronous upload and is excluded from the uncapped results.

The final verification run completed all 17 selected steps including
3203 default and 3205 all-feature Rust tests (six ignored in each),
202 Python tests, 21 Godot smoke checks and API comparison. Formatting,
Clippy, the standalone server example and strict MkDocs build passed.
ThreadSanitizer and the dependency advisory audit were not run.
