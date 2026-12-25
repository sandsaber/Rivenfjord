use voxel_core::destruction::{
    mine::Mine,
    support::{CutError, SupportLayout},
};

#[test]
fn same_host_contract_survives_every_retry_and_restore() {
    // All four walls carry the upper floor. The railing and stair load
    // form a cycle above it. Node 7 never had a path to ground.
    let layout = SupportLayout::new(
        8,
        &[
            (0, 4),
            (1, 4),
            (2, 4),
            (3, 4),
            (4, 6),
            (6, 5),
            (5, 6),
            (7, 7),
        ],
    )
    .unwrap();
    for before in 0u64..16 {
        for hits in 0u64..256 {
            let mut state = layout.state(15, before).unwrap();
            let version = state.revision();
            let change = state.cut(version, hits).unwrap();
            let now = state.revision();
            let direct = hits & version.attached();
            assert_eq!(change.removed, direct);
            assert_eq!(change.released & direct, 0);
            assert_eq!(
                change.released | direct | now.attached(),
                version.attached()
            );
            assert_eq!(change.released & now.attached(), 0);
            let mut restored = layout.state(15, before | hits).unwrap();
            let retired = layout.state(15, before | direct | change.released).unwrap();
            assert_eq!(now, restored.revision());
            assert_eq!(now, retired.revision());
            if version != now {
                assert_eq!(restored.cut(version, 255), Err(CutError::StaleRevision));
                assert_eq!(restored.revision(), now);
            }
            let retry = restored.cut(now, hits).unwrap();
            assert_eq!(retry.removed | retry.released, 0);
            assert_eq!(retry.revision, now);
        }
    }
}

#[test]
fn release_order_is_stable_and_invalid_batches_are_atomic() {
    let graph = SupportLayout::new(6, &[(1, 4), (4, 2), (4, 3), (2, 5), (3, 5)]).unwrap();
    let mut state = graph.state(3, 0).unwrap();
    let initial = state.revision();
    assert_eq!(state.cut(initial, 66), Err(CutError::InvalidMembers));
    assert_eq!(state.revision(), initial);
    let loss = state.cut(initial, 2 | 8).unwrap();
    assert_eq!(loss.removed, 10);
    assert_eq!(loss.released_ids().collect::<Vec<_>>(), [2, 4, 5]);
    assert_eq!(state.revision().attached(), 1);
    let large = SupportLayout::grid([65, 1, 1]).unwrap();
    assert!(large.state(1, 0).is_err());
    let full = SupportLayout::grid([64, 1, 1]).unwrap();
    let mut state = full.state(1, 0).unwrap();
    assert_eq!(
        state
            .cut(state.revision(), 1)
            .unwrap()
            .released_ids()
            .last(),
        Some(63)
    );
}

#[test]
fn loaded_frame_rejects_an_old_hit_on_a_still_intact_member() {
    let mut m = Mine::timber_gallery(false).unwrap();
    let original = m.frame_revision().unwrap();
    for x in [4, 11] {
        assert_eq!(
            m.cut_frame(m.frame_revision().unwrap(), [x, 3, 23], true),
            Ok(1)
        );
    }
    for t in 0..7 {
        m.advance_free(t).unwrap();
    }
    let current = m.frame_revision().unwrap();
    let parts = m.snapshot().unwrap();
    let mut copy = Mine::restore(&parts).unwrap();
    copy.focus(25, false).unwrap();
    assert_eq!(copy.frame_revision(), Some(current));
    assert_eq!(
        copy.cut_frame(original, [11, 3, 22], true),
        Err(CutError::StaleRevision)
    );
    assert_eq!(copy.cut_frame(current, [11, 3, 23], true), Ok(0));
    assert_eq!(copy.snapshot().unwrap(), parts);
    assert_eq!(copy.drift().unwrap().beams.len(), 1);
    assert_eq!(copy.cut_frame(current, [11, 3, 22], true), Ok(1));
    assert_eq!(
        copy.cut_frame(current, [4, 3, 22], true),
        Err(CutError::StaleRevision)
    );
    assert_eq!(
        copy.cut_frame(copy.frame_revision().unwrap(), [4, 3, 22], true),
        Ok(1)
    );
    assert_eq!(copy.drift().unwrap().beams.len(), 2);
    assert_eq!(
        copy.drift().unwrap().beams[0].centre,
        m.drift().unwrap().beams[0].centre
    );
}
