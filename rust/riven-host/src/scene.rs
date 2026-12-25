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
    cart(&mut m);
    m.vertices
}

fn cart(m: &mut Model) {
    let metal = 0x304257;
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
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct View {
    matrix: [f32; 16],
    eye: [f32; 4],
    motion: [f32; 4],
    target: [f32; 4],
    roofs: [f32; 4],
    ties: [[f32; 4]; 4],
    pieces: [[[f32; 4]; 3]; 28],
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
        ties: [[0.; 4]; 4],
        pieces: [[[0.; 4]; 3]; 28],
        matrix: (projection * Mat4::look_at_rh(eye, focus, Vec3::Y)).to_cols_array(),
        eye: eye.extend(1.).to_array(),
        roofs: [0.; 4],
        motion: [cart, t, step as f32, 0.],
        target: [0.; 4],
    }
}

use crate::stream::{Chunk, Gallery};
use voxel_core::destruction::mine::STEP;

pub fn chunk(id: usize, page: &Chunk) -> Vec<Vertex> {
    let mut m = Model::default();
    let a = &page.mesh;
    m.vertices.extend(a.indices.iter().map(|&idx| {
        let i = idx as usize;
        let (p, n, c) = (a.positions[i], a.normals[i], a.colors[i]);
        Vertex::new(
            v(p.x, p.y, p.z) * STEP + page.origin,
            v(n.x, n.y, n.z),
            v(c.r, c.g, c.b),
            1.,
        )
    }));
    if id == 4 {
        cart(&mut m);
        m.kind = 0.;
    }
    let band = id / 2;
    if id % 2 == 1 && !(2..6).contains(&band) {
        return m.vertices;
    }
    let x = page.origin.x + 3.2;
    let z = page.origin.z + 3.2;
    let wood = 0x9b5935;
    let iron = 0x35405a;
    for s in [-1., 1.] {
        let edge = x + s * 1.83;
        m.block(v(x + s * 0.61, 0.154, z), v(0.085, 0.095, 6.4), 0xc6b4a1);
        // Keep the cross gallery clear between the two tracks.
        if matches!(band, 2 | 4 | 5) && (s > 0.) == id.is_multiple_of(2) {
            continue;
        }
        m.block(v(edge, 2., z), v(0.21, 4., 0.27), wood);
        m.box_rot(
            v(edge - s * 0.44, 3.32, z),
            v(0.16, 1.42, 0.17),
            Quat::from_rotation_z(s * 0.76),
            0xca854a,
        );
        for y in [0.24, 2.52, 3.66] {
            m.block(v(edge, y, z), v(0.256, 0.155, 0.31), iron);
            m.block(v(edge, y, z - 0.16), Vec3::splat(0.05), 0xc08c4b);
        }
        let lamp = v(edge - s * 0.28, 2.42, z + 0.19);
        m.block(lamp + v(0.14 * s, 0.21, 0.), v(0.44, 0.05, 0.08), iron);
        for h in [-0.19, 0.19] {
            m.block(lamp + Vec3::Y * h, v(0.23, 0.06, 0.23), iron);
        }
        m.kind = 2.;
        m.block(lamp, v(0.19, 0.33, 0.19), 0xffcf77);
        m.kind = 0.;
    }
    for j in 0..8 {
        m.block(
            v(x, 0.049, z - 2.8 + j as f32 * 0.8),
            v(1.86, 0.104, 0.23),
            0x935633,
        );
    }
    m.block(v(x, 3.99, z), v(4.16, 0.31, 0.33), wood);
    m.kind = 3.;
    for j in 0..8 {
        let a = j as f32;
        let p = v(x - 1.64 + 0.18 * (a * 2.7).sin(), 0.05, z + 1.17 + 0.13 * a);
        m.shard(
            p,
            0.57 + 0.51 * (1. + (a * 4.83).cos()),
            0.27 * a.sin(),
            [0x4aeced, 0xbc7fff, 0x68a6ff][id % 3],
        );
    }
    m.vertices
}

// A small screen-space quad keeps the sight visible even over empty space.
pub fn sight() -> [Vertex; 6] {
    [
        (-1., -1.),
        (1., -1.),
        (1., 1.),
        (-1., -1.),
        (1., 1.),
        (-1., 1.),
    ]
    .map(|(x, y)| Vertex::new(v(x * 0.05, y * 0.08, 0.), Vec3::Z, Vec3::ONE, 5.))
}

// Both spans share an immutable buffer. The vertex shader receives
// the same lower-face heights used by movement and clearance queries.
pub fn spans() -> Vec<Vertex> {
    let mut m = Model::default();
    for (id, plane) in voxel_core::destruction::mine::ROOFS.into_iter().enumerate() {
        let z = plane as f32 * STEP;
        // Stationary crown around the opening, with no solid below the
        // height of the cuttable rock. The loose span moves independently.
        m.kind = 8. + id as f32;
        m.block(v(3.2, 5.55, z), v(8., 0.6, 12.8), 0x302a40);
        for side in [-1., 1.] {
            for j in 0..16 {
                let x = 3.2 + side * 2.50;
                let depth = z - 6. + j as f32 * 0.8;
                let height = 2.64 + 0.12 * ((j * 7 + id) % 4) as f32;
                m.block(
                    v(x, 5.4 - height * 0.5, depth),
                    v(0.94, height, 0.798),
                    0x51465f,
                );
            }
            for j in 0..10 {
                let x = 1.4 + j as f32 * 0.4;
                let height = 1.1 + 0.12 * ((j * 3 + id) % 4) as f32;
                m.block(
                    v(x, 5.3 - height * 0.5, z + side * 3.6),
                    v(0.398, height, 5.6),
                    0x50445a,
                );
            }
        }
        m.kind = 6. + id as f32;
        for side in [-1., 1.] {
            let beam = z + side * 0.61;
            m.block(v(3.2, 0.15, beam), v(4., 0.3, 0.31), 0x93542b);
            for x in [1.6, 2.8, 3.6, 4.8] {
                m.block(v(x, 0.15, beam), v(0.17, 0.31, 0.34), 0x384353);
                m.block(v(x, 0.16, beam + side * 0.18), Vec3::splat(0.066), 0xf3b568);
            }
            for i in 0..10 {
                let x = 1.4 + i as f32 * 0.4;
                let h = 0.93 + 0.12 * ((i * 7 + id) % 6) as f32;
                if side < 0. {
                    m.block(v(x, 0.37, z), v(0.389, 0.14, 1.58), 0xc4814b);
                }
                for layer in 0..3 {
                    let d = h / 3.;
                    let tone = [0x807185, 0x645c71, 0x887786, 0x6a6279][(i + layer * 3 + id) % 4];
                    m.block(
                        v(x, 0.44 + d * (layer as f32 + 0.5), z + side * 0.4),
                        v(0.395, d - 0.007, 0.79),
                        tone,
                    );
                }
            }
        }
    }
    m.vertices
}

pub fn fragments() -> Vec<Vertex> {
    let mut m = Model::default();
    for i in 0..voxel_core::destruction::mine::drift::MAX_PIECES {
        m.kind = 20. + i as f32;
        m.block(Vec3::ZERO, v(1., 0.38, 0.38), [0xe89642, 0xba602b][i % 2]);
        for x in [-0.39, 0.39] {
            m.block(v(x, 0., 0.), v(0.06, 0.397, 0.397), 0x433846);
            m.block(v(x, 0.2, 0.), v(0.03, 0.01, 0.06), 0xfaba56);
        }
    }
    m.vertices
}

impl View {
    pub fn fragments(
        &mut self,
        drift: &voxel_core::destruction::mine::drift::Drift,
        resident: u16,
    ) {
        for (slot, b) in self.pieces.iter_mut().zip(&drift.beams) {
            let p = b.centre;
            let page = (p.z / 6.4) as u32 * 2 + (p.x / 6.4) as u32;
            if resident & (1 << page) != 0 {
                *slot = [
                    [p.x, p.y, p.z, b.len_m()],
                    [b.axis.x, b.axis.y, b.axis.z, 0.],
                    [b.up.x, b.up.y, b.up.z, 0.],
                ];
            }
        }
    }

    pub fn timber(
        &mut self,
        rack: &voxel_core::destruction::mine::timber::Rack,
        tick: u32,
        resident: u16,
    ) {
        self.ties = rack.ties.map(|tie| {
            let loaded = resident & (1 << (2 * (tie.z / 6400))) != 0;
            [
                tie.z as f32 * 0.001,
                if loaded { tie.y as f32 * 0.001 } else { -32. },
                0.,
                0.,
            ]
        });
        self.roofs[3] = if resident & 4 == 0 {
            -1.
        } else if rack.released == 0 {
            0.
        } else {
            ((tick - rack.released + 1) as f32 / 6.).min(1.)
        };
    }
}

pub fn timber() -> Vec<Vertex> {
    let mut m = Model::default();
    for i in 0..4 {
        m.kind = 10. + i as f32;
        m.block(
            v(3.2, 0., 0.),
            v(1.44, 0.27, 0.27),
            [0xe18b35, 0xa7551e, 0xfcac46, 0xca732b][i],
        );
        for x in [2.67, 3.73] {
            m.block(v(x, 0., 0.), v(0.095, 0.28, 0.28), 0x3c393c);
            m.block(v(x, 0.142, 0.), v(0.05, 0.022, 0.05), 0xffcf86);
        }
    }
    m.kind = 14.;
    for x in [2.55, 2.88, 3.52, 3.85] {
        m.block(v(x, 0.86, 8.845), v(0.065, 1.72, 0.09), 0x373743);
        m.block(v(x, 1.68, 8.845), v(0.094, 0.15, 0.11), 0xeeae53);
    }
    for y in [0.24, 1.19] {
        m.block(v(3.2, y, 8.92), v(1.59, 0.105, 0.1), 0x5b4851);
        for x in [2.55, 3.85] {
            m.block(v(x, y, 8.98), Vec3::splat(0.072), 0xffb452);
        }
    }
    m.vertices
}

pub fn player_view(
    eye: Vec3,
    look: Vec3,
    target: Option<[usize; 3]>,
    flash: f32,
    status: f32,
    roofs: [f32; 2],
    tick: u32,
) -> View {
    let eye = (eye - Vec3::Y) * STEP;
    let matrix = Mat4::perspective_rh(66f32.to_radians(), 16. / 9., 0.025, 90.)
        * Mat4::look_to_rh(eye, look, Vec3::Y);
    let at = target.map_or([-1.; 3], |xyz| xyz.map(|i| i as f32));
    View {
        ties: [[0.; 4]; 4],
        pieces: [[[0.; 4]; 3]; 28],
        matrix: matrix.to_cols_array(),
        eye: eye.extend(1.).to_array(),
        motion: [status, flash, 0., -20.],
        target: [at[0], at[1], at[2], 1.],
        roofs: [roofs[0], roofs[1], tick as f32 / 30., 0.],
    }
}

pub fn deep_view(world: &Gallery, frame: u32, manual: bool) -> View {
    let t = frame as f32;
    let ramp = |a: f32, b: f32| {
        let u = ((t - a) / (b - a)).clamp(0., 1.);
        u * u * (3. - 2. * u)
    };
    let z = if manual {
        world.centre as f32
    } else {
        world.camera_z
    } * STEP;
    let side = if manual {
        f32::from(world.centre == 40)
    } else {
        ramp(80., 101.) - ramp(128., 149.)
    };
    let fly = if manual {
        f32::from(!matches!(world.centre, 32 | 40))
    } else {
        ramp(132., 154.) - ramp(201., 224.)
    };
    let pan = if manual {
        0.
    } else {
        0.37 * (t * 0.046).sin() * (1. - ramp(60., 80.))
    };
    let mut eye = v(3.52 + pan, 2.51, z - 2.96).lerp(v(2.97, 1.6, z + 0.28), side);
    let mut aim = v(3.2, 1.38, z).lerp(v(6.4, 1.25, z), side);
    let orbit = ramp(145., 206.);
    eye = eye.lerp(v(19. - 7. * orbit, 16.5, z - 11.), fly);
    aim = aim.lerp(v(6.4, 0.7, z), fly);
    let matrix = Mat4::perspective_rh(66f32.to_radians(), 16. / 9., 0.045, 90.)
        * Mat4::look_at_rh(eye, aim, Vec3::Y);
    View {
        ties: [[0.; 4]; 4],
        pieces: [[[0.; 4]; 3]; 28],
        matrix: matrix.to_cols_array(),
        eye: eye.extend(1.).to_array(),
        target: [0.; 4],
        roofs: [0.; 4],
        motion: [
            z,
            t,
            fly,
            if world.passage(false, true) == Some(false) {
                10.38
            } else if manual {
                18.2
            } else {
                10.38 + 7.82 * ramp(64., 95.)
            },
        ],
    }
}
