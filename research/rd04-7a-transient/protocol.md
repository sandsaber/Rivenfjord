# R&D 4.7a · Transient dispatch protocol

Use the [4.7 workloads and gates](../rd04-7-grouping/protocol.md).
Freeze the following changes before the first Mac screen.

- A lets each of four consumers read the writer's exact changes.
- C dispatches once from the latest retained journal entry.
- T dispatches once from the writer's batch and retains no journal.
  C and T share the same loop. All three pay for the writer's normal
  consolidation of overlapping moves and edits.
- Start each replay with an empty journal. Compare all three paths
  with R after every update outside the timer. Require equal changes,
  mask work, occupancy, contacts, support, openings, transfer, water
  volumes, reloads and face payloads. Compare the three recordings
  within each device. Reject mismatches before making performance claims.
- Require a nonzero journal timer for C across each replay, no journal
  time for A or T, and equal retained array bytes for A and T at every
  step. Reject any measured batch above 65,536 changes. At 65,537 C
  falls back to independent processing. Cover both cases in Rust tests.
- Run a six-order Mac screen, exclude it, then use two fresh timing
  processes per device. Each runs every permutation once with seeds
  47031 and 47032. Use the same camera and draw waits as 4.7. Warm all
  routes before measurement. Capture A, C and T in separate processes.

The primary comparison is T against A for 24 updates through the final
post-draw. Use the median of 12 within-group savings, require at least
5% and ten wins, and allow at most 5% median regression in frame p95
and gate opening response. Check both scenes on A16 first, then Mac
and S26 Ultra. Score T against C separately. A win over C alone cannot
justify switching synchronous readers to T. Keep quiet and scale tests
as secondary CPU measurements. Retain all outliers and report failures.

## Sensitivity check added after the initial Mac timings

Five complete castle groups in the first Mac process took about 196 ms
per replay. Most replays in the second process took 22–27 ms. One
group spans the change. Keep all original samples and the decision
rule above. Repeat both Mac timing processes once after the build and
device tests finish. Report this repeat separately. Do not select a
faster process, pool the two sessions or use the repeat for promotion.

## Capture diagnostic added after the initial image comparison

The first mine JPEG on A16 differed in T. Keep the primary capture
and its failed exact-image check. Repeat all three capture processes
on A16 once using the same APK. Compare each arm with itself and
with the other arms. Report both sets, with no change to the original
measurements or gate.

The repeat changed frames at the start of the independent arm too.
As a separate diagnostic, hold the initial scene for eight post-draw
signals before capture on A16. Keep the physics clock, camera samples
and commands unchanged. This check cannot replace the original gate.
