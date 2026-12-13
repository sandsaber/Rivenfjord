//! Shared destruction archive fixture for the fuzzer and its seed generator.
#[path = "../../voxel-core/tests/destruction/fixture.rs"]
mod fixture;

use std::sync::Arc;
use voxel_core::destruction::{archive::fingerprint, source::SourceMesh, volume::Blueprint};
use voxel_core::math::Vector3f;

pub fn box_template() -> (Arc<SourceMesh>, Arc<Blueprint>) {
    let faces = fixture::cube(Vector3f::new(0.5, 1.0, 0.5));
    let identity = fingerprint(&faces);
    let mesh = Arc::new(SourceMesh::new(faces).unwrap());
    let template = Blueprint::prepare(mesh.clone(), 0.25, 1, false, identity).unwrap();
    (mesh, Arc::new(template))
}

/// Rebuild just the outer envelope so mutations can reach the record reader.
/// The seed generator checks this against both production writers.
pub fn envelope(magic: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let checksum = body.iter().fold(0xcbf29ce484222325_u64, |state, &byte| {
        (state ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    });
    let mut bytes = magic.to_vec();
    bytes.extend(checksum.to_le_bytes());
    bytes.extend(lz4_flex::compress_prepend_size(body));
    bytes
}
