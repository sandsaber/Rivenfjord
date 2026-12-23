# Rivenfjord research

These experiments have their own numbering, separate from the
[gameplay plan](../rust/docs/DESTRUCTION_PLAN.md). Each note records a
question, baseline, correctness check, costs, failure cases and commands
to repeat the work. Keep measurements in text form. Captures, device logs
and build products stay local.

| Study | Finding | Decision |
| --- | --- | --- |
| [R&D 1 · Repairing anchor paths after voxel edits](rd01-support/README.md) | Repeated edits on Raven amortize the index. A wide cut with a surviving path makes repair slower. | Opt in per volume. Test a fallback on other structures. |

The earlier [cellar flow experiment](../rust/docs/VOXEL_FLOW_STUDY.md)
compares two discharge calculations on voxel openings. It remains a
separate study.
