# R&D 4.7b · Face publication protocol

Freeze the comparison before screening. Replay the two [4.7 scenes](../rd04-7-grouping/README.md)
with independent change readers (arm 5). Keep palette, lighting,
camera, water and physics identical. Use the same reusable MultiMesh,
64-byte record and render-thread upload API in every arm.

| Arm | Build | Submit |
| --- | --- | --- |
| F | Regenerate every visible face on a changed step | One full active range |
| P | Reconcile affected cells and fill holes from the tail | Merge spans separated by at most 16 clean records |
| H | Same reconciliation as P | Send the whole active prefix above 12 spans or at least 60% covered |

All arms skip unchanged steps. Rebuild on reload, resend the full live
prefix on growth and hide unused capacity immediately on shrink.
Measure setup separately. Charge cache maintenance, compaction,
packing, copying and submission through post-draw. Track regeneration,
relocations, live slots, spare capacity, writes and submitted bytes.
Count logical payloads and cache array sizes separately from physical
memory traffic. A queued write is not a GPU execution timestamp.

Use an untimed GPU readback after every step on all paths. Compare each
record against the dense reference by cell and face, ignoring slot order.
Check all fields, visible count, duplicates, water, contacts, occupancy
and support. Exercise tail relocation, recolour, growth, reload, empty
and refill. Reject a missed or failed write. Keep separate capture
processes and report any JPEG differences. A byte mismatch blocks
automatic promotion even if the buffer comparison passes.

Screen all six orders once on Mac. Exclude that process. Confirm with
two fresh timing processes per device and all six orders once per
process, shuffled with seeds 47031 and 47032. Use the readback pass
as warm-up. Keep all samples. Primary comparison is H versus F over
24 steps through final post-draw. Report P against F separately.
Use the [4.7 gate](../rd04-7-grouping/protocol.md#acceptance) on
both scenes, with A16 primary. Keep defaults unchanged unless the
combined conditions hold.
