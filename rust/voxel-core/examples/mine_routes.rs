//! Compare block-local carving with a full scan, then test routes on edited rock.
use std::{collections::VecDeque, hint::black_box, time::Instant};
use voxel_core::{
    destruction::support::{analyze_support, SupportConfig},
    math::Vector3i,
    storage::VoxelBuffer,
    streams::block_serializer::{deserialize, serialize},
};

type Point = [usize; 3];
const SIZE: Point = [96, 48, 96];
const BLOCK: usize = 16;
const CELLS: usize = SIZE[0] * SIZE[1] * SIZE[2];
const ENTRY: Point = [5, 30, 48];
const RAIL: Point = [45, 9, 6];
const EXIT: Point = [45, 9, 90];

#[derive(Clone, Copy)]
struct Box3(Point, Point);

impl Box3 {
    fn contains(self, p: Point) -> bool {
        (0..3).all(|a| self.0[a] <= p[a] && p[a] < self.1[a])
    }

    fn overlaps(self, origin: Point) -> bool {
        (0..3).all(|a| self.0[a] < origin[a] + BLOCK && origin[a] < self.1[a])
    }

    fn points(self) -> impl Iterator<Item = Point> {
        let Self([x, y, z], [u, v, w]) = self;
        (z..w).flat_map(move |k| (x..u).flat_map(move |i| (y..v).map(move |j| [i, j, k])))
    }
}

fn index([x, y, z]: Point) -> usize {
    (z * SIZE[0] + x) * SIZE[1] + y
}

fn size() -> Vector3i {
    Vector3i::new(SIZE[0] as i32, SIZE[1] as i32, SIZE[2] as i32)
}

fn layout(mut seed: u32) -> Vec<Box3> {
    // The entrance and crossing stay fixed. Side chambers only widen the main cuts.
    let mut cuts = vec![
        Box3([4, 28, 44], [92, 36, 52]),
        Box3([44, 8, 4], [52, 16, 92]),
        Box3([8, 28, 12], [16, 36, 48]),
        Box3([8, 28, 12], [88, 36, 20]),
        Box3([80, 28, 12], [88, 36, 48]),
        Box3([43, 16, 68], [53, 25, 74]),
    ];
    for x in (10..88).step_by(7) {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let width = 5 + (seed >> 28) as usize;
        cuts.push(Box3([x - 3, 28, 48 - width], [x + 4, 37, 48 + width]));
        if x < 60 {
            cuts.push(Box3([48 - width, 8, x - 3], [48 + width, 16, x + 4]));
        }
    }
    cuts
}

fn paint(rock: &mut [i16], region: Box3, value: i16) {
    for p in region.points() {
        rock[index(p)] = value;
    }
}

const SLAB: Box3 = Box3([44, 16, 69], [52, 24, 73]);
const PILLAR: Box3 = Box3([47, 8, 70], [49, 16, 72]);

fn generate(cuts: &[Box3], indexed: bool) -> Vec<i16> {
    let mut rock = vec![-1; CELLS];
    let mut local = Vec::new();
    for block in Box3([0; 3], SIZE.map(|s| s / BLOCK)).points() {
        let origin = block.map(|n| n * BLOCK);
        let candidates = if indexed {
            local.clear();
            local.extend(cuts.iter().copied().filter(|cut| cut.overlaps(origin)));
            local.as_slice()
        } else {
            cuts
        };
        if candidates.is_empty() {
            continue;
        }
        for p in Box3(origin, origin.map(|i| i + BLOCK)).points() {
            if candidates.iter().any(|cut| cut.contains(p)) {
                rock[index(p)] = 1;
            }
        }
    }
    paint(&mut rock, SLAB, -1);
    paint(&mut rock, PILLAR, -1);
    // An ore seam on one side of the support. Keep the cart lane clear.
    paint(&mut rock, Box3([49, 8, 70], [51, 16, 72]), -1);
    rock
}

// Reachable pore space under a fixed water level. No flow rates or pressure solver.
fn reaches(rock: &[i16], start: Point, end: Point, level: usize) -> bool {
    if rock[index(start)] < 0 || start[1] > level {
        return false;
    }
    let mut seen = vec![false; CELLS];
    seen[index(start)] = true;
    let mut queue = VecDeque::from([start]);
    while let Some(p) = queue.pop_front() {
        if p == end {
            return true;
        }
        for axis in 0..3 {
            for step in [-1, 1] {
                let mut q = p;
                q[axis] = p[axis].wrapping_add_signed(step);
                if q[axis] >= SIZE[axis] || q[1] > level {
                    continue;
                }
                let i = index(q);
                if rock[i] > 0 && !seen[i] {
                    seen[i] = true;
                    queue.push_back(q);
                }
            }
        }
    }
    false
}

fn round_trip(rock: &[i16]) -> Vec<i16> {
    let mut block = VoxelBuffer::with_size(size());
    let points = Box3([0; 3], SIZE);
    for [x, y, z] in points.points() {
        if rock[index([x, y, z])] < 0 {
            block.set_voxel(1, x as i32, y as i32, z as i32, 0);
        }
    }
    let mut bytes = Vec::new();
    serialize(&block, &mut bytes).unwrap();
    let mut restored = VoxelBuffer::with_size(Vector3i::new(1, 1, 1));
    deserialize(&bytes, &mut restored).unwrap();
    let result: Vec<_> = points
        .points()
        .map(|[x, y, z]| {
            if restored.get_voxel(x as i32, y as i32, z as i32, 0) == 1 {
                -1
            } else {
                1
            }
        })
        .collect();
    assert_eq!(rock, result);
    result
}

fn scenario(seed: u32) {
    let cuts = layout(seed);
    let mut rock = generate(&cuts, true);
    assert_eq!(rock, generate(&cuts, false));
    let lane = Box3([44, 8, 4], [47, 12, 92]);
    assert!(lane.points().all(|p| rock[index(p)] > 0));
    assert!(!reaches(&rock, ENTRY, RAIL, 31));
    paint(&mut rock, Box3([47, 16, 47], [49, 27, 49]), 1);
    assert!(!reaches(&rock, ENTRY, RAIL, 31));
    paint(&mut rock, Box3([47, 27, 47], [49, 28, 49]), 1);
    rock = round_trip(&rock);
    assert!(reaches(&rock, ENTRY, RAIL, 31));

    let detached = |r: &[i16]| {
        analyze_support(size(), r, &[], SupportConfig::default())
            .unwrap()
            .fragments
    };
    paint(&mut rock, Box3([49, 8, 70], [51, 16, 72]), 1);
    assert!(detached(&rock).is_empty());
    assert!(reaches(&rock, RAIL, EXIT, 15));
    paint(&mut rock, PILLAR, 1);
    let bodies = detached(&rock);
    assert_eq!(bodies.len(), 1);
    let slab = &bodies[0].indices;
    assert_eq!(slab.len(), SLAB.points().count());
    // Remove the entire body before sweeping it so it cannot collide with itself.
    for &i in slab {
        rock[i as usize] = 1;
    }
    let drop = (1..=16)
        .take_while(|d| slab.iter().all(|&i| rock[i as usize - d] > 0))
        .count();
    assert_eq!(drop, 8);
    for &i in slab {
        rock[i as usize - drop] = -1;
    }
    rock = round_trip(&rock);
    assert!(!reaches(&rock, RAIL, EXIT, 15));
    assert!(reaches(&rock, RAIL, EXIT, 16));
    assert!(!lane.points().all(|p| rock[index(p)] > 0));
    paint(&mut rock, Box3([41, 8, 66], [45, 12, 76]), 1);
    assert!(reaches(&round_trip(&rock), RAIL, EXIT, 15));
}

fn main() {
    for seed in [1, 17, 42, 99] {
        scenario(seed);
    }
    let cuts = layout(42);
    let mut times = [Vec::new(), Vec::new()];
    for i in 0..12 {
        for j in [i % 2, 1 - i % 2] {
            let start = Instant::now();
            let field = generate(black_box(&cuts), j == 1);
            times[j].push(start.elapsed().as_micros());
            black_box(field);
        }
    }
    println!(
        "4 seeds passed, {} cells, {} cuts, 256 fallen cells, 8 cell drop",
        CELLS,
        cuts.len()
    );
    for (name, mut samples) in ["scan", "indexed"].into_iter().zip(times) {
        samples.sort_unstable();
        println!("{name} microseconds {samples:?}");
    }
}

#[test]
fn routes_follow_saved_edits() {
    for seed in [1, 17, 42, 99] {
        scenario(seed);
    }
}
