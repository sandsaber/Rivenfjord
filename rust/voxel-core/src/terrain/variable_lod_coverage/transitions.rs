//! Transvoxel stitching follows the active visual frontier, independently
//! from resident geometry and collision coverage.
use super::{
    BTreeSet, CoverageFeature, CoverageInvariantError, CoverageKey, CoverageNode,
    FeatureTopologyGroup, MeshBlockLocation, OrdMap, OrdSet, TransitionFace, TransitionMask,
    Vector3i,
};

fn adjacent(block: MeshBlockLocation, n: Vector3i) -> Option<MeshBlockLocation> {
    let p = block.position_in_blocks;
    Some(MeshBlockLocation::new(
        Vector3i::new(
            p.x.checked_add(n.x)?,
            p.y.checked_add(n.y)?,
            p.z.checked_add(n.z)?,
        ),
        block.lod_index,
    ))
}

fn parent(block: MeshBlockLocation) -> MeshBlockLocation {
    let p = block.position_in_blocks;
    MeshBlockLocation::new(
        Vector3i::new(p.x >> 1, p.y >> 1, p.z >> 1),
        block.lod_index + 1,
    )
}

// Four children of the adjacent cell on its face toward the original block.
// Treat coordinates outside the representable world as absent neighbors.
fn touching_children(
    neighbor: MeshBlockLocation,
    n: Vector3i,
) -> impl Iterator<Item = MeshBlockLocation> {
    let p = neighbor.position_in_blocks;
    (0..4).filter_map(move |index| {
        let mut bits = index;
        let mut child = |axis: i32, direction: i32| {
            let offset = match direction {
                -1 => 1,
                1 => 0,
                _ => {
                    let bit = bits & 1;
                    bits >>= 1;
                    bit
                }
            };
            axis.checked_mul(2)?.checked_add(offset)
        };
        Some(MeshBlockLocation::new(
            Vector3i::new(child(p.x, n.x)?, child(p.y, n.y)?, child(p.z, n.z)?),
            neighbor.lod_index.checked_sub(1)?,
        ))
    })
}

impl TransitionMask {
    /// Upstream get_transition_mask, in shader order (-X, +X, -Y, +Y, -Z, +Z).
    /// Only the finer side stitches. At an open border, intermediate levels
    /// assume a coarse neighbor unless the adjacent finer face is visible.
    pub fn for_block(
        block: MeshBlockLocation,
        lod_count: u8,
        active: impl Fn(MeshBlockLocation) -> bool,
    ) -> Self {
        if block.lod_index >= lod_count.saturating_sub(1) {
            return Self::NONE;
        }
        let mut bits = 0;
        for face in TransitionFace::ALL {
            let n = face.normal();
            let Some(neighbor) = adjacent(block, n) else {
                continue;
            };
            if active(neighbor) {
                continue;
            }
            if (parent(neighbor) != parent(block) && active(parent(neighbor)))
                || (block.lod_index > 0 && !touching_children(neighbor, n).any(&active))
            {
                bits |= 1 << (face as u8);
            }
        }
        Self::from_bits(bits)
    }
}

/// Update only the changed blocks and the faces they touch at LOD N-1, N
/// and N+1. Evaluate against the final frontier, after every split and join.
pub(super) fn update(
    lod_count: u8,
    groups: &[FeatureTopologyGroup],
    active: &OrdSet<CoverageKey>,
    nodes: &mut OrdMap<CoverageKey, CoverageNode>,
) -> Result<Vec<(MeshBlockLocation, TransitionMask)>, CoverageInvariantError> {
    let mut dirty = BTreeSet::new();
    let mut mark = |block: MeshBlockLocation| {
        let key = CoverageKey::from_location(block);
        if key.lod + 1 < lod_count && active.contains(&key) {
            dirty.insert(key);
        }
    };
    for group in groups
        .iter()
        .filter(|group| group.feature == CoverageFeature::Visual)
    {
        for &block in group.activate.iter().chain(&group.deactivate) {
            mark(block);
            for face in TransitionFace::ALL {
                let n = face.normal();
                let Some(neighbor) = adjacent(block, n) else {
                    continue;
                };
                mark(neighbor);
                mark(parent(neighbor));
                if block.lod_index > 0 {
                    touching_children(neighbor, n).for_each(&mut mark);
                }
            }
        }
    }
    let mut changes = Vec::new();
    for key in dirty {
        let mask = TransitionMask::for_block(key.location(), lod_count, |location| {
            active.contains(&CoverageKey::from_location(location))
        });
        if nodes
            .get(&key)
            .ok_or(CoverageInvariantError::InvalidPartition)?
            .transition_mask
            != mask
        {
            nodes
                .get_mut(&key)
                .ok_or(CoverageInvariantError::InvalidPartition)?
                .transition_mask = mask;
            changes.push((key.location(), mask));
        }
    }
    Ok(changes)
}
