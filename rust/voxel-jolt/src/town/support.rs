//! One scheduled deck edit for the harbour comparison. Keep the edit pending
//! across saves if the connected pile would exceed either simulation budget.
use super::*;

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct SupportEdit {
    pub lot: usize,
    pub tick: u64,
    pub wake: bool,
    pub applied: bool,
}

#[derive(Clone, Copy)]
struct Bounds {
    center: Vec3,
    half: Vec3,
}

impl Bounds {
    fn touches(self, other: Self) -> bool {
        // Allow solver penetration and the small gap at a sleeping contact.
        (self.center - other.center)
            .abs()
            .cmple(self.half + other.half + Vec3::splat(0.06))
            .all()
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
    fn supported(&self, lot: usize) -> BTreeMap<usize, Vec<usize>> {
        let site = &self.sites[lot];
        let mut frontier = vec![Bounds {
            center: site.origin,
            half: Vec3::new(site.deck_width(), 0., 4.),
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
                            half: rotation.abs() * panel.half,
                        },
                    ));
                }
            }
        }
        let mut selected = BTreeMap::<usize, Vec<usize>>::new();
        while let Some(previous) = frontier.pop() {
            candidates.retain(|&(id, index, bounds)| {
                if !previous.touches(bounds) {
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
        let Some(edit) = self.save.edit else {
            return Ok(());
        };
        if edit.applied || tick < edit.tick || !self.save.ruins.contains_key(&edit.lot) {
            return Ok(());
        }
        let affected = self.supported(edit.lot);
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
                println!("SUPPORT_PENDING tick={tick} lot={}", edit.lot);
            }
            return Ok(());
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
        self.save.edit = Some(SupportEdit {
            applied: true,
            ..edit
        });
        println!(
            "SUPPORT tick={tick} lot={} wake={} woken={woken} candidates={affected:?}",
            edit.lot, edit.wake
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
