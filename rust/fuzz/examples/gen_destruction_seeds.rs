use std::{fs, path::Path};
use voxel_core::destruction::{
    archive::delta_mode,
    source::SourceMesh,
    support::SupportConfig,
    volume::{Blueprint, Brush, Mode, Operation, Volume},
};
use voxel_core::math::Vector3f as V;
use voxel_core_fuzz::{box_template, envelope};

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("seed_corpus/destruction_archive");
    fs::create_dir_all(&dir).unwrap();
    let write = |name: &str, record: Vec<u8>| {
        let body = lz4_flex::decompress_size_prepended(&record[12..]).unwrap();
        let magic = record[..4].try_into().unwrap();
        assert_eq!(envelope(magic, &body), record);
        fs::write(dir.join(name), &record).unwrap();
        let mut tagged = vec![magic[2]];
        tagged.extend(body);
        fs::write(dir.join(format!("{name}.raw")), tagged).unwrap();
    };
    // A source writes its record where the reader finds its mode.
    let write_source = |name: &str, part: &Volume| {
        let bytes = part.delta();
        assert_eq!(delta_mode(&bytes, part.is_fragment()), Ok(part.mode()));
        write(name, bytes);
    };

    let (_, template) = box_template();
    write("box.rvt", template.prepared_data());
    let mut source = template.instance(Mode::Smooth);
    source
        .edit(V::zero(), Brush::Box(V::new(1., 0.2, 1.)), Operation::Cut)
        .unwrap();
    let mut parts = source.detach(&[], SupportConfig::default()).unwrap();
    assert_eq!(parts.len(), 1);
    let mut fragment = parts.pop().unwrap();
    fragment.set_mode(Mode::Cubes);
    source
        .edit(
            V::new(0.5, -0.5, 0.),
            Brush::Sphere(0.4),
            Operation::Build(4),
        )
        .unwrap();
    for (name, part) in [("source.rvd", source), ("fragment.rvd", fragment)] {
        let bytes = part.delta();
        assert_eq!(delta_mode(&bytes, part.is_fragment()), Ok(part.mode()));
        write(name, bytes);
    }

    // More records of the same template: the cuts and the builds a player
    // makes, a fragment in smooth mode, and what a cut of cubes leaves.
    let mut cut = template.instance(Mode::Smooth);
    cut.edit(V::new(0.3, 0.0, -0.2), Brush::Sphere(0.35), Operation::Cut)
        .unwrap();
    write_source("cut_sphere.rvd", &cut);

    // A box built onto a side of the shape, of another material.
    let mut built = template.instance(Mode::Smooth);
    built
        .edit(
            V::new(0.6, 0.0, 0.0),
            Brush::Box(V::new(0.2, 0.2, 0.2)),
            Operation::Build(2),
        )
        .unwrap();
    write_source("build_box.rvd", &built);

    let mut cubes = template.instance(Mode::Cubes);
    cubes
        .edit(V::new(-0.2, 0.0, 0.2), Brush::Sphere(0.3), Operation::Cut)
        .unwrap();
    write_source("cubes_cut.rvd", &cubes);

    // A slab through the middle leaves a top standing on nothing, which
    // becomes a fragment of its own, in smooth mode.
    let mut sliced = template.instance(Mode::Smooth);
    sliced
        .edit(
            V::new(0.0, 0.0, 0.1),
            Brush::Box(V::new(1., 0.15, 1.)),
            Operation::Cut,
        )
        .unwrap();
    let mut parts = sliced.detach(&[], SupportConfig::default()).unwrap();
    assert!(!parts.is_empty());
    let top = parts.pop().unwrap();
    write_source("cut_top.rvd", &top);

    // A second template, of a box twice as wide as it is deep.
    let faces = voxel_core_fuzz::box_faces(V::new(1.0, 0.5, 0.25));
    let identity = voxel_core::destruction::archive::fingerprint(&faces);
    let mesh = std::sync::Arc::new(SourceMesh::new(faces).unwrap());
    let slab = Blueprint::prepare(mesh.clone(), 0.25, 1, false, identity).unwrap();
    let saved = slab.prepared_data();
    let restored = Blueprint::load_prepared(mesh, identity, &saved).unwrap();
    assert_eq!(restored.prepared_data(), saved);
    write("slab.rvt", saved);
}
