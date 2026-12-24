//! A shared distance field for pedestrians travelling to any of several exits.
//! Cells must already include static obstacle clearance. All moves take one
//! interval, and walkers interpolate their centres linearly over that interval.
use std::cmp::Reverse;
use std::collections::{BinaryHeap, VecDeque};

const LIMIT: usize = 1 << 20;
const UNREACHABLE: u32 = u32::MAX;

#[derive(Default)]
pub struct CrowdGrid {
    width: usize,
    distance: Vec<u32>,
    directions: Vec<u8>,
    reserved: Vec<i32>,
    order: Vec<usize>,
}

fn neighbours(i: usize, width: usize, size: usize) -> impl Iterator<Item = usize> {
    [
        i.checked_sub(width),
        (i + width < size).then_some(i + width),
        (!i.is_multiple_of(width)).then(|| i - 1),
        (!(i + 1).is_multiple_of(width)).then_some(i + 1),
    ]
    .into_iter()
    .flatten()
}

fn allowed(from: usize, to: usize, width: usize, mask: u8) -> bool {
    let bit = if to + width == from {
        1
    } else if from + width == to {
        2
    } else if to < from {
        4
    } else {
        8
    };
    mask & bit != 0
}

impl CrowdGrid {
    /// Any nonzero byte blocks a cell. Invalid changes leave the last field intact.
    pub fn configure(&mut self, width: usize, blocked: &[u8], exits: &[i32]) -> bool {
        let n = blocked.len();
        if width == 0
            || n == 0
            || n > LIMIT
            || !n.is_multiple_of(width)
            || exits.is_empty()
            || exits.len() > n
            || exits.iter().any(|&i| blocked.get(i as usize) != Some(&0))
        {
            return false;
        }
        let mut goals = vec![0; n];
        for &i in exits {
            goals[i as usize] = 1;
        }
        let directions: Vec<_> = blocked
            .iter()
            .map(|&v| if v == 0 { 15 } else { 0 })
            .collect();
        self.configure_routes(width, &directions, &goals)
    }

    /// Outgoing bits are north, south, west and east. A zero mask closes a
    /// cell unless it is a terminal. Positive labels identify destination areas.
    pub fn configure_routes(&mut self, width: usize, directions: &[u8], goals: &[u8]) -> bool {
        let n = directions.len();
        if width == 0
            || n == 0
            || n > LIMIT
            || !n.is_multiple_of(width)
            || goals.len() != n
            || directions.iter().any(|&v| v > 15)
        {
            return false;
        }
        let groups = usize::from(goals.iter().copied().max().unwrap_or(0));
        if groups == 0 || groups > 16 || n * groups > LIMIT {
            return false;
        }
        let mut distance = vec![UNREACHABLE; n * groups];
        let mut queue = VecDeque::new();
        for (g, layer) in distance.chunks_exact_mut(n).enumerate() {
            for (i, &id) in goals.iter().enumerate() {
                if usize::from(id) == g + 1 {
                    layer[i] = 0;
                    queue.push_back(i);
                }
            }
            if queue.is_empty() {
                return false;
            }
            while let Some(i) = queue.pop_front() {
                for j in neighbours(i, width, n) {
                    if goals[j] == 0
                        && layer[j] == UNREACHABLE
                        && allowed(j, i, width, directions[j])
                    {
                        layer[j] = layer[i] + 1;
                        queue.push_back(j);
                    }
                }
            }
        }
        self.width = width;
        self.directions = directions.to_vec();
        self.distance = distance;
        self.reserved.resize(n, -1);
        true
    }

    /// Use a single shared destination and reserve one step per walker.
    pub fn advance(&mut self, starts: &[i32]) -> Option<Vec<i32>> {
        self.plan(starts, None, false)
    }

    /// Predict four steps and reprice busy cells before committing a step.
    pub fn advance_balanced(&mut self, starts: &[i32]) -> Option<Vec<i32>> {
        self.plan(starts, None, true)
    }

    /// All labels are one-based, in the same order as the starts. Keep
    /// identities aligned when removing arrivals between calls.
    pub fn advance_assigned(&mut self, starts: &[i32], goals: &[u8]) -> Option<Vec<i32>> {
        self.plan(starts, Some(goals), true)
    }

    fn plan(&mut self, starts: &[i32], goals: Option<&[u8]>, balanced: bool) -> Option<Vec<i32>> {
        let n = self.reserved.len();
        if starts.len() > n
            || goals.is_some_and(|g| g.len() != starts.len())
            || (goals.is_none() && self.distance.len() != n)
        {
            return None;
        }
        let mut agents = Vec::with_capacity(starts.len());
        self.reserved.fill(-1);
        for (k, &p) in starts.iter().enumerate() {
            let i = p as usize;
            let layer = usize::from(goals.map_or(1, |g| g[k])).checked_sub(1)? * n;
            if i >= n || *self.distance.get(layer + i)? == UNREACHABLE || self.reserved[i] != -1 {
                return None;
            }
            self.reserved[i] = p;
            agents.push((i, layer));
        }
        let direct = self.reserve(&agents, None);
        if !balanced || starts.len() < 2 {
            return Some(direct);
        }
        let mut load = vec![0u8; n];
        let mut waiting = false;
        let mut predicted = direct.clone();
        let mut current = agents.clone();
        for step in 0..4 {
            if step > 0 {
                predicted = self.reserve(&current, None);
            }
            for ((from, layer), to) in current.iter_mut().zip(&predicted) {
                if self.distance[*layer + *from] != 0 {
                    let stopped = *from == *to as usize;
                    waiting |= stopped;
                    load[*to as usize] += if stopped { 3 } else { 1 };
                    *from = *to as usize;
                }
            }
            current.retain(|&(i, layer)| self.distance[layer + i] != 0);
            if current.is_empty() {
                break;
            }
        }
        if !waiting {
            return Some(direct);
        }
        let costs = self.weighted_distances(&load);
        let candidate = self.reserve(&agents, Some((&costs, &load)));
        // A forecast can move a queue back and forth. Measure progress
        // against each resident's own destination on the unweighted grid.
        let remaining = |cells: &[i32]| {
            cells
                .iter()
                .zip(&agents)
                .map(|(&i, &(_, layer))| u64::from(self.distance[layer + i as usize]))
                .sum::<u64>()
        };
        Some(if remaining(&candidate) < remaining(starts) {
            candidate
        } else {
            direct
        })
    }

    fn weighted_distances(&self, load: &[u8]) -> Vec<u32> {
        let n = load.len();
        let mut cost = vec![UNREACHABLE; self.distance.len()];
        let mut queue = BinaryHeap::new();
        for (g, layer) in cost.chunks_exact_mut(n).enumerate() {
            let base = &self.distance[g * n..(g + 1) * n];
            for (i, &d) in base.iter().enumerate() {
                if d == 0 {
                    layer[i] = 0;
                    queue.push(Reverse((0u32, i)));
                }
            }
            while let Some(Reverse((at, i))) = queue.pop() {
                if at != layer[i] {
                    continue;
                }
                // Reverse search: every predecessor pays for entering i.
                let via = at + 10 + u32::from(load[i]);
                for j in neighbours(i, self.width, n) {
                    if base[j] != UNREACHABLE
                        && via < layer[j]
                        && allowed(j, i, self.width, self.directions[j])
                    {
                        layer[j] = via;
                        queue.push(Reverse((via, j)));
                    }
                }
            }
        }
        cost
    }

    fn reserve(
        &mut self,
        agents: &[(usize, usize)],
        forecast: Option<(&[u32], &[u8])>,
    ) -> Vec<i32> {
        let distance = forecast.map_or(self.distance.as_slice(), |(costs, _)| costs);
        self.reserved.fill(-1);
        for &(i, _) in agents {
            self.reserved[i] = i as i32;
        }
        self.order.clear();
        self.order.extend(0..agents.len());
        self.order.sort_unstable_by_key(|&a| {
            let (i, layer) = agents[a];
            (distance[layer + i], a)
        });
        let mut targets = vec![0; agents.len()];
        for &a in &self.order {
            let (i, layer) = agents[a];
            let mut best = distance[layer + i];
            let mut chosen = i;
            for j in neighbours(i, self.width, self.reserved.len()) {
                // A follower may enter only if the previous occupant leaves
                // along the same axis in the same direction.
                let free = self.reserved[j] == -1;
                let following = self.reserved[j] - j as i32 == j as i32 - i as i32;
                let score = distance[layer + j]
                    .saturating_add(forecast.map_or(0, |(_, l)| u32::from(l[j])));
                if score < best
                    && (free || following)
                    && allowed(i, j, self.width, self.directions[i])
                {
                    best = score;
                    chosen = j;
                    if forecast.is_none() {
                        break;
                    }
                }
            }
            self.reserved[i] = chosen as i32;
            self.reserved[chosen] = chosen as i32;
            targets[a] = chosen as i32;
        }
        targets
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labelled_targets_are_terminal_and_survive_reordering() {
        let mut grid = CrowdGrid::default();
        assert!(grid.configure_routes(3, &[0, 0, 0, 15, 15, 15], &[1, 0, 2, 0, 0, 0]));
        assert_eq!(grid.advance_assigned(&[4], &[1]), Some(vec![3]));
        assert_eq!(grid.advance_assigned(&[4], &[2]), Some(vec![5]));
        assert_eq!(grid.advance_assigned(&[5, 3], &[2, 1]), Some(vec![2, 0]));
        assert_eq!(grid.advance_assigned(&[2], &[1]), None);
        assert_eq!(grid.advance_assigned(&[4], &[0]), None);
        assert_eq!(grid.advance_assigned(&[4], &[3]), None);
        assert_eq!(grid.advance_assigned(&[4], &[]), None);
        assert_eq!(grid.advance(&[4]), None);
        assert!(!grid.configure_routes(3, &[1; 3], &[0, 2, 0]));
        assert!(!grid.configure_routes(3, &[1; 3], &[1]));
        assert!(!grid.configure_routes(3, &[16; 3], &[1, 0, 0]));
        assert_eq!(grid.advance_assigned(&[4], &[1]), Some(vec![3]));
    }

    #[test]
    fn directed_detour_can_be_reopened_for_a_required_reversal() {
        let mut grid = CrowdGrid::default();
        let goals = [0, 0, 1, 0, 0, 0];
        assert!(grid.configure_routes(3, &[8, 8, 0, 8, 8, 1], &goals));
        assert_eq!(grid.advance_assigned(&[0], &[1]), Some(vec![1]));
        // A collapsed link leaves only the path back via cell zero.
        assert!(grid.configure_routes(3, &[2, 0, 0, 8, 8, 1], &goals));
        assert_eq!(grid.advance_assigned(&[1], &[1]), None);
        assert!(grid.configure_routes(3, &[2, 4, 0, 8, 8, 1], &goals));
        assert_eq!(grid.advance_assigned(&[1], &[1]), Some(vec![0]));
        assert_eq!(grid.advance_assigned(&[0], &[1]), Some(vec![3]));
        // Width one must distinguish vertical edges from horizontal ones.
        assert!(grid.configure_routes(1, &[0, 4], &[1, 0]));
        assert_eq!(grid.advance_assigned(&[1], &[1]), None);
    }

    #[test]
    fn forecast_keeps_free_routes_and_rejects_bad_batches() {
        let mut grid = CrowdGrid::default();
        assert!(grid.configure(3, &[0; 12], &[0, 1, 2]));
        assert_eq!(
            grid.advance_balanced(&[9, 10, 11]),
            grid.advance(&[9, 10, 11])
        );
        assert_eq!(grid.advance_balanced(&[9, 9]), None);
        assert_eq!(grid.advance_balanced(&[-1]), None);
        assert_eq!(grid.advance_balanced(&[]), Some(vec![]));
    }

    #[test]
    fn forecast_reserves_safe_moves_and_makes_progress() {
        let mut grid = CrowdGrid::default();
        let mut diverted = false;
        for mask in 1u32..256 {
            let mut cells = vec![0u8; 36];
            for i in 0..8 {
                cells[8 + i] = ((mask >> i) & 1) as u8;
            }
            assert!(grid.configure(6, &cells, &[0, 5]));
            let mut live: Vec<i32> = (18..36)
                .filter(|&i| grid.distance[i as usize] != UNREACHABLE)
                .collect();
            while !live.is_empty() {
                let targets = grid.advance_balanced(&live).unwrap();
                diverted |= targets != grid.advance(&live).unwrap();
                let mut progress = 0i64;
                for (a, (&i, &j)) in live.iter().zip(&targets).enumerate() {
                    assert!(i == j || neighbours(i as usize, 6, 36).any(|p| p == j as usize));
                    assert!(!targets[..a].contains(&j));
                    if let Some(b) = live.iter().position(|&start| start == j) {
                        assert_eq!(targets[b] - j, j - i);
                    }
                    assert_eq!(cells[j as usize], 0);
                    progress +=
                        i64::from(grid.distance[i as usize]) - i64::from(grid.distance[j as usize]);
                }
                assert!(progress > 0);
                live = targets
                    .into_iter()
                    .filter(|&j| grid.distance[j as usize] != 0)
                    .collect();
            }
        }
        assert!(diverted);
    }

    #[test]
    fn closing_a_gate_changes_the_route_and_opening_it_restores_it() {
        let mut field = CrowdGrid::default();
        let mut blocked = [0; 15];
        for (closed, next) in [(0, 7), (1, 11), (0, 7)] {
            blocked[7] = closed;
            assert!(field.configure(5, &blocked, &[2]));
            assert_eq!(field.advance(&[12]), Some(vec![next]));
        }
        assert!(!field.configure(0, &blocked, &[2]));
        assert!(!field.configure(3, &blocked, &[-1]));
        assert_eq!(field.advance(&[12]), Some(vec![7]));
    }

    #[test]
    fn reserve_crossings_and_keep_walkers_away_from_sealed_exits() {
        let mut field = CrowdGrid::default();
        assert!(field.configure(3, &[1, 0, 1, 0, 0, 0, 1, 0, 1], &[1]));
        assert_eq!(field.advance(&[3, 5, 7]), Some(vec![4, 5, 7]));
        assert_eq!(field.advance(&[4, 5, 7]), Some(vec![1, 5, 4]));
        assert_eq!(field.advance(&[5, 7]), Some(vec![4, 7]));
        for invalid in [&[3, 3][..], &[0], &[-1], &[9]] {
            assert!(field.advance(invalid).is_none());
        }
        assert!(field.configure(3, &[1, 1, 0, 0, 1, 1], &[2]));
        assert_eq!(field.advance(&[3]), None); // no wrapping across rows
    }
}
