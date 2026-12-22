//! One breakable seal below the east wall. Losing the wall-to-footing
//! connection opens the authored breach. Only the server steps the basins.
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

pub(super) struct Panel {
    rows: Vec<V>,
    mask: Vec<u8>,
}

impl Panel {
    // Precompute the one supported hit. The through mask sent to the
    // renderer and the hydraulic strips come from the same cut volume.
    pub fn new() -> Result<Self> {
        let half = V::new(2.125, 1.75, 0.09375);
        let faces = cuboid(half);
        let base = Templates::default().prepare(faces, PITCH, 0, false)?.0;
        let mut pane = base.instance(Mode::Smooth);
        let intact = pane.solid_count();
        let start = V::new(0.35, -0.70, -0.09);
        let shards = pane.patterned_impact(
            start,
            start + V::new(0., 0., 0.98 * 1.35),
            0.98,
            9,
            4,
            None,
            Some((731, 6)),
        )?;
        if shards.is_empty()
            || intact != pane.solid_count() + shards.iter().map(|s| s.solid_count()).sum::<usize>()
        {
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
        if area <= 0. || (area - rows.iter().map(|r| r.y * r.z).sum::<f32>()).abs() > 0.0001 {
            return Err("gate mask does not match opening".into());
        }
        Ok(Self { rows, mask })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Flood {
    pub play: bool,
    opened: u64,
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
            cellar_ml: 0,
            flow_ml: 0,
            crate_y: 0.56,
            velocity: 0.,
            geometry: crc32c(&panel.mask),
        }
    }

    pub fn step(&mut self, tick: u64, broken: bool, panel: &Panel) -> Result<()> {
        if !broken {
            if self.opened != 0 {
                return Err("unexpected repair of east wall".into());
            }
            return Ok(());
        }
        if self.opened == 0 {
            self.opened = tick;
        }
        let dt = 1. / f64::from(HZ);
        self.flow_ml = transfer_ml(
            &panel.rows,
            [32., 24.],
            [TOTAL - self.cellar_ml, self.cellar_ml],
            dt,
        )
        .ok_or("invalid cellar volumes")?;
        self.cellar_ml += self.flow_ml;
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

    pub fn validate(&self, tick: u64, owners: &[Owner], panel: &Panel) -> Result<()> {
        if tick > if self.play { 23400 } else { 780 }
            || self.opened > tick
            || (self.opened != 0) != super::live::east_open(owners)?
        {
            return Err("east wall and cellar disagree".into());
        }
        let mut expected = Self::new(panel, self.play);
        if self.opened != 0 {
            for t in self.opened..=tick {
                expected.step(t, true, panel)?;
            }
        }
        if *self != expected {
            return Err("invalid cellar checkpoint".into());
        }
        Ok(())
    }

    pub fn wire(&self, tick: u64, panel: &Panel) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(HEADER + panel.mask.len());
        for v in [
            tick as u32,
            self.opened as u32,
            (TOTAL - self.cellar_ml) as u32,
            self.cellar_ml as u32,
            self.flow_ml as u32,
            (self.crate_y * 1e6).round() as u32,
            if self.opened == 0 { 0 } else { self.geometry },
        ] {
            bytes.extend(v.to_le_bytes());
        }
        if self.opened != 0 {
            bytes.extend(&panel.mask);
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
        let panel = Panel::new()?;
        let intact = [group(127, &[127, 128])?];
        let broken = [group(127, &[127])?, group(153, &[128])?];
        let mut flood = Flood::new(&panel, false);
        flood.validate(90, &intact, &panel)?;
        assert!(flood.validate(90, &broken, &panel).is_err());
        assert_eq!(flood.wire(90, &panel).len(), HEADER);
        for tick in 91..=350 {
            flood.step(tick, true, &panel)?;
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
    fn interactive_session_stops_at_equilibrium() -> Result<()> {
        let panel = Panel::new()?;
        let mut flood = Flood::new(&panel, true);
        for tick in 1..=23_400 {
            flood.step(tick, true, &panel)?;
        }
        assert_eq!(flood.flow_ml, 0);
        assert!((flood.cellar_ml - 34_971_428).abs() <= 1);
        assert!(flood.crate_y.is_finite() && flood.crate_y > 1.5);
        Ok(())
    }
}
