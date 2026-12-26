//! Deck edits for the harbour. Keep the edit pending
//! across saves if the connected pile would exceed either simulation budget.
use super::*;

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct SupportEdit {
    pub lot: usize,
    pub tick: u64,
    pub wake: bool,
    pub applied: bool,
}

// Two halves per house along the three long quays. The fish market
// occupies the twelfth bay and has no house ID in the signed site plan.
const QUAYS: std::ops::RangeInclusive<usize> = 107..=117;

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Cut {
    lot: usize,
    side: u8,
    at: u64,
    applied: bool,
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Repeat {
    wake: bool,
    cuts: Vec<Cut>,
}

impl Town {
    pub fn repeat(wake: bool) -> Result<Self> {
        let mut town = Self::district()?;
        town.save.repeat = Some(Repeat {
            wake,
            cuts: Vec::new(),
        });
        Ok(town)
    }

    pub fn repeat_mode(&self) -> Option<bool> {
        self.save.repeat.as_ref().map(|r| r.wake)
    }

    fn cuts(&self) -> &[Cut] {
        self.save.repeat.as_ref().map_or(&[], |r| r.cuts.as_slice())
    }

    pub(super) fn applied_cuts(&self) -> usize {
        self.cuts().iter().filter(|c| c.applied).count()
    }

    pub(super) fn removed_mask(&self, lot: usize) -> u8 {
        self.cuts()
            .iter()
            .filter(|c| c.applied && c.lot == lot)
            .fold(0, |mask, c| mask | (1 << c.side))
    }

    pub(super) fn validate_cuts(&self, tick: u64) -> Result<()> {
        if self.save.repeat.is_none() {
            return Ok(());
        }
        let mut seen = HashSet::new();
        if self.save.edit.is_some()
            || !self.has_sections()
            || self.cuts().iter().any(|c| {
                !QUAYS.contains(&c.lot)
                    || c.side > 1
                    || !seen.insert((c.lot, c.side))
                    || self.save.ruins.get(&c.lot).is_none_or(|r| c.at <= r.tick)
                    || (c.applied && c.at > tick)
            })
        {
            return Err("invalid quay cuts".into());
        }
        Ok(())
    }

    /// Requests are idempotent by physical section, even across peers and saves.
    pub fn request_cut(&mut self, lot: usize, side: u8, at: u64) -> bool {
        if !QUAYS.contains(&lot)
            || side > 1
            || self.save.ruins.get(&lot).is_none_or(|r| at <= r.tick)
            || self.cuts().iter().any(|c| c.lot == lot && c.side == side)
        {
            return false;
        }
        let Some(repeat) = &mut self.save.repeat else {
            return false;
        };
        repeat.cuts.push(Cut {
            lot,
            side,
            at,
            applied: false,
        });
        repeat.cuts.sort_by_key(|c| (c.at, c.lot, c.side));
        true
    }

    pub(super) fn make_deck(
        &mut self,
        world: &mut PhysicsWorld,
        lot: usize,
    ) -> Result<Option<BodyId>> {
        let mask = self.removed_mask(lot);
        if self.deck_removed(lot) || mask == 3 {
            return Ok(None);
        }
        let site = &self.sites[lot];
        let width = site.deck_width();
        let half = if mask == 0 { width } else { width * 0.5 };
        let dx = match mask {
            1 => half,
            2 => -half,
            _ => 0.,
        };
        let deck = world.create_body(
            &Shape::new_box([half, 3., 4.].into())?,
            &BodySettings::new_static()
                .position((site.origin + Vec3::new(dx, -3., 0.)).to_array().into()),
        )?;
        self.handles.insert(deck, Collider::Deck);
        Ok(Some(deck))
    }
}

#[derive(Clone, Copy)]
struct Bounds {
    center: Vec3,
    half: Vec3,
    axes: glam::Mat3,
}

impl Bounds {
    fn overlaps(self, other: Self) -> bool {
        (self.center - other.center)
            .abs()
            .cmple(self.axes.abs() * self.half + other.axes.abs() * other.half + Vec3::splat(0.06))
            .all()
    }

    fn touches(self, other: Self) -> bool {
        // A rotated wall can pass the broad phase while missing the whole
        // support. Test face normals and the nine edge cross products.
        let delta = self.center - other.center;
        let separates = |axis: Vec3| {
            let Some(unit) = axis.try_normalize() else {
                return false;
            };
            let radius = |b: Self| (b.axes.transpose() * unit).abs().dot(b.half);
            unit.dot(delta).abs() > radius(self) + radius(other) + 0.06
        };
        let axes = |m: glam::Mat3| [m.x_axis, m.y_axis, m.z_axis];
        for a in axes(self.axes) {
            if separates(a) || axes(other.axes).into_iter().any(|b| separates(a.cross(b))) {
                return false;
            }
        }
        !axes(other.axes).into_iter().any(separates)
    }
}

impl Town {
    pub fn support_trial(lot: usize, tick: u64, wake: bool) -> Result<Self> {
        let mut town = Self::district()?;
        if lot >= town.sites.len() || tick == 0 {
            return Err("invalid support trial".into());
        }
        town.save.edit = Some(SupportEdit {
            lot,
            tick,
            wake,
            applied: false,
        });
        Ok(town)
    }

    pub fn support_schedule(&self) -> Option<(usize, u64, bool)> {
        self.save.edit.map(|e| (e.lot, e.tick, e.wake))
    }

    pub(super) fn deck_removed(&self, lot: usize) -> bool {
        self.save.edit.is_some_and(|e| e.lot == lot && e.applied)
    }

    // Reconstruct conservative world bounds from saved poses, including cold
    // lots with no native handles. A wall may have crossed a plot boundary.
    fn supported(&self, lot: usize, side: Option<u8>) -> BTreeMap<usize, Vec<usize>> {
        let site = &self.sites[lot];
        let half = if side.is_some() {
            site.deck_width() * 0.5
        } else {
            site.deck_width()
        };
        let dx = match side {
            Some(0) => -half,
            Some(_) => half,
            None => 0.,
        };
        let mut frontier = vec![Bounds {
            center: site.origin + Vec3::X * dx,
            half: Vec3::new(half, 0., 4.),
            axes: glam::Mat3::IDENTITY,
        }];
        let mut candidates = Vec::new();
        for (&id, ruin) in &self.save.ruins {
            let panels = self.sites[id].sections(ruin.parent.is_some());
            for (index, (piece, panel)) in ruin.pieces.iter().zip(panels).enumerate() {
                if piece.resting {
                    let rotation = glam::Mat3::from_quat(Quat::from_array(piece.rotation));
                    candidates.push((
                        id,
                        index,
                        Bounds {
                            center: piece.position.into(),
                            half: panel.half,
                            axes: rotation,
                        },
                    ));
                }
            }
        }
        let mut selected = BTreeMap::<usize, Vec<usize>>::new();
        while let Some(previous) = frontier.pop() {
            candidates.retain(|&(id, index, bounds)| {
                if !previous.overlaps(bounds) || (side.is_some() && !previous.touches(bounds)) {
                    return true;
                }
                selected.entry(id).or_default().push(index);
                frontier.push(bounds);
                false
            });
        }
        selected
    }

    pub(super) fn apply_support_edit(&mut self, world: &mut PhysicsWorld, tick: u64) -> Result<()> {
        if let Some(edit) = self.save.edit {
            if !edit.applied
                && tick >= edit.tick
                && self.save.ruins.contains_key(&edit.lot)
                && self.release_pile(world, tick, edit, None)?
            {
                self.save.edit = Some(SupportEdit {
                    applied: true,
                    ..edit
                });
            }
        }
        if let Some(wake) = self.repeat_mode() {
            for index in 0..self.cuts().len() {
                let cut = self.cuts()[index];
                if cut.applied || cut.at > tick {
                    continue;
                }
                let edit = SupportEdit {
                    lot: cut.lot,
                    tick: cut.at,
                    wake,
                    applied: false,
                };
                if self.release_pile(world, tick, edit, Some(cut.side))? {
                    let repeat = self.save.repeat.as_mut().ok_or("lost cut queue")?;
                    repeat.cuts[index].applied = true;
                    if self.hot.contains_key(&cut.lot) {
                        let deck = self.make_deck(world, cut.lot)?;
                        self.hot.get_mut(&cut.lot).ok_or("lost quay")?.deck = deck;
                    }
                    report!(
                        self,
                        "DECK tick={tick} lot={} side={} mask={}",
                        cut.lot,
                        cut.side,
                        self.removed_mask(cut.lot)
                    );
                }
            }
        }
        Ok(())
    }

    fn release_pile(
        &mut self,
        world: &mut PhysicsWorld,
        tick: u64,
        edit: SupportEdit,
        side: Option<u8>,
    ) -> Result<bool> {
        let affected = self.supported(edit.lot, side);
        let cold = affected
            .keys()
            .filter(|id| self.save.ruins[id].retired)
            .count();
        let missing = affected
            .keys()
            .filter(|id| !self.hot.contains_key(id))
            .count();
        if edit.wake && (self.live(tick) + cold > MAX_LIVE || self.hot.len() + missing > MAX_HOT) {
            if tick == edit.tick {
                report!(self, "SUPPORT_PENDING tick={tick} lot={}", edit.lot);
            }
            return Ok(false);
        }
        let mut woken = 0;
        if edit.wake {
            for (&lot, indices) in &affected {
                let ruin = self.save.ruins.get_mut(&lot).ok_or("lost supported lot")?;
                ruin.retired = false;
                for &index in indices {
                    let piece = &mut ruin.pieces[index];
                    if let Some(id) = piece.handle.take() {
                        world.remove_body(id)?;
                        self.handles.remove(&id);
                    }
                    piece.resting = false;
                    woken += 1;
                }
                self.arm(world, lot)?;
                self.spawn(world, lot)?;
            }
        }
        if let Some(id) = self.hot.get_mut(&edit.lot).and_then(|lot| lot.deck.take()) {
            self.handles.remove(&id);
            world.remove_body(id)?;
        }
        report!(
            self,
            "SUPPORT tick={tick} lot={} wake={} woken={woken} candidates={affected:?}",
            edit.lot,
            edit.wake
        );
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parallel_diagonal_walls_can_overlap_in_world_bounds_without_touching() {
        let wall = Bounds {
            center: Vec3::ZERO,
            half: Vec3::new(2., 1., 0.15),
            axes: glam::Mat3::from_rotation_y(0.78),
        };
        let shifted = |offset| Bounds {
            center: wall.axes.z_axis * offset,
            ..wall
        };
        assert!(wall.overlaps(shifted(0.6)));
        assert!(!wall.touches(shifted(0.6)));
        assert!(wall.touches(shifted(0.33)));
    }

    fn cold_pile() -> Result<TownSave> {
        let mut town = Town::support_trial(108, 720, true)?;
        // A wall from 109 came to rest on a wall from 108. A third lot
        // is on the other end of the pier. None has a native handle.
        for lot in [108, 109, 110] {
            let mut pieces: Vec<_> = town.sites[lot]
                .panels()
                .iter()
                .enumerate()
                .map(|(index, _)| Piece {
                    position: [100. + index as f32 * 8., 1., lot as f32 * 8.],
                    rotation: Quat::IDENTITY.to_array(),
                    linear: [0.; 3],
                    angular: [0.; 3],
                    resting: true,
                    handle: None,
                })
                .collect();
            let base = town.sites[if lot == 110 { 110 } else { 108 }].origin;
            pieces[0].position = (base + Vec3::Y * if lot == 109 { 3.48 } else { 1.16 }).into();
            town.save.ruins.insert(
                lot,
                Ruin {
                    room: false,
                    tick: 401,
                    bearing: 0,
                    parent: None,
                    member: 1,
                    retired: true,
                    pieces,
                },
            );
        }
        Ok(town.snapshot())
    }

    #[test]
    fn cold_cross_lot_pile_wakes_once_and_survives_reload() -> Result<()> {
        let mut server = Server::new(1, 1)?;
        server.tick = 719;
        server.members.insert(1, 1);
        let mut town = Town::restore(&mut server, cold_pile()?)?;
        assert!(town.hot.is_empty());
        town.apply_support_edit(&mut server.world, 720)?;
        assert_eq!(town.live(720), 2);
        assert!(town.hot[&108].deck.is_none());
        assert!(!town.hot.contains_key(&110));
        for id in [108, 109] {
            let pieces = &town.save.ruins[&id].pieces;
            assert!(!pieces[0].resting && pieces[1..].iter().all(|p| p.resting));
        }
        let mut restart = Server::new(1, 1)?;
        restart.tick = 720;
        restart.members.insert(1, 1);
        let mut restored = Town::restore(&mut restart, town.snapshot())?;
        assert_eq!(town.wire(720), restored.wire(720));
        assert!(restored.hot[&108].deck.is_none());
        let control = restored.save.ruins[&110].pieces[0].position;
        for tick in 721..=750 {
            assert!(restart.world.step(1. / HZ as f32)?.is_complete());
            restored.finish(&mut restart.world, tick)?;
        }
        for lot in [108, 109] {
            assert!(
                town.save.ruins[&lot].pieces[0].position[1]
                    - restored.save.ruins[&lot].pieces[0].position[1]
                    > 1.
            );
        }
        assert_eq!(control, restored.save.ruins[&110].pieces[0].position);
        Ok(())
    }

    #[test]
    fn two_cuts_in_reverse_order_restore_the_remaining_half() -> Result<()> {
        let mut town = Town::repeat(true)?;
        town.save.ruins = cold_pile()?.ruins;
        for id in [108, 109] {
            town.save.ruins.get_mut(&id).unwrap().pieces[0].position[0] -= 2.7;
        }
        assert!(town.request_cut(108, 0, 720));
        assert!(town.request_cut(108, 1, 600));
        assert!(!town.request_cut(108, 1, 610));
        let mut server = Server::new(1, 1)?;
        town.apply_support_edit(&mut server.world, 600)?;
        assert_eq!(town.removed_mask(108), 2);
        assert!(town.hot.is_empty());
        server.tick = 600;
        server.members.insert(1, 1);
        let mut town = Town::restore(&mut server, town.snapshot())?;
        town.arm(&mut server.world, 108)?;
        let deck = town.hot[&108].deck.unwrap();
        let pos: Point = server.world.body(deck)?.position().into();
        assert_eq!(pos[0], town.sites[108].origin.x - 2.75);
        town.apply_support_edit(&mut server.world, 720)?;
        assert_eq!(town.removed_mask(108), 3);
        assert!(town.hot[&108].deck.is_none());
        assert_eq!(town.live(720), 2);
        assert!(!town.save.ruins[&108].pieces[0].resting);
        assert!(!town.save.ruins[&109].pieces[0].resting);
        assert!(town.save.ruins[&110].retired);
        assert!(!town.request_cut(108, 0, 730));
        Ok(())
    }

    #[test]
    fn one_panel_can_settle_and_wake_again_on_the_second_cut() -> Result<()> {
        let mut town = Town::repeat(true)?;
        let mut ruin = cold_pile()?.ruins.remove(&108).unwrap();
        // One horizontal wall bridges the centre line but keeps its centre
        // of mass above the eastern half after the first cut.
        ruin.pieces[0].position = (town.sites[108].origin + Vec3::new(1.45, 0.15, 0.)).into();
        ruin.pieces[0].rotation = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2).to_array();
        town.save.ruins.insert(108, ruin);
        let mut server = Server::new(1, 1)?;
        server.enable_damage();
        server.tick = 599;
        server.members.insert(1, 1);
        assert!(town.request_cut(108, 0, 600));
        server.step_with_town(Some(&mut town))?;
        assert!(!town.save.ruins[&108].pieces[0].resting);
        for _ in 0..180 {
            server.step_with_town(Some(&mut town))?;
        }
        let piece = &town.save.ruins[&108].pieces[0];
        assert!(piece.resting && piece.handle.is_none());
        let y = piece.position[1];
        assert!((y - 2.30).abs() < 0.05);
        assert!(town.request_cut(108, 1, 781));
        server.step_with_town(Some(&mut town))?;
        assert!(!town.save.ruins[&108].pieces[0].resting);
        for _ in 0..30 {
            server.step_with_town(Some(&mut town))?;
        }
        assert!(town.save.ruins[&108].pieces[0].position[1] < y - 1.);
        Ok(())
    }

    #[test]
    fn pending_deck_cut_waits_for_the_whole_pile() -> Result<()> {
        let mut server = Server::new(1, 1)?;
        let mut town = Town::new()?;
        town.save = cold_pile()?;
        for lot in 0..MAX_LIVE - 1 {
            let mut ruin = town.save.ruins[&110].clone();
            ruin.retired = false;
            town.save.ruins.insert(lot, ruin);
        }
        town.arm(&mut server.world, 108)?;
        town.apply_support_edit(&mut server.world, 720)?;
        assert!(!town.deck_removed(108));
        assert!(town.hot[&108].deck.is_some());
        assert!(town.save.ruins[&108].retired && town.save.ruins[&109].retired);
        town.save.ruins.remove(&0);
        town.apply_support_edit(&mut server.world, 721)?;
        assert!(town.deck_removed(108));
        assert_eq!(town.live(721), MAX_LIVE);
        Ok(())
    }
}
