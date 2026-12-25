//! Face-connected islands of a dense object and directed supports between objects.
//! Layout queries are read-only. A caller can stage changes on a copy before committing
//! changes to the parent, or defer the entire operation when physics is full.

mod blocks;
mod change;
pub use change::{CutError, SupportChange, SupportRevision, SupportState};
mod contacts;
pub use contacts::{contact_change, ContactChange};
mod graph;
mod hierarchy;
pub(super) mod incremental;
pub use graph::{
    joint_components, support_graph, SupportGraph, SupportLayout, MAX_SUPPORT_LINKS,
    MAX_SUPPORT_NODES,
};
pub use incremental::SupportWork;

use crate::math::{Box3i, Vector3f, Vector3i};
use std::cmp::Reverse;
use std::fmt;

pub const NEG_X: u8 = 1;
pub const POS_X: u8 = 2;
pub const NEG_Y: u8 = 4;
pub const POS_Y: u8 = 8;
pub const NEG_Z: u8 = 16;
pub const POS_Z: u8 = 32;
pub const ALL_FACES: u8 = NEG_X | POS_X | NEG_Y | POS_Y | NEG_Z | POS_Z;

pub const MAX_SUPPORT_SAMPLES: usize = 1 << 22;
pub const MAX_ANCHORS: usize = 256;
pub const MAX_FRAGMENTS: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SupportError {
    InvalidGrid,
    InvalidAnchors,
    InvalidGraph,
    FragmentBudgetExceeded,
}

impl fmt::Display for SupportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidGrid => "invalid support grid dimensions, length or sample count",
            Self::InvalidAnchors => "invalid anchor faces, padding, box dimensions or count",
            Self::InvalidGraph => "invalid support graph size or node index",
            Self::FragmentBudgetExceeded => "fragment budget exceeded by independent islands",
        })
    }
}

impl std::error::Error for SupportError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SupportConfig {
    /// Bitwise union of NEG_X, POS_X, NEG_Y, POS_Y, NEG_Z and POS_Z.
    pub faces: u8,
    /// Extra sample layers inward from each selected face. Zero tests the face itself.
    pub padding: i32,
    /// Moving objects retain just the largest island, ignoring all anchors.
    /// Ties keep the island with the lowest ZXY index.
    pub keep_largest: bool,
    /// Smaller islands share a body with a larger one. A field of only small
    /// islands still gets one compound body if there is budget.
    pub min_samples: usize,
    /// Clamped to MAX_FRAGMENTS. Zero leaves all samples on the parent.
    pub max_fragments: usize,
}

impl Default for SupportConfig {
    fn default() -> Self {
        Self {
            faces: NEG_Y,
            padding: 0,
            keep_largest: false,
            min_samples: 1,
            max_fragments: 32,
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct SupportReport {
    pub retained_samples: usize,
    /// Unsupported islands before budget merging, including deferred islands.
    pub detached_islands: usize,
    pub fragments: Vec<Fragment>,
}

#[derive(Debug, PartialEq)]
pub struct Fragment {
    /// Unique source indices in deterministic flood order, Y fastest.
    pub indices: Vec<u32>,
    /// Minimal half-open sample box in the original grid.
    pub bounds: Box3i,
    /// Mean of sample coordinates, with the first sample at (0, 0, 0).
    pub centroid: Vector3f,
    /// Number of connected components in this physical body.
    pub islands: usize,
}

// A run covers [start, end) in one Y column. The flood queue doubles as
// compressed membership storage until the budget policy chooses the bodies.
#[derive(Clone, Copy)]
struct Run {
    start: u32,
    end: u32,
}

#[derive(Clone, Copy)]
struct Island {
    first: u32,
    end: u32,
    samples: u32,
}

/// Analyze negative SDF samples with six-neighbour connectivity. Interior
/// anchors are half-open sample boxes. A single solid sample inside one
/// anchors its whole island. Empty space never connects or anchors anything.
///
/// Scratch grows with grid size, independent of fragment budget: one byte
/// per sample, eight bytes per solid run and twelve bytes per free island.
/// No recursion or allocation per island. Output uses four bytes per detached
/// sample plus vector capacity. The input is limited to MAX_SUPPORT_SAMPLES.
pub fn analyze_support(
    size: Vector3i,
    sdf: &[i16],
    anchors: &[Box3i],
    config: SupportConfig,
) -> Result<SupportReport, SupportError> {
    analyze_occupancy(size, sdf.len(), anchors, config, || {
        sdf.iter().map(|&s| u8::from(s < 0)).collect()
    })
    .map(|(report, _)| report)
}

/// As `analyze_support`, but each unsupported island at least as large as
/// `config.min_samples` needs its own body. If the fragment budget cannot
/// accommodate them, defer the detachment by returning an error. Smaller
/// islands may still join the nearest body; a field of only small islands
/// gets one compound body. A zero budget still leaves all samples on the parent.
pub fn analyze_support_separate_macro_islands(
    size: Vector3i,
    sdf: &[i16],
    anchors: &[Box3i],
    config: SupportConfig,
) -> Result<SupportReport, SupportError> {
    analyze_occupancy_separate_macro_islands(size, sdf.len(), anchors, config, || {
        sdf.iter().map(|&s| u8::from(s < 0)).collect()
    })
    .map(|(report, _)| report)
}

/// All solid runs are consumed, leaving a zeroed mask the caller can reuse
/// for gathering fragments without another object-sized allocation.
pub(crate) fn analyze_occupancy(
    size: Vector3i,
    len: usize,
    anchors: &[Box3i],
    config: SupportConfig,
    occupancy: impl FnOnce() -> Vec<u8>,
) -> Result<(SupportReport, Vec<u8>), SupportError> {
    analyze_occupancy_impl(size, len, anchors, config, false, None, occupancy)
}

pub(super) fn analyze_occupancy_separate_macro_islands(
    size: Vector3i,
    len: usize,
    anchors: &[Box3i],
    config: SupportConfig,
    occupancy: impl FnOnce() -> Vec<u8>,
) -> Result<(SupportReport, Vec<u8>), SupportError> {
    analyze_occupancy_impl(size, len, anchors, config, true, None, occupancy)
}

pub(super) fn analyze_occupancy_impl(
    size: Vector3i,
    len: usize,
    anchors: &[Box3i],
    config: SupportConfig,
    separate_macro_islands: bool,
    ground: Option<&super::ground::GroundContact>,
    occupancy: impl FnOnce() -> Vec<u8>,
) -> Result<(SupportReport, Vec<u8>), SupportError> {
    validate(size, len, anchors, config)?;
    flood(
        size,
        anchors,
        config,
        separate_macro_islands,
        ground,
        occupancy(),
        None,
    )
}

fn validate(
    size: Vector3i,
    len: usize,
    anchors: &[Box3i],
    config: SupportConfig,
) -> Result<(), SupportError> {
    if size.x <= 0
        || size.y <= 0
        || size.z <= 0
        || len > MAX_SUPPORT_SAMPLES
        || size
            .x
            .checked_mul(size.y)
            .and_then(|xy| xy.checked_mul(size.z))
            != Some(len as i32)
    {
        return Err(SupportError::InvalidGrid);
    }
    if config.faces & !ALL_FACES != 0
        || config.padding < 0
        || anchors.len() > MAX_ANCHORS
        || anchors.iter().any(|a| {
            a.is_empty() || (0..3).any(|axis| a.position[axis].checked_add(a.size[axis]).is_none())
        })
    {
        return Err(SupportError::InvalidAnchors);
    }

    Ok(())
}

// The incremental path already knows the exact unsupported set. Reuse
// the same run order, fragment budgets and centroid calculations.
fn flood(
    size: Vector3i,
    anchors: &[Box3i],
    config: SupportConfig,
    separate_macro_islands: bool,
    ground: Option<&super::ground::GroundContact>,
    mut unvisited: Vec<u8>,
    seeds: Option<&[u32]>,
) -> Result<(SupportReport, Vec<u8>), SupportError> {
    let len = unvisited.len();
    let mut candidates = seeds.unwrap_or_default().iter();
    let mut runs = Vec::new();
    let mut islands = Vec::new();
    let mut retained_samples = 0;
    let mut seed = 0;
    loop {
        seed = if seeds.is_some() {
            let Some(&next) = candidates.find(|&&i| unvisited[i as usize] != 0) else {
                break;
            };
            next
        } else {
            skip_same(&unvisited, seed, len as u32, 0)
        };
        if seed == len as u32 {
            break;
        }
        let first = runs.len();
        collect_runs(&mut unvisited, seed, seed + 1, size.y as u32, &mut runs);
        let mut cursor = first;
        let mut anchored = false;
        let mut samples = 0;
        while cursor < runs.len() {
            let run = runs[cursor];
            cursor += 1;
            let len = run.end - run.start;
            samples += len;
            let p = Vector3i::from_zxy_index(run.start, size);
            if !anchored && !config.keep_largest {
                anchored = touches_anchor(p, len as i32, size, anchors, config, ground);
            }
            // Only adjoining columns with overlapping Y intervals can connect.
            let sy = size.y as u32;
            let plane = sy * size.x as u32;
            let mut visit = |start| collect_runs(&mut unvisited, start, start + len, sy, &mut runs);
            if p.x > 0 {
                visit(run.start - sy);
            }
            if p.x + 1 < size.x {
                visit(run.start + sy);
            }
            if p.z > 0 {
                visit(run.start - plane);
            }
            if p.z + 1 < size.z {
                visit(run.start + plane);
            }
        }
        if anchored {
            retained_samples += samples as usize;
            runs.truncate(first);
        } else {
            islands.push(Island {
                first: first as u32,
                end: runs.len() as u32,
                samples,
            });
        }
    }
    debug_assert!(unvisited.iter().all(|&b| b == 0));

    let report = finish_islands(
        size,
        config,
        separate_macro_islands,
        &runs,
        islands,
        retained_samples,
    )?;
    Ok((report, unvisited))
}

fn finish_islands(
    size: Vector3i,
    config: SupportConfig,
    separate_macro_islands: bool,
    runs: &[Run],
    mut islands: Vec<Island>,
    mut retained_samples: usize,
) -> Result<SupportReport, SupportError> {
    let priority = |island: &Island| (Reverse(island.samples), island.first);
    if config.keep_largest {
        if let Some((i, _)) = islands.iter().enumerate().min_by_key(|(_, a)| priority(a)) {
            retained_samples += islands.swap_remove(i).samples as usize;
        }
    }
    let detached_islands = islands.len();
    let fragments = if config.max_fragments == 0 || islands.is_empty() {
        retained_samples += islands.iter().map(|a| a.samples as usize).sum::<usize>();
        Vec::new()
    } else {
        // Keep the largest independent bodies. Only sort the bounded prefix.
        let limit = config.max_fragments.min(MAX_FRAGMENTS);
        if islands.len() > limit {
            let (_, excess, _) = islands.select_nth_unstable_by_key(limit, priority);
            // The first excluded island is the largest one that would be
            // merged. Defer rather than merging it if it needs its own body.
            if separate_macro_islands && excess.samples as usize >= config.min_samples {
                return Err(SupportError::FragmentBudgetExceeded);
            }
        }
        let n = limit.min(islands.len());
        islands[..n].sort_unstable_by_key(priority);
        let seeds = islands[..n]
            .partition_point(|a| a.samples as usize >= config.min_samples)
            .max(1);
        build_fragments(size, runs, &islands, seeds)
    };
    Ok(SupportReport {
        retained_samples,
        detached_islands,
        fragments,
    })
}

// Long stretches of empty or already visited samples are common in every
// neighbouring column. Compare whole words without alignment requirements.
#[inline]
fn skip_same(mask: &[u8], mut start: u32, end: u32, value: u8) -> u32 {
    while start + 16 <= end && mask[start as usize..start as usize + 16] == [value; 16] {
        start += 16;
    }
    while start < end && mask[start as usize] == value {
        start += 1;
    }
    start
}

// Expand each hit to the complete contiguous run before queuing it. Clearing
// it immediately makes it impossible to enqueue the same sample twice.
fn collect_runs(mask: &mut [u8], mut start: u32, end: u32, height: u32, runs: &mut Vec<Run>) {
    while start < end {
        start = skip_same(mask, start, end, 0);
        if start == end {
            break;
        }
        let base = start - start % height;
        let mut lo = start;
        while lo > base && mask[(lo - 1) as usize] != 0 {
            lo -= 1;
        }
        start = skip_same(mask, start, base + height, 1);
        mask[lo as usize..start as usize].fill(0);
        runs.push(Run {
            start: lo,
            end: start,
        });
    }
}

fn touches_anchor(
    p: Vector3i,
    len: i32,
    size: Vector3i,
    anchors: &[Box3i],
    config: SupportConfig,
    ground: Option<&super::ground::GroundContact>,
) -> bool {
    let faces = config.faces;
    let padding = config.padding;
    (faces & NEG_X != 0 && p.x <= padding)
        || (faces & POS_X != 0 && p.x >= size.x - 1 - padding)
        // A live footing loses its bottom anchor once excavated. Keep
        // explicit box anchors and the other authored faces independent.
        || (faces & NEG_Y != 0 && p.y <= padding && ground.is_none_or(|contact|
            (p.y..(p.y + len).min(padding.saturating_add(1)))
                .any(|y| contact.embedded(Vector3i::new(p.x, y, p.z)))))
        || (faces & POS_Y != 0 && p.y + len >= size.y - padding)
        || (faces & NEG_Z != 0 && p.z <= padding)
        || (faces & POS_Z != 0 && p.z >= size.z - 1 - padding)
        || anchors
            .iter()
            .any(|a| a.intersects(&Box3i::new(p, Vector3i::new(1, len, 1))))
}

#[derive(Default)]
struct Moments {
    sum: [u64; 3],
    bounds: Box3i,
}

impl Moments {
    fn add(&mut self, bounds: Box3i, sum: [u64; 3]) {
        self.bounds = if self.bounds.is_empty() {
            bounds
        } else {
            Box3i::get_bounding_box(self.bounds, bounds)
        };
        for (total, addend) in self.sum.iter_mut().zip(sum) {
            *total += addend;
        }
    }

    fn centroid(&self, samples: usize) -> Vector3f {
        let [x, y, z] = self.sum.map(|s| (s as f64 / samples as f64) as f32);
        Vector3f::new(x, y, z)
    }
}

fn build_fragments(
    size: Vector3i,
    runs: &[Run],
    islands: &[Island],
    seed_count: usize,
) -> Vec<Fragment> {
    let mut fragments = Vec::with_capacity(seed_count);
    let mut totals: Vec<Moments> = Vec::with_capacity(seed_count);
    for island in islands {
        let spans = &runs[island.first as usize..island.end as usize];
        let mut moments = Moments::default();
        for run in spans {
            let p = Vector3i::from_zxy_index(run.start, size);
            let n = (run.end - run.start) as u64;
            // Sum a complete arithmetic progression in Y without decoding
            // an index or rounding the centroid for each individual sample.
            moments.add(
                Box3i::new(p, Vector3i::new(1, n as i32, 1)),
                [
                    n * p.x as u64,
                    n * p.y as u64 + n * (n - 1) / 2,
                    n * p.z as u64,
                ],
            );
        }
        let centroid = moments.centroid(island.samples as usize);
        let target = if fragments.len() < seed_count {
            fragments.push(Fragment {
                indices: Vec::with_capacity(island.samples as usize),
                bounds: moments.bounds,
                centroid,
                islands: 0,
            });
            totals.push(Moments::default());
            fragments.len() - 1
        } else {
            // Fixed seed centroids prevent order-dependent drift when many
            // small islands join a body. Equal distances favor the larger seed.
            let mut nearest = 0;
            let mut best = f32::INFINITY;
            for (i, body) in fragments.iter().enumerate() {
                let d = body.centroid - centroid;
                let distance = d.x * d.x + d.y * d.y + d.z * d.z;
                if distance < best {
                    nearest = i;
                    best = distance;
                }
            }
            nearest
        };
        totals[target].add(moments.bounds, moments.sum);
        let fragment = &mut fragments[target];
        fragment.islands += 1;
        for run in spans {
            fragment.indices.extend(run.start..run.end);
        }
    }
    for (fragment, total) in fragments.iter_mut().zip(totals) {
        fragment.bounds = total.bounds;
        fragment.centroid = total.centroid(fragment.indices.len());
    }
    fragments
}
