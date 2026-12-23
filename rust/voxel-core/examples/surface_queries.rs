//! Time surface queries on overlapping beams. Write the ordered samples to
//! stdout so the two builds can be compared byte for byte outside the timer.
#[path = "../tests/destruction/fixture.rs"]
mod fixture;

use std::io::{self, Write};
use std::time::Instant;
use voxel_core::destruction::source::{SourceMesh, SourceTriangle};
use voxel_core::math::Vector3f as V;

fn frame() -> Vec<SourceTriangle> {
    let mut faces = Vec::new();
    for level in 0..4 {
        for lane in -3..=3 {
            for along_x in [false, true] {
                let (extent, offset) = if along_x {
                    (V::new(3.6, 0.21, 0.19), V::new(0., 0., lane as f32))
                } else {
                    (V::new(0.18, 0.17, 3.5), V::new(lane as f32, 0.09, 0.))
                };
                for mut face in fixture::cube(extent) {
                    face.vertices = face.vertices.map(|p| {
                        let p = p + offset;
                        V::new(p.x + p.z * 0.0625, p.y + level as f32 + p.x * 0.125, p.z)
                    });
                    face.uv2 = Some(face.uv.map(|[u, v]| [v, u]));
                    faces.push(face);
                }
            }
        }
    }
    faces
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let faces = frame();
    let start = Instant::now();
    let mesh = SourceMesh::new(faces)?;
    let build = start.elapsed();
    assert!(mesh.has_covered_faces());
    let mut points = Vec::new();
    for z in -32..=32 {
        for x in -32..=32 {
            for y in 0..4 {
                points.push(V::new(x as f32, y as f32 * 8. + 0.5, z as f32) * 0.125);
            }
        }
    }
    let mut samples = Vec::with_capacity(points.len());
    let start = Instant::now();
    for point in points {
        samples.push(mesh.sample(point));
    }
    let query = start.elapsed();
    eprintln!(
        "{} samples, build {} us, query {} us",
        samples.len(),
        build.as_micros(),
        query.as_micros()
    );
    let mut out = io::BufWriter::new(io::stdout().lock());
    for sample in samples {
        out.write_all(&sample.surface.to_le_bytes())?;
        let n = sample.normal;
        for value in [sample.distance, n.x, n.y, n.z]
            .into_iter()
            .chain(sample.uv)
            .chain(sample.uv2.ok_or("lost UV2")?)
            .chain(sample.color)
        {
            out.write_all(&value.to_le_bytes())?;
        }
    }
    out.flush()?;
    Ok(())
}
