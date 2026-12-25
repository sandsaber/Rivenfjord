# C4 · Frozen selection protocol

Each device starts three fresh processes. Fit only on the synthetic slab
with a supported cap. Only after fitting generate the arched bridge
and layered spread workloads. Reserve castle and mine inputs for C5.
Keep the driver at the application boundary and the update kernels
in the existing Rust world. No engine default changes.

Choose between full (0), independent local (5) and transient shared (8).
Index them by 0, 1, 2 in the data. Use the submitted command count plus
twice the previous free-cell count. This upper bound accounts for both
old and new positions before deduplication. Use five buckets for 0, 1–64,
65–1024, 1025–8192 and larger batches. The seventh step reloads derived
state and always gets a separate sixth bucket.

After warm-up run four balanced orders on the training slab. For each
bucket use the median per policy. Estimate local uncertainty as the median
absolute residual of the paired independent-minus-shared difference.
Estimate switching overhead as the nonnegative median of rotating minus
fixed costs at the same steps after the first. All paths share the same
state layout. There is no separate conversion buffer.

Start in independent mode. Switch to the lowest estimate only when the
saving exceeds the transition estimate plus local uncertainty. Include
the decision and real transition in elapsed measurements. Keep the
calibration charge separate for amortization. Check all derived arrays
against the full policy outside the timed replay.

Run four balanced orders per process. Report 12 paired totals per device,
each covering the two workloads. As in 4.3 require median savings of at
least 5%, 10 wins out of 12 and no more than 5% median paired p95
regression against **each** fixed policy. Zero microseconds is a possible
quantized reading for an idle callback. Report a retrospective schedule
from dynamic programming over per-step fixed measurements with the same
transition estimate. It is an estimate on sampled costs, not a physical
lower bound on a separate run. This CPU-only test excludes drawing.
