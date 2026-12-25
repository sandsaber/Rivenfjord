# C5 · Confirmation protocol

Freeze the [C4 selector](../c4-policy/protocol.md) and its synthetic
calibration before loading either scene. Keep the 24 original [castle
and mine updates](../rd04-7-grouping/protocol.md) as a regression prefix.
Close and reopen the passage four times, then leave eight ticks without
new commands. Both traces have 40 steps. No validation result can change
a coefficient during evaluation.

Use the same 64³ materials, camera, fixed simulation clock, 0.2 m cells,
water heads, Jolt probe and face submission for full, independent,
shared and adaptive. Each unsupported component descends one cell per
update until contact with the supported set. Use the same two reservoirs
and opening law in all arms. The Jolt query checks the central 4 × 5 × 5
cell passage. The voxel solver owns support, vertical descent and water.

The full reference and each other arm must agree at every step on cells,
face masks, columns, grounded and moving cells, contacts, openings, flow
and volumes. Verify the Jolt envelope on every rendered step. Check that
a fresh process accepts a saved falling state before step 7, rejects the
previous command and agrees with uninterrupted execution through step 40.
Each timed arm includes checkpoint encoding and reconstruction at the same
boundary. The separate process-restart check runs outside the timer.

Use three fresh processes per device. Warm all four arms and rotate through
four balanced orders per process. Report 12 paired totals per device and
scene. Record cold setup separately. Measure from the first update loop
through the final post-draw, including scheduling and waits. Keep all
outliers. Measure latency to the first newly opened passage from the start
of the corresponding step through post-draw. Use the same interval for
the p95 comparison as the complete frame sequence, including waits.

Compare shared with independent first, then adaptive with
each fixed local policy. Require at least 5% median paired elapsed savings,
10 wins in 12 pairs and at most 5% median paired regression in both frame
p95 and first opening latency, on both scenes on each device. Report full
versus local separately. A failure leaves the fixed local policy in place.
Captures use separate processes. Display intervals do not establish GPU
execution time or a screen refresh rate.
