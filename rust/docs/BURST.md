# First movement during simultaneous edits

20 December 2026 · [Plan](DESTRUCTION_PLAN.md) · [Trial data](benchmarks/burst-scheduling.json) · [Protocol](COAST_BENCH.md)

**The A16 frame target remains open.** Use the same render scale, 60 Hz
physics, observation window and input count on both sides. All timing
rows are individual runs. The reference is `6ff7bd0b8`. The demo changes
in this pass use the same release extension as the reference.

## What held up the first release

A diagnostic A16 run with prepared templates had ten edits in flight.
At 71 ms the district selected CrownBase, which had 17 tiles left and
no moving bodies reserved. It finished at 404 ms. The next group was
ready at 641 ms. Movement was first observed at 709 ms. These are
example times for one order of worker completion. The diagnostic version
recorded phases and remaining tiles and printed them after first release.

During the initial scheduling turn the district now collects provisional
fields before starting their hidden tile uploads. If several independent
groups arrived in the same display frame, a ready group with reserved
bodies can go first. Among such groups the fewest outstanding root tiles
win, with input order breaking ties. A ready static edit can yield one
selection turn while other workers finish. After the first choice the
district resumes its usual ready ordering. A later input frame closes the
opportunity to overtake. The temporary install priority expires on commit
or cancellation. The existing limit of three priority turns per ordinary
install still applies.

The existing dependency sets, terrain checks, capacity limits, cancellation
and physics swap stay in effect. The shared span still needs both piers.
The [handoff fixture](../demo/tools/handoff_check.gd) presents a completed
wall edit before a tower cut, delays the second worker, then repeats
with a later input. It checks notification order, save exclusion, final
saveability and release of temporary priority. The topology reported by
one and four workers agreed on both backends.

## A16

SM-A166B, Mali-G68, Godot 4.7.1, Jolt, low, 2340 × 1080 at 0.75 scale.
Eight seconds requested, three seconds of warm-up and ten seconds
between trials. Both warm comparisons used `--warm-templates`. All 175
preparations were ready when play started.

| Route | Build | FPS | Frame p99 ms | Movement ms | Frames over 50 ms |
| --- | --- | ---: | ---: | ---: | ---: |
| Ten cuts, two waves | Previous | 30.76 | 59.47 | 750 | 20/430 |
| Ten cuts, two waves | Current | 30.08 | 65.82 | 540 | 23/429 |
| Five edits, one wave | Previous | 27.68 | 65.31 | 459 | 29/222 |
| Five edits, one wave | Current | 29.12 | 58.68 | 497 | 16/234 |

Movement for two waves uses the lower of the two observations, as in
the benchmark. The current second value was 623 ms against 771 ms
previously. The five-edit median latency went from 63.3 to 50.3 ms,
but the first motion in this staggered scenario was later. The scheduling
rule only applies to concurrent requests. Do not infer a throughput gain
for every route from the faster simultaneous release.

With normal startup, a candidate before the input-frame restriction
(`fairA`) completed one ten-cut wave at 29.91 FPS, 57.27 ms p99 and
592 ms to movement. Its five-edit trial reached 28.52 FPS and 69.99 ms
p99. Continuous edits ran at 27.50 FPS with 18 accepted hits. Exploration,
wall edits, streaming and saves measured 38.95, 39.64, 33.57 and 36.38
FPS. Their p99 values were 42.78, 45.65, 44.63 and 39.79 ms respectively.
The earlier stream route was faster at 39.12 FPS. Exploration retained
724 loads and 340 meshes. The final mixed route recovered all 16 saved
bodies and hit on 14/14 overlapping frames. Cut, repair, save and return
took 68, 78, 118 and 2287 ms. The previous return took 1872 ms.

The real-time Android recording used a different camera and observed
first release at 1319 ms with templates enabled. It retains all 587
timestamps over 20.93 seconds and the longest gap was 89 ms. The Mac
capture used fixed 60 Hz steps with templates off. Both movies are
excluded from the performance tables.

## Mac

Apple M5 Pro, Godot 4.8, Metal high, measured fullscreen 3456 × 2104,
two seconds of warm-up, VSync off and a 60 FPS cap. The reference and
current Jolt ten-cut runs held 59.99 FPS. Their frame p99 was 19.32
and 19.41 ms, with 99 ms to first motion in each. For five moving edits
the same values were 18.93 and 19.27 ms p99 and 201 and 199 ms to
movement. Both final physics backends restored 16 bodies and every
overlapping ray hit on the mixed route.

## Regression notes

The first selection prototype passed both 30-case matrices. A subsequent
Godot Physics matrix failed two main runs and one viewer departure.
Another recorded a late 4.27 m timber ejection during a single tower
cut, where simultaneous selection is inactive. Jolt passed those
matrices. Keep the 0.25 m rise limit and the full traces. The extra
cross-section experiments are labelled `sectionPrimary`, `sectionTrial`,
`grainGate` and `protectedTrial`. One produced a 1.89 m ejection. They
remain outside the runtime. Allocating half of the frame budget to the
first group also increased slow frames in an exploratory run and was
discarded.

An intermediate standalone brush test under concurrent load installed
8 of 16 colliders on the publication frame. An intermediate rockfall
run missed secondary damage on Godot Physics. All four final rockfall
tests passed without changing their criteria.

The final concurrent runs (`burstFinalJ` and `burstFinalG`) passed
30/30 on Jolt and 29/30 on Godot Physics, plus 3/3 viewer departures
on each. The failed case was the single tower with a neighbouring
wall omitted. A subsequent sequential Godot Physics comparison passed
30/30 and 3/3 on both `previousTimed` and `queueTimed`. Those passes
do not erase the earlier ejection. All recorded support ledgers balanced
and no swap spanned two physics ticks. Investigate the loaded post
between the eaves and gate with continuous per-contact traces.

The final 16 demo scenarios passed on each backend. Verification completed
17 steps, including 3206 default and 3208 all-feature Rust tests, six
ignored per run, 202 Python tests, 21 Godot smoke scenes and API comparison.
The standalone example and strict documentation build passed. ThreadSanitizer
and the dependency advisory audit were skipped.
