//! Grid-space camera. Both live input and recorded poses use the centre ray.
use crate::{scene, stream::Gallery};
use glam::{vec2, vec3, Vec2, Vec3};
use std::{io, path::Path, time::Instant};
use voxel_core::destruction::mine::ROOFS;
use winit::{
    dpi::PhysicalSize,
    event::{ElementState, MouseButton, TouchPhase, WindowEvent},
    keyboard::{KeyCode, PhysicalKey},
};

#[derive(Clone, Copy, PartialEq)]
pub enum DriftRoute {
    Narrow,
    Wide,
    Twin,
    Offset,
    Retry,
}
impl DriftRoute {
    pub fn twin(self) -> bool {
        matches!(self, Self::Twin | Self::Offset)
    }
    pub fn resume(self) -> u32 {
        if self == Self::Retry {
            30
        } else if self.twin() {
            363
        } else {
            173
        }
    }
    pub fn continuous(self) -> bool {
        matches!(self, Self::Wide | Self::Offset)
    }
}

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
    pub fn centre(&self) -> usize {
        self.eye.z as usize
    }

    pub fn at_frame() -> Self {
        Self {
            eye: vec3(8., 3.4, 29.5),
            look: vec3(-3.5, -0.9, -6.).normalize(),
            ..Self::default()
        }
    }

    pub fn at_rack() -> Self {
        Self {
            eye: vec3(8.25, 4.8, 27.5),
            look: vec3(-0.75, -2.5, -10.5).normalize(),
            ..Self::default()
        }
    }

    pub fn at_lake() -> Self {
        Self {
            eye: vec3(8.25, 4.8, 21.25),
            look: vec3(-0.75, -2.5, -4.25).normalize(),
            ..Self::default()
        }
    }

    pub fn at_roof() -> Self {
        Self {
            eye: vec3(8., 4.8, 56.5),
            look: -Vec3::Z,
            ..Self::default()
        }
    }

    pub fn view(&mut self, gallery: &Gallery) -> scene::View {
        // The inspection camera has no health or rigid body. Move it to
        // the nearer edge if the player stands below a closing span.
        if let Some(id) = gallery.under_low_roof(self.eye) {
            let z = ROOFS[id] as f32;
            self.eye.z = z + if self.eye.z < z { -2.6 } else { 2.6 };
        }
        let target = gallery.target(self.eye, self.look);
        let status = match &gallery.writer {
            Some(w) if w.failure.is_some() => -1.,
            Some(w) if w.confirmed != gallery.queued_tick || gallery.pending_cut => 1.,
            Some(_) => 2.,
            None => 0.,
        };
        let roofs = std::array::from_fn(|id| {
            if gallery.roof_loaded(id) {
                gallery.roofs()[id].bottom_mm as f32 * 0.001
            } else {
                -32.
            }
        });
        let mut view = scene::player_view(
            self.eye,
            self.look,
            target,
            self.flash,
            status,
            roofs,
            gallery.tick(),
        );
        if let Some(rack) = gallery.rack() {
            view.timber(rack, gallery.tick(), gallery.resident);
        }
        if let Some(d) = gallery.drift() {
            view.fragments(d, gallery.resident);
        }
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

    /// Both widths use the same cuts until the observer opens the shoulders.
    pub fn drift_replay(
        &mut self,
        gallery: &mut Gallery,
        i: u32,
        dir: &Path,
        route: DriftRoute,
    ) -> io::Result<Stroke> {
        let step = i - u32::from(i >= route.resume());
        let f = step as f32;
        let wide = route == DriftRoute::Wide;
        let left = if route == DriftRoute::Twin { 5.5 } else { 4.5 };
        let ramp = |a: f32, b: f32| {
            let v = ((f - a) / (b - a)).clamp(0., 1.);
            v * v * (3. - 2. * v)
        };
        self.eye = vec3(
            8.,
            3.4 + 1.4 * ramp(24., 38.) + 2.6 * ramp(64., 100.) - 1.6 * ramp(175., 190.),
            29.5 + 9.5 * ramp(80., 128.) + 5.5 * ramp(205., 260.),
        );
        if route == DriftRoute::Retry {
            self.eye = vec3(8., 3.5 + 2.7 * ramp(64., 88.), 29.5 + 9. * ramp(119., 192.));
            let x = 4.5 + 7. * (ramp(12., 24.) - ramp(47., 61.))
                - 3.5 * (ramp(24., 29.) - ramp(38., 47.));
            let target = vec3(x, 3.5, 23.5 - ramp(26., 44.))
                .lerp(vec3(5.5 + 3. * ramp(83., 97.), 2.5, 16.5), ramp(64., 83.))
                .lerp(vec3(8., 1.9, 23. + 7.5 * ramp(126., 190.)), ramp(98., 120.));
            self.look = (target - self.eye).normalize();
            gallery.focus(self.centre())?;
            const HITS: [u32; 6] = [12, 24, 47, 61, 83, 97];
            let stroke = if HITS.contains(&step) && i != route.resume() {
                self.strike(gallery, step <= 61, dir)?
            } else {
                Stroke::default()
            };
            // Replaying the same step after process restart must also repeat
            // the impact light. It belongs to the camera, not the world save.
            if let Some(last) = HITS.iter().rev().find(|&&hit| hit <= step) {
                self.flash = (1. - 0.15 * (step - last) as f32).max(0.);
            }
            if i > 24 && i != route.resume() {
                gallery.physics_step(dir)?;
            }
            return Ok(stroke);
        }
        let target = vec3(4.5 + 7. * ramp(12., 24.), 2.5, 23.5)
            .lerp(vec3(8., 1.5, 23.), ramp(24., 34.))
            .lerp(vec3(5.5 + 3. * ramp(50., 60.), 2.5, 16.5), ramp(38., 50.))
            .lerp(vec3(8.7, 2., 23. + 7.5 * ramp(85., 135.)), ramp(60., 80.))
            .lerp(
                vec3(left + (11.5 - left) * ramp(192., 200.), 2.5, 32.5),
                ramp(175., 192.),
            )
            .lerp(vec3(8.6, 2., 33. + 5. * ramp(210., 270.)), ramp(200., 216.));
        // The wide route follows the beams under the first roof.
        let target = if wide && f >= 114. {
            let blend = ramp(114., 148.);
            let elapsed = f - 114.;
            let z = 26. + 0.262 * elapsed - 0.00068 * elapsed * elapsed;
            self.eye.z += (z + 7.5 - self.eye.z) * blend;
            self.eye.y -= 0.5 * blend;
            target.lerp(vec3(8.7, 2.4, z), blend)
        } else if route.twin() {
            let travel = ramp(234., 343.);
            self.eye.z += 10. * travel;
            self.eye.y += 0.7 * travel;
            target.lerp(vec3(8., 2.2, 46.6), travel)
        } else {
            target
        };
        self.look = (target - self.eye).normalize();
        gallery.focus(self.centre())?;
        let hit = matches!(step, 12 | 24 | 50 | 60) || (!wide && matches!(step, 192 | 200));
        let stroke = if hit {
            self.strike(gallery, false, dir)?
        } else {
            Stroke::default()
        };
        if i > 24 && i != route.resume() {
            gallery.physics_step(dir)?;
        }
        Ok(stroke)
    }

    /// The release is driven by the solver. Only the two aim inputs,
    /// observer path and checkpoint boundary are prescribed here.
    pub fn jam_replay(&mut self, gallery: &mut Gallery, i: u32, dir: &Path) -> io::Result<Stroke> {
        let frame = i - u32::from(i >= 61);
        let ramp = |start: f32, end: f32| {
            let t = ((frame as f32 - start) / (end - start)).clamp(0., 1.);
            t * t * (3. - 2. * t)
        };
        let pull = ramp(68., 118.);
        let travel = ramp(118., 144.) - ramp(149., 177.);
        let z = 27.5 + 12.5 * pull + 15. * travel + 5.5 * ramp(149., 177.);
        self.eye = vec3(8.25 - 1.6 * ramp(83., 105.), 4.8 + 1.5 * ramp(27., 48.), z);
        gallery.focus(z as usize)?;
        let ray = vec3(-0.75 + 2. * ramp(15., 23.), -2.5, -10.5)
            .lerp(vec3(0., -4.2, -6.5), ramp(26., 50.))
            .lerp(vec3(1., -3.5, -8.), pull);
        self.look = ray.normalize();
        let stroke = if matches!(i, 14 | 24) {
            self.strike(gallery, false, dir)?
        } else {
            Stroke::default()
        };
        if i > 14 && i != 61 {
            gallery.physics_step(dir)?;
        }
        Ok(stroke)
    }

    /// Gallery and camera coordinates are in cells. The replay uses the
    /// interactive ray and brush, with extra 30 Hz steps between shots.
    pub fn flood_replay(
        &mut self,
        gallery: &mut Gallery,
        i: u32,
        dir: &Path,
    ) -> io::Result<Stroke> {
        let ramp = |start: f32, end: f32| {
            let t = ((i as f32 - start) / (end - start)).clamp(0., 1.);
            t * t * (3. - 2. * t)
        };
        let side = ramp(207., 230.) - ramp(279., 299.);
        let z = 21.25
            + 4. * ramp(27., 48.)
            + 14.25 * ramp(82., 109.)
            + 52. * (ramp(230., 253.) - ramp(261., 279.));
        self.eye = vec3(8.25 + 15.5 * side, 4.8, z);
        gallery.focus(z as usize)?;
        let mut ray = vec3(
            -0.75 + 2. * ramp(18., 24.) - 2. * ramp(26., 32.),
            -2.5 + 3. * ramp(25., 31.),
            -4.25,
        );
        if i >= 32 {
            let turn = std::f32::consts::PI * (1. - ramp(32., 51.));
            ray = vec3(5.75 * turn.sin(), 0.7, 5.75 * turn.cos());
            ray.x += -0.75 + 2. * ramp(56., 62.) - 2. * ramp(64., 70.) + 2. * ramp(72., 78.);
            ray.y -= 3. * ramp(64., 70.);
        }
        if i >= 80 {
            ray = ray.lerp(vec3(0., -2.8, 7.5), ramp(80., 97.));
            ray = ray.lerp(vec3(-4., -0.5, 7.5), ramp(101., 119.));
            ray.x += 7.5 * ramp(122., 142.);
            ray = ray.lerp(vec3(0., 0.6, 7.5), ramp(144., 154.));
            ray.y -= 2.6 * ramp(161., 176.);
            ray = ray.lerp(vec3(6.75, -2.5, 0.), ramp(178., 193.));
            ray.y += 3.1 * ramp(195., 202.);
            ray = ray.lerp(vec3(0., -2.5, 7.), ramp(214., 233.));
            let yaw = std::f32::consts::PI
                * (ramp(249., 266.) + 0.5 * ramp(268., 279.) + 0.5 * ramp(290., 302.));
            if i >= 249 {
                ray = vec3(7. * yaw.sin(), -3., 7. * yaw.cos());
            }
        }
        self.look = ray.normalize();
        let stroke = if matches!(i, 16 | 25 | 55 | 63 | 71 | 79 | 120 | 144 | 194 | 203) {
            self.strike(gallery, false, dir)?
        } else {
            Stroke::default()
        };
        // The breach itself advances one tick. Hold the checkpoint pose
        // before continuing to integrate the saved face velocities.
        let steps = match i {
            0..=16 | 160 => 0,
            17..=144 => 2,
            145..=170 => 1,
            _ => 4,
        };
        for _ in 0..steps {
            gallery.physics_step(dir)?;
        }
        Ok(stroke)
    }

    // The control and restarted runs sample the same camera. Frame 74
    // repeats the checkpoint before either simulation advances again.
    pub fn roof_replay(
        &mut self,
        gallery: &mut Gallery,
        frame: u32,
        dir: &Path,
    ) -> io::Result<Stroke> {
        let camera_frame = if frame == 74 { 73 } else { frame };
        let ramp = |a: f32, b: f32| {
            let t = ((camera_frame as f32 - a) / (b - a)).clamp(0., 1.);
            t * t * (3. - 2. * t)
        };
        let z = 56.5 + 15. * ramp(96., 119.) + 44. * ramp(149., 166.) - 27. * ramp(174., 194.);
        self.eye = vec3(8., 4.8, z);
        gallery.focus(z as usize)?;
        let yaw = std::f32::consts::PI * (1. - ramp(94., 117.) + ramp(158., 176.));
        let follow = ramp(66., 84.) * (1. - ramp(95., 116.)) + ramp(174., 194.);
        let mut ray = vec3(yaw.sin() * 7.5, 1.55 - 2.45 * follow, yaw.cos() * 7.5);
        for (start, hit, x) in [
            (0., 18., -3.75),
            (31., 58., 3.75),
            (116., 128., -3.75),
            (131., 149., 3.75),
        ] {
            let weight = ramp(start, hit - 2.) * (1. - ramp(hit, hit + 8.));
            ray.x += weight * x;
            ray.y -= weight * 2.05;
        }
        self.look = ray.normalize();
        if matches!(frame, 18 | 58 | 128 | 149) {
            return self.strike(gallery, false, dir);
        }
        if frame != 74 {
            gallery.physics_step(dir)?;
        }
        Ok(Stroke::default())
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
