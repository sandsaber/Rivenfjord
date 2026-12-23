//! A shared distance field for pedestrians travelling to any of several exits.
//! Cells must already include static obstacle clearance. All moves take one
//! interval, and walkers interpolate their centres linearly over that interval.
use std::collections::VecDeque;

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

    /// Return destinations in input order. Remove arrivals before the next
    /// step. A blocked, duplicate or unreachable start rejects the whole batch.
    pub fn advance(&mut self, starts: &[i32]) -> Option<Vec<i32>> {
        if starts.len() > self.distance.len() {
            return None;
        }
        self.reserved.fill(-1);
        for &start in starts {
            let i = start as usize;
            if *self.distance.get(i)? == UNREACHABLE || self.reserved[i] != -1 {
                return None;
            }
            self.reserved[i] = start;
        }
        self.order.clear();
        self.order.extend(0..starts.len());
        self.order
            .sort_unstable_by_key(|&a| (self.distance[starts[a] as usize], a));
        let mut targets = starts.to_vec();
        for &a in &self.order {
            let i = starts[a] as usize;
            for j in neighbours(i, self.width, self.distance.len()) {
                // Follow a departing neighbour only on the same straight line.
                // Turning into that cell would cut the separation mid-step.
                let free = self.reserved[j] == -1;
                let following = self.reserved[j] - j as i32 == j as i32 - i as i32;
                if self.distance[j] < self.distance[i] && (free || following) {
                    self.reserved[i] = j as i32;
                    self.reserved[j] = j as i32;
                    targets[a] = j as i32;
                    break;
                }
            }
        }
        Some(targets)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
