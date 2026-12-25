# R&D 4 · Results and decisions

The [scheduled studies](../rd04-plan.md#stages) from 4.0 through 4.7b
are complete. Four local changes reached engine defaults in the
[rollout](../rd04-rollout/README.md). Neither shared change tracking
nor partial face publication met the threshold for replacing the
existing renderer across both scenes and three devices.

The [paper hypothesis](../adaptive-grouping.md) remains open beyond
bounded, synchronous edits. A smaller dirty set can save CPU work.
It does not guarantee shorter frames when rendering and display
pacing dominate. The results here support a technical report. A
claim of novelty would need a broader prior-art review and independent
reproduction.

## What shipped in the codebase

| Path | Current behaviour | Scope |
| --- | --- | --- |
| [Greedy cube builds](../rd04-rollout/README.md#greedy-cubes) | Sample alpha transitions before choosing packed masks or scalar traversal. | Applies to supported padded sizes. Fragmented inputs can still favour the forced scalar path. |
| [Dry grains](../rd04-rollout/README.md#dry-grains) | Skip a settled dense bed until an edit wakes it. Keep advancing its tick. | The active queue remains a separate option. Both schedules retain directional bias. |
| [Mass queries](../rd04-rollout/README.md#mass-queries) | Reuse unchanged page sums in the default Godot query. | Native body frames and saved angular motion retain their existing conventions. |
| [Palette edits](../rd04-rollout/README.md#bounded-palette-changes) | Bound the work using submitted batch size. | Synchronous grids only. The fitted selector remains experimental. |

The rollout won every measured installation pair on the three devices.
Galaxy A16 installation time fell by a paired median of 20.8%, while
the entire frame sequence improved by 4.9%. S26 Ultra showed a repeatable
p95 regression despite lower installation cost. Retain the scalar override.

## What the experiments established

- [4.0](../rd04-method/README.md), [4.1](../rd04-1-journal/README.md)
  and [4.2](../rd04-2-shared/README.md) separate edit cost from stale
  work and publication. Revisions protect delayed readers. The playable
  mine still requires an explicit switch for that journal.
- [4.1a](../rd04-1a-timber/README.md), [4.2a](../rd04-2a-grains/README.md)
  and [4.4](../rd04-4-deck/README.md) connect illustrative timber
  strength, deposited material and water. The active queue lost all
  36 paired wet releases against dense stepping with sleep.
- [4.2b](../rd04-2b-packed/README.md), [4.2c](../rd04-2c-room/README.md),
  [4.2d](../rd04-2d-inertia/README.md) and [4.3a](../rd04-3a-hybrid/README.md)
  tested surface packing, support connectivity, inertia and cuts in
  baked pieces. Local costs depend on the shape and the query. A cut
  affecting one patch can detach remote material.
- [4.2e](../rd04-2e-purr/README.md) retained three shared pages instead
  of fifteen for five identical carvings. Exact comparison still
  confirms matches. [PurrHash extraction](../PURRHASH.md) stays separate.
- [4.3](../rd04-3-selection/README.md) tested a cost model against
  full, local and hindsight paths. The simpler bounded rule remains
  available alongside the research selectors.
- [4.5](../rd04-5-dispatch/README.md) favoured the direct CPU path for
  the small coupled deck in all 36 comparisons against each alternative.
  Batching independent inputs reduced synchronous GPU cost per job.
- [4.6](../rd04-6-recovery/README.md) recovered 408 ticks of falling
  timber and 300 late observer views per device. The stop occurred
  before contact with water. A later [mine experiment](../mine-rejoin/README.md)
  recovered an active Jolt contact in a fixed gallery. Recovery during
  region eviction remains open.

## Combined test

| Stage | Candidate and reference | Result |
| --- | --- | --- |
| [4.7](../rd04-7-grouping/README.md) | C retains history. A reads the writer batch independently. | A saved CPU time over full recomputation. Adding the journal cost more CPU time on both scenes on all devices. |
| [4.7a](../rd04-7a-transient/README.md) | T borrows a single change set. A remains the baseline. | T avoided journal overhead. The median time spent tracking changes in A stayed below 0.4% of rendered time. |
| [4.7b](../rd04-7b-faces/README.md) | P updates face ranges. H also allows full writes. F rebuilds all visible faces. | P saved 78.9% of submitted face bytes in the castle and 70.0% in the mine. H saved 4.11% elapsed time in the A16 castle. No arm reached the complete gate. |

The [24 comparisons](comparisons.csv) cover four candidate/reference
contrasts, two scenes and three devices. Each uses 12 matched groups.
P and H share a baseline within 4.7b. The comparisons are dependent.
The renderer also changed between stages, so compare policies within
a stage. A timing pass requires at least 5% median savings, ten wins
and no more than 5% median regression on either frame p95 or opening
latency. The separate image checks still apply even if timing passes.
The last two studies recorded small image differences on mobile.

## Recheck without a device

Run `python3 research/rd04-results/check.py` from the repository root.
It reads the committed CSVs with the Python standard library. It
checks page sharing, the rollout, wet grain scheduling, dispatch,
restart and observer continuity. It reconstructs the last three
studies' within-group timing decisions and checks full publication
volume across stages. Use `--write` to regenerate the comparison
table after an intentional data change.

The check cannot revalidate GPU contents, reconstruct private captures
or replace a fresh hardware run. Each linked study gives its own
protocol and limits.

## Next decision

The [streamed mine](../streamed-mine/README.md) has since exercised
boundary edits, a water route and a local restart. The
[next goal](../PLAN.md#next-goal) combines streaming with independent
water volumes. Keep independent readers and a full-publication control
when repeating the comparison. Record which stage consumes the response
budget. Open a fifth research series if that workload exposes a specific
unresolved limit. The current data do not establish which of GPU
bandwidth, submission overhead, streaming or continuous physics would
justify it. No release is scheduled.
