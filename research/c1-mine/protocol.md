# C1 comparison protocol

Run the same 480 ticks on all 16 resident Deep Shift pages. Each accepted
brush changes one or more columns. Tick 62 repeats a cut. It must cause
zero rebuilds. The three policies share the renderer, support test,
water integrator, camera and two simulation steps per draw.

- Full rebuilds the bed and all resident page meshes and collision shapes
  after each successful brush. It checks both remaining spans.
- Independent records a column and a 16-bit mask of removed levels
  once, then visits the changes separately for padded pages, support
  and bed elevation.
- Shared consumes the same temporary list in one loop. Each consumer
  still checks its own dependencies. Both local timers include recording
  the list. Neither retains a history.

Cut four cells above the bed at tick 300. In the Rust test keep a second
world intact there. Its water must match until the span approaches
the flow and diverge before the next brush. Restore each policy in flight
at tick 312. Rebuild the dense pages and compare both halos.

Reject any mismatch in the 480 state rows, including release ticks, roof
heights, signed flows and water fingerprints. Require exactly 53,760,000 ml
at every tick. Compare the cart and walker clearance probes and hashes of
published mesh arrays, collision faces and snapshots in separate capture
runs. Check output equality within each device before comparing devices.

Time the rendered runs without frame capture. Record setup separately,
the work of each two-tick update, the draw interval, page publications,
bytes copied from page buffers and sampled process RSS. Report the full
trace and edited frames separately. Display waits and sampling can dominate
these numbers. Keep the 30 Hz grid step even with no new edits.

For isolated brush costs warm all three policies and run all six orders.
For each brush time 32 replicas together. Exclude initialization, advancing
water, mesh publication, capture and display waits from this microbenchmark.
Compare within-order differences on each device. Six orders are exploratory.
Treat disagreement in sign as inconclusive. Require an independent
end-to-end replication before recommending a change to the default.
