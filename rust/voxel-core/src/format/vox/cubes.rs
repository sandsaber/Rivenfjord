//! A model's voxels as unit cubes, for a quick look at a file.
//!
//! Each voxel that has a color becomes six quads. Nothing is merged and no
//! face is culled, so the result is bounded by [`MAX_CUBE_VOXELS`].

use super::Model;
use crate::math::Vector3f;

/// The most voxels [`cubes`] builds. Each is 24 vertices, and a full model of
/// 256³ would ask for 12 GB of arrays.
pub const MAX_CUBE_VOXELS: usize = 1 << 17;

/// Why a model has no [`Cubes`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CubesError {
    /// The model has more voxels than [`MAX_CUBE_VOXELS`]; the count of them.
    TooMany(usize),
    /// The arrays of the cubes could not be reserved.
    NoMemory,
}

/// Triangles of unit cubes in model axes, with the normal at every vertex.
#[derive(Debug, Default, PartialEq)]
pub struct Cubes {
    pub positions: Vec<Vector3f>,
    pub normals: Vec<Vector3f>,
    pub indices: Vec<u32>,
}

/// Every voxel of `model` that has a color, as a cube at its position.
pub fn cubes(model: &Model) -> Result<Cubes, CubesError> {
    let solid = model
        .color_indexes
        .iter()
        .filter(|&&color| color != 0)
        .count();
    if solid > MAX_CUBE_VOXELS {
        return Err(CubesError::TooMany(solid));
    }
    let mut out = Cubes::default();
    let vertices = solid * 24;
    let reserved = out
        .positions
        .try_reserve(vertices)
        .and_then(|()| out.normals.try_reserve(vertices))
        .and_then(|()| out.indices.try_reserve(solid * 36));
    if reserved.is_err() {
        return Err(CubesError::NoMemory);
    }
    let (sx, sy) = (model.size.x as usize, model.size.y as usize);
    for (index, &color) in model.color_indexes.iter().enumerate() {
        if color == 0 {
            continue;
        }
        let (x, y, z) = (
            (index / sy % sx) as f32,
            (index % sy) as f32,
            (index / sy / sx) as f32,
        );
        // The first two triangles of every face wind with its normal.
        const FACES: [(Vector3f, [[f32; 3]; 4]); 6] = [
            (
                Vector3f::new(1., 0., 0.),
                [[1., 0., 0.], [1., 1., 0.], [1., 1., 1.], [1., 0., 1.]],
            ),
            (
                Vector3f::new(-1., 0., 0.),
                [[0., 0., 1.], [0., 1., 1.], [0., 1., 0.], [0., 0., 0.]],
            ),
            (
                Vector3f::new(0., 1., 0.),
                [[0., 1., 0.], [0., 1., 1.], [1., 1., 1.], [1., 1., 0.]],
            ),
            (
                Vector3f::new(0., -1., 0.),
                [[0., 0., 1.], [0., 0., 0.], [1., 0., 0.], [1., 0., 1.]],
            ),
            (
                Vector3f::new(0., 0., 1.),
                [[0., 0., 1.], [1., 0., 1.], [1., 1., 1.], [0., 1., 1.]],
            ),
            (
                Vector3f::new(0., 0., -1.),
                [[1., 0., 0.], [0., 0., 0.], [0., 1., 0.], [1., 1., 0.]],
            ),
        ];
        for (normal, corners) in FACES {
            let first = out.positions.len() as u32;
            for corner in corners {
                out.positions
                    .push(Vector3f::new(x, y, z) + Vector3f::new(corner[0], corner[1], corner[2]));
                out.normals.push(normal);
            }
            out.indices.extend_from_slice(&[
                first,
                first + 1,
                first + 2,
                first,
                first + 2,
                first + 3,
            ]);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{vector3::math as v3, Vector3i};

    /// A model of `size`³ with the voxels whose index is below `solid` set.
    fn model(size: i32, solid: usize) -> Model {
        let side = size as usize;
        Model {
            size: Vector3i::splat(size),
            color_indexes: (0..side * side * side)
                .map(|i| u8::from(i < solid))
                .collect(),
        }
    }

    #[test]
    fn every_voxel_is_a_cube_its_triangles_wind_outward() {
        let cubes = super::cubes(&model(3, 4)).unwrap();
        assert_eq!(
            (
                cubes.positions.len(),
                cubes.normals.len(),
                cubes.indices.len()
            ),
            (96, 96, 144)
        );
        for chunk in cubes.indices.chunks_exact(3) {
            let corner = |i: u32| cubes.positions[i as usize];
            let (a, b, c) = (corner(chunk[0]), corner(chunk[1]), corner(chunk[2]));
            let normal = cubes.normals[chunk[0] as usize];
            assert_eq!(normal, cubes.normals[chunk[1] as usize]);
            assert!(
                v3::dot(v3::cross(b - a, c - a), normal) > 0.0,
                "triangle {chunk:?}"
            );
        }
        assert_eq!(cubes.positions[0], Vector3f::new(1., 0., 0.));
        let far = model(4, 64);
        assert!(super::cubes(&far)
            .unwrap()
            .positions
            .iter()
            .any(|p| *p == Vector3f::new(4., 4., 4.)));
        assert!(super::cubes(&model(2, 0)).unwrap().positions.is_empty());
    }

    #[test]
    fn a_model_past_the_budget_is_refused_before_it_allocates() {
        let limit = super::cubes(&model(51, MAX_CUBE_VOXELS)).unwrap();
        assert_eq!(limit.positions.len(), MAX_CUBE_VOXELS * 24);
        assert_eq!(
            super::cubes(&model(51, MAX_CUBE_VOXELS + 1)),
            Err(CubesError::TooMany(MAX_CUBE_VOXELS + 1))
        );
    }
}
