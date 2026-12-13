//! Desired legacy forest. The shared coverage state machine owns the live
//! frontier, including joins, split readiness and holds during remeshing.

use super::{
    checked_children, demand_key_at, ClipboxViewerUpdate, CoordinatorError, DemandCounts,
    ResidentBlockKind, TransitionAccumulator,
};
use crate::constants::voxel_constants::MAX_LOD;
use crate::math::{Box3i, Vector3f, Vector3i};
use crate::meshers::MeshBlockLocation;
use crate::terrain::lod_clipbox::{
    bounds_in_lod_blocks, clipped_meshing_data_box_for_sizes, lod_block_stride, LodClipboxSettings,
    LodMathError,
};
use crate::terrain::lod_octree::LodOctree;

// Bound the entire transaction, including all ancestors and one data-block
// halo. Check before allocating demand maps or submitting any physical work.
const MAX_NODES: usize = 32_768;
const MAX_DATA_BLOCKS: usize = 65_536;

fn volume(area: Box3i) -> Result<usize, CoordinatorError> {
    let size = area.size;
    (size.x as usize)
        .checked_mul(size.y as usize)
        .and_then(|xy| xy.checked_mul(size.z as usize))
        .ok_or(CoordinatorError::OctreeDemandTooLarge)
}

fn root_box(
    viewer: Vector3i,
    distance: i32,
    stride: i32,
    bounds: Box3i,
) -> Result<Box3i, CoordinatorError> {
    if distance < 0 {
        return Err(LodMathError::NegativeDistance.into());
    }
    let stride = i64::from(stride);
    let extent = 1 + i64::from(distance) / stride;
    let mut min = Vector3i::zero();
    let mut max = Vector3i::zero();
    for axis in 0..3 {
        // The forest is centered on the nearest root grid intersection.
        // Clip in i64 before narrowing, including for viewers outside the world.
        let center = (i64::from(viewer[axis]) + stride / 2).div_euclid(stride);
        let lo = (center - extent).max(i64::from(bounds.position[axis]));
        let hi =
            (center + extent).min(i64::from(bounds.position[axis]) + i64::from(bounds.size[axis]));
        if lo >= hi {
            return Ok(Box3i::default());
        }
        min[axis] = i32::try_from(lo).map_err(|_| CoordinatorError::CoordinateOverflow)?;
        max[axis] = i32::try_from(hi).map_err(|_| CoordinatorError::CoordinateOverflow)?;
    }
    let roots = Box3i::from_min_max(min, max);
    if volume(roots)? > MAX_NODES {
        return Err(CoordinatorError::OctreeDemandTooLarge);
    }
    Ok(roots)
}

struct Forest {
    viewer: Vector3i,
    settings: LodClipboxSettings,
    bounds: Box3i,
}

impl Forest {
    fn splits(&self, node: MeshBlockLocation) -> Result<bool, CoordinatorError> {
        if node.lod_index == 0 {
            return Ok(false);
        }
        let mesh_size = self.settings.mesh_block_size;
        let stride = i64::from(lod_block_stride(mesh_size, node.lod_index)?);
        // Work relative to the node origin so distant roots keep voxel precision.
        let relative = |axis: usize| {
            (i64::from(self.viewer[axis]) - i64::from(node.position_in_blocks[axis]) * stride)
                as f32
                / mesh_size as f32
        };
        Ok(LodOctree::is_below_split_distance(
            Vector3i::zero(),
            u32::from(node.lod_index),
            Vector3f::new(relative(0), relative(1), relative(2)),
            self.settings.lod0_distance_voxels as f32 / mesh_size as f32,
        ))
    }

    fn same_branch(&self, next: &Self, node: MeshBlockLocation) -> Result<bool, CoordinatorError> {
        let split = self.splits(node)?;
        if split != next.splits(node)? {
            return Ok(false);
        }
        // Children of a level-one branch are necessarily leaves.
        if split && node.lod_index > 1 {
            for child in checked_children(node)? {
                if !self.same_branch(next, child)? {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    fn walk(
        &self,
        node: MeshBlockLocation,
        visit: &mut impl FnMut(MeshBlockLocation, bool, Box3i) -> Result<(), CoordinatorError>,
    ) -> Result<(), CoordinatorError> {
        let split = self.splits(node)?;
        let mesh_size = self.settings.mesh_block_size;
        let halo = clipped_meshing_data_box_for_sizes(
            node,
            self.settings.data_block_size,
            mesh_size,
            1,
            self.bounds,
        )?;
        visit(node, split, halo)?;
        if split {
            for child in checked_children(node)? {
                self.walk(child, visit)?;
            }
        }
        Ok(())
    }
}

/// Equal root boxes and split decisions imply the same mesh and data
/// demand, including every halo. Evaluate against the same distance test
/// as a fresh walk so threshold crossings are never approximated.
pub(super) fn same_layout(
    previous: &ClipboxViewerUpdate,
    viewer: &ClipboxViewerUpdate,
    distance: i32,
    settings: LodClipboxSettings,
    bounds: Box3i,
) -> Result<bool, CoordinatorError> {
    if previous.demand != viewer.demand {
        return Ok(false);
    }
    let lod = settings.lod_count - 1;
    let stride = lod_block_stride(settings.mesh_block_size, lod)?;
    let limit = bounds_in_lod_blocks(bounds, settings.mesh_block_size, lod)?;
    let roots = root_box(previous.position_voxels, distance, stride, limit)?;
    if roots != root_box(viewer.position_voxels, distance, stride, limit)? {
        return Ok(false);
    }
    let old = Forest {
        viewer: previous.position_voxels,
        settings,
        bounds,
    };
    let next = Forest {
        viewer: viewer.position_voxels,
        settings,
        bounds,
    };
    for pos in roots.iter_cells_zxy() {
        if !old.same_branch(&next, MeshBlockLocation::new(pos, lod))? {
            return Ok(false);
        }
    }
    Ok(true)
}

pub(super) fn checked_roots(
    position: Vector3i,
    distance: i32,
    settings: LodClipboxSettings,
    bounds: Box3i,
) -> Result<Box3i, CoordinatorError> {
    let lod = settings.lod_count - 1;
    let roots = root_box(
        position,
        distance,
        lod_block_stride(settings.mesh_block_size, lod)?,
        bounds_in_lod_blocks(bounds, settings.mesh_block_size, lod)?,
    )?;
    let forest = Forest {
        viewer: position,
        settings,
        bounds,
    };

    // A conservative bound on distinct data blocks without counting shared
    // neighbors once per mesh. Traverse again only after both budgets fit.
    let mut nodes = 0;
    let mut halos = [Box3i::default(); MAX_LOD];
    for pos in roots.iter_cells_zxy() {
        forest.walk(MeshBlockLocation::new(pos, lod), &mut |node, _, halo| {
            nodes += 1;
            if nodes > MAX_NODES {
                return Err(CoordinatorError::OctreeDemandTooLarge);
            }
            let area = &mut halos[usize::from(node.lod_index)];
            *area = if area.is_empty() {
                halo
            } else {
                Box3i::get_bounding_box(*area, halo)
            };
            Ok(())
        })?;
    }
    let mut remaining = MAX_DATA_BLOCKS;
    for area in halos {
        remaining = remaining
            .checked_sub(volume(area)?)
            .ok_or(CoordinatorError::OctreeDemandTooLarge)?;
    }

    Ok(roots)
}

pub(super) fn record_demand(
    viewer: &ClipboxViewerUpdate,
    distance: i32,
    settings: LodClipboxSettings,
    bounds: Box3i,
    accumulator: &mut TransitionAccumulator,
) -> Result<(), CoordinatorError> {
    let lod = settings.lod_count - 1;
    let roots = checked_roots(viewer.position_voxels, distance, settings, bounds)?;
    let forest = Forest {
        viewer: viewer.position_voxels,
        settings,
        bounds,
    };
    let demand = viewer.demand;
    for pos in roots.iter_cells_zxy() {
        forest.walk(
            MeshBlockLocation::new(pos, lod),
            &mut |node, split, halo| {
                for data in halo.iter_cells_zxy() {
                    let key = demand_key_at(ResidentBlockKind::Data, node.lod_index, data);
                    // One viewer contributes at most once to each overlapping halo.
                    accumulator.counts.entry(key).or_default().enters.resident = 1;
                }
                if demand.any() {
                    let key = demand_key_at(
                        ResidentBlockKind::Mesh,
                        node.lod_index,
                        node.position_in_blocks,
                    );
                    accumulator.counts.entry(key).or_default().enters = DemandCounts {
                        resident: 1,
                        visuals: u32::from(demand.visuals),
                        collisions: u32::from(demand.collisions),
                        visual_splits: u32::from(split && demand.visuals),
                        collision_splits: u32::from(split && demand.collisions),
                    };
                }
                Ok(())
            },
        )?;
    }
    Ok(())
}
