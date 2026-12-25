//! Grid-space camera. Both live input and recorded poses use the centre ray.
use crate::{scene, stream::Gallery};
use glam::{vec2, vec3, Vec2, Vec3};
use std::{io, path::Path, time::Instant};
use winit::{
    dpi::PhysicalSize,
    event::{ElementState, MouseButton, TouchPhase, WindowEvent},
    keyboard::{KeyCode, PhysicalKey},
};

pub struct Player {
    eye: Vec3,
    look: Vec3,
    cursor: Vec2,
    drag: Option<(Option<u64>, Vec2, bool)>,
    flash: f32,
}

#[derive(Default)]
pub struct Stroke {
    pub at: Option<[usize; 3]>,
    pub removed: usize,
    pub elapsed: u128,
    pub save_ns: u128,
}

impl Default for Player {
    fn default() -> Self {
        Self {
            eye: vec3(8.25, 4.8, 25.25),
            look: Vec3::Z,
            cursor: Vec2::ZERO,
            drag: None,
            flash: 0.,
        }
    }
}

impl Player {
    pub fn view(&mut self, gallery: &Gallery) -> scene::View {
        let target = gallery.target(self.eye, self.look);
        let status = match &gallery.writer {
            Some(w) if w.failure.is_some() => -1.,
            Some(w) if w.confirmed != gallery.tick() => 1.,
            Some(_) => 2.,
            None => 0.,
        };
        let view = scene::player_view(self.eye, self.look, target, self.flash, status);
        self.flash = (self.flash - 0.15).max(0.);
        view
    }

    fn strike(&mut self, gallery: &mut Gallery, precision: bool, dir: &Path) -> io::Result<Stroke> {
        let start = Instant::now();
        let at = gallery.target(self.eye, self.look);
        let (removed, save_ns) = match at {
            Some(at) => gallery.strike(at, precision, dir)?,
            None => (0, 0),
        };
        if removed > 0 {
            self.flash = 1.;
        }
        Ok(Stroke {
            at,
            removed,
            elapsed: start.elapsed().as_nanos(),
            save_ns,
        })
    }

    fn walk(&mut self, gallery: &mut Gallery, forward: f32, right: f32) -> io::Result<()> {
        let front = (self.look * vec3(1., 0., 1.)).normalize();
        let step = (front * forward + front.cross(Vec3::Y) * right) * 0.25;
        for _ in 0..4 {
            let p = self.eye + step;
            if ![-0.32, 0.32].into_iter().all(|x| {
                [-0.32, 0.32]
                    .into_iter()
                    .all(|z| gallery.walkable(p + vec3(x, 0., z)))
            }) {
                break;
            }
            self.eye = p;
        }
        gallery.focus(self.eye.z as usize)
    }

    fn motion(&mut self, id: Option<u64>, to: Vec2, scale: f32) {
        let Some((owner, last, moved)) = &mut self.drag else {
            return;
        };
        if *owner != id {
            return;
        }
        let delta = (to - *last) / scale.max(1.);
        if !*moved && delta.length() < 0.008 {
            return;
        }
        *moved = true;
        *last = to;
        let yaw = self.look.x.atan2(self.look.z) - delta.x * 3.;
        let pitch = (self.look.y.asin() - delta.y * 2.).clamp(-1.45, 1.45);
        self.look = vec3(
            yaw.sin() * pitch.cos(),
            pitch.sin(),
            yaw.cos() * pitch.cos(),
        );
    }

    // Leave reload, exit, resize and redraw to the host.
    pub fn input(
        &mut self,
        event: &WindowEvent,
        size: PhysicalSize<u32>,
        gallery: &mut Gallery,
        dir: &Path,
    ) -> io::Result<bool> {
        let scale = size.height as f32;
        match event {
            WindowEvent::KeyboardInput { event: k, .. } if k.state == ElementState::Pressed => {
                match k.physical_key {
                    PhysicalKey::Code(KeyCode::KeyW) => self.walk(gallery, 1., 0.)?,
                    PhysicalKey::Code(KeyCode::KeyS) => self.walk(gallery, -1., 0.)?,
                    PhysicalKey::Code(KeyCode::KeyA) => self.walk(gallery, 0., -1.)?,
                    PhysicalKey::Code(KeyCode::KeyD) => self.walk(gallery, 0., 1.)?,
                    PhysicalKey::Code(KeyCode::Space) if !k.repeat => {
                        self.strike(gallery, false, dir)?;
                    }
                    PhysicalKey::Code(KeyCode::KeyR | KeyCode::Escape) => return Ok(false),
                    _ => {}
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = vec2(position.x as f32, position.y as f32);
                self.motion(None, self.cursor, scale);
            }
            WindowEvent::MouseInput { state, button, .. } => match (button, state) {
                (MouseButton::Left, ElementState::Pressed) => {
                    self.drag = Some((None, self.cursor, false))
                }
                (MouseButton::Left, ElementState::Released) => {
                    if matches!(self.drag.take(), Some((None, _, false))) {
                        self.strike(gallery, false, dir)?;
                    }
                }
                (MouseButton::Right, ElementState::Pressed) => {
                    self.strike(gallery, true, dir)?;
                }
                _ => {}
            },
            WindowEvent::Touch(t) => {
                let p = vec2(t.location.x as f32, t.location.y as f32);
                if self.drag.is_some_and(|(id, _, _)| id != Some(t.id)) {
                    return Ok(true);
                }
                match t.phase {
                    TouchPhase::Started => self.drag = Some((Some(t.id), p, false)),
                    TouchPhase::Moved => self.motion(Some(t.id), p, scale),
                    TouchPhase::Cancelled => self.drag = None,
                    TouchPhase::Ended => {
                        self.motion(Some(t.id), p, scale);
                        if let Some((_, _, false)) = self.drag.take() {
                            let u = p.x / size.width.max(1) as f32;
                            if !(0.18..=0.82).contains(&u) {
                                self.walk(gallery, if u < 0.18 { -1. } else { 1. }, 0.)?;
                            } else {
                                self.strike(gallery, p.y < scale * 0.25, dir)?;
                            }
                        }
                    }
                }
            }
            WindowEvent::Focused(false) => self.drag = None,
            _ => return Ok(false),
        }
        Ok(true)
    }

    pub fn replay(&mut self, gallery: &mut Gallery, frame: u32, dir: &Path) -> io::Result<Stroke> {
        let ramp = |a: f32, b: f32| {
            let t = ((frame as f32 - a) / (b - a)).clamp(0., 1.);
            t * t * (3. - 2. * t)
        };
        let z = 25.25 + 15. * ramp(96., 116.) + 69. * ramp(159., 189.) - 84. * ramp(190., 224.);
        self.eye = vec3(8.25, 4.8, z);
        gallery.focus(z as usize)?;
        // These are sight lines, not brush coordinates. Two successive hits
        // down the same line must select different layers of the wall.
        let rail = vec3(7.5, 5.5, 31.) - vec3(8.25, 4.8, 25.25);
        let mut ray = rail;
        for (start, end, direction) in [
            (29., 39., vec3(1.25, 0.7, 5.75)),
            (42., 50., vec3(-0.75, -2.3, 5.75)),
            (53., 61., vec3(1.25, -2.3, 5.75)),
            (66., 80., vec3(4.75, -2.3, 2.25)),
            (91., 102., Vec3::Z * 5.),
            (109., 120., vec3(6.75, 0.7, -0.75)),
            (122., 130., vec3(6.75, 0.7, 1.25)),
            (132., 140., vec3(6.75, -2.3, -0.75)),
            (142., 150., vec3(6.75, -2.3, 1.25)),
            (154., 166., Vec3::Z * 5.),
            (221., 225., rail),
            (244., 254., vec3(0.25, 2.7, 5.75)),
        ] {
            ray = ray.lerp(direction, ramp(start, end));
        }
        self.look = ray.normalize();
        if matches!(
            frame,
            16 | 27 | 32 | 40 | 51 | 62 | 81 | 90 | 121 | 131 | 141 | 151 | 255
        ) {
            self.strike(gallery, frame == 16, dir)
        } else {
            Ok(Stroke::default())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn replay_matches_resident_terrain_and_can_continue_after_reload() {
        let root = std::env::temp_dir().join(format!("riven-dig-{}", std::process::id()));
        let dense = root.join("dense");
        let streamed = root.join("streamed");
        fs::create_dir_all(&dense).unwrap();
        fs::create_dir_all(&streamed).unwrap();
        let mut a = Gallery::load(&dense, true, false, true).unwrap();
        let mut b = Gallery::load(&streamed, false, false, true).unwrap();
        let (mut first, mut second) = (Player::default(), Player::default());
        let mut total = 0;
        for i in 0..crate::stream::LENGTH {
            if i == crate::stream::RESTART {
                b = Gallery::load(&streamed, false, true, true).unwrap();
                second = Player::default();
            }
            let left = first.replay(&mut a, i, &dense).unwrap();
            let right = second.replay(&mut b, i, &streamed).unwrap();
            b.prepare().unwrap();
            assert_eq!((left.at, left.removed), (right.at, right.removed));
            total += left.removed;
            if i == 32 {
                assert_eq!(left.at, None);
            }
            if left.elapsed > 0 || matches!(i, 0 | 225 | 240) {
                for (id, chunk) in &b.chunks {
                    assert_eq!(a.chunks[id].mesh.positions, chunk.mesh.positions);
                    assert_eq!(a.chunks[id].mesh.indices, chunk.mesh.indices);
                }
                for side in [true, false] {
                    for cart in [true, false] {
                        assert_eq!(a.passage(side, cart), b.passage(side, cart));
                    }
                }
            }
        }
        assert_eq!(total, 164);
        for slot in ["shift.0", "shift.1"] {
            assert_eq!(
                fs::read(dense.join(slot)).unwrap(),
                fs::read(streamed.join(slot)).unwrap()
            );
        }
        // Dig beyond the preset clock, then exercise the actual disk reader.
        for x in 3..=12 {
            assert_eq!(b.strike([x, 8, 22], true, &streamed).unwrap().0, 1);
        }
        assert_eq!(b.tick(), 49);
        let reopened = Gallery::load(&streamed, false, true, true).unwrap();
        assert_eq!(reopened.tick(), b.tick());
        assert_eq!(reopened.fingerprint(), b.fingerprint());
        fs::remove_dir_all(&root).unwrap();
    }
}
