use std::{fs, path::Path, process::Command, time::SystemTime};
use voxel_core::{
    generators::noise::{DomainWarpType, FractalType, WarpConfig},
    streams::RegionFilesStream,
};

#[test]
fn independent_workspace_matches_the_cpp_noise_seam() {
    // The full parity fixture lives in voxel-core/tests/fastnoise_parity.rs.
    let warp = WarpConfig {
        noise_type: Some(DomainWarpType::OpenSimplex2),
        fractal_type: Some(FractalType::DomainWarpProgressive),
        fractal_octaves: Some(5),
        fractal_lacunarity: Some(6.),
        fractal_gain: Some(0.5),
        frequency: Some(0.06),
        amplitude: Some(25.),
        seed: Some(42),
        ..Default::default()
    }
    .build();
    let (x, y, z) = warp.domain_warp_3d(0.25, 0.5, 0.75);
    assert_eq!(
        [x, y, z].map(f32::to_bits),
        [0x407bf540, 0xbeba7de6, 0x3f09547b]
    );
}

fn launch(path: &Path, check: bool, success: bool) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_standalone-world"));
    command.arg(path);
    if check {
        command.arg("--check");
    }
    let output = command.output().unwrap();
    assert_eq!(output.status.success(), success, "{output:?}");
    if success {
        assert!(String::from_utf8_lossy(&output.stdout).contains("WORLD OK"));
    }
}

#[test]
fn a_new_process_loads_both_sides_and_respects_the_writer_lock() {
    let stamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("voxel-world-{}-{stamp}", std::process::id()));
    launch(&path, true, false);
    assert!(!path.exists());
    launch(&path, false, true);
    launch(&path, false, false);
    let writer = RegionFilesStream::new(path.clone());
    writer.lock_for_writing().unwrap();
    launch(&path, true, false);
    drop(writer);
    launch(&path, true, true);
    fs::remove_dir_all(path).unwrap();
}
