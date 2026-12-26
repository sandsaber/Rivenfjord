//! Tracks modified instance layers and restores them as authoritative snapshots.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use crate::math::{Basis3f, Quaternionf, Transform3f, Vector3f, Vector3i};
use crate::streams::instance_data::{InstanceBlockData, InstanceData, LayerData};
use crate::streams::{StreamResult, VoxelStream, VoxelStreamError};

use super::{BlockInstanceData, InstanceBlock};

/// Persistence and scatter use the storage grid even when one render block
/// contains eight data blocks. Changing the render size never changes a key.
pub const DATA_BLOCK_SIZE: i32 = 1 << crate::constants::voxel_constants::DEFAULT_BLOCK_SIZE_PO2;

pub fn mesh_position(data: Vector3i, mesh_size: i32) -> Vector3i {
    if mesh_size == DATA_BLOCK_SIZE {
        data
    } else {
        debug_assert_eq!(mesh_size, DATA_BLOCK_SIZE * 2);
        data >> 1
    }
}

pub fn data_blocks(mesh: Vector3i, mesh_size: i32) -> impl Iterator<Item = Vector3i> {
    let split = mesh_size != DATA_BLOCK_SIZE;
    debug_assert!(!split || mesh_size == DATA_BLOCK_SIZE * 2);
    let first = if split { mesh * 2 } else { mesh };
    (0..if split { 8 } else { 1 })
        .map(move |octant| first + Vector3i::new(octant & 1, (octant >> 1) & 1, octant >> 2))
}

type BlockKey = (i32, i32, i32, u8);

fn key(position: Vector3i, lod: u8) -> BlockKey {
    (position.x, position.y, position.z, lod)
}

/// Residency and writeback state for one instancer. An explicit empty layer
/// suppresses procedural spawning just like a layer with saved transforms.
#[derive(Default)]
pub struct InstancePersistence {
    blocky_tops: bool,
    stream: Option<Arc<dyn VoxelStream>>,
    frozen: HashMap<BlockKey, HashSet<u16>>,
    pending: BTreeMap<BlockKey, InstanceBlockData>,
}

impl InstancePersistence {
    /// Blocky top faces are owned by the solid cell below. Smooth SDF
    /// crossings on a boundary belong to the positive half instead.
    pub fn set_blocky_tops(&mut self, enabled: bool) {
        self.blocky_tops = enabled;
    }

    /// A scene moved outside its render block stays with its owner.
    pub fn data_position(
        &self,
        mesh: Vector3i,
        mesh_size: i32,
        lod: u8,
        point: Vector3f,
    ) -> Vector3i {
        if mesh_size == DATA_BLOCK_SIZE {
            return mesh;
        }
        debug_assert_eq!(mesh_size, DATA_BLOCK_SIZE * 2);
        let first = mesh * 2;
        let size = DATA_BLOCK_SIZE as f32 * 2.0_f32.powi(i32::from(lod));
        let mid_y = (first.y + 1) as f32 * size;
        first
            + Vector3i::new(
                i32::from(point.x >= (first.x + 1) as f32 * size),
                i32::from(point.y > mid_y || (!self.blocky_tops && point.y == mid_y)),
                i32::from(point.z >= (first.z + 1) as f32 * size),
            )
    }

    /// Change backing streams after unloading the old blocks and flushing
    /// their dirty snapshots. Retain the old stream if a write needs retrying.
    pub fn set_stream(&mut self, stream: Option<Arc<dyn VoxelStream>>) -> StreamResult<()> {
        if let Some(error) = self.flush().1.into_iter().next() {
            return Err(error);
        }
        self.stream = stream.filter(|stream| stream.supports_instance_blocks());
        Ok(())
    }

    pub fn is_enabled(&self) -> bool {
        self.stream.is_some()
    }

    pub fn frozen_layers(&self, position: Vector3i, lod: u8) -> Option<&HashSet<u16>> {
        self.frozen.get(&key(position, lod))
    }

    /// Freeze only the edited data block within its resident mesh, keeping
    /// supported instances. A previously solid block has no scatter to
    /// preserve: an explicit empty layer keeps its new floor bare. A block
    /// whose mesh is still loading may already have saved transforms.
    pub fn edit_surface(
        &mut self,
        position: Vector3i,
        mesh_size: i32,
        ids: &[Option<u16>],
        resident: Option<&mut InstanceBlock>,
        has_surface: bool,
        mut grounded: impl FnMut(&BlockInstanceData) -> bool,
    ) -> StreamResult<Vec<BlockInstanceData>> {
        if !self.is_enabled() {
            return Ok(Vec::new());
        }
        let is_resident = resident.is_some();
        let mut saved = Vec::new();
        let instances = if let Some(block) = resident {
            &mut block.instances
        } else {
            if let Some(block) = self.load(position, 0)? {
                for layer in block.layers {
                    if let Some(index) = ids.iter().position(|id| *id == Some(layer.id)) {
                        saved.extend(restore_layer(
                            position,
                            0,
                            DATA_BLOCK_SIZE,
                            index as u32,
                            layer,
                        ));
                    }
                }
            }
            &mut saved
        };
        let mut removed = Vec::new();
        let mut survivors = vec![Vec::new(); ids.len()];
        let mut changed = vec![false; ids.len()];
        let mesh = mesh_position(position, mesh_size);
        instances.retain(|instance| {
            if is_resident && self.data_position(mesh, mesh_size, 0, instance.position) != position
            {
                return true;
            }
            let index = instance.item_index as usize;
            if ids.get(index).is_none_or(Option::is_none) {
                return true;
            }
            if grounded(instance) {
                survivors[index].push(*instance);
                true
            } else {
                changed[index] = true;
                if is_resident {
                    removed.push(*instance);
                }
                false
            }
        });
        for (index, id) in ids.iter().enumerate() {
            let Some(id) = id else { continue };
            let frozen = self
                .frozen_layers(position, 0)
                .is_some_and(|ids| ids.contains(id));
            if changed[index] || (!frozen && (has_surface || !survivors[index].is_empty())) {
                self.record_layer(position, 0, DATA_BLOCK_SIZE, *id, &survivors[index]);
            }
        }
        if !is_resident {
            self.frozen.remove(&key(position, 0));
        }
        Ok(removed)
    }

    /// Read saved layers and make them authoritative until this block unloads.
    /// An unsaved snapshot from a failed write already contains the newest
    /// state for its layers, so overlay it on the stream's copy.
    pub fn load(&mut self, position: Vector3i, lod: u8) -> StreamResult<Option<InstanceBlockData>> {
        let Some(stream) = &self.stream else {
            return Ok(None);
        };
        let mut block = stream.load_instance_block(position, lod)?;
        let key = key(position, lod);
        if let Some(pending) = self.pending.get(&key) {
            let block = block.get_or_insert_with(|| InstanceBlockData {
                position_range: pending.position_range,
                layers: Vec::new(),
            });
            for layer in &pending.layers {
                replace_layer(&mut block.layers, layer.clone());
            }
        }
        if let Some(block) = &block {
            self.frozen
                .insert(key, block.layers.iter().map(|layer| layer.id).collect());
        }
        Ok(block)
    }

    /// Reconcile instance edits in resident order. Use indices, since two roots
    /// can occupy the same position. Record only the final state of each
    /// changed persistent layer, including removal of its last instance.
    pub fn edit_instances(
        &mut self,
        resident: &mut InstanceBlock,
        mesh_size: i32,
        ids: &[Option<u16>],
        edits: &[(usize, Option<BlockInstanceData>)],
    ) -> Vec<BlockInstanceData> {
        let mesh = resident.position_in_blocks;
        let lod = resident.lod_index;
        let mut removed = Vec::new();
        let mut affected = BTreeMap::new();
        let mut edits = edits.iter().copied().peekable();
        let mut cursor = 0;
        resident.instances.retain_mut(|instance| {
            let index = cursor;
            cursor += 1;
            let Some((_, replacement)) = edits.next_if(|(at, _)| *at == index) else {
                return true;
            };
            let item_index = instance.item_index as usize;
            if let Some(Some(id)) = ids.get(item_index) {
                // Moving across an internal face changes two stream layers.
                let mut touch = |point| {
                    let p = self.data_position(mesh, mesh_size, lod, point);
                    affected.insert((item_index, p.x, p.y, p.z), *id);
                };
                touch(instance.position);
                if let Some(replacement) = replacement {
                    touch(replacement.position);
                }
            }
            if let Some(replacement) = replacement {
                *instance = replacement;
                true
            } else {
                removed.push(*instance);
                false
            }
        });
        for ((index, x, y, z), id) in affected {
            let data = Vector3i::new(x, y, z);
            let instances: Vec<_> = resident
                .instances
                .iter()
                .copied()
                .filter(|instance| {
                    instance.item_index as usize == index
                        && self.data_position(mesh, mesh_size, lod, instance.position) == data
                })
                .collect();
            self.record_layer(data, lod, DATA_BLOCK_SIZE, id, &instances);
        }
        removed
    }

    /// Write one edited data block from a layer spanning the entire mesh.
    pub fn record_data_layer(
        &mut self,
        data: Vector3i,
        lod: u8,
        mesh_size: i32,
        id: u16,
        instances: &[BlockInstanceData],
    ) {
        if mesh_size == DATA_BLOCK_SIZE {
            self.record_layer(data, lod, DATA_BLOCK_SIZE, id, instances);
            return;
        }
        let mesh = mesh_position(data, mesh_size);
        let local: Vec<_> = instances
            .iter()
            .copied()
            .filter(|instance| self.data_position(mesh, mesh_size, lod, instance.position) == data)
            .collect();
        self.record_layer(data, lod, DATA_BLOCK_SIZE, id, &local);
    }

    /// Record the current transforms of a modified layer. Unchanged layers
    /// stay procedural and require no memory or stream writes.
    pub fn record_layer(
        &mut self,
        position: Vector3i,
        lod: u8,
        block_size: i32,
        id: u16,
        instances: &[BlockInstanceData],
    ) {
        if !self.is_enabled() {
            return;
        }
        let size = block_size as f32 * (1u32 << lod) as f32;
        let origin = block_origin(position, size);
        let mut layer = LayerData {
            id,
            instances: Vec::with_capacity(instances.len()),
            ..LayerData::default()
        };
        for instance in instances {
            let [x, y, z, w] = instance.rotation;
            let basis = Basis3f::from_quaternion(Quaternionf::new(x, y, z, w));
            let scale = instance.scale;
            if layer.instances.is_empty() {
                layer.scale_min = scale;
                layer.scale_max = scale;
            } else {
                layer.scale_min = layer.scale_min.min(scale);
                layer.scale_max = layer.scale_max.max(scale);
            }
            layer.instances.push(InstanceData {
                transform: Transform3f::new(basis.scaled(scale), instance.position - origin),
            });
        }
        let key = key(position, lod);
        self.frozen.entry(key).or_default().insert(id);
        let block = self
            .pending
            .entry(key)
            .or_insert_with(|| InstanceBlockData {
                position_range: size,
                layers: Vec::new(),
            });
        replace_layer(&mut block.layers, layer);
    }

    /// Attempt all data blocks even if one write fails. Failed writes stay
    /// pending, but no octant may keep stale residency after mesh eviction.
    pub fn unload_mesh(&mut self, mesh: Vector3i, lod: u8, mesh_size: i32) -> StreamResult<()> {
        if !self.is_enabled() {
            return Ok(());
        }
        let mut result = Ok(());
        for data in data_blocks(mesh, mesh_size) {
            result = result.and(self.unload(data, lod));
        }
        result
    }

    pub fn unload(&mut self, position: Vector3i, lod: u8) -> StreamResult<()> {
        self.frozen.remove(&key(position, lod));
        self.save(position, lod)
    }

    /// Return the number of attempted blocks and any errors. A failed
    /// snapshot remains pending for the next flush, even after unloading.
    pub fn flush(&mut self) -> (usize, Vec<VoxelStreamError>) {
        let count = self.pending.len();
        let keys: Vec<_> = self.pending.keys().copied().collect();
        let errors = keys
            .into_iter()
            .filter_map(|(x, y, z, lod)| self.save(Vector3i::new(x, y, z), lod).err())
            .collect();
        (count, errors)
    }

    fn save(&mut self, position: Vector3i, lod: u8) -> StreamResult<()> {
        let key = key(position, lod);
        if let Some((stream, block)) = self.stream.as_ref().zip(self.pending.get(&key)) {
            stream.update_instance_block(position, lod, block.clone())?;
            self.pending.remove(&key);
        }
        Ok(())
    }
}

/// Reconstruct the instancer's scatter data after looking up a persisted
/// layer's stable library ID in the current library.
pub fn restore_layer(
    position: Vector3i,
    lod: u8,
    block_size: i32,
    item_index: u32,
    layer: LayerData,
) -> impl Iterator<Item = BlockInstanceData> {
    let size = block_size as f32 * (1u32 << lod) as f32;
    let origin = block_origin(position, size);
    layer.instances.into_iter().map(move |instance| {
        let mut transform = instance.transform;
        transform.origin += origin;
        unpack_transform(transform, item_index)
    })
}

/// The scatter representation stores one signed scale and one rotation.
/// Reject skew and nonuniform scales instead of silently changing a scene.
pub fn scene_instance(transform: Transform3f, item_index: u32) -> Option<BlockInstanceData> {
    let finite = |v: Vector3f| v.x.is_finite() && v.y.is_finite() && v.z.is_finite();
    if !finite(transform.origin) || !transform.basis.rows.into_iter().all(finite) {
        return None;
    }
    let instance = unpack_transform(transform, item_index);
    let [x, y, z, w] = instance.rotation;
    let basis = Basis3f::from_quaternion(Quaternionf::new(x, y, z, w)).scaled(instance.scale);
    let tolerance = 1e-5 * instance.scale.abs();
    for (input, output) in transform.basis.rows.into_iter().zip(basis.rows) {
        let delta = input - output;
        if !finite(delta) || delta.x.abs().max(delta.y.abs()).max(delta.z.abs()) > tolerance {
            return None;
        }
    }
    Some(instance)
}

fn unpack_transform(transform: Transform3f, item_index: u32) -> BlockInstanceData {
    let basis = transform.basis;
    let axis = basis.get_column(1);
    let magnitude =
        (f64::from(axis.x).powi(2) + f64::from(axis.y).powi(2) + f64::from(axis.z).powi(2)).sqrt();
    let (rotation, scale) = if magnitude == 0.0 {
        (Quaternionf::IDENTITY, 0.0)
    } else {
        // Normalize first so the determinant is stable even for tiny
        // or very large signed scales.
        let normalized = Basis3f {
            rows: basis.rows.map(|row| {
                Vector3f::new(
                    (f64::from(row.x) / magnitude) as f32,
                    (f64::from(row.y) / magnitude) as f32,
                    (f64::from(row.z) / magnitude) as f32,
                )
            }),
        };
        let sign = normalized.determinant().signum();
        (
            normalized.scaled(sign).get_rotation_quaternion(),
            magnitude as f32 * sign,
        )
    };
    BlockInstanceData {
        position: transform.origin,
        rotation: [rotation.x, rotation.y, rotation.z, rotation.w],
        scale,
        item_index,
    }
}

fn block_origin(position: Vector3i, size: f32) -> Vector3f {
    Vector3f::new(position.x as f32, position.y as f32, position.z as f32) * size
}

fn replace_layer(layers: &mut Vec<LayerData>, replacement: LayerData) {
    if let Some(layer) = layers.iter_mut().find(|layer| layer.id == replacement.id) {
        *layer = replacement;
    } else {
        layers.push(replacement);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use crate::streams::MemoryStream;

    use super::*;

    #[test]
    fn mesh_octants_keep_signed_coordinates_and_exact_upper_half_boundaries() {
        let persistence = InstancePersistence::default();
        let mesh = Vector3i::new(-2, -1, 3);
        assert_eq!(data_blocks(mesh, 16).collect::<Vec<_>>(), [mesh]);
        let blocks: HashSet<_> = data_blocks(mesh, 32).collect();
        assert_eq!(blocks.len(), 8);
        for data in blocks {
            assert_eq!(mesh_position(data, 32), mesh);
            assert_eq!(mesh_position(data, 16), data);
            for lod in [0, 2] {
                let origin = block_origin(data, (16 << lod) as f32);
                assert_eq!(persistence.data_position(mesh, 32, lod, origin), data);
                let top = origin + Vector3f::splat((16 << lod) as f32 - 0.125);
                assert_eq!(persistence.data_position(mesh, 32, lod, top), data);
            }
        }
    }

    fn tree(position: Vector3f) -> BlockInstanceData {
        BlockInstanceData {
            position,
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: 1.0,
            item_index: 0,
        }
    }

    #[test]
    fn blocky_tops_save_and_edit_in_the_ground_octant_only() {
        let stream = Arc::new(MemoryStream::new());
        let mut persistence = InstancePersistence::default();
        persistence.set_stream(Some(stream.clone())).unwrap();
        let mesh = Vector3i::new(-1, -1, 0);
        let ground = Vector3i::new(-1, -2, 1);
        let air = Vector3i::new(-1, -1, 1);
        let top = tree(Vector3f::new(-15.5, -16.0, 16.5));
        let tall = tree(Vector3f::new(-15.5, -15.0, 16.5));
        assert_eq!(persistence.data_position(mesh, 32, 0, top.position), air);
        persistence.set_blocky_tops(true);
        assert_eq!(persistence.data_position(mesh, 32, 0, top.position), ground);
        let mut resident = InstanceBlock::new(mesh, 0, vec![top, tall]);
        let ids = [Some(43)];
        persistence.record_data_layer(ground, 0, 32, 43, &resident.instances);
        assert_eq!(persistence.flush(), (1, vec![]));
        let saved = stream.load_instance_block(ground, 0).unwrap().unwrap();
        assert_eq!(saved.layers[0].instances.len(), 1);
        assert_eq!(saved.layers[0].instances[0].transform.origin.y, 16.0);
        assert!(persistence
            .edit_surface(air, 32, &ids, Some(&mut resident), true, |i| *i == tall)
            .unwrap()
            .is_empty());
        assert_eq!(persistence.flush(), (1, vec![]));
        assert_eq!(
            persistence.edit_instances(&mut resident, 32, &ids, &[(0, None)]),
            [top]
        );
        assert_eq!(persistence.flush(), (1, vec![]));
        assert!(stream
            .load_instance_block(ground, 0)
            .unwrap()
            .unwrap()
            .layers[0]
            .instances
            .is_empty());
        assert_eq!(
            stream.load_instance_block(air, 0).unwrap().unwrap().layers[0]
                .instances
                .len(),
            1
        );
    }

    #[test]
    fn a_move_across_a_mesh_midplane_updates_only_the_two_storage_blocks() {
        let stream = Arc::new(MemoryStream::new());
        let mut persistence = InstancePersistence::default();
        persistence.set_stream(Some(stream.clone())).unwrap();
        let mesh = Vector3i::new(-1, -1, 0);
        let source = Vector3i::new(-2, -1, 0);
        let destination = Vector3i::new(-1, -1, 0);
        let original = tree(Vector3f::new(-17.0, -0.5, 1.0));
        let moved = tree(Vector3f::new(-16.0, -0.5, 1.0));
        let neighbor = tree(Vector3f::new(-8.0, -0.5, 1.0));
        let other = tree(Vector3f::new(-17.0, -0.5, 20.0));
        let mut block = InstanceBlock::new(mesh, 0, vec![original, neighbor, other]);
        persistence.edit_instances(&mut block, 32, &[Some(43)], &[(0, Some(moved))]);
        assert_eq!(persistence.flush(), (2, vec![]));
        persistence.unload_mesh(mesh, 0, 32).unwrap();
        for data in data_blocks(mesh, 32) {
            assert!(persistence.frozen_layers(data, 0).is_none());
            let saved = stream.load_instance_block(data, 0).unwrap();
            if data == source {
                assert!(saved.unwrap().layers[0].instances.is_empty());
            } else if data == destination {
                let saved = saved.unwrap();
                assert_eq!(saved.position_range, 16.0);
                assert_eq!(
                    saved.layers[0].instances[0].transform.origin,
                    Vector3f::new(0.0, 15.5, 1.0)
                );
                assert_eq!(
                    restore_layer(data, 0, 16, 0, saved.layers[0].clone()).collect::<Vec<_>>(),
                    [moved, neighbor]
                );
            } else {
                assert!(saved.is_none());
            }
        }
    }

    #[test]
    fn an_edit_in_one_octant_does_not_remove_or_freeze_the_other_seven() {
        let stream = Arc::new(MemoryStream::new());
        let mut persistence = InstancePersistence::default();
        persistence.set_stream(Some(stream.clone())).unwrap();
        let mesh = Vector3i::new(1, -1, 0);
        let edited = Vector3i::new(3, -1, 1);
        let instances: Vec<_> = data_blocks(mesh, 32)
            .map(|p| tree(block_origin(p, 16.0) + Vector3f::splat(1.0)))
            .collect();
        let mut block = InstanceBlock::new(mesh, 0, instances.clone());
        let removed = persistence
            .edit_surface(edited, 32, &[Some(43)], Some(&mut block), true, |_| false)
            .unwrap();
        assert_eq!(removed, [tree(Vector3f::new(49.0, -15.0, 17.0))]);
        assert_eq!(block.instances.len(), 7);
        assert_eq!(persistence.flush(), (1, vec![]));
        for data in data_blocks(mesh, 32) {
            assert_eq!(persistence.frozen_layers(data, 0).is_some(), data == edited);
        }
        let other = Vector3i::new(2, -2, 0);
        persistence.record_data_layer(other, 0, 32, 43, &block.instances);
        persistence.unload_mesh(mesh, 0, 32).unwrap();
        let saved = persistence.load(other, 0).unwrap().unwrap();
        assert_eq!(saved.layers[0].instances.len(), 1);
        assert_eq!(
            saved.layers[0].instances[0].transform.origin,
            Vector3f::splat(1.0)
        );
        assert!(persistence.load(edited, 0).unwrap().unwrap().layers[0]
            .instances
            .is_empty());
    }

    #[test]
    fn scene_transform_requires_a_representable_basis_and_finite_position() {
        let origin = Vector3f::new(-8.5, 0.125, 4.0);
        let turn = Basis3f::from_axes(
            Vector3f::new(0.0, 0.0, -1.0),
            Vector3f::new(0.0, 1.0, 0.0),
            Vector3f::new(1.0, 0.0, 0.0),
        );
        for scale in [0.0, -1.25, 1e-25, 1e25] {
            let transform = Transform3f::new(turn.scaled(scale), origin);
            let restored = scene_instance(transform, 5).unwrap();
            assert_eq!(restored.position, origin);
            assert_eq!(restored.item_index, 5);
            assert_eq!(restored.scale, scale);
        }
        let mut invalid = Transform3f::new(turn, origin);
        invalid.basis.rows[0].x = 0.1;
        assert!(scene_instance(invalid, 5).is_none());
        invalid.basis = turn;
        invalid.basis.rows[1].y = 0.5;
        assert!(scene_instance(invalid, 5).is_none());
        invalid.basis.rows[1].y = f32::NAN;
        assert!(scene_instance(invalid, 5).is_none());
        invalid.basis = turn;
        invalid.origin.z = f32::INFINITY;
        assert!(scene_instance(invalid, 5).is_none());
    }

    #[test]
    fn scene_edits_distinguish_coincident_roots_and_only_write_changed_layers() {
        let stream = Arc::new(MemoryStream::new());
        let mut persistence = InstancePersistence::default();
        persistence.set_stream(Some(stream.clone())).unwrap();
        let pos = Vector3i::new(-1, 0, 0);
        let root = BlockInstanceData {
            position: Vector3f::new(-8.0, 1.0, 2.0),
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: 1.0,
            item_index: 0,
        };
        let moved = BlockInstanceData {
            scale: -1.5,
            ..root
        };
        let other = BlockInstanceData {
            item_index: 1,
            ..root
        };
        let temporary = BlockInstanceData {
            item_index: 2,
            ..root
        };
        let mut block = InstanceBlock::new(pos, 0, vec![root, root, root, other, temporary]);
        let ids = [Some(43), Some(91), None];
        let removed = persistence.edit_instances(
            &mut block,
            16,
            &ids,
            &[(0, Some(moved)), (2, None), (4, None)],
        );
        assert_eq!(removed, [root, temporary]);
        assert_eq!(block.instances, [moved, root, other]);
        assert_eq!(persistence.flush(), (1, vec![]));
        let stored = stream.load_instance_block(pos, 0).unwrap().unwrap();
        assert_eq!(stored.layers.len(), 1);
        assert_eq!(stored.layers[0].id, 43);
        assert_eq!(
            restore_layer(pos, 0, 16, 0, stored.layers[0].clone()).collect::<Vec<_>>(),
            [moved, root]
        );
        persistence.edit_instances(&mut block, 16, &ids, &[(0, None), (1, None)]);
        persistence.unload(pos, 0).unwrap();
        let stored = stream.load_instance_block(pos, 0).unwrap().unwrap();
        assert!(stored.layers[0].instances.is_empty());
    }

    #[derive(Default)]
    struct RejectingStream {
        memory: MemoryStream,
        reject: AtomicBool,
    }

    impl VoxelStream for RejectingStream {
        fn supports_instance_blocks(&self) -> bool {
            true
        }

        fn load_instance_block(
            &self,
            position: Vector3i,
            lod: u8,
        ) -> StreamResult<Option<InstanceBlockData>> {
            self.memory.load_instance_block(position, lod)
        }

        fn update_instance_block(
            &self,
            position: Vector3i,
            lod: u8,
            data: InstanceBlockData,
        ) -> StreamResult<()> {
            if self.reject.load(Ordering::Relaxed) {
                return Err(VoxelStreamError::Io("test write rejected".into()));
            }
            self.memory.update_instance_block(position, lod, data)
        }
    }

    #[test]
    fn a_surface_edit_replaces_a_saved_layer_once_and_leaves_procedural_items_alone() {
        let stream = Arc::new(MemoryStream::new());
        let mut persistence = InstancePersistence::default();
        persistence.set_stream(Some(stream.clone())).unwrap();
        let pos = Vector3i::new(0, -1, 0);
        let tree = BlockInstanceData {
            position: Vector3f::new(8.0, -0.5, 8.0),
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: 1.0,
            item_index: 0,
        };
        let shrub = BlockInstanceData {
            item_index: 1,
            ..tree
        };
        let mut resident = InstanceBlock::new(pos, 0, vec![tree, shrub]);
        let ids = [Some(43), None];
        persistence.record_layer(pos, 0, 16, 43, &[tree]);
        assert_eq!(persistence.flush(), (1, vec![]));
        let removed = persistence
            .edit_surface(pos, 16, &ids, Some(&mut resident), true, |_| false)
            .unwrap();
        assert_eq!(removed, [tree]);
        assert_eq!(resident.instances, [shrub]);
        assert_eq!(persistence.flush(), (1, vec![]));
        let stored = stream.load_instance_block(pos, 0).unwrap().unwrap();
        assert_eq!(stored.layers.len(), 1);
        assert_eq!(stored.layers[0].id, 43);
        assert!(stored.layers[0].instances.is_empty());
        persistence
            .edit_surface(pos, 16, &ids, Some(&mut resident), true, |_| true)
            .unwrap();
        assert_eq!(persistence.flush(), (0, vec![]));
    }

    #[test]
    fn an_exposed_floor_stays_empty_even_when_the_mesh_was_never_loaded() {
        let mut persistence = InstancePersistence::default();
        persistence
            .set_stream(Some(Arc::new(MemoryStream::new())))
            .unwrap();
        let pos = Vector3i::new(0, -1, 0);
        persistence
            .edit_surface(pos, 16, &[Some(43)], None, true, |_| true)
            .unwrap();
        assert!(persistence.frozen_layers(pos, 0).is_none());
        assert_eq!(persistence.flush(), (1, vec![]));
        let block = persistence.load(pos, 0).unwrap().unwrap();
        assert!(block.layers[0].instances.is_empty());
        assert_eq!(
            persistence.frozen_layers(pos, 0),
            Some(&HashSet::from([43]))
        );
    }

    #[test]
    fn a_failed_unload_keeps_authoritative_layers_until_the_next_flush() {
        let stream = Arc::new(RejectingStream::default());
        let mut persistence = InstancePersistence::default();
        persistence.set_stream(Some(stream.clone())).unwrap();
        let block = Vector3i::new(-2, 0, 3);
        let rotation = [
            0.0,
            std::f32::consts::FRAC_1_SQRT_2,
            0.0,
            std::f32::consts::FRAC_1_SQRT_2,
        ];
        let instance = BlockInstanceData {
            position: Vector3f::new(-30.0, -0.5, 48.5),
            rotation,
            scale: -1.5,
            item_index: 2,
        };
        persistence.record_layer(block, 0, 16, 73, &[instance]);
        assert_eq!(persistence.flush(), (1, vec![]));
        stream.reject.store(true, Ordering::Relaxed);
        persistence.record_layer(block, 0, 16, 101, &[]);
        assert!(persistence.unload(block, 0).is_err());
        assert!(persistence.frozen_layers(block, 0).is_none());
        let from_stream = persistence.load(block, 0).unwrap().unwrap();
        assert_eq!(
            persistence.frozen_layers(block, 0),
            Some(&HashSet::from([73, 101]))
        );
        let [saved, removed] = from_stream.layers.as_slice() else {
            panic!("expected both the saved layer and the failed empty layer");
        };
        assert_eq!(removed.id, 101);
        assert!(removed.instances.is_empty());
        let restored = restore_layer(block, 0, 16, 4, saved.clone())
            .next()
            .unwrap();
        assert_eq!(restored.position, instance.position);
        assert!((restored.scale - instance.scale).abs() < 1e-6);
        assert!((restored.rotation[1].abs() - instance.rotation[1]).abs() < 1e-6);
        assert_eq!(restored.item_index, 4);
        stream.reject.store(false, Ordering::Relaxed);
        assert_eq!(persistence.flush(), (1, vec![]));
        assert_eq!(persistence.flush(), (0, vec![]));
        assert_eq!(
            stream.memory.load_instance_block(block, 0).unwrap(),
            Some(from_stream)
        );
    }
}
