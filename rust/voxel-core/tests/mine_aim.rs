use voxel_core::destruction::mine::Mine;

#[test]
fn first_solid_and_negative_face_follow_the_current_edit() {
    let mut m = Mine::default();
    m.focus(32, false).unwrap();
    let eye = [8.25, 4.5, 25.25];
    let forward = [0., 0., 3.];
    assert_eq!(m.pick(eye, forward, 5.), None);
    assert_eq!(m.pick(eye, forward, 6.), Some([8, 4, 31]));
    assert_eq!(m.pick([8., 4., 34.], [0., 0., -1.], 2.), Some([8, 4, 32]));
    assert_eq!(m.pick([8., 4., 33.], [0., 0., -1.], 4.), None);
    assert_eq!(m.pick(eye, [0., -1., 0.], 6.), None);
    assert_eq!(m.pick(eye, [0.; 3], 8.), None);
    assert_eq!(m.pick(eye, [f32::NAN; 3], 8.), None);
    assert_eq!(m.pick([f32::INFINITY; 3], forward, 8.), None);
    assert_eq!(m.excavate([8, 4, 31], true), Some(1));
    assert_eq!(m.pick(eye, forward, 8.), Some([8, 4, 32]));
    assert_eq!(m.excavate([8, 4, 32], false), Some(17));
    assert_eq!(m.pick(eye, forward, 8.), None);
    assert_eq!(m.excavate([8, 4, 32], true), None);
    assert_eq!(m.excavate([8, 0, 32], true), None);
}

#[test]
fn incomplete_brush_does_not_change_the_loaded_half() {
    let mut m = Mine::default();
    m.focus(0, false).unwrap();
    for id in 0..4 {
        m.page(id).unwrap();
    }
    let before = m.snapshot().unwrap();
    assert_eq!(m.excavate([7, 5, 31], false), None);
    assert_eq!(m.dirty(), 0);
    assert_eq!(m.snapshot().unwrap(), before);
    assert_eq!(m.excavate([7, 5, 31], true), Some(1));
    assert_eq!(m.pick([7.5, 5.5, 26.], [0., 0., 1.], 12.), None);
    m.focus(32, false).unwrap();
    assert_eq!(m.pick([7.5, 5.5, 26.], [0., 0., 1.], 12.), Some([7, 5, 32]));
}

#[test]
fn ordinary_rock_crosses_pages_and_reloads_beyond_the_script_clock() {
    let mut m = Mine::default();
    m.focus(25, false).unwrap();
    assert_eq!(m.dig([13, 1, 26], [15, 4, 29]), Some(0));
    let eye = [8.5, 2.5, 27.5];
    for x in [13, 15] {
        let at = m.pick(eye, [1., 0., 0.], 12.).unwrap();
        assert_eq!(at, [x, 2, 27]);
        assert!(m.excavate(at, false).unwrap() > 0);
    }
    for tick in 0..51 {
        m.advance_play(tick).unwrap();
    }
    let parts = m.snapshot().unwrap();
    assert!(parts[2].starts_with(b"RMP2") && parts[3].starts_with(b"RMP2"));
    assert!(parts[4].starts_with(b"RMP1"));
    let mut restored = Mine::restore(&parts).unwrap();
    restored.focus(25, false).unwrap();
    for id in 0..6 {
        assert_eq!(restored.page(id), m.page(id));
    }
    assert_eq!(restored.pick(eye, [1., 0., 0.], 12.), Some([17, 2, 27]));
    assert_eq!(restored.snapshot().unwrap(), parts);
}
