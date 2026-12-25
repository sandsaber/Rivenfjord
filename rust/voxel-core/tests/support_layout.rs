//! Reference checks independent of the scene adapters and traversal order.
use voxel_core::destruction::support::{
    support_graph, SupportError, SupportLayout, MAX_SUPPORT_NODES,
};

#[test]
fn the_roof_does_not_hold_up_a_cut_wall() {
    // Foundation 0 -> wall 1 -> roof 2 <- wall 3 <- foundation 4.
    let links = [(0, 1), (1, 2), (3, 2), (4, 3)];
    let plan = SupportLayout::new(5, &links).unwrap();
    let partial = plan.analyze(&[0, 4], &[4]).unwrap();
    assert_eq!(partial.supported, [true, true, true, false, false]);
    assert_eq!(partial.collapse, [vec![3]]);
    assert_eq!(plan.supported_mask(17, 16), Ok(7));
    let lost = plan.analyze(&[0, 4], &[4, 0]).unwrap();
    assert_eq!(lost.collapse, [vec![1, 3], vec![2]]);
    assert_eq!(plan.supported_mask(17, 17), Ok(0));
    assert_eq!(plan.supported_mask(17, 0), Ok(31));
    assert_eq!(support_graph(5, &[0, 4], &links, &[4]), Ok(partial));
}

#[test]
fn sparse_and_mask_queries_match_iterated_link_relaxation() {
    let links = [
        (0, 1),
        (1, 2),
        (2, 1),
        (2, 3),
        (3, 4),
        (4, 5),
        (5, 5),
        (2, 3),
    ];
    let plan = SupportLayout::new(6, &links).unwrap();
    let ids = |mask: u64| (0..6).filter(|i| mask & (1 << i) != 0).collect::<Vec<_>>();
    for roots in 0u64..64 {
        for removed in 0u64..64 {
            let mut reference = roots & !removed;
            for _ in 0..6 {
                for &(a, b) in &links {
                    if reference & (1 << a) != 0 && removed & (1 << b) == 0 {
                        reference |= 1 << b;
                    }
                }
            }
            assert_eq!(plan.supported_mask(roots, removed), Ok(reference));
            let (sources, cuts) = (ids(roots), ids(removed));
            let result = plan.analyze(&sources, &cuts).unwrap();
            assert_eq!(plan.supported(&sources, &cuts).unwrap(), result.supported);
            let mut loose = result.collapse.into_iter().flatten().collect::<Vec<_>>();
            loose.sort_unstable();
            assert_eq!(loose, ids(!(reference | removed)));
        }
    }
}

#[test]
fn grid_has_no_row_wrap_and_can_follow_a_path_down() {
    let grid = SupportLayout::grid([3, 2, 1]).unwrap();
    assert_eq!(grid.supported_mask(1, 0b010010), Ok(0b001001));
    assert_eq!(grid.supported_mask(1, 0b000010), Ok(0b111101));
    let post = SupportLayout::grid([2, 2, 8]).unwrap();
    for level in 0..8 {
        for gap in 0..16 {
            let live = post.supported_mask(15, gap << (level * 4)).unwrap();
            assert_eq!(live >> 28 != 0, gap != 15);
        }
    }
}

#[test]
fn mask_boundaries_and_disconnected_cycles() {
    let grid = SupportLayout::grid([4, 4, 4]).unwrap();
    assert_eq!(grid.supported_mask(1 << 63, 0), Ok(u64::MAX));
    let larger = SupportLayout::grid([65, 1, 1]).unwrap();
    assert_eq!(larger.supported_mask(1, 0), Err(SupportError::InvalidGraph));
    assert!(larger.supported(&[64], &[]).unwrap()[0]);
    assert!(larger.supported(&[65], &[]).is_err());
    assert!(SupportLayout::grid([0, 1, 1]).is_err());
    assert!(SupportLayout::grid([usize::MAX, 2, 1]).is_err());
    assert!(SupportLayout::new(MAX_SUPPORT_NODES + 1, &[]).is_err());
    let cycle = SupportLayout::new(4, &[(0, 1), (1, 2), (2, 1), (2, 3)]).unwrap();
    assert!(cycle.supported_mask(16, 0).is_err());
    assert!(cycle.supported_mask(0, 16).is_err());
    assert_eq!(
        cycle.analyze(&[0], &[0]).unwrap().collapse,
        [vec![1, 2], vec![3]]
    );
}
