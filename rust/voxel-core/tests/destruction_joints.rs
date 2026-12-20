use voxel_core::destruction::support::joint_components;

#[test]
fn struck_members_are_released_without_reconnecting_neighbours() {
    let chain = [(0, 1), (1, 2), (2, 3), (3, 4)];
    assert_eq!(
        joint_components(5, &chain, &[2]).unwrap(),
        [vec![0, 1], vec![2], vec![3, 4]]
    );
    assert_eq!(
        joint_components(5, &chain, &[3, 1]).unwrap(),
        [vec![0], vec![1], vec![2], vec![3], vec![4]]
    );
}

#[test]
fn intact_posts_carry_the_roof_after_one_fails() {
    let joints = [
        (0, 1),
        (0, 2),
        (0, 3),
        (0, 4),
        (1, 5),
        (2, 5),
        (3, 5),
        (4, 5),
    ];
    assert_eq!(
        joint_components(6, &joints, &[2]).unwrap(),
        [vec![0, 1, 3, 4, 5], vec![2]]
    );
    let groups = joint_components(6, &joints, &[1, 2, 3, 4]).unwrap();
    assert_eq!(groups.len(), 6);
}

#[test]
fn reject_bad_topology_before_partitioning() {
    for edges in [
        vec![(0, 0)],
        vec![(2, 1)],
        vec![(0, 3)],
        vec![(0, 1), (0, 1)],
        vec![(1, 2), (0, 1)],
    ] {
        assert!(joint_components(3, &edges, &[]).is_err());
    }
    assert!(joint_components(0, &[], &[]).is_err());
    assert!(joint_components(3, &[], &[2, 2]).is_err());
    assert!(joint_components(3, &[], &[3]).is_err());
}
