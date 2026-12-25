use voxel_core::destruction::support::{contact_change, support_graph, SupportError};

#[test]
fn parallel_patches_restore_and_replay_at_castle_scale() {
    // The span still has a bearing after the first patch disappears.
    let both = [(0, 130), (0, 130), (130, 188), (130, 165)];
    let one = &both[1..];
    let none = &both[2..];
    let roots: Vec<_> = (0..189).filter(|i| ![130, 165, 188].contains(i)).collect();
    let change = |a: &[(usize, usize)], b: &[(usize, usize)]| {
        contact_change(189, &roots, a, &[], b, &[]).unwrap()
    };
    assert!(change(&both, one).collapse.is_empty());
    let last = change(one, none);
    assert_eq!(last.released, [vec![130], vec![165, 188]]);
    assert_eq!(
        last.collapse,
        support_graph(189, &roots, none, &[]).unwrap().collapse
    );
    let retry = change(none, none);
    assert_eq!(retry.collapse, last.collapse);
    assert!(retry.released.is_empty());
    assert!(change(none, one).released.is_empty());
    assert_eq!(change(one, none), last);
}

#[test]
fn cuts_keep_prior_losses_separate_from_new_cycles_and_removed_members() {
    let before = [(0, 1), (1, 2), (2, 1), (2, 3), (0, 4), (4, 5)];
    let after = &before[1..];
    // Node 6 was already unsupported. Node 4 was removed directly.
    let result = contact_change(7, &[0], &before, &[], after, &[4]).unwrap();
    assert_eq!(result.collapse, [vec![1, 2, 5, 6], vec![3]]);
    assert_eq!(result.released, [vec![1, 2, 5], vec![3]]);
    let repaired = contact_change(7, &[0], after, &[4], &before, &[]).unwrap();
    assert_eq!(repaired.collapse, [vec![6]]);
    assert!(repaired.released.is_empty());
}

#[test]
fn validate_both_inputs_even_when_no_member_falls() {
    let valid = [(0, 1)];
    for change in [
        contact_change(2, &[0], &[(2, 1)], &[], &valid, &[]),
        contact_change(2, &[0], &valid, &[2], &valid, &[]),
        contact_change(2, &[0], &valid, &[], &[(1, 2)], &[]),
        contact_change(2, &[0], &valid, &[], &valid, &[2]),
    ] {
        assert_eq!(change, Err(SupportError::InvalidGraph));
    }
}
