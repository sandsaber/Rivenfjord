# Dispatch comparison protocol

Use the [4.4 deck](../rd04-4-deck/README.md), wet pine and dense grain
updates with whole-bed sleep. Preserve the seed, 60 Hz simulation,
pressure rule, dig tick, material counts, Jolt bodies and camera.
Test these three integer operations where the next CPU consumer needs
the answer during the current tick.

1. Label occupied stock samples by fracture half.
2. Count the sand and gravel connected to the bottom of each 2 × 2
   group of fine columns.
3. Apply the signed face transfers to all water columns in millilitres.

Keep bending, fragment extraction, contact and force integration,
grain conflicts, pressure, transport decisions and floating-point
flux evaluation on the CPU. The measured rates apply to this split.

## Procedure

- The direct arm keeps the original algorithms. A second arm uses
  the owner and one persistent CPU helper. A third uses a local
  hardware compute device with blocking readback. A fourth diagnostic
  arm runs the worker packet format on the owner alone.
- Run one fresh process per main arm on each device. Measure the live
  scene separately from capture. Store its Jolt point inputs in local
  memory and use the exact same inputs for every replay in that process.
- Before timing, compare all four arms against the original step for
  every tick. Check every returned kernel word against a serial reference,
  state, force vectors, free surface, measured outcomes and both ledgers.
  Reject any missed, corrupt or substituted result. No tolerance for a
  change of one millilitre or grain. Compare within each device.
- The audit warms every route. Run four groups per process, twelve per
  device. Shuffle all six main orders twice with seed 4507 and rotate
  the packet diagnostic through all four slots. Reset the deck and
  helper before each run. Report setup separately.
- The primary measurement starts before the first replay step and ends
  after the last result and counters. Include packet preparation, calls,
  helper joins, GPU transfers, synchronization and readback. Exclude live
  body integration, rendering and recording. Report the live owner cost,
  visual update, frame p95 and maximum separately.
- Also group 1, 8 and 64 audited inputs into a single GPU submission.
  Use five iterations per batch. These independent snapshots come from
  different ticks. A future step cannot wait for later input in live play.
- Retain the direct default unless a candidate passes all checks,
  saves at least 5% median paired time, wins 10 of 12 pairs and increases
  live frame p95 by at most 5% on each device. Treat this as a screen.

A Mac pilot caught a shared timing array between live GPU dispatch
and the untimed audit. Reset the counters at the boundary, require
exact submission counts, and exclude this pilot.
