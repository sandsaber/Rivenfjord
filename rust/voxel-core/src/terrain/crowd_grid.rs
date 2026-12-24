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
        let mut distance = vec![UNREACHABLE; n];
        let mut queue = VecDeque::new();
        for &exit in exits {
            let i = exit as usize;
            if distance[i] != 0 {
                distance[i] = 0;
                queue.push_back(i);
            }
        }
        while let Some(i) = queue.pop_front() {
            for j in neighbours(i, width, n) {
                if blocked[j] == 0 && distance[j] == UNREACHABLE {
                    distance[j] = distance[i] + 1;
                    queue.push_back(j);
                }
            }
        }
        self.width = width;
        self.distance = distance;
        self.reserved.resize(n, -1);
        true
    }

    /// Predict four steps at the current shortest-path policy, then commit
    /// one move with congested cells priced by visits and forced waits.
    /// Input validation and hard reservations are identical to `advance`.
    pub fn advance_balanced(&mut self, starts: &[i32]) -> Option<Vec<i32>> {
        let direct = self.advance(starts)?;
        if starts.len() < 2 {
            return Some(direct);
        }
        let mut load = vec![0u8; self.distance.len()];
        let mut waiting = false;
        let mut predicted = direct.clone();
        let mut current = starts.to_vec();
        for step in 0..4 {
            if step > 0 {
                predicted = self.advance(&current)?;
            }
            for (&from, &to) in current.iter().zip(&predicted) {
                if self.distance[from as usize] == 0 {
                    continue;
                }
                let stopped = from == to;
                waiting |= stopped;
                load[to as usize] += if stopped { 3 } else { 1 };
            }
            std::mem::swap(&mut current, &mut predicted);
            current.retain(|&i| self.distance[i as usize] != 0);
            if current.is_empty() {
                break;
            }
        }
        if !waiting {
            return Some(direct);
        }
        let costs = self.weighted_distances(&load);
        let candidate = self.reserve(starts, Some((&costs, &load)))?;
        // A forecast can move a queue back and forth. Require strict progress
        // in a fixed, unweighted metric until the next obstacle change.
        let remaining = |cells: &[i32]| {
            cells
                .iter()
                .map(|&i| u64::from(self.distance[i as usize]))
                .sum::<u64>()
        };
        Some(if remaining(&candidate) < remaining(starts) {
            candidate
        } else {
            direct
        })
    }

    fn weighted_distances(&self, load: &[u8]) -> Vec<u32> {
        let mut cost = vec![UNREACHABLE; self.distance.len()];
        let mut queue = BinaryHeap::new();
        for (i, &d) in self.distance.iter().enumerate() {
            if d == 0 {
                cost[i] = 0;
                queue.push(Reverse((0u32, i)));
            }
        }
        while let Some(Reverse((at, i))) = queue.pop() {
            if at != cost[i] {
                continue;
            }
            // Reverse search: every predecessor pays for entering i.
            // At most four occupants over four predictions, so 22 per edge.
            let via = at + 10 + u32::from(load[i]);
            for j in neighbours(i, self.width, cost.len()) {
                if self.distance[j] != UNREACHABLE && via < cost[j] {
                    cost[j] = via;
                    queue.push(Reverse((via, j)));
                }
            }
        }
        cost
    }

    /// Return destinations in input order. Remove arrivals before the next
    /// step. A blocked, duplicate or unreachable start rejects the whole batch.
    pub fn advance(&mut self, starts: &[i32]) -> Option<Vec<i32>> {
        self.reserve(starts, None)
    }

    fn reserve(&mut self, starts: &[i32], forecast: Option<(&[u32], &[u8])>) -> Option<Vec<i32>> {
        let distance = forecast.map_or(self.distance.as_slice(), |(costs, _)| costs);
        if starts.len() > self.distance.len() {
            return None;
        }
        self.reserved.fill(-1);
        for &start in starts {
            let i = start as usize;
            if *distance.get(i)? == UNREACHABLE || self.reserved[i] != -1 {
                return None;
            }
            self.reserved[i] = start;
        }
        self.order.clear();
        self.order.extend(0..starts.len());
        self.order
            .sort_unstable_by_key(|&a| (distance[starts[a] as usize], a));
        let mut targets = starts.to_vec();
        for &a in &self.order {
            let i = starts[a] as usize;
            let mut best = distance[i];
            let mut chosen = i;
            for j in neighbours(i, self.width, distance.len()) {
                // Follow a departing neighbour only on the same straight line.
                // Turning into that cell would cut the separation mid-step.
                let free = self.reserved[j] == -1;
                let following = self.reserved[j] - j as i32 == j as i32 - i as i32;
                let score =
                    distance[j].saturating_add(forecast.map_or(0, |(_, l)| u32::from(l[j])));
                if score < best && (free || following) {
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
        Some(targets)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
