//! Mesh-grid changes reuse the existing storage, dirty journal and workers.
//! A new grid never reuses a mesh revision, even at the same block address.
use super::*;

impl VoxelTerrainCore {
    /// Check bounds and storage compatibility before a host retires instances.
    pub fn validate_mesh_block_size(&self, size: i32) -> Result<(), VoxelTerrainRuntimeError> {
        if self.shutdown_epoch.is_some() || self.shut_down {
            return Err(VoxelTerrainRuntimeError::ShutdownRetryPending);
        }
        mesh_to_data_factor(self.data_block_size(), size)?;
        if let Some(runtime) = &self.variable_lod {
            let settings = LodClipboxSettings {
                mesh_block_size: size,
                ..runtime.settings
            };
            settings.validate_for_bounds(self.data_block_size(), self.data.bounds())?;
            // Verify the settings before retiring any live ownership.
            ClipboxCoordinator::new(settings, self.data.bounds())?;
            self.validate_live_forest(settings, runtime.coordinator.octree_view_distance())?;
        }
        Ok(())
    }

    /// Retire the old meshes, keeping loaded voxels and in-flight saves.
    /// The next viewer tick requests meshes on the new grid. In-flight mesh
    /// responses are fenced by the terrain's monotonic revision allocator.
    pub fn try_set_mesh_block_size(&mut self, size: i32) -> Result<(), VoxelTerrainRuntimeError> {
        if size == self.mesh_block_size {
            return Ok(());
        }
        self.validate_mesh_block_size(size)?;
        if self.variable_lod.is_some() {
            let plan = self.mesh_reset_plan()?;
            self.commit_variable_plan(plan)?;
        } else {
            self.retire_fixed_mesh_grid()?;
        }
        if let Some(runtime) = &mut self.variable_lod {
            debug_assert!(runtime.coverage_holds.is_empty());
            let mut settings = runtime.settings;
            settings.mesh_block_size = size;
            runtime.coordinator.reconfigure(settings)?;
            runtime.settings = settings;
        }
        debug_assert!(self.mesh_maps.iter().all(HashMap::is_empty));
        // Every mesh left with its entry, on this side of the change too.
        debug_assert_eq!(self.stats.resident_mesh_bytes, 0);
        self.mesh_block_size = size;
        // A paused terrain may have committed uploads in its outbox. Only
        // storage events and exits can cross the grid boundary.
        self.event_outbox.retain(|event| {
            matches!(
                event,
                VoxelTerrainEvent::DataBlockLoaded(_)
                    | VoxelTerrainEvent::DataBlockUnloaded(_)
                    | VoxelTerrainEvent::MeshBlockExited(_)
            )
        });
        Ok(())
    }

    fn retire_fixed_mesh_grid(&mut self) -> Result<(), VoxelTerrainRuntimeError> {
        // Reserve before mutating a single entry. Data demand is left exactly
        // as published, including the old halo, until the next viewer diff.
        let mut exits = Vec::new();
        exits
            .try_reserve_exact(self.mesh_maps[0].len())
            .map_err(|_| VoxelTerrainRuntimeError::CompletionDrainCapacityFailed)?;
        exits.extend(self.mesh_maps[0].iter().filter_map(|(&pos, entry)| {
            entry
                .accepted_upload
                .is_some()
                .then_some(MeshBlockLocation::new(pos, 0))
        }));
        exits.sort_unstable_by_key(|location| canonical_mesh_location_key(*location));
        self.event_outbox
            .try_reserve(exits.len())
            .map_err(|_| VoxelTerrainRuntimeError::CompletionDrainCapacityFailed)?;
        self.event_outbox
            .extend(exits.into_iter().map(VoxelTerrainEvent::MeshBlockExited));
        // The entries leave the map without a publication, so the count is
        // moved here: each takes the capacity of the mesh it holds with it.
        for (_, entry) in self.mesh_maps[0].drain() {
            move_resident_mesh_bytes(
                &mut self.stats.resident_mesh_bytes,
                accepted_mesh_bytes(Some(&entry)),
                0,
            );
            entry.cancel_physical_request_if_superseded_by(None);
        }
        self.blocks_pending_update[0].clear();
        for viewer in &mut self.paired_viewers {
            viewer.state.mesh_box = Box3i::default();
            viewer.prev_state.mesh_box = Box3i::default();
        }
        Ok(())
    }
}

/// A node in a published legacy streaming tree. State values match the Godot
/// debug API: 0 missing, 1 awaiting current mesh, 2 up to date.
pub struct OctreeDebugNode {
    pub state: u8,
    pub children: Option<Box<[OctreeDebugNode; 8]>>,
}

impl VoxelTerrainCore {
    /// Select the legacy single-viewer planner. Passing None restores
    /// multi-viewer clipboxes. Retain the current frontier until the next tick.
    pub fn try_set_octree_view_distance(
        &mut self,
        distance: Option<i32>,
    ) -> Result<(), CoordinatorError> {
        let distance = distance.map(|radius| radius.max(0).min(self.max_view_distance_voxels));
        if let Some(runtime) = &self.variable_lod {
            if runtime.coordinator.octree_view_distance() == distance {
                return Ok(());
            }
            self.validate_live_forest(runtime.settings, distance)?;
        }
        if let Some(runtime) = &mut self.variable_lod {
            runtime.coordinator.set_octree_view_distance(distance);
        }
        Ok(())
    }

    /// Set the greatest view distance in voxels. The octree distance is
    /// clamped to it when it is set, so it is clamped again here: a lower
    /// maximum takes effect without another request.
    pub fn set_max_view_distance_voxels(&mut self, distance: i32) {
        self.max_view_distance_voxels = distance.max(0);
        if let Some(runtime) = &mut self.variable_lod {
            let distance = runtime
                .coordinator
                .octree_view_distance()
                .map(|radius| radius.min(self.max_view_distance_voxels));
            runtime.coordinator.set_octree_view_distance(distance);
        }
    }

    /// Whether a forest of `radius` fits the node and block budgets around
    /// every paired viewer. With none, the one at the origin stands for the
    /// viewers to come: otherwise an oversized distance would be committed
    /// and fail every tick once a viewer arrives.
    pub(super) fn validate_live_forest(
        &self,
        settings: LodClipboxSettings,
        distance: Option<i32>,
    ) -> Result<(), CoordinatorError> {
        let (Some(runtime), Some(radius)) = (&self.variable_lod, distance) else {
            return Ok(());
        };
        if self.paired_viewers.is_empty() {
            runtime
                .coordinator
                .validate_forest(Vector3i::zero(), settings, radius)
        } else {
            self.paired_viewers.iter().try_for_each(|viewer| {
                runtime.coordinator.validate_forest(
                    viewer.state.local_position_voxels,
                    settings,
                    radius,
                )
            })
        }
    }

    pub fn uses_octrees(&self) -> bool {
        self.variable_lod
            .as_ref()
            .is_some_and(|runtime| runtime.coordinator.octree_view_distance().is_some())
    }

    pub fn mesh_node_count(&self) -> usize {
        if let Some(runtime) = self.variable_lod.as_ref().filter(|_| self.uses_octrees()) {
            runtime.coordinator.octree_mesh_locations().count()
        } else {
            self.mesh_maps.iter().map(HashMap::len).sum()
        }
    }

    pub fn data_block_count(&self) -> usize {
        self.data.block_count()
    }

    pub fn debug_octrees(&self) -> Vec<(Vector3i, OctreeDebugNode)> {
        let Some(runtime) = self.variable_lod.as_ref().filter(|_| self.uses_octrees()) else {
            return Vec::new();
        };
        let coordinator = &runtime.coordinator;
        let root_lod = self.lod_count - 1;
        coordinator
            .octree_mesh_locations()
            .filter(|root| root.lod_index == root_lod)
            .map(|root| {
                (
                    root.position_in_blocks,
                    self.debug_octree_node(coordinator, root),
                )
            })
            .collect()
    }

    fn debug_octree_node(
        &self,
        coordinator: &ClipboxCoordinator,
        location: MeshBlockLocation,
    ) -> OctreeDebugNode {
        let lod = location.lod_index;
        let position = location.position_in_blocks;
        let state = match self.mesh_maps[usize::from(lod)].get(&position) {
            None => 0,
            Some(entry)
                if entry.is_loaded && entry.applied_revision == entry.requested_revision =>
            {
                2
            }
            Some(_) => 1,
        };
        let demand = coordinator.mesh_demand(location);
        let children =
            (lod > 0 && (demand.visual_splits > 0 || demand.collision_splits > 0)).then(|| {
                Box::new(std::array::from_fn(|i| {
                    let i = i as i32;
                    let child = position * 2 + Vector3i::new(i & 1, (i >> 1) & 1, (i >> 2) & 1);
                    self.debug_octree_node(coordinator, MeshBlockLocation::new(child, lod - 1))
                }))
            });
        OctreeDebugNode { state, children }
    }
}
