# R&D 4.7 · Combined replay protocol

Freeze the comparison before screening. Use the same palette, 0.2 m
cells, camera, fixed steps and release build for all arms. The unit
of comparison is one complete synchronous replay.

| Arm | Work |
| --- | --- |
| R | Full face masks, collision columns, cell flood from the floor and aperture scan |
| G, P, F, W | Replace one reference consumer with local face masks, bit updates to collision columns, column flood for fracture, or cached aperture rows |
| A | All four optimisations, each reading the exact edits it needs |
| B | A plus collection in the existing region journal, with no reader |
| C | Collect as in B and dispatch the journal changes in one pass |

A gets the same occupancy and finish information as C. Neither rebuilds
a collider on a recolour. Both use the same local update limits, support
rule, contact step, water exchange and rendering. Log B−A, B−C and A−C
within each group. Only A−C measures the net benefit of coordination.

## Workloads

Use two bounded 64³ fixtures. Cut the front tower, overlap two cuts,
breach the cellar gate, settle and strike again. In the mine drop a
supported span, block the drain and open a bypass. Rebuild derived
state from a mid-fall snapshot. Count quiet ticks and repeat cuts.
Run scale controls with the same 64 writes in one block of a 16³, 32³
and 64³ volume. In the last volume spread those writes across 8 and
64 blocks as well. Alternate splitting and restoring the same supports.

Use one lattice step of vertical descent for every unsupported component
per update. Stop on reconnection to the floor. All cells in flight
translate together. Measure new contacts with the grounded set. This
exact grid rule excludes rotation and sliding. Use the existing two-basin
transfer law with the current through-openings. The experiment measures
coordination within this rule. The separate [Jolt recovery test](../rd04-6-recovery/README.md)
covers continuous poses, granular flow and process termination.

## Acceptance

- Compare every arm with R after every update outside the timer. Require
  exact materials, face orientation and coverage, collision bits, support
  membership, falling cells, contacts, occupancy of the passage, aperture
  widths, water balance, transfer and arrival. Reject a mismatch of one
  cell or one ml. Reject stale steps before applying edits. Check the
  restored state before resuming.
- First screen all six A/B/C orders on Mac. Exclude that process from
  confirmation. Then run two fresh processes per device. Warm all paths
  with the audit. Each process runs the six permutations once in seeded
  shuffled order. Rotate reference and isolated measurements separately.
  Time initial construction separately. Keep every outlier. Record the
  movie in other processes.
- The primary endpoint for each scene is elapsed time from the first
  update through the final post-draw on the owner thread. Count CPU
  preparation, journal work, recovery, submission and frame waits. Also
  report whole CPU replays for all arms and scale controls, frame p50,
  p95, maximum and latency of the first new opening. A post-draw wait
  cannot establish GPU execution time.
- Require at least 5% median paired elapsed savings, at least 10 of 12
  wins and at most 5% median paired regression in both frame p95 and
  opening latency. Require both scenes on A16, then check Mac and S26
  Ultra separately. Report counters and CPU-only changes even if the
  frame test fails. Treat this as an engineering screen. Two processes
  do not support a publication-level claim.
