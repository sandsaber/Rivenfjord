use voxel_core::{
    edition::{
        journal::{Change, Journal, FINISH, MATERIAL, OCCUPANCY, STATE},
        patch::{floor_support, COLLIDER, FULL, MESH, SUPPORT},
    },
    math::Vector3i,
    storage::{ChannelId, VoxelBuffer},
};

fn change(cell: [i32; 3], mask: u8) -> Change {
    Change {
        cell,
        mask,
        before: 0,
        after: 1,
    }
}

#[test]
fn the_cursor_follows_publication_even_with_reordered_results() {
    let mut log = Journal::default();
    let plan = |log: &mut Journal, c| log.plan_patch(0, c, [7, -1, 14], [18, 14, 4]).unwrap();
    let first = plan(&mut log, -1);
    assert_eq!(first.work, FULL);
    assert!(log.accept(0, first.ticket));
    let cursor = first.cursor;
    for (tick, cell, mask, want) in [
        (1, [6, 2, 15], OCCUPANCY, 0), // Same region, outside the padded box.
        (2, [7, 2, 15], OCCUPANCY, MESH | COLLIDER),
        (3, [15, 2, 16], FINISH, MESH),
        (4, [15, 2, 16], STATE, SUPPORT),
        (5, [15, 2, 16], MATERIAL, MESH | SUPPORT),
    ] {
        log.record(tick, vec![change(cell, mask)]).unwrap();
        let p = plan(&mut log, tick - 1);
        assert_eq!(p.work, want);
        assert!(log.accept(0, p.ticket));
    }
    let old = plan(&mut log, cursor);
    assert_eq!(old.work, FULL);
    log.record(6, vec![change([15, 2, 15], OCCUPANCY)]).unwrap();
    let held = plan(&mut log, 5);
    log.record(7, vec![change([16, 2, 16], FINISH)]).unwrap();
    let current = plan(&mut log, 5);
    assert_eq!(current.work, FULL);
    assert!(!log.accept(0, old.ticket));
    assert!(!log.accept(0, held.ticket));
    assert!(log.accept(0, current.ticket));
    assert!(!log.accept(0, current.ticket));
    let idle = plan(&mut log, current.cursor);
    assert_eq!(idle.work, 0);
    log.residency(8, [1, 0, 1], false).unwrap();
    assert!(!log.accept(0, idle.ticket));
    assert_eq!(plan(&mut log, current.cursor).work, FULL);
}

#[test]
fn gap_rebuilds_and_invalid_windows_cannot_displace_a_job() {
    let mut log = Journal::default();
    for t in 0..300 {
        log.record(t, vec![change([-5, 0, 0], FINISH)]).unwrap();
    }
    let p = log.plan_patch(1, 0, [-9, -1, -1], [8; 3]).unwrap();
    assert_eq!(p.work, FULL);
    for (cursor, origin, size) in [
        (301, [0; 3], [3; 3]),
        (-2, [0; 3], [3; 3]),
        (0, [0; 3], [2; 3]),
        (0, [i32::MAX; 3], [5; 3]),
        (0, [0; 3], [1000; 3]),
    ] {
        assert!(log.plan_patch(1, cursor, origin, size).is_none());
    }
    assert!(log.accept(1, p.ticket));
}

#[test]
fn one_eight_and_sixty_four_resident_and_edited_blocks() {
    for (resident, active) in [(1, 1), (8, 1), (64, 1), (64, 8), (64, 64)] {
        let mut log = Journal::default();
        for t in 1..=2 {
            let mask = if t == 1 { FINISH } else { OCCUPANCY };
            log.record(
                t,
                (0..active)
                    .map(|i| change([i * 16 + 8, 8, 8], mask))
                    .collect(),
            )
            .unwrap();
            let mut work = [0; 3];
            for i in 0..resident {
                let p = log
                    .plan_patch(i.into(), t - 1, [i * 16, 0, 0], [16; 3])
                    .unwrap();
                for (j, bit) in [MESH, COLLIDER, SUPPORT].into_iter().enumerate() {
                    work[j] += i32::from(p.work & bit != 0);
                }
                assert!(log.accept(i.into(), p.ticket));
            }
            assert_eq!(work, if t == 1 { [active, 0, 0] } else { [active; 3] });
        }
    }
}

#[test]
fn a_single_foot_holds_a_remote_span_but_the_border_does_not() {
    let mut buffer = VoxelBuffer::with_size(Vector3i::new(54, 5, 3));
    let mut log = Journal::default();
    let c = ChannelId::Color.index();
    for x in 0..54 {
        buffer.set_voxel(1, x, 2, 1, c);
    }
    buffer.set_voxel(1, 0, 1, 1, c);
    buffer.set_voxel(1, 1, 1, 1, c);
    assert_eq!(floor_support(&buffer), Some([53, 0, 0]));
    let p = log.plan_patch(0, -1, [0; 3], [54, 5, 3]).unwrap();
    buffer.set_voxel(0, 1, 1, 1, c);
    log.record(1, vec![change([1, 1, 1], OCCUPANCY)]).unwrap();
    assert!(!log.accept(0, p.ticket));
    assert_eq!(floor_support(&buffer), Some([0, 52, 1]));
    buffer.set_voxel(1, 52, 1, 1, c);
    assert_eq!(floor_support(&buffer), Some([53, 0, 0]));
}
