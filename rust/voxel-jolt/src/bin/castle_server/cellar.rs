//! Breakable seals below the east wall. Losing the wall-to-footing
//! connection opens the authored breach. Only the server steps the basins.
use super::drift::{Cargo, Room};
use super::live::Owner;
use serde::{Deserialize, Serialize};
use voxel_core::destruction::{
    flood::transfer_ml, service::Templates, source::SourceTriangle, volume::Mode,
};
use voxel_core::math::{Vector3f as V, Vector3i};
use voxel_core::streams::region::checksum::crc32c;
use voxel_jolt::{Result, HZ};

const TOTAL: i64 = 81_600_000;
pub(super) const HEADER: usize = 28;
const WIDTH: usize = 68;
const HEIGHT: usize = 56;
const PITCH: f32 = 0.0625;
pub(super) fn check_sources(art: &serde_json::Value) -> Result<()> {
    if art["sources"]["127"] != "EastFoot0" || art["sources"]["128"] != "EastWall0" {
        return Err("missing east wall or footing".into());
    }
    Ok(())
}

fn cuboid(half: V) -> Vec<SourceTriangle> {
    let mut faces = Vec::new();
    for axis in 0..3 {
        for sign in [-1., 1.] {
            let corner = |u: f32, v: f32| {
                let mut p = V::zero();
                p[axis] = sign;
                p[(axis + 1) % 3] = u;
                p[(axis + 2) % 3] = v * sign;
                p * half
            };
            let a = corner(-1., -1.);
            let b = corner(-1., 1.);
            let c = corner(1., 1.);
            let d = corner(1., -1.);
            for vertices in [[a, b, c], [a, c, d]] {
                faces.push(SourceTriangle {
                    vertices,
                    surface: 0,
                    uv: [[0.; 2]; 3],
                    uv2: None,
                    colors: [[1.; 4]; 3],
                });
            }
        }
    }
    faces
}

// The chamber is a cutaway in a static foundation. Falling castle bodies
// collide with its outer shell. The inner pane separates the two basins.
pub(super) fn foundation(server: &mut super::Server) -> Result<()> {
    let faces = cuboid(V::new(3.9, 5., 4.35))
        .into_iter()
        .flat_map(|t| t.vertices.map(|p| [p.x, p.y, p.z]))
        .collect();
    server.replace_terrain(u64::MAX, 1, [-39.7, 14., -61.5], faces)
}

pub(super) const MULTI_HEADER: usize = HEADER + 8;
pub(super) const MASK: usize = WIDTH * HEIGHT / 8;

pub(super) fn header_len(bytes: &[u8]) -> usize {
    if bytes.len() > MASK {
        bytes.len() - MASK
    } else {
        bytes.len()
    }
}

struct Aperture {
    rows: Vec<V>,
    mask: Vec<u8>,
}

pub(super) struct Panel {
    // Index by the three broken seals. Always build in the same order so
    // simultaneous impacts and late joins agree on one union of through cells.
    cuts: Vec<Aperture>,
    geometry: u32,
}

impl Panel {
    pub fn new(multi: bool) -> Result<Self> {
        let faces = cuboid(V::new(2.125, 1.75, 0.09375));
        let base = Templates::default().prepare(faces, PITCH, 0, false)?.0;
        // Low wall joint, upper and middle targets, in pane-local metres.
        let hits: &[(f32, f32, f32)] = if multi {
            &[(1.36, -1., 0.71), (-1.36, 0.55, 0.48), (0., -0.18, 0.63)]
        } else {
            &[(0.35, -0.70, 0.98)]
        };
        let mut cuts = Vec::new();
        for bits in 0..(1 << hits.len()) {
            let mut pane = base.instance(Mode::Smooth);
            let intact = pane.solid_count();
            let mut removed = 0;
            for (i, &(x, y, radius)) in hits.iter().enumerate() {
                if bits & (1 << i) == 0 {
                    continue;
                }
                let start = V::new(x, y, -0.09);
                let shards = pane.patterned_impact(
                    start,
                    start + V::new(0., 0., radius * 1.35),
                    radius,
                    9,
                    4,
                    None,
                    Some((731, 6)),
                )?;
                if shards.is_empty() {
                    return Err("empty glass hit".into());
                }
                removed += shards.iter().map(|s| s.solid_count()).sum::<usize>();
            }
            if intact != pane.solid_count() + removed {
                return Err("invalid glass handoff".into());
            }
            let rows = pane.breach_rows(2.05).ok_or("invalid gate")?;
            let mut mask = vec![0u8; WIDTH * HEIGHT / 8];
            let size = pane.size();
            if size != Vector3i::new(WIDTH as i32 + 6, HEIGHT as i32 + 6, 9)
                || intact != WIDTH * HEIGHT * 3
            {
                return Err("unexpected gate grid".into());
            }
            for i in 0..WIDTH * HEIGHT {
                let x = (i % WIDTH) as i32 + 3;
                let y = (i / WIDTH) as i32 + 3;
                if (3..6).all(|z| {
                    pane.signed_sample(Vector3i::new(x, y, z))
                        .is_some_and(|s| s >= 0)
                }) {
                    mask[i / 8] |= 1 << (i % 8);
                }
            }
            let area = mask.iter().map(|n| n.count_ones()).sum::<u32>() as f32 * PITCH * PITCH;
            if (bits != 0 && area <= 0.)
                || (area - rows.iter().map(|r| r.y * r.z).sum::<f32>()).abs() > 0.0001
            {
                return Err("gate mask does not match opening".into());
            }
            cuts.push(Aperture { rows, mask });
        }
        let geometry = crc32c(&cuts[cuts.len() - 1].mask);
        Ok(Self { cuts, geometry })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Flood {
    pub play: bool,
    opened: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strikes: Option<[u64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cargo: Option<Cargo>,
    cellar_ml: i64,
    flow_ml: i64,
    crate_y: f64,
    velocity: f64,
    geometry: u32,
}

impl Flood {
    pub fn new(panel: &Panel, play: bool) -> Self {
        Self {
            play,
            opened: 0,
            strikes: (panel.cuts.len() == 8).then_some([0; 2]),
            cargo: None,
            cellar_ml: 0,
            flow_ml: 0,
            crate_y: 0.56,
            velocity: 0.,
            geometry: panel.geometry,
        }
    }

    fn bits(&self) -> usize {
        let [upper, middle] = self.strikes.unwrap_or_default();
        usize::from(self.opened != 0)
            | (usize::from(upper != 0) << 1)
            | (usize::from(middle != 0) << 2)
    }

    pub fn step(
        &mut self,
        tick: u64,
        broken: bool,
        panel: &Panel,
        room: Option<&mut Room>,
    ) -> Result<()> {
        if broken && self.opened == 0 {
            self.opened = tick;
        }
        if !broken && self.opened != 0 {
            return Err("unexpected repair of east wall".into());
        }
        let cut = &panel.cuts[self.bits()];
        if cut.rows.is_empty() {
            return Ok(());
        }
        let dt = 1. / f64::from(HZ);
        // Debris displaces liquid without adding to the stored water volume.
        let displaced = self.cargo.as_ref().map_or(0, |c| c.displaced_ml);
        self.flow_ml = transfer_ml(
            &cut.rows,
            [32., 24.],
            [TOTAL - self.cellar_ml, self.cellar_ml + displaced],
            dt,
        )
        .ok_or("invalid cellar volumes")?
        .max(0);
        self.cellar_ml += self.flow_ml;
        if let Some(cargo) = &mut self.cargo {
            room.ok_or("missing cellar solver")?.step(
                cargo,
                self.cellar_ml,
                self.flow_ml,
                broken,
            )?;
            self.crate_y = cargo.poses[0][1].into();
            return Ok(());
        }
        // A guided crate has one vertical degree of freedom. Integrate
        // displaced-water lift, vertical drag and the floor stop at 60 Hz.
        let depth = (self.cellar_ml as f64 / 24e6 - self.crate_y + 0.56).clamp(0., 1.12);
        let acceleration =
            9.8 * (1000. * 1.12 * 1.12 * depth / 425. - 1.) - self.velocity * (12. * depth).min(6.);
        self.velocity += acceleration * dt;
        self.crate_y += self.velocity * dt;
        if self.crate_y < 0.56 {
            self.crate_y = 0.56;
            self.velocity = 0.;
        }
        Ok(())
    }

    pub fn validate(&self, tick: u64, owners: &[Owner], panel: &Panel) -> Result<Option<Room>> {
        if tick > if self.play { 23400 } else { 780 }
            || self.opened > tick
            || (self.opened != 0) != super::live::east_open(owners)?
        {
            return Err("east wall and cellar disagree".into());
        }
        let mut expected = Self::new(panel, self.play);
        // Replay the small isolated room to recover contact caches and
        // velocities. Never accept client poses or trust a saved transform.
        let mut room = if self.cargo.is_some() {
            expected.cargo = Some(Cargo::initial());
            Some(Room::new()?)
        } else {
            None
        };
        let strikes = self.strikes.unwrap_or_default();
        if strikes.iter().any(|&t| t > tick) {
            return Err("future glass hit".into());
        }
        for t in 1..=tick {
            if let Some(times) = &mut expected.strikes {
                for (time, hit) in times.iter_mut().zip(strikes) {
                    if hit == t {
                        *time = t;
                    }
                }
            }
            expected.step(
                t,
                self.opened != 0 && t >= self.opened,
                panel,
                room.as_mut(),
            )?;
        }
        if *self != expected {
            return Err("invalid cellar checkpoint".into());
        }
        Ok(room)
    }

    pub fn wire(&self, tick: u64, panel: &Panel) -> Vec<u8> {
        let cut = &panel.cuts[self.bits()];
        let mut bytes = Vec::with_capacity(MULTI_HEADER + MASK);
        for v in [
            tick as u32,
            self.opened as u32,
            (TOTAL - self.cellar_ml) as u32,
            self.cellar_ml as u32,
            self.flow_ml as u32,
            (self.crate_y * 1e6).round() as u32,
            if self.bits() == 0 {
                0
            } else {
                crc32c(&cut.mask)
            },
        ] {
            bytes.extend(v.to_le_bytes());
        }
        if let Some(times) = self.strikes {
            for t in times {
                bytes.extend((t as u32).to_le_bytes());
            }
        }
        if let Some(cargo) = &self.cargo {
            cargo.wire(&mut bytes);
        }
        if self.bits() != 0 {
            bytes.extend(&cut.mask);
        }
        bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn group(id: u64, ids: &[u64]) -> Result<Owner> {
        let members: Vec<_> = ids
            .iter()
            .map(|member| {
                json!({
                    "id":member,"generation":1,"offset":[0,0,0],"rotation":[0,0,0,1]
                })
            })
            .collect();
        Ok(serde_json::from_value(
            json!({"key":{"id":id,"generation":1},
            "position":[0,0,0],"rotation":[0,0,0,1],"members":members}),
        )?)
    }

    #[test]
    fn reject_dry_broken_wall_and_wrong_water_even_with_valid_totals() -> Result<()> {
        let panel = Panel::new(false)?;
        let intact = [group(127, &[127, 128])?];
        let broken = [group(127, &[127])?, group(153, &[128])?];
        let mut flood = Flood::new(&panel, false);
        flood.validate(90, &intact, &panel)?;
        assert!(flood.validate(90, &broken, &panel).is_err());
        assert_eq!(flood.wire(90, &panel).len(), HEADER);
        for tick in 91..=350 {
            flood.step(tick, true, &panel, None)?;
        }
        flood.validate(350, &broken, &panel)?;
        assert_eq!(flood.cellar_ml, 25_115_341);
        assert!(flood.validate(350, &intact, &panel).is_err());
        assert_eq!(flood.wire(350, &panel).len(), HEADER + 476);
        flood.cellar_ml += 1;
        assert!(flood.validate(350, &broken, &panel).is_err());
        Ok(())
    }

    #[test]
    fn upper_flow_decays_and_a_lower_hit_restarts_the_jet() -> Result<()> {
        let panel = Panel::new(true)?;
        let intact = [group(127, &[127, 128])?];
        let mut flood = Flood::new(&panel, true);
        flood.strikes = Some([1, 0]);
        for tick in 1..=15000 {
            flood.step(tick, false, &panel, None)?;
        }
        let upper = flood.cellar_ml;
        assert!(upper > 0 && upper < 15_000_000);
        let sill = f64::from(panel.cuts[2].rows[0].x);
        let upstream = ((TOTAL - upper) as f64) / 32e6;
        assert!(
            (sill..sill + f64::from(PITCH)).contains(&upstream),
            "sill={sill} level={upstream}"
        );
        assert!(flood.flow_ml < 200);
        assert_eq!(
            transfer_ml(
                &panel.cuts[2].rows,
                [32., 24.],
                [64_000_000, 17_600_000],
                1. / 60.
            ),
            Some(0)
        );
        flood.strikes = Some([1, 15001]);
        flood.step(15001, false, &panel, None)?;
        assert!(flood.cellar_ml > upper + 10_000);
        flood.validate(15001, &intact, &panel)?;
        flood.strikes = Some([1, 15002]);
        assert!(flood.validate(15001, &intact, &panel).is_err());
        Ok(())
    }

    #[test]
    fn combined_mask_and_flow_match_the_union_of_all_hits() -> Result<()> {
        let panel = Panel::new(true)?;
        let mut flood = Flood::new(&panel, true);
        flood.strikes = Some([1, 1]);
        flood.step(1, true, &panel, None)?;
        let mut sum = 0;
        for i in [1, 2, 4] {
            sum += transfer_ml(&panel.cuts[i].rows, [32., 24.], [TOTAL, 0], 1. / 60.).unwrap();
        }
        assert!((sum - flood.flow_ml).abs() <= 1);
        for i in 0..MASK {
            assert_eq!(
                panel.cuts[7].mask[i],
                panel.cuts[1].mask[i] | panel.cuts[2].mask[i] | panel.cuts[4].mask[i]
            );
        }
        for tick in 2..=2400 {
            flood.step(tick, true, &panel, None)?;
        }
        assert_eq!(flood.flow_ml, 0);
        assert!((flood.cellar_ml - 34_971_428).abs() <= 1);
        Ok(())
    }

    #[test]
    fn drifting_room_replays_the_whole_interactive_session() -> Result<()> {
        let panel = Panel::new(true)?;
        let broken = [group(127, &[127])?, group(153, &[128])?];
        let mut flood = Flood::new(&panel, true);
        let mut room = Room::new()?;
        flood.cargo = Some(Cargo::initial());
        // Wall first, then both glass hits on the same step.
        for tick in 1..=23400 {
            if tick == 120 {
                flood.strikes = Some([120, 120]);
            }
            flood.step(tick, true, &panel, Some(&mut room))?;
        }
        let cargo = flood.cargo.as_ref().unwrap();
        let depth = (flood.cellar_ml + cargo.displaced_ml) as f64 / 24e6;
        let reservoir = (TOTAL - flood.cellar_ml) as f64 / 32e6;
        assert!(cargo.displaced_ml > 0 && (depth - reservoir).abs() < 0.01);
        let mut copy: Flood = serde_json::from_slice(&serde_json::to_vec(&flood)?)?;
        assert!(copy.validate(23400, &broken, &panel)?.is_some());
        copy.cargo.as_mut().unwrap().poses[4][1] += 0.25;
        assert!(copy.validate(23400, &broken, &panel).is_err());
        Ok(())
    }

    #[test]
    fn interactive_session_stops_at_equilibrium() -> Result<()> {
        let panel = Panel::new(false)?;
        let mut flood = Flood::new(&panel, true);
        for tick in 1..=23_400 {
            flood.step(tick, true, &panel, None)?;
        }
        assert_eq!(flood.flow_ml, 0);
        assert!((flood.cellar_ml - 34_971_428).abs() <= 1);
        assert!(flood.crate_y.is_finite() && flood.crate_y > 1.5);
        Ok(())
    }
}

#[cfg(test)]
#[path = "water_study.rs"]
mod water_study;
