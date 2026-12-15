//! Gameplay calibration for the six actor materials. All distances use metres.
//! Use normal closing speed so tangential sliding cannot power a fracture.
use super::support::{MAX_SUPPORT_LINKS, MAX_SUPPORT_NODES};

pub struct Material {
    onset_j: f32,
    work_j_m3: f32,
    penetration: f32,
    pieces_per_m: f32,
    pub capacity_pa: f32,
}

impl Material {
    /// These are tunable gameplay values for a damaged section, not rated
    /// strengths of real construction materials.
    pub fn from_id(id: i32) -> Option<Self> {
        let (onset_j, work_j_m3, penetration, pieces_per_m, capacity_pa) = match id {
            1 => (1400., 160_000., 1.65, 2.4, 1_600_000.), // stone
            2 => (340., 65_000., 2.0, 3.2, 700_000.),      // timber
            3 => (850., 100_000., 1.5, 3.8, 950_000.),     // brick
            4 => (2500., 240_000., 1.4, 2.2, 2_500_000.),  // concrete
            5 => (8000., 600_000., 0.8, 1.0, 5_000_000.),  // metal
            6 => (35., 20_000., 1.0, 7.0, 220_000.),       // glass
            _ => return None,
        };
        Some(Self {
            onset_j,
            work_j_m3,
            penetration,
            pieces_per_m,
            capacity_pa,
        })
    }

    pub fn response(&self, mass_kg: f32, closing_m_s: f32, limit_m: f32) -> Option<Response> {
        if [mass_kg, closing_m_s, limit_m]
            .iter()
            .any(|v| !v.is_finite() || *v <= 0.)
        {
            return None;
        }
        let momentum = mass_kg * closing_m_s;
        let energy_j = 0.5 * momentum * closing_m_s;
        if !energy_j.is_finite() || energy_j <= self.onset_j {
            return None;
        }
        let radius = ((energy_j - self.onset_j) / self.work_j_m3)
            .cbrt()
            .min(limit_m);
        Some(Response {
            energy_j,
            momentum,
            radius,
            depth: radius * self.penetration,
            pieces: (2. + self.pieces_per_m * radius).ceil().min(16.) as i32,
        })
    }
}

#[derive(Debug)]
pub struct Response {
    pub energy_j: f32,
    pub momentum: f32,
    pub radius: f32,
    pub depth: f32,
    pub pieces: i32,
}

/// Split each supported mass equally between its surviving supports. The
/// returned load excludes each node's own mass. Closed cycles have no unique
/// load split here, so reject them without changing connectivity semantics.
/// A support listed twice is one support.
pub fn carried_masses(masses: &[f32], links: &[(usize, usize)]) -> Option<Vec<f32>> {
    let n = masses.len();
    if n > MAX_SUPPORT_NODES
        || links.len() > MAX_SUPPORT_LINKS
        || masses.iter().any(|v| !v.is_finite() || *v < 0.)
    {
        return None;
    }
    let mut parents = vec![Vec::new(); n];
    let mut children = vec![0usize; n];
    let mut listed = std::collections::HashSet::with_capacity(links.len());
    for &(parent, child) in links {
        // One piece can list the same support more than once.
        if !listed.insert((parent, child)) {
            continue;
        }
        parents.get_mut(child)?.push(parent);
        *children.get_mut(parent)? += 1;
    }
    let mut queue: Vec<_> = (0..n).filter(|&i| children[i] == 0).collect();
    let mut loads = vec![0f32; n];
    for i in 0..n {
        let node = *queue.get(i)?;
        if parents[node].is_empty() {
            continue;
        }
        let share = (masses[node] + loads[node]) / parents[node].len() as f32;
        for &parent in &parents[node] {
            loads[parent] += share;
            if !loads[parent].is_finite() {
                return None;
            }
            children[parent] -= 1;
            if children[parent] == 0 {
                queue.push(parent);
            }
        }
    }
    Some(loads)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn material_thresholds_and_energy_control_breakup() {
        let hit = |id, speed| Material::from_id(id).unwrap().response(100., speed, 10.);
        let radii = [6, 2, 3, 1, 4, 5].map(|id| hit(id, 20.).unwrap().radius);
        assert!(radii.windows(2).all(|pair| pair[0] > pair[1]));
        assert!(hit(6, 1.).is_some() && hit(1, 1.).is_none());
        assert_eq!(hit(1, 10.).unwrap().energy_j, 5000.);
        assert!(hit(1, 20.).unwrap().radius > hit(1, 10.).unwrap().radius);
        assert!(hit(5, 20.).unwrap().pieces < hit(6, 20.).unwrap().pieces);
        let glass = Material::from_id(6).unwrap();
        let capped = glass.response(1e6, 50., 3.).unwrap();
        assert_eq!((capped.pieces, capped.radius), (16, 3.));
        for v in [-1., 0., f32::NAN, f32::INFINITY] {
            assert!(glass.response(v, 20., 2.).is_none());
            assert!(glass.response(100., v, 2.).is_none());
            assert!(glass.response(100., 20., v).is_none());
        }
        assert!(glass.response(f32::MAX, 10., 1.).is_none());
        assert!(Material::from_id(0).is_none());
    }

    #[test]
    fn a_lost_support_redistributes_the_full_load() {
        let masses = [10., 10., 100., 50.];
        assert_eq!(
            carried_masses(&masses, &[(2, 3), (0, 2), (1, 2)]).unwrap(),
            [75., 75., 50., 0.]
        );
        assert_eq!(
            carried_masses(&masses, &[(2, 3), (1, 2)]).unwrap(),
            [0., 150., 50., 0.]
        );
        assert!(carried_masses(&masses, &[(2, 3), (3, 2)]).is_none());
        assert!(carried_masses(&masses, &[(4, 3)]).is_none());
        assert!(carried_masses(&[f32::NAN], &[]).is_none());
        // A support listed twice still takes one share.
        assert_eq!(
            carried_masses(&masses, &[(2, 3), (0, 2), (1, 2), (1, 2)]).unwrap(),
            [75., 75., 50., 0.]
        );
    }
}
