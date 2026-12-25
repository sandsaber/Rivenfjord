//! Presentation-only geometry. The editable wall always comes from voxel-core.
use crate::wall::Wall;
use bytemuck::{Pod, Zeroable};
use glam::{vec3 as v, Mat4, Quat, Vec3};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Vertex {
    position: [f32; 3],
    normal: [f32; 3],
    color: [f32; 3],
    kind: f32,
}

impl Vertex {
    fn new(pos: Vec3, n: Vec3, col: Vec3, kind: f32) -> Self {
        Self {
            position: pos.to_array(),
            normal: n.to_array(),
            color: col.to_array(),
            kind,
        }
    }
}

pub fn masonry(wall: &Wall) -> Vec<Vertex> {
    let a = &wall.mesh;
    a.indices
        .iter()
        .map(|&i| {
            let i = i as usize;
            let (p, n, c) = (a.positions[i], a.normals[i], a.colors[i]);
            Vertex::new(
                v(p.x, p.y, p.z) * 0.2 - v(1.6, 0., 0.2),
                v(n.x, n.y, n.z),
                v(c.r, c.g, c.b),
                1.,
            )
        })
        .collect()
}

fn rgb(c: u32) -> Vec3 {
    v((c >> 16) as f32, ((c >> 8) & 255) as f32, (c & 255) as f32) / 255.
}
#[derive(Default)]
struct Model {
    vertices: Vec<Vertex>,
    kind: f32,
}

impl Model {
    fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, color: u32) {
        let n = (b - a).cross(c - a).normalize();
        self.vertices
            .extend([a, b, c].map(|p| Vertex::new(p, n, rgb(color), self.kind)));
    }

    fn block(&mut self, p: Vec3, size: Vec3, c: u32) {
        self.box_rot(p, size, Quat::IDENTITY, c);
    }

    fn box_rot(&mut self, p: Vec3, size: Vec3, rot: Quat, c: u32) {
        let h = size * 0.5;
        let axes = [Vec3::X, Vec3::Y, Vec3::Z];
        for i in 0..3 {
            for s in [-1., 1.] {
                let middle = p + rot * axes[i] * h[i] * s;
                let u = rot * axes[(i + 1) % 3] * h[(i + 1) % 3];
                let w = rot * axes[(i + 2) % 3] * h[(i + 2) % 3] * s;
                let [a, b, d, e] = [
                    middle - u - w,
                    middle + u - w,
                    middle + u + w,
                    middle - u + w,
                ];
                self.tri(a, b, d, c);
                self.tri(a, d, e, c);
            }
        }
    }

    fn shard(&mut self, p: Vec3, h: f32, lean: f32, c: u32) {
        let axis = v(lean, h, 0.12 * h);
        let ring = |i: f32| {
            let a = i * std::f32::consts::TAU / 5.;
            v(a.cos(), 0., a.sin()) * h * 0.128
        };
        for i in 0..5 {
            let (a, b) = (ring(i as f32), ring(i as f32 + 1.));
            let (u, w) = (p + a + axis * 0.72, p + b + axis * 0.72);
            self.tri(p + a, u, w, c);
            self.tri(p + a, w, p + b, c);
            self.tri(u, p + axis, w, c);
        }
    }
}

pub fn gallery() -> Vec<Vertex> {
    let mut m = Model::default();
    let metal = 0x304257;
    m.block(v(0., -0.15, 0.), v(7., 0.24, 18.), 0x504450);
    m.block(v(0., 3.3, 0.), v(7., 0.8, 18.), 0x40344a);
    m.block(v(0., 1.4, 6.), v(7., 4., 0.6), 0x433456);
    for side in [-1., 1.] {
        for j in -5..7 {
            for k in 0..4 {
                let a = (j * 17 + k * 31) as f32;
                m.box_rot(
                    v(
                        side * (2.84 + 0.12 * a.sin()),
                        0.4 + 0.8 * k as f32,
                        j as f32 + 0.2 * a.cos(),
                    ),
                    v(1.2, 0.99, 1.48),
                    Quat::from_rotation_z(a.sin() * 0.16),
                    0x574962,
                );
            }
        }
        for z in [-3.1, -0.38, 1.9, 4.2] {
            let x = if z < 0. && z > -1. { 1.69 } else { 1.96 };
            m.block(v(side * x, 1.4, z), v(0.24, 2.95, 0.29), 0x905232);
            m.box_rot(
                v(side * (x - 0.31), 2.33, z),
                v(0.14, 0.98, 0.15),
                Quat::from_rotation_z(side * 0.79),
                0xca8048,
            );
            for y in [0.2, 1.88, 2.54] {
                m.block(v(side * x, y, z), v(0.285, 0.107, 0.33), metal);
                m.block(v(side * x, y, z - 0.17), Vec3::splat(0.037), 0xbb9a69);
            }
        }
        m.block(v(side * 1.94, 1.2, 0.), v(0.68, 2.52, 0.46), 0x553435);
        m.block(v(side * 0.257, 0.036, 0.), v(0.057, 0.066, 13.), 0xb1a797);
        let lamp = v(side * 1.4, 1.69, -0.58);
        m.block(lamp + v(side * 0.15, 0.215, 0.), v(0.41, 0.045, 0.1), metal);
        for sy in [-1., 1.] {
            m.block(lamp + Vec3::Y * 0.184 * sy, v(0.25, 0.062, 0.25), metal);
            m.block(lamp + v(sy * 0.1, 0., -0.108), v(0.023, 0.36, 0.03), metal);
        }
        m.kind = 2.;
        m.block(lamp, v(0.207, 0.32, 0.201), 0xffdf8b);
        m.kind = 0.;
        for j in 0..48 {
            let a = j as f32;
            m.box_rot(
                v(side * (1.46 + 0.59 * (a * 5.2).sin()), 0., -3.4 + 0.062 * a),
                Vec3::splat(0.12 + 0.09 * a.cos()),
                Quat::from_rotation_x(a) * Quat::from_rotation_z(1.26 * a),
                0x695a69,
            );
        }
        m.kind = 3.;
        for j in 0..19 {
            let a = j as f32;
            m.shard(
                v(
                    side * (0.9 + 0.29 * (a * 2.7).sin()),
                    -0.06,
                    1.05 + a * 0.218,
                ),
                0.81 + 0.57 * (a * 4.8).cos(),
                0.32 * a.sin(),
                if j % 3 == 0 { 0x649bff } else { 0x28efdb },
            );
        }
        m.kind = 0.;
    }
    for z in [-3.1, -0.38, 1.9, 4.2] {
        m.block(v(0., 2.69, z), v(4.5, 0.32, 0.31), 0x805034);
    }
    for j in -22..22 {
        let z = j as f32 * 0.29;
        m.block(v(0., -0.024, z), v(0.89, 0.066, 0.136), 0x925935);
        for x in [-0.32, 0.32] {
            m.block(v(x, 0.025, z), v(0.044, 0.038, 0.044), metal);
        }
    }
    // A brass 04 plate on the lintel.
    m.block(v(0., 2.635, -0.565), v(0.74, 0.235, 0.065), 0x282534);
    m.kind = 2.;
    for (j, row) in ["1110101", "1010101", "1010111", "1010001", "1110001"]
        .iter()
        .enumerate()
    {
        for (i, pixel) in row.bytes().enumerate() {
            if pixel == b'1' {
                m.block(
                    v(
                        (3. - i as f32) * 0.028,
                        2.635 + (2. - j as f32) * 0.03,
                        -0.604,
                    ),
                    v(0.028, 0.03, 0.01),
                    0xffd793,
                );
            }
        }
    }
    m.kind = 4.;
    m.block(v(0., 0.185, 0.), v(0.6, 0.08, 0.78), metal);
    for i in 0..4 {
        let w = 0.59 + 0.041 * i as f32;
        m.block(
            v(0., 0.245 + i as f32 * 0.095, 0.),
            v(w, 0.088, w + 0.15),
            0xb76931,
        );
    }
    m.block(v(0., 0.595, 0.), v(0.758, 0.05, 0.9), metal);
    for side in [-1., 1.] {
        for z in [-0.27, 0.27] {
            let p = v(0.257 * side, 0.16, z);
            for i in 0..9 {
                m.box_rot(
                    p,
                    v(0.082, 0.192, 0.07),
                    Quat::from_rotation_x(i as f32 * 0.35),
                    0x222836,
                );
            }
            m.block(p, v(0.12, 0.067, 0.067), 0xd6a065);
        }
        m.box_rot(
            v(0.335 * side, 0.4, -0.407),
            v(0.054, 0.43, 0.071),
            Quat::from_rotation_z(-0.19 * side),
            metal,
        );
    }
    for j in 0..14 {
        let a = j as f32;
        m.box_rot(
            v(a.cos() * 0.2, 0.616, 0.31 * (2.23 * a).sin()),
            Vec3::splat(0.175),
            Quat::from_rotation_z(a) * Quat::from_rotation_x(2.6 * a),
            0x444051,
        );
    }
    m.vertices
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct View {
    matrix: [f32; 16],
    eye: [f32; 4],
    motion: [f32; 4],
}

pub fn view(t: f32, cart: f32, step: u8) -> View {
    let smooth = |a: f32, b: f32| {
        let x = ((t - a) / (b - a)).clamp(0., 1.);
        x * x * (3. - 2. * x)
    };
    let u = smooth(200., 308.) - smooth(402., 520.);
    let eye = v(-0.82 + 1.15 * smooth(0., 195.), 1.49, -3.78).lerp(v(1.02, 1.03, -2.89), u);
    let focus = v(0., 1.09 - 0.46 * u, 0.);
    let projection = Mat4::perspective_rh(56f32.to_radians(), 16. / 9., 0.035, 30.);
    View {
        matrix: (projection * Mat4::look_at_rh(eye, focus, Vec3::Y)).to_cols_array(),
        eye: eye.extend(1.).to_array(),
        motion: [cart, t, step as f32, 0.],
    }
}
