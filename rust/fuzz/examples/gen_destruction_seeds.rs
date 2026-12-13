use std::{fs, path::Path};
use voxel_core::destruction::{
    archive::delta_mode,
    support::SupportConfig,
    volume::{Brush, Mode, Operation},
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
}
