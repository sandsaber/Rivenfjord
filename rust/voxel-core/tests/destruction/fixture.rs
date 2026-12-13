use voxel_core::destruction::source::SourceTriangle;
use voxel_core::math::Vector3f as V;

pub const X: V = V::new(1.0, 0.0, 0.0);
pub const Y: V = V::new(0.0, 1.0, 0.0);
pub const Z: V = V::new(0.0, 0.0, 1.0);

pub fn face(vertices: [V; 3], uv: [[f32; 2]; 3], surface: u16) -> SourceTriangle {
    SourceTriangle {
        vertices,
        uv,
        uv2: None,
        colors: uv.map(|[u, v]| [u, v, 1.0 - u, 0.25 + 0.5 * v]),
        surface,
    }
}

// As in a BoxMesh, corners are split for the UVs and hard normals.
// Each side additionally occupies a separate material surface.
pub fn cube(extent: V) -> Vec<SourceTriangle> {
    let mut faces = Vec::new();
    for (surface, (n, right, down)) in [
        (X, Z, Y),
        (-X, -Z, Y),
        (Y, X, Z),
        (-Y, -X, Z),
        (Z, Y, X),
        (-Z, -Y, X),
    ]
    .into_iter()
    .enumerate()
    {
        for uv in [
            [[0., 0.], [1., 0.], [1., 1.]],
            [[0., 0.], [1., 1.], [0., 1.]],
        ] {
            let vertices =
                uv.map(|[u, v]| (n + right * (2. * u - 1.) + down * (2. * v - 1.)) * extent);
            faces.push(face(vertices, uv, surface as u16));
        }
    }
    faces
}
