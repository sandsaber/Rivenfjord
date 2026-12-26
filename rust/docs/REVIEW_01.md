# Review 01 · Findings and decisions

The review covered revision `a62d4f22d`. The identifiers below refer to
that review. Severity describes the reachable failure. A source-level
hazard alone does not establish a process crash, a time saving or an
exploitable input.

## Critical findings

| ID | Result and verification |
|---|---|
| P0-1 | A Rust destructor still drops its fields. Take and forget only a leftover Godot reference during thread teardown. Normal ticket release retains its existing ownership path. The invalid teardown order is hard to force in a smoke test. |
| P0-2 | An indexed mesh can omit UVs. Bake with zero UVs for missing entries. The blocky parity scene exercises this path. |
| P0-3 | Snapshot metadata before calling scripts. Release the owner borrow before graph notifications. Collect a completed bake once, then emit from the poll or defer notification from a bound reader. Exercise callbacks that re-enter their resource in both binding configurations. |
| P0-4 | Detect self-aliasing by instance ID. A whole-channel self-copy does nothing. Overlapping copies, downscaling, metadata, selection and arithmetic read from a snapshot. The binding does not register several example names from the review. The smoke tests call the actual methods. |
| P0-5 | Reject nonfinite rays, negative ranges and zero directions before traversal. Use double-precision crossings and checked grid steps. Preserve tie order and the negative-boundary rule. Very long valid rays still cost one visit per crossed cell. |
| P0-6 | Validate the complete 11-byte records before allocation, reject invalid ranges, replace the zero quaternion with identity and publish a decoded block only after the trailer check. Validate counts and transforms before appending. The old decoder stopped at the first truncated layer, so a short header alone could not allocate every declared layer's transforms. |
| P0-7 | Use cell coordinates for the cache. Only owners write reusable corners. Match the packed material data and the LOD border mask on reads. A table test checks every referenced edge of all 512 cases. Equal endpoint values cannot explain a negative index for a valid case. A defensive triangle guard remains. |
| P0-8 | Handle NaN clamp bounds in both evaluators, check block and world bounds before shifting, and require an SDF output for a graph brush. A huge subdivision cannot divide a positive smaller axis, so it already falls back to one section. |
| P0-9 | Worker departure updates the live count on unwind. Joining a failed worker no longer raises a second panic from shutdown. This does not promise recovery from an allocator abort. |
| P0-10 | Unmap on early return, suppress empty water draws, copy frames only when saving, and forward renderer errors to the draw caller. The native tests cover resident ranges. GPU device loss and failed capture on a live device remain unverified. |
| P0-11 | Use Cargo workspace member IDs to skip first-party crates in both packagers. Vendored FastNoiseLite also has no registry source and must keep its attribution. Test both a local member and a vendored dependency. |

### Seam measurement

A separate build of the original Rust source and the patched half-space
fixture in `voxel-core/tests/parity_suite.rs` both produced 338 regular
triangles and 72 seam triangles. Regular vertices stayed at 676. Seam
vertices fell from 120 to 84 (30%). The 8,640 bytes of indexed seam
positions, normals and CUSTOM0 values expanded in draw order matched
exactly. This fixture measures vertex count only. There is no general
factor-of-two or frame-time claim.

The textured regression compares reuse enabled and disabled on all six
faces with margins 0 and 0.02. It checks positions, normals, CUSTOM0 bits
and both packed CUSTOM1 words. Regular-cell C++ fixtures remain unchanged.

## Other corrections

- **Scheduling and publication (3.1, 3.2).** Work notifications use a
  generation predicate. One worker refreshes priorities and sorts outside
  the queue lock. Loads and meshes use committed viewer positions. Paused
  persistence gets a temporary worker. The next terrain tick continues to
  follow the engine count as documented in [HEADLESS](HEADLESS.md).
  The fixed-LOD draft indexes the resident dirty prefix and filters retired
  payloads once. Topology changes hold back edits that would remove a
  required payload. A compatible refresh still advances ahead of streaming
  geometry. A blanket barrier delayed the smoke fixture from one update to
  110 and was rejected.
- **Storage and generation (3.2).** Region metadata uses typed JSON and a
  unique staged file. Size rounds to a representable power of two up to 128.
  Sector capacity is a separate constraint. Journal flushes call `sync_data`.
  Publication keeps the staged handle across rename to avoid a fallible
  reopen after commit. Directory sync is best effort on Unix after commit.
  Windows replacement and machine power loss need platform tests.
  Dense-channel bytes count against decode limits before allocation.
  Legacy metadata loss propagates to the loss-aware reader. The modifier
  snapshot clears the coarse completion hint even for a shape between
  samples. Mesh sampling is limited to the baked domain, so growing its
  world AABB alone would not extend the distance field.
- **Native adapters and tools (3.3).** Validate compound inputs before
  rotation and release staged bodies on refused retirement. Oxijolt also
  validates body settings before FFI. A failure to add a freshly staged
  handle after retirement faults the server and requires rebuilding it.
  Empty cooked terrain keeps its record revision for reattachment while
  exposing no collider. Bound pending handshakes and malformed Castle
  commands. Reject stale explicit epochs. A joined lockstep participant
  is still required. Host reads are bounded and checkpoint publication
  takes a file lock. Android uses the actual debug output directory and
  gives Cargo the requested library type. Capture waits for audio using
  the parsed mode.
- **Hot paths (4).** Graph outputs reuse their slice capacity. FastNoise2
  cache entries include the seed. Uniform cubes skip expansion and keep
  both material slots. Single spatial guards release their own slots.
  Replication skips scans for clean paging and bookkeeping, retires peer
  records for unloaded edits and compares decompressed bytes during
  catch-up. Generated refresh charges stream probes to the per-call
  budget. Its pending count includes candidates awaiting that check.
- **Boundaries and checks (5–6).** Compact graph import moved to the core
  with old-export regression tests. Core forbids unsafe code. Test-only
  capacity injection stays out of normal builds. The verification script
  covers both native packages and all five audit inputs. Formatting names
  workspace members explicitly because `cargo fmt --all` follows the
  excluded vendor path. Godot bindings have their own unwrap baseline.
  The three remaining expects are conversions of Godot format constants.
  See [fuzz targets](../fuzz/README.md) and the [updated experiments](../../research/ENGINE_PLAN.md).

## Integration observations

The verification script stopped first on a moved graph test reference
and later on the ordering assertion below. After each correction the
affected checks ran again. The final all-feature suite and the remaining
build, Python, Godot and API steps ran separately.

| Local check | Result |
|---|---|
| Workspace, default features | 3,457 passed, 9 ignored. The changed concurrency test also passed separately. |
| Workspace, all features | 3,460 passed, 9 ignored |
| Standalone world, native host and Jolt | 2, 14 and 66 passed respectively. One Jolt benchmark ignored. |
| Python 3.14 | 481 passed |
| Godot 4.8 headless | 20 checks on the default build, all 21 with script callbacks |
| Registered API against `44ef4bf1e` | Zero differing declarations. The reference still has 19 missing methods, 36 properties, one signal and 22 constants. |
| Builds and lint | Debug and release workspace builds, formatting, Clippy and the port manifest passed. |

The two macOS ZIPs contain the same library as the demo. Packaging builds
`-p voxel-gdext` in release mode. The workspace build additionally unifies
dependency features across packages, so its binary can differ.

- The streaming test asks whether a stream mesh jumps ahead of an edit.
  In 63 of 80 stress runs the old test rejected three edits in the same
  update. A previous stroke still had a mesh to publish. The revised test
  checks the complete edited prefix, then requires at least one real
  mixed batch. It passed 160 repeated runs in an ordinary all-feature
  build. This does not substitute for an instrumented TSan run.
- In the packaged assembly check, 15 simulated seconds could elapse
  while background work was still pending. The watchdog now measures
  15 seconds of wall time. Both capture mode spellings wait for the mixer.
- The final macOS arm64 demo ZIP passed 32 packaged checks with Jolt.
  The two Rockfall routes ended at 3.120 m and 1.937 m after recontact.
  An earlier package run failed at 0.885 m against the same 1 m minimum.
  Final displacement varies between runs. Keep reporting failed trials
  separately from peak motion as in `scripts/physics/rockfall_report.py`.
- Both Android debug libraries cross-compiled for arm64. This is a build
  check only. No device performance or compatibility claim follows.
- All ten fuzz targets built with Zstandard. The five added targets and the
  block and region targets ran their seed inputs without instrumentation.
  This checks the harness and examples only.

## Decisions left open

| Finding | Constraint and next discriminating check |
|---|---|
| Unbounded key history | `VoxelTerrainDataView::block_revision` promises an exact counter per coordinate after removal. Discarding tombstones can accept an old observation after removal and reinsertion. A map-wide counter invalidates disjoint transactions. Choose a new public revision contract or durable history before bounding memory. |
| Publication backlog and completion quarantine | Dropping arbitrary entries can lose lifecycle notifications, topology dependencies or retry ownership. Measure sustained backlog and define producer backpressure and event replacement rules before adding a cap. |
| Spatial fairness | A waiting batch currently permits readers of its free region. Blanket writer preference could deadlock nested readers. Define admission and reentrancy rules before replacing shared wakeups. Poison recovery needs an invariant per owner. |
| Other performance proposals | Measure warp construction, rotated brushes, gradient and mask caching, allocation costs, lock duration, HUD drawing and queue clones independently. The changed paths do not establish which dominates a real frame. |
| Public interfaces and packaging | Separate extraction of terrain, storage, research scenarios, shared pools and editor features needs an API and save compatibility matrix. The demo loads scripts under `tools/` at runtime. Packaged checks and Android labs also depend on that tree. A blanket exclusion would remove required files. |
| Repository policy | Existing device profiles, translations, dependency pins, workflow enablement, third-party action pins, historical benchmarks and local checkpoints are unchanged. Workflow permissions are read-only. Further sanitizer coverage, long fuzz campaigns and release hardening remain separate work. |
