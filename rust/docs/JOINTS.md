# Local failure of connected sections

20 December 2026 · [Plan](DESTRUCTION_PLAN.md) · [Run data](benchmarks/joint-release.json) · [Previous measurements](TEMPLATE_REUSE.md)

The district now keeps unbroken load paths after an impact. An edit
on the centre of a five-part chain yields two pairs and one edited
member. Three remaining posts can still connect the roof to its base
after a fourth post detaches. Subsequent contacts can break the survivors.

## What survives a hit

1. The district records the actual undirected joints that passed the
   existing contact-patch test. Members of one host have local indices.
   The same source can contribute several islands.
2. The current material, closing speed, impulse and foundation area
   determine which members take a damaging hit. A manifold can report
   the same member many times. Keep the strongest qualifying hit per
   member, including independent hits on both ends of a span.
3. Rust removes the connections incident to those members and partitions
   the remaining graph in stable order. Detached members keep their own
   fields. A committed moving edit uses the same separation before
   installing the new field. A failed edit leaves the assembly intact.
4. On the owning thread, compute the velocity at each member centre
   before disabling the old host. Prepare replacement compounds from
   those poses, masses and inertia tensors. The children stay frozen on
   layer zero until the new host owns the collision shapes. Single
   members inherit the angular velocity. No second registration, new
   member slot or launch impulse is needed.
5. Saves encode each joint once, using local slots and forward edges.
   Direct and staged restore reject incomplete, duplicate, disconnected
   or out-of-range graphs before replacing live state. Pre-existing
   groups without a joint graph keep their whole-group break behaviour.
   Externally freeing a member still dissolves its host.

This model removes all joints of a damaged member. It cannot yet model
failure of a single fastener within a member. The counters `splits`,
`retained_groups` and `max_split_us` in the debris stats cover impact and
edit splits. Retained groups are counted across splits and can themselves
break later.

## Regression results

The base was `4c0036c4e`. Release binaries were built from its working tree
before the follow-up commit. Use the [castle commands](DESTRUCTION_PLAN.md#measure-the-castle)
and `cargo test --locked -p voxel-core --test destruction_joints` from
`rust/`. The final `jointEndJ` and `jointEndG` matrices ran at 60 physics
ticks per second with the existing gates. Values below are peak metres.

| Backend | Main | Viewer departure | Extra stress | First step | Unexplained up | Rise |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Jolt | 30/30 | 3/3 | 30/30 | 0.08285 | 0.06767 | 0.19870 |
| Godot Physics | 30/30 | 3/3 | 30/30 | 0.02436 | 0.02231 | 0.19878 |

The three movement columns refer to the main runs. The extra stress
sets, `edgeStressJ` and `edgeExtra`, repeat six- and ten-support cuts,
the tower, a neighbouring support omission and a secondary cascade.
All observed swaps stayed within the same tick and the cut sample
ledgers balanced. In the main ten-cut cases, Jolt retained 11–12 groups
over 15–16 splits. Godot Physics retained 11–14 over 16–19 splits.

The expanded assembly fixture checks two independent impacts in one
step, a repeated source ID, reordered saves, malformed data, ray hits,
velocity and pose continuity, and a real edit at full capacity. The
rockfall fixture resolves the contacted shape before deferring the
callback. A struck spire can change hosts before the callback executes.
The same five projectiles, required moving contact, secondary damage
check and travel limits remain in use.

### Adverse cases

- The first implementation chose one member per host. The bridge stayed
  balanced on the other support. Both backends failed all three bridge
  cases and the departing bridge viewer. Godot Physics reported 32
  contacts on just one bearing. A limit of 96 still missed the other
  bearing. The structural preset now allows 256 reports on Godot Physics
  compounds of three or more members. Jolt keeps 32. The two-contact
  rule is the same on both engines.
- An early stress trial ejected a squeezed timber post. A later
  instrumented Godot Physics trial recorded a 0.395 m SaltBase rise
  during contact with its tower. Earlier attempts also missed a required
  secondary rockfall hit. Repeated passes cannot exclude rare ejections.
- One Godot Physics run lost a sliding post through loaded terrain. A
  test with its centre 3 mm below a one-sided triangle reproduced a gap
  in the crossing guard on both engines. A grazing segment gains very
  little height when extended backwards. Its query now starts 1 cm
  above the previous centre on shallow approaches. The surface must
  still face the incoming motion. The test checks tangential speed,
  outward motion and a real opening. Final runs retained the original
  1 mm clearance and all solver settings.

## End-to-end measurements

Use the [benchmark protocol](COAST_BENCH.md) with eight requested
seconds plus drain, one repeat, smooth mode and the original tick rate.
The phone used Android 17, Mali-G68, Godot 4.7.1, Jolt, 2340 × 1080,
low profile at 0.75 scale, three seconds of warm-up and ten seconds
between trials. The M5 Pro used Godot 4.8, Metal high, two seconds of
warm-up and a 60 FPS cap. The final and reference Mac runs both
used a measured 3456 × 2104 fullscreen viewport. A different display
area was available during the previous session.

| A16 with template warmup | FPS | Frame p99 ms | First movement ms | Waves |
| --- | ---: | ---: | ---: | ---: |
| Previous ten cuts | 26.48 | 98.40 | 595 | 1 |
| Local joints, ten cuts | 30.76 | 59.47 | 750 | 2 |
| Previous five edits | 29.17 | 70.74 | 516 | 1 |
| Local joints, five edits | 27.68 | 65.31 | 459 | 1 |

These are individual trials. `opt22A` is the [previous warm
reference](TEMPLATE_REUSE.md). `edgePhone` is the latest run. Warmup
is still opt-in. The ten-cut workload completed another wave on the
new build, so the five-hit case is the closer workload match. Both
reached 58 members. The five edit median changed from 59.1 to 63.3 ms.
The single longest split measured 3.46 ms in collapse and 2.39 ms in
the five-hit trial. The latter still had 29 of 222 frames over 50 ms.
Avoid attributing the entire slow frame to splitting.

Without warmup, the earlier local-joint candidate (`jointPhone`, before
the grazing-ray correction) showed substantial variance. Ten cuts
measured 30.52 FPS and 68.20 ms p99 over two waves. Five edits measured
24.51 FPS and 125.71 ms p99, worse than 28.43 FPS and 66.41 ms on
`new22A`. Continuous hits reached 27.72 FPS and 68.65 ms p99 with 16
edits against 25.20 FPS and 98.53 ms with 20 edits. Exploration still
loaded 724 blocks and built 340 meshes. Exploration, streaming, wall
editing and save/reload measured 38.99, 39.12, 39.88 and 36.08 FPS.
The respective frame p99 values were 36.13, 38.54, 44.93 and 40.12 ms.

The final mixed route recovered all 16 saved bodies and recorded 13/13
hits during overlap on the phone. The cut and repair took 57 and 76 ms
against 50 and 66 ms previously. Saving took 112 ms against 117 ms.
Return to the district took 1.87 s against 2.28 s. Both Mac backends
recovered all 16 bodies and hit on every overlapping frame.

| Fullscreen Mac | FPS | Frame p99 ms | First movement ms |
| --- | ---: | ---: | ---: |
| Reference Jolt ten cuts | 60.00 | 19.51 | 99 |
| Jolt ten cuts | 60.00 | 19.89 | 99 |
| Godot Physics ten cuts | 59.98 | 18.84 | 100 |
| Reference Jolt five edits | 60.01 | 18.88 | 201 |
| Jolt five edits | 60.00 | 19.10 | 201 |
| Godot Physics five edits | 59.98 | 19.36 | 201 |

The separate Android recording retained 612 timestamps over 20.88 s.
Its longest interval was 80 ms. The camera and recording workload differ
from the timed trials. With warmup enabled, it observed the first release
after 1.19 s. The Mac recording uses 720 fixed steps with no warmup.
After capture, the demo allows the audio thread to complete its normal
shutdown interval in real time. An earlier fixed-step exit leaked two
looping WAVs and two playbacks. The verbose rerun closed cleanly.

All four final rockfall cases and both sets of 16 demo scenarios passed.
The 17 selected verification steps passed, including 3206 default and
3208 all-feature Rust tests (six ignored in each), 202 Python tests,
21 smoke scenes and API comparison. The standalone server example and
strict documentation build passed. ThreadSanitizer and the dependency
advisory audit were not run.

**Keep the mobile gate open.** Repeat paired trials with the same wave
count and cooling interval. Trace time to the last required ground
collider and first visible motion separately from the total frame cost.
Retain the bridge checks and the adverse cases in the next comparison.
