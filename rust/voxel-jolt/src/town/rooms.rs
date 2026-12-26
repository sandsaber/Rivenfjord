//! A ground-floor wall is a selectable bearing. The last release gives
//! gravity control of the upper storeys, as one compound or loose panels.
use super::*;
use voxel_core::destruction::support::{CutError, SupportLayout, SupportState};

#[derive(Clone, Copy, Serialize, Deserialize)]
struct WallCut {
    lot: usize,
    wall: u8,
    at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    expected: Option<u8>,
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Rooms {
    rigid: bool,
    queue: Vec<WallCut>,
}

impl Site {
    fn room_panels(&self) -> Vec<Panel> {
        let mut panels = self.panels();
        for p in &mut panels[..4] {
            // Leave room for the corners to rotate out between the deck
            // and the ceiling. Flush collision boxes can wedge a cut wall.
            p.half.y = 1.21;
            p.center.y = 1.275;
        }
        // A 20 cm floor rests on the four ground walls. Preserve the air
        // inside the upper shell and its open window and roof geometry.
        for p in &mut panels[4..] {
            p.center.y += 0.1;
        }
        panels.push(Panel {
            center: Vec3::Y * 2.65,
            rotation: Quat::IDENTITY,
            half: Vec3::new(self.w, 0.10, self.d),
        });
        panels
    }

    fn room_pieces(&self, rigid: bool) -> Vec<Piece> {
        let mut parts = self.room_panels();
        if rigid {
            parts.truncate(4);
            // The body transform is the building origin, not its mass centre.
            parts.push(Panel {
                center: Vec3::ZERO,
                rotation: Quat::IDENTITY,
                half: Vec3::ZERO,
            });
        }
        parts
            .iter()
            .map(|p| Piece {
                position: (self.origin + self.yaw * p.center).into(),
                rotation: (self.yaw * p.rotation).to_array(),
                linear: [0.; 3],
                angular: [0.; 3],
                resting: true,
                handle: None,
            })
            .collect()
    }
}

fn compound(panels: &[Panel]) -> Result<Shape> {
    let shapes = panels
        .iter()
        .map(|p| Shape::new_box(p.half.to_array().into()))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let children: Vec<_> = panels
        .iter()
        .zip(&shapes)
        .map(|(p, shape)| CompoundChild {
            shape,
            position: p.center.to_array().into(),
            rotation: p.rotation.to_array().into(),
            user_data: 0,
        })
        .collect();
    Ok(Shape::new_compound(&children)?)
}

impl Town {
    pub fn rooms(rigid: bool) -> Result<Self> {
        let mut town = Self::district()?;
        town.save.rooms = Some(Rooms {
            rigid,
            queue: Vec::new(),
        });
        Ok(town)
    }

    pub fn room_mode(&self) -> Option<bool> {
        self.save.rooms.as_ref().map(|r| r.rigid)
    }

    fn can_cut(&self, lot: usize, wall: u8) -> bool {
        lot < self.sites.len()
            && wall < 4
            && self
                .save
                .ruins
                .get(&lot)
                .is_none_or(|r| r.room && r.bearing & (1 << wall) != 0)
    }

    pub fn request_wall(&mut self, lot: usize, wall: u8, at: u64) -> bool {
        self.queue_wall(lot, wall, at, None)
    }

    /// Conditional commands are scoped to one lot in this town. Existing
    /// absolute schedules continue to target a wall even after other cuts.
    pub fn request_wall_if(&mut self, lot: usize, wall: u8, at: u64, bearings: u8) -> bool {
        if self.save.ruins.get(&lot).map_or(15, |r| r.bearing) != bearings {
            return false;
        }
        self.queue_wall(lot, wall, at, Some(bearings))
    }

    fn queue_wall(&mut self, lot: usize, wall: u8, at: u64, expected: Option<u8>) -> bool {
        if at == 0 || !self.can_cut(lot, wall) {
            return false;
        }
        let Some(rooms) = self.save.rooms.as_mut() else {
            return false;
        };
        if rooms.queue.iter().any(|c| c.lot == lot && c.wall == wall) {
            return false;
        }
        rooms.queue.push(WallCut {
            lot,
            wall,
            at,
            expected,
        });
        rooms.queue.sort_by_key(|c| (c.at, c.lot, c.wall));
        true
    }

    pub(super) fn validate_rooms(&self) -> Result<()> {
        let Some(rooms) = &self.save.rooms else {
            return Ok(());
        };
        let mut seen = HashSet::new();
        if self.save.edit.is_some()
            || self.save.repeat.is_some()
            || !self.has_sections()
            || rooms.queue.iter().any(|c| {
                c.at == 0
                    || !self.can_cut(c.lot, c.wall)
                    || c.expected
                        .is_some_and(|mask| mask > 15 || mask & (1 << c.wall) == 0)
                    || !seen.insert((c.lot, c.wall))
            })
        {
            return Err("invalid wall queue".into());
        }
        Ok(())
    }

    pub(super) fn validate_room(&self, lot: usize, r: &Ruin) -> Result<()> {
        let rigid = self.room_mode().ok_or("missing room mode")?;
        let initial = self.sites[lot].room_pieces(rigid);
        if r.parent.is_some() || r.member != 0 || r.bearing >= 15 || r.pieces.len() != initial.len()
        {
            return Err("invalid room state".into());
        }
        let held = room_state(r.bearing)?.revision().attached();
        for (index, (p, q)) in r.pieces.iter().zip(initial).enumerate() {
            if held & member(index) != 0
                && (!p.resting || p.position != q.position || p.rotation != q.rotation)
            {
                return Err("displaced attached wall or room".into());
            }
        }
        Ok(())
    }

    pub(super) fn spawn_room(&mut self, world: &mut PhysicsWorld, lot: usize) -> Result<()> {
        let rigid = self.room_mode().ok_or("no room mode")?;
        let panels = self.sites[lot].room_panels();
        let ruin = self.save.ruins.get_mut(&lot).ok_or("missing room")?;
        for (i, p) in ruin.pieces.iter_mut().enumerate() {
            if p.handle.is_some() {
                continue;
            }
            let (shape, mass) = if i == 4 && rigid {
                (
                    compound(&panels[4..])?,
                    panels[4..].iter().map(Panel::mass).sum(),
                )
            } else {
                (
                    Shape::new_box(panels[i].half.to_array().into())?,
                    panels[i].mass(),
                )
            };
            let settings = if p.resting {
                BodySettings::new_static()
            } else {
                BodySettings::new_dynamic()
                    .mass(mass)
                    .linear_velocity(p.linear.into())
                    .angular_velocity(p.angular.into())
                    .friction(0.68)
                    .angular_damping(0.55)
            };
            let id = world.create_body(
                &shape,
                &settings
                    .position(p.position.into())
                    .rotation(p.rotation.into()),
            )?;
            p.handle = Some(id);
            // Room panels collide physically but cannot seed a second chain.
            self.handles.insert(id, Collider::Deck);
        }
        Ok(())
    }

    pub(super) fn apply_walls(&mut self, world: &mut PhysicsWorld, tick: u64) -> Result<()> {
        let Some(rooms) = self.save.rooms.as_mut() else {
            return Ok(());
        };
        let rigid = rooms.rigid;
        let mut pending = Vec::new();
        for cut in std::mem::take(&mut rooms.queue) {
            let WallCut {
                lot,
                wall,
                at,
                expected,
            } = cut;
            // A tower impact may have consumed the entire house in the meantime.
            if !self.can_cut(lot, wall) {
                continue;
            }
            if at > tick
                || (!self.hot.contains_key(&lot) && self.hot.len() >= MAX_HOT)
                || (self.save.ruins.get(&lot).is_none_or(|r| r.retired)
                    && self.live(tick) >= MAX_LIVE)
            {
                pending.push(cut);
                continue;
            }
            let bearing = self.save.ruins.get(&lot).map_or(15, |r| r.bearing);
            let mut state = room_state(bearing)?;
            let version = match expected {
                Some(mask) => room_state(mask)?.revision(),
                None => state.revision(),
            };
            let change = match state.cut(version, 1 << wall) {
                Ok(change) => change,
                Err(CutError::StaleRevision) => continue,
                Err(e) => return Err(e.into()),
            };
            self.arm(world, lot)?;
            let site = &self.sites[lot];
            if let Some(id) = self.hot.get_mut(&lot).and_then(|l| l.house.take()) {
                self.handles.remove(&id);
                world.remove_body(id)?;
                self.save.ruins.insert(
                    lot,
                    Ruin {
                        room: true,
                        parent: None,
                        bearing: 15,
                        retired: false,
                        tick,
                        member: 0,
                        pieces: site.room_pieces(rigid),
                    },
                );
            }
            let ruin = self.save.ruins.get_mut(&lot).ok_or("missing house")?;
            ruin.retired = false;
            // The struck wall gets an outward kick. Only newly unsupported
            // panels drop under gravity. Never re-arm a previous fall.
            let released = change.removed | change.released;
            ruin.bearing = (change.revision.attached() & 15) as u8;
            for (i, p) in ruin.pieces.iter_mut().enumerate() {
                if released & member(i) == 0 {
                    continue;
                }
                if let Some(id) = p.handle.take() {
                    self.handles.remove(&id);
                    world.remove_body(id)?;
                }
                p.resting = false;
                if i < 4 {
                    let outward = [-Vec3::Z, -Vec3::X, Vec3::Z, Vec3::X][i];
                    p.linear = (site.yaw * outward * 4.).into();
                    p.angular = (site.yaw * Vec3::Y.cross(outward) * 1.5).into();
                }
            }
            report!(
                self,
                "WALL tick={tick} lot={lot} wall={wall} remaining={} rigid={rigid}",
                ruin.bearing
            );
            self.spawn_room(world, lot)?;
        }
        self.save.rooms.as_mut().ok_or("lost room mode")?.queue = pending;
        Ok(())
    }
}

// Four independent wall bearings carry one upper storey. Its panels
// share a support decision even when Jolt gives them separate bodies.
fn member(index: usize) -> u64 {
    1 << index.min(4)
}

fn room_state(mask: u8) -> Result<SupportState<'static>> {
    static ROOM: std::sync::LazyLock<Option<SupportLayout>> =
        std::sync::LazyLock::new(|| SupportLayout::new(5, &[(0, 4), (1, 4), (2, 4), (3, 4)]).ok());
    if mask > 15 {
        return Err("invalid room bearing mask".into());
    }
    Ok(ROOM
        .as_ref()
        .ok_or("invalid room layout")?
        .state(15, u64::from(15 ^ mask))?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_bearing_masks_match_compound_and_separate_panels() -> Result<()> {
        let town = Town::rooms(true)?;
        for rigid in [false, true] {
            let count = town.sites[117].room_pieces(rigid).len();
            for mask in 0u8..16 {
                let held = room_state(mask)?.revision().attached();
                for i in 0..count {
                    let expected = if i < 4 {
                        mask & (1 << i) != 0
                    } else {
                        mask != 0
                    };
                    assert_eq!(held & member(i) != 0, expected);
                }
            }
        }
        assert!(room_state(16).is_err());
        Ok(())
    }

    #[test]
    fn stale_cut_after_queue_restore_cannot_displace_a_second_wall() -> Result<()> {
        let mut server = Server::new(1, 1)?;
        server.enable_damage();
        let mut town = Town::rooms(true)?;
        assert!(town.request_wall_if(117, 0, 1, 15));
        assert!(town.request_wall_if(117, 1, 2, 15));
        server.step_with_town(Some(&mut town))?;
        assert_eq!(town.save.ruins[&117].bearing, 14);
        let saved = serde_json::to_vec(&town.snapshot())?;
        let mut restart = Server::new(1, 1)?;
        restart.enable_damage();
        restart.tick = server.tick;
        let mut town = Town::restore(&mut restart, serde_json::from_slice(&saved)?)?;
        let mut server = restart;
        let first = town.save.ruins[&117].pieces[0].handle;
        assert!(first.is_some());
        server.step_with_town(Some(&mut town))?;
        assert_eq!(town.save.ruins[&117].bearing, 14);
        assert!(!town.request_wall_if(117, 1, 3, 15));
        assert!(town.request_wall_if(117, 1, 3, 14));
        server.step_with_town(Some(&mut town))?;
        assert_eq!(town.save.ruins[&117].bearing, 12);
        assert_eq!(town.save.ruins[&117].pieces[0].handle, first);
        Ok(())
    }

    #[test]
    fn every_last_wall_releases_the_same_upper_mass() -> Result<()> {
        for lot in [115, 117] {
            for last in 0..4 {
                for rigid in [false, true] {
                    let mut server = Server::new(1, 1)?;
                    server.enable_damage();
                    let mut town = Town::rooms(rigid)?;
                    assert!(!town.request_wall(126, last, 1));
                    assert!(!town.request_wall(lot, 4, 1));
                    for i in 0..4 {
                        if i != last {
                            assert!(town.request_wall(lot, i, 1));
                        }
                    }
                    server.step_with_town(Some(&mut town))?;
                    let room = &town.save.ruins[&lot];
                    assert_eq!(room.bearing, 1 << last);
                    assert!(room.pieces[4..].iter().all(|p| p.resting));
                    assert!(town.request_wall(lot, last, 3));
                    assert!(!town.request_wall(lot, last, 4));
                    server.step_with_town(Some(&mut town))?;
                    server.step_with_town(Some(&mut town))?;
                    let room = &town.save.ruins[&lot];
                    assert_eq!(room.bearing, 0);
                    assert!(!room.pieces[last as usize].resting);
                    assert!(room.pieces[4..].iter().all(|p| !p.resting));
                    assert_eq!(room.pieces.len() == 5, rigid);
                    let mut mass = 0.;
                    for p in &room.pieces[4..] {
                        mass += server.world.body(p.handle.unwrap())?.mass().unwrap();
                        assert_eq!(p.linear, [0.; 3]);
                        assert_eq!(p.angular, [0.; 3]);
                    }
                    let expected: f32 = town.sites[lot].room_panels()[4..]
                        .iter()
                        .map(Panel::mass)
                        .sum();
                    assert!((mass - expected).abs() < 0.1);
                }
            }
        }
        Ok(())
    }

    #[test]
    fn partial_room_cools_reloads_and_falls_on_a_later_hit() -> Result<()> {
        let mut server = Server::new(1, 1)?;
        server.enable_damage();
        let mut town = Town::rooms(true)?;
        for wall in [1, 2, 3] {
            assert!(town.request_wall(9, wall, 1));
        }
        for _ in 0..240 {
            server.step_with_town(Some(&mut town))?;
        }
        let upper = &town.save.ruins[&9].pieces[4];
        assert_eq!(upper.position, town.sites[9].origin.to_array());
        let mut restart = Server::new(1, 1)?;
        restart.enable_damage();
        restart.tick = server.tick;
        let mut restored = Town::restore(&mut restart, town.snapshot())?;
        assert!(!restored.request_wall(9, 1, 241));
        assert!(restored.request_wall(9, 0, 241));
        for _ in 0..25 {
            restart.step_with_town(Some(&mut restored))?;
        }
        assert!(restored.save.ruins[&9].pieces[4].position[1] < upper.position[1] - 0.1);
        Ok(())
    }
}
