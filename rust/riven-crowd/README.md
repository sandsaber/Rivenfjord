# riven-crowd

This standalone Rust crate routes pedestrians on a flat grid. It uses
only the standard library. The caller supplies blocked cells, passage
directions, destinations and the simulation clock. The crate has no
dependency on terrain storage, a physics server or a renderer.

For Rust callers, replace `voxel_core::terrain::crowd_grid::CrowdGrid`
with `riven_crowd::CrowdGrid` and add a path dependency on
`rust/riven-crowd` from your application. The Godot adapter in
[`voxel-gdext`](../voxel-gdext/src/crowd_grid.rs) exposes the same planner
as `RivenCrowdGrid`. The voxel core does not link the planner.

## Shared exits

Call `configure(width, blocked, exits)` with a row-major byte mask
(nonzero means blocked) and the indices of open exits. Use `advance`
for nearest-exit routing or `advance_balanced` to forecast congestion
over the next four intervals.

## Assigned destinations

Call `configure_routes(width, directions, goals)` with two equally sized
row-major byte arrays. A cell can allow any combination of outgoing edges.

| Bit | Destination |
| ---: | --- |
| 1 | Previous row |
| 2 | Next row |
| 4 | Previous column |
| 8 | Next column |

A zero direction mask blocks an ordinary cell. A positive goal label
makes the cell a terminal, even with no outgoing edges. A pedestrian
cannot pass through a different goal. Labels start at 1, use consecutive
numbers and can identify multiple cells. The planner stores one field
per label, up to 16 labels and 1,048,576 total field entries.

```rust
use riven_crowd::CrowdGrid;

let mut grid = CrowdGrid::default();
assert!(grid.configure_routes(3, &[0, 0, 0, 15, 15, 15], &[1, 0, 2, 0, 0, 0]));
assert_eq!(grid.advance_assigned(&[4], &[1]), Some(vec![3]));
assert_eq!(grid.advance_assigned(&[4], &[2]), Some(vec![5]));
```

`advance_assigned` forecasts congestion with a shared set of reservations
across destinations. Keep actor order stable and remove arrivals from
both arrays together. Every move covers one edge in the same interval.
A repeated position means wait. Interpolate all centres linearly.

A failed configuration leaves the previous map intact. An invalid,
duplicate or unreachable start rejects the batch. Handle closures
at interval boundaries. Reopen a return route if an outbound policy
would strand an actor. A reachable exit alone cannot rule out deadlock
in a crowded grid with competing destinations.

## Check

From `rust/`, run `cargo test --locked -p riven-crowd` and
`cargo run --locked -p riven-crowd --example crowd_routes`. See
[the two-collapse study](../../research/harbour-crossing/README.md)
for measurements with up to 1,000 residents.
