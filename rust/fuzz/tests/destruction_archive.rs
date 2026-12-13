//! A fuzzer can miss a regression if every input starts returning Err.
//! Keep the checked-in records readable and check corruption past the checksum.
use std::sync::Arc;
use voxel_core::destruction::{
    archive::delta_mode,
    volume::{Blueprint, Mode},
};
use voxel_core_fuzz::{box_template, envelope};

#[test]
fn prepared_template() {
    let (mesh, template) = box_template();
    let load = |bytes: &[u8]| Blueprint::load_prepared(mesh.clone(), template.identity(), bytes);
    let saved = include_bytes!("../seed_corpus/destruction_archive/box.rvt");
    let raw = include_bytes!("../seed_corpus/destruction_archive/box.rvt.raw");
    assert_eq!(raw[0], b'T');
    let mut body = raw[1..].to_vec();
    assert_eq!(envelope(b"RVT1", &body), saved);
    assert_eq!(load(saved).unwrap().prepared_data(), saved);
    let end = body.len();
    body[end - 2..].copy_from_slice(&i16::MIN.to_le_bytes());
    assert!(load(&envelope(b"RVT1", &body)).is_err());
}

#[test]
fn edits_on_saved_template() {
    let (mesh, template) = box_template();
    let saved = include_bytes!("../seed_corpus/destruction_archive/box.rvt");
    let base = Arc::new(Blueprint::load_prepared(mesh, template.identity(), saved).unwrap());
    let source = base.instance(Mode::Smooth);
    let check = |saved: &[u8], raw: &[u8], fragment: bool, mode: Mode| {
        assert_eq!(raw[0], b'D');
        let mut body = raw[1..].to_vec();
        assert_eq!(envelope(b"RVD1", &body), saved);
        assert_eq!(delta_mode(saved, fragment), Ok(mode));
        assert!(delta_mode(saved, !fragment).is_err());
        assert_eq!(source.fork_delta(saved).unwrap().delta(), saved);
        *body.last_mut().unwrap() = 255; // Invalid material in the final change.
        let corrupt = envelope(b"RVD1", &body);
        assert!(delta_mode(&corrupt, fragment).is_err());
        assert!(source.fork_delta(&corrupt).is_err());
    };
    check(
        include_bytes!("../seed_corpus/destruction_archive/source.rvd"),
        include_bytes!("../seed_corpus/destruction_archive/source.rvd.raw"),
        false,
        Mode::Smooth,
    );
    check(
        include_bytes!("../seed_corpus/destruction_archive/fragment.rvd"),
        include_bytes!("../seed_corpus/destruction_archive/fragment.rvd.raw"),
        true,
        Mode::Cubes,
    );
}
