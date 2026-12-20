# Material packs and local reactions

Stage 3 · [Plan](DESTRUCTION_PLAN.md) · [Demo controls](../demo/README.md#explore-and-edit) · [Coast pack](../voxel-core/src/destruction/coast.json)

## Try it

In the hall at landmark **7**, aim at the cedar wall beside the entrance.
Press **T** twice at the same spot, waiting for each edit to finish.
The charred patch is lighter and weaker. On fresh timber press **Y**
first. The first heat pulse dries it. The next warms it and the third
chars it. Cooling preserves damage. Restore with **R** and left-click.
Use **C** to choose any of the seven construction materials. Applying
heat and water from the demo is limited to fixed fortress and yard
pieces. The Rust operations also work on detached volumes. Press **G**
for a [timed fire](WORLD_DAMAGE.md) on a dry beam and **Y** to put it out.

| Local repair · 0.48 m radius | Support failure · 0.63 m radius |
| --- | --- |
| ![Dry cedar chars first. Both patches are repaired.](../../doc/source/images/shattered/timber-repair.webp) | ![The wider charred band fails under the weight above.](../../doc/source/images/shattered/timber-overload.webp) |

The [walkthrough](../../doc/source/shattered-coast.md#record-the-timber-comparison)
includes the capture and encoding commands. The first run restores
the panel. The second keeps the damaged samples under load.

## Representation

The local Tony Goblin checkout at `ef1ece2` uses a dense runtime table,
a normalized pack manifest, and an inactive catalogue distinct from
playable definitions. See [material_table.rs](https://github.com/sandsaber/tony-goblin-game/blob/feat/sand-feel-poc/game/rust-server/crates/world-core/src/material_table.rs)
and [material_pack.rs](https://github.com/sandsaber/tony-goblin-game/blob/feat/sand-feel-poc/game/rust-server/crates/world-core/src/material_pack.rs).
Rivenfjord borrows the table and compatibility model. It uses explicit
IDs and a small JSON document. The runtime has no Tony dependency.

- Substrate identifies the original physical material. The original mesh
  has independent render slots. An occupied sample can override the
  substrate and acquire a construction finish. A cut removes the override
  when it removes the sample. Restore clears thermal history as well.
- IDs 1–6 remain `core:stone`, `core:wood`, `core:brick`, `core:concrete`,
  `core:metal` and `core:glass`. Zero means no override. The shipped
  extension is `coast:charred_wood`, ID 7, construction slot −8.
- The [compiler](../voxel-core/src/destruction/catalogue.rs) accepts schema
  1, at most 64 KiB of input and 64 total materials. Extension entries
  start at 7 and use consecutive IDs. A key contains a namespace, a
  colon and a local name. Use lowercase ASCII letters, digits and
  underscores, up to 64 bytes total. The core namespace is reserved.
- Density uses integer kg/m³, compressive capacity uses Pa, impact onset
  uses J and fracture work uses J/m³. Penetration scales the fracture
  radius. Pieces per metre controls the split count. These values are
  gameplay parameters. The actor scales density relative to stone at
  1,600 kg/m³. `material_load_ratio` takes the scaled substrate density.
  `body_shape` takes the reference density.
- A rule maps an input key and a heat threshold of 1–255 pulses to a
  different output key. Duplicate inputs, unknown names, missing IDs
  and invalid numeric ranges fail compilation. The bundled rule uses
  threshold 2. Moisture absorbs one pulse. Partial damage reduces section
  capacity by half the ratio of peak heat to threshold. A completed
  reaction replaces the physical material and clears the state.
- A brush visits its bounded region in ZXY order. Only affected samples
  receive records in a persistent ordered map. One operation can change
  at most 65,536 states and the volume can retain that many. Limits
  are checked before writes. No frame callback advances idle reactions.
  The demo schedules two follow-up brushes per local fire. The core
  has no autonomous spread, fluid transport or global temperature field. Identical event order gives identical
  results independent of worker timing.
- A mixed section starts from cached original counts and adjusts them
  from modified pages and sparse damage. Body mass and moments use the
  occupied field regardless of collider budget. Splits transfer thermal
  state to the same owner as the original sample.

## Standalone and save compatibility

Use `Catalogue::compile(json)` once per content set. Pass the shared
result to `Blueprint::instance_with_catalogue`. The shipped extension uses
`Catalogue::coast()`. Older Rust callers of `Blueprint::instance` retain the
six-material table, old IDs and original RVD1 writer. Hosts must agree
on the source identity, substrate and calibration as well as the table.

RVD2 records include the canonical table and version, sorted sparse
states and the original model-space edit data in a checksummed LZ4
envelope. Receivers compare manifest bytes and validate the payload
with `delta_mode_with_catalogue` before calling `fork_delta` on a matching
template. Field restoration checks source identity and occupied samples.
Reordering definitions preserves compatibility. Changing physical
parameters, keys or rules rejects the record. Keep the matching pack
with the world. The new reader accepts RVD1 and restricts those records
to the original six IDs. **An old binary cannot open RVD2.** Preserve an
original checkpoint before upgrading. RVT1 template data is unchanged.

Run from `rust/` with the release library copied to `demo/bin/` for Godot.

```sh
cargo test --locked -p voxel-core --test destruction_elements
cargo run --locked -p voxel-core --example material_replay
godot --headless --path demo --script res://tools/elements_check.gd
```

The [loopback example](../voxel-core/examples/material_replay.rs) compares
two independently loaded catalogues, constructs a repair, heats timber,
detaches a panel and sends its delta over local TCP. A second heat pulse
on the receiver completes the reaction. The example uses a 64 KiB frame
limit for this fixture. General multiplayer authority and sequencing
remain in stage 8.

## Verification on 20 December 2026

The [surface benchmark](COAST_BENCH.md#compare-full-surface-rebuilds)
exercises a normal edit with no active reaction. Both builds retained
257,166 vertices and identical sample and piece counts. The
[per-model results](benchmarks/materials.json) give the following
sums of medians.

| Device | Stage 2.1 baseline, ms | Stage 3, ms |
| --- | ---: | ---: |
| M5 Pro, Godot 4.8 | 9.920, 9.891 | 9.950, 9.884 |
| Galaxy A16, Godot 4.7.1 | 60.929 | 65.303 |

Mac trials 1 and 4 used the previous library, 2 and 3 the new one.
`surfaceNewA` is the earlier phone reference and `surfaceElementA` the
first material build. The phone measurement was 7.2% slower in this
single comparison. It cannot establish a sustained regression or frame
rate. The subsequent pack error-handling fix and cedar finish passed
the functional device test. The phone timing was not repeated.

The door fixture passed with both desktop physics backends and on the
A16 with Jolt. The object retained 544 solid samples through charring.
The standalone TCP fixture transferred 14,203 bytes. Its second pulse
changed 64 samples, reducing panel mass from 647.30 to 613.55 kg.

The first material build passed the 30 primary motion cases and three
viewer departures on each backend. All 180 primary cut ledgers
balanced with zero swap skew. After extending the Japanese and Chinese
font subsets, both controls checks passed. The ordinary rockfalls and
Jolt cascade passed. The extra Godot Physics cascade missed the secondary
hit twice. In a paired repeat the stage 2.1 binary also missed it, while
the new build registered seven. This intermittent issue remains open.
