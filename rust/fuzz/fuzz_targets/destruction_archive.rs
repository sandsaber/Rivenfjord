//! Exercise on-disk RVT1/RVD1/RVD2 envelopes and checksum-valid mutated bodies.
#![no_main]

use libfuzzer_sys::fuzz_target;
use std::sync::{Arc, LazyLock};
use voxel_core::destruction::{
    archive::delta_mode_with_catalogue,
    catalogue::Catalogue,
    source::SourceMesh,
    volume::{Blueprint, Mode, Volume},
};
use voxel_core_fuzz::{box_template, envelope};

const LIMIT: usize = 64 * 1024;
static BOX: LazyLock<(Arc<SourceMesh>, Arc<Blueprint>)> = LazyLock::new(box_template);
static SOURCE: LazyLock<Volume> = LazyLock::new(|| BOX.1.instance(Mode::Smooth));

static EXTENDED: LazyLock<Volume> = LazyLock::new(|| {
    BOX.1
        .instance_with_catalogue(Mode::Smooth, Catalogue::coast().unwrap())
});

fn check_template(data: &[u8]) {
    let (mesh, template) = &*BOX;
    let load = |bytes: &[u8]| Blueprint::load_prepared(mesh.clone(), template.identity(), bytes);
    if let Ok(template) = load(data) {
        let encoded = template.prepared_data();
        let restored = load(&encoded).unwrap();
        assert_eq!(restored.prepared_data(), encoded);
    }
}

fn check_delta(data: &[u8]) {
    let base = if data.starts_with(b"RVD2") {
        &*EXTENDED
    } else {
        &*SOURCE
    };
    let source = delta_mode_with_catalogue(data, false, base.catalogue());
    let fragment = delta_mode_with_catalogue(data, true, base.catalogue());
    assert!(source.is_err() || fragment.is_err());
    if let Ok(part) = base.fork_delta(data) {
        // World preflight excludes empty fragments even if the grid can be restored.
        if part.is_fragment() {
            assert!(source.is_err());
            assert_eq!(
                fragment.ok(),
                (part.solid_count() > 0).then_some(part.mode())
            );
        } else {
            assert_eq!(source, Ok(part.mode()));
        }
        // A noncanonical input can contain redundant baseline samples.
        let encoded = part.delta();
        let restored = base.fork_delta(&encoded).unwrap();
        assert_eq!(restored.is_fragment(), part.is_fragment());
        assert_eq!(restored.mode(), part.mode());
        assert_eq!(restored.origin(), part.origin());
        assert_eq!(restored.size(), part.size());
        assert_eq!(restored.solid_count(), part.solid_count());
        assert_eq!(restored.delta(), encoded);
    }
}

fuzz_target!(|data: &[u8]| {
    if data.len() > LIMIT {
        return;
    }
    match data {
        [b'T', body @ ..] => check_template(&envelope(b"RVT1", body)),
        [b'E', body @ ..] => {
            let mut raw = EXTENDED.catalogue().manifest().to_vec();
            raw.extend(body);
            check_delta(&envelope(b"RVD2", &raw));
        }
        [b'D', body @ ..] => check_delta(&envelope(b"RVD1", body)),
        _ => {
            // Bound the allocation requested by the LZ4 size prefix as well.
            if let Some(size) = data.get(12..16) {
                if u32::from_le_bytes(size.try_into().unwrap()) as usize > LIMIT {
                    return;
                }
            }
            check_template(data);
            check_delta(data);
        }
    }
});
