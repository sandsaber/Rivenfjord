# PurrHash · Engine default and possible standalone crate

**Status.** PurrHash lives in [voxel-core](../rust/voxel-core/src/destruction/field/purr.rs).
It is the primary fingerprint for Rivenfjord's opt-in edit-page sharing.
The default policy uses exact direct comparison for up to eight live
page references and four-lane PurrHash above that limit. Godot callers
can omit the strategy in `RivenVolume.share_edit_pages(fields)`. Rust
callers can pass `Strategy::default()`. Explicit comparison modes remain
available. No repository split, crate publication or public release has
taken place.

Keep this choice scoped to edit pages. An index hit still requires equal
change counts, distances and paint before pages can share storage.
The keys are process-local. Do not use them for archive identity, network
validation, cryptographic protection or compatibility with upstream hashes.

## Benchmarks to preserve

The [4.2e study](rd04-2e-purr/README.md) measured 12 matched groups per
device through the real brush API. The following medians are in µs for
64 panels with distinct edit positions. The warm query follows one
additional edit per panel. The total includes both edit rounds and
both lookups. Each pair gives XXH3 → PurrHash.

| Device | First lookup | Warm lookup | Two rounds including edits | Warm wins for PurrHash |
| --- | ---: | ---: | ---: | ---: |
| Mac M5 Pro | 22.5 → 79.5 | 22 → 25 | 349.5 → 406 | 0/12 |
| Galaxy A16 | 160 → 211.5 | 130 → 106.5 | 1,675.5 → 1,689 | 10/12 |
| Galaxy S26 Ultra | 30 → 46 | 29 → 26 | 430 → 446.5 | 12/12 |

No pages matched in that workload. PurrHash processed 89,344 of
557,056 payload bytes on the warm query and retained 19,584 bytes
of keys. XXH3 won the first lookup and the two-round median on all
three devices. With 64 identical edits the direct scan won the warm
lookup on every device. The five-panel film reduced edit payload
from 60 to 12 KiB, plus 432 B of keys. Exact sharing provided that
saving regardless of the index method.

Keep the [per-group timings](rd04-2e-purr/timings.csv),
[work counters](rd04-2e-purr/work.csv), [summary](rd04-2e-purr/summary.csv)
and [replay commands](rd04-2e-purr/README.md#reproduce) together.
The earlier [4.2b microbenchmark](rd04-2b-packed/README.md#should-we-hash-blocks)
excludes index construction and uses late misses. Keep it separate.

## Final tests before extraction

1. Replay long-lived edits from another project with its own dirty
   ranges. Measure real hit rates, distinct candidates, paint changes,
   early misses, quiet queries, saves and reloads. Test a new workload
   on ARM64 and x86-64. Keep calibration and evaluation inputs separate.
2. Compare private storage, direct lookup, XXH3, scalar and four-lane
   PurrHash, and the adaptive path. Include MeowHash on a supported host.
   Account for invalidation, copy-on-write, key memory, temporary index,
   first query, p95 and full sequence cost. Report losses too.
3. Require byte-exact results on collisions, short pages and forks.
   Establish a repeatable net benefit over the best fixed alternative
   where page sharing is needed. A single warm lookup is insufficient.
4. If these conditions hold, extract a small Rust crate in a separate
   repository with a byte-slice and dirty-range API, a scalar reference,
   portable acceleration, a benchmark harness and documented limits.
   Keep the Godot adapter, volume ownership and material rules in
   Rivenfjord. Decide the crate name, version and publication separately.
