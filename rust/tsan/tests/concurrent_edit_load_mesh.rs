//! ThreadSanitizer target for the `SharedVoxelData` worker bridge.
//!
//! Mirrors `voxel-core/tests/threaded_edit_load_mesh_stress.rs` but lives in
//! the `tsan` crate so it can be built with `-Zsanitizer=thread` without
//! pulling in `criterion` (whose `zerocopy` proc-macro dependency is
//! incompatible with the sanitizer runtime). Exercises the same path the
//! production terrain/mesh workers use: concurrent mesh-block tasks on a
//! shared `SharedVoxelData` plus two mutator threads performing region-locked
//! edits and block inserts. Every fourth task is one an edit asked for, and
//! its output must say so. A second test makes edits while a terrain streams
//! behind a budget of three meshes an update.
//!
//! Run with:
//! ```text
//! RUSTFLAGS="-Zsanitizer=thread -Cunsafe-allow-abi-mismatch=sanitizer" \
//!   cargo +nightly test -p tsan --test concurrent_edit_load_mesh -- --test-threads=1
//! ```

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier};
use std::thread;
use std::time::Duration;
use voxel_core::engine::MeshingDependency;
use voxel_core::generators::simple::Flat;
use voxel_core::math::{Box3i, Vector3i};
use voxel_core::meshers::{
    MeshBlockKey, MeshBlockLocation, MeshBlockTask, MeshBlockTaskParams, MesherInput, MesherOutput,
    TransvoxelMesher, VoxelMesher,
};
use voxel_core::storage::{
    ChannelId, SharedVoxelData, VoxelBuffer, VoxelData, VoxelDataBlock, VoxelFormat,
};
use voxel_core::streams::MemoryStream;
use voxel_core::tasks::{ScheduledTask, TaskLane, ThreadedTaskRunner};
use voxel_core::terrain::lod_clipbox::LodClipboxSettings;
use voxel_core::terrain::{MeshDemand, ViewerUpdate, VoxelTerrainCore, VoxelTerrainEvent};

const MESH_TASKS: usize = 96;
const EDIT_OPS: usize = 128;
const LOAD_OPS: usize = 64;

struct StressMesher {
    builds: Arc<AtomicUsize>,
}

impl VoxelMesher for StressMesher {
    fn build(&self, _output: &mut MesherOutput, input: &MesherInput<'_>) {
        assert!(input.voxels.size().x > 0);
        self.builds.fetch_add(1, Ordering::SeqCst);
        // A short sleep widens the window in which mesh tasks overlap on the
        // shared data, giving TSan more opportunity to observe cross-thread
        // access to the same blocks.
        thread::sleep(Duration::from_millis(1));
    }

    fn minimum_padding(&self) -> u32 {
        1
    }

    fn maximum_padding(&self) -> u32 {
        1
    }

    fn used_channels_mask(&self) -> u32 {
        1 << ChannelId::Type.index()
    }
}

#[test]
fn concurrent_edit_load_mesh_keeps_data_and_region_locks_consistent() {
    let mut voxel_data = VoxelData::new();
    voxel_data.set_bounds(Box3i::new(Vector3i::splat(-512), Vector3i::splat(2048)));
    voxel_data.set_streaming_enabled(false);
    voxel_data.set_full_load_completed(true);

    let data = Arc::new(SharedVoxelData::new(voxel_data));
    let builds = Arc::new(AtomicUsize::new(0));
    let mesher = Arc::new(StressMesher {
        builds: builds.clone(),
    });
    let meshing_dependency = MeshingDependency::new(mesher, None);
    let mut runner = ThreadedTaskRunner::new(6);
    let start = Arc::new(Barrier::new(3));
    let edit_successes = Arc::new(AtomicUsize::new(0));
    let load_successes = Arc::new(AtomicUsize::new(0));

    thread::scope(|scope| {
        let edit_data = data.clone();
        let edit_start = start.clone();
        let edit_successes = edit_successes.clone();
        scope.spawn(move || {
            edit_start.wait();
            for i in 0..EDIT_OPS {
                let pos = Vector3i::new((i % 32) as i32 - 16, 1, (i / 32) as i32 - 2);
                if edit_data
                    .try_edit_voxel_checked(i as u64, pos, ChannelId::Type.index())
                    .unwrap_or(false)
                {
                    edit_successes.fetch_add(1, Ordering::SeqCst);
                }
                thread::yield_now();
            }
        });

        let load_data = data.clone();
        let load_start = start.clone();
        let load_successes = load_successes.clone();
        scope.spawn(move || {
            load_start.wait();
            let block_size = load_data.block_size() as i32;
            for i in 0..LOAD_OPS {
                let block_pos = Vector3i::new(64 + i as i32, 0, 8);
                let mut voxels = VoxelBuffer::with_size(Vector3i::splat(block_size));
                VoxelFormat::new().configure_buffer(&mut voxels);
                voxels.fill((i % 255) as u64, ChannelId::Type.index());

                if load_data
                    .try_set_block(block_pos, VoxelDataBlock::with_voxels(voxels, 0))
                    .unwrap()
                {
                    load_successes.fetch_add(1, Ordering::SeqCst);
                }
                thread::yield_now();
            }
        });

        start.wait();

        let tasks = (0..MESH_TASKS).map(|i| {
            let pos = Vector3i::new((i % 8) as i32 - 4, 0, (i / 8) as i32 - 6);
            ScheduledTask::new(
                Box::new(
                    MeshBlockTask::new(MeshBlockTaskParams {
                        key: MeshBlockKey {
                            location: MeshBlockLocation::new(pos, 0),
                            revision: 0,
                        },
                        data: data.clone(),
                        meshing_dependency: meshing_dependency.clone(),
                        collision_hint: false,
                        lod_hint: false,
                        mesh_arrays_pool: None,
                    })
                    // Every fourth block is one an edit asked a mesh for.
                    .with_edited((pos.x + 4) % 4 == 0),
                ),
                TaskLane::Parallel,
            )
        });
        runner.enqueue_many(tasks);
        runner.wait_for_all_tasks();
    });

    let mut completed = std::collections::VecDeque::new();
    runner.try_drain_completed_into(&mut completed).unwrap();
    let mut mesh_outputs = 0;
    let mut edited_outputs = 0;
    for task in &mut completed {
        let Some(task) = task.task_any_mut().downcast_mut::<MeshBlockTask>() else {
            continue;
        };
        let output = task.take_output().expect("mesh task should expose output");
        assert!(!output.dropped());
        let pos = output.upload().key().location.position_in_blocks;
        assert_eq!(output.upload().edited(), (pos.x + 4) % 4 == 0);
        edited_outputs += usize::from(output.upload().edited());
        mesh_outputs += 1;
    }

    assert_eq!(mesh_outputs, MESH_TASKS);
    assert_eq!(edited_outputs, MESH_TASKS / 4);
    assert_eq!(builds.load(Ordering::SeqCst), MESH_TASKS);
    assert_eq!(edit_successes.load(Ordering::SeqCst), EDIT_OPS);
    assert_eq!(load_successes.load(Ordering::SeqCst), LOAD_OPS);
    assert_eq!(data.locked_region_count(0), 0);
    assert!(data.block_count() >= LOAD_OPS);
}

/// A variable-LOD terrain of three levels with a generator, as the workers
/// of the engine build it: the owner thread streams it and edits it.
fn make_terrain() -> VoxelTerrainCore {
    let mut data = VoxelData::new();
    data.set_bounds(Box3i::new(Vector3i::splat(-256), Vector3i::splat(512)));
    let generator: Arc<Flat> = Arc::new(Flat::default());
    data.set_generator(Some(generator.clone()));
    let settings = LodClipboxSettings {
        data_block_size: 16,
        mesh_block_size: 16,
        lod_count: 3,
        lod0_distance_voxels: 16,
        secondary_distance_voxels: 16,
        unload_hysteresis_blocks: 2,
    };
    let dep = MeshingDependency::new(Arc::new(TransvoxelMesher::new()), Some(generator));
    VoxelTerrainCore::new_variable_lod(data, Arc::new(MemoryStream::new()), dep, settings)
        .expect("construct")
}

fn viewer(id: u32, position: Vector3i) -> ViewerUpdate {
    ViewerUpdate {
        id,
        world_position_voxels: position,
        horizontal_view_distance_voxels: 48,
        vertical_view_distance_voxels: 48,
        demand: MeshDemand {
            visuals: true,
            collisions: false,
        },
    }
}

/// The mesh block an event uploads to, and whether an edit asked for it.
fn uploaded_mesh(event: &VoxelTerrainEvent) -> Option<(MeshBlockLocation, bool)> {
    let mesh = match event {
        VoxelTerrainEvent::MeshBlockEntered(mesh)
        | VoxelTerrainEvent::MeshBlockUpdated(mesh)
        | VoxelTerrainEvent::MeshBlockBecameEmpty(mesh) => mesh,
        _ => return None,
    };
    Some((mesh.key().location, mesh.edited()))
}

fn loads_of(events: &[VoxelTerrainEvent]) -> usize {
    events
        .iter()
        .filter(|event| matches!(event, VoxelTerrainEvent::DataBlockLoaded(_)))
        .count()
}

/// One update with the workers waited for. Gives its events.
fn update(core: &mut VoxelTerrainCore, viewers: &[ViewerUpdate]) -> Vec<VoxelTerrainEvent> {
    let events = core.try_process(viewers).expect("the update is taken");
    core.wait_for_pending_tasks();
    events
}

#[test]
fn an_edit_during_streaming_is_applied_first_and_races_nothing() {
    let mut core = make_terrain();
    core.set_threaded_update_enabled(true).unwrap();
    // Three meshes an update, as the count budget limits a weak machine. The
    // slot is never taken from the edit by a mesh of the stream that was
    // ready before it.
    core.set_mesh_upload_budget(3);
    let channel = ChannelId::Type.index();
    let mut strokes = 0usize;
    let mut loads = 0usize;
    let mut streamed_meshes = 0usize;
    let mut stream_after_the_edit = 0usize;
    let reads = Arc::new(AtomicUsize::new(0));

    thread::scope(|scope| {
        let view = core.data();
        let reads_of_reader = Arc::clone(&reads);
        scope.spawn(move || {
            for _ in 0..512 {
                let _ = view.block_snapshot(Vector3i::zero(), 0);
                let _ = view.lod_count();
                reads_of_reader.fetch_add(1, Ordering::SeqCst);
                thread::yield_now();
            }
        });

        // The viewer walks a block at a time: each step brings blocks of the
        // stream in and takes others out, and an edit is made where it stands.
        for step in 0..12_i32 {
            let viewers = [viewer(1, Vector3i::new(step * 16, 0, 0))];
            let voxel = viewers[0].world_position_voxels + Vector3i::splat(8);
            // The terrain takes the edit once the block and the parents of
            // it are in.
            let mut outcome = None;
            for _ in 0..64 {
                if let Some(taken) = core
                    .try_edit_voxel(61 + u64::try_from(step).unwrap(), voxel, channel)
                    .unwrap()
                {
                    outcome = Some(taken);
                    break;
                }
                loads += loads_of(&update(&mut core, &viewers));
            }
            let outcome = outcome.expect("the terrain never took the edit");
            strokes += 1;

            // All edited meshes precede streaming results. An earlier stroke
            // can still have a second mesh ready in the same update.
            let mut came = false;
            for _ in 0..64 {
                let events = update(&mut core, &viewers);
                loads += loads_of(&events);
                let meshes: Vec<_> = events.iter().filter_map(uploaded_mesh).collect();
                let edits = meshes.iter().take_while(|(_, edited)| *edited).count();
                assert!(
                    meshes[edits..].iter().all(|(_, edited)| !edited),
                    "a stream mesh preceded an edit at step {step}: {meshes:?}"
                );
                streamed_meshes += meshes.len() - edits;
                let of_the_edit = meshes
                    .iter()
                    .position(|(location, _)| outcome.affected_mesh_blocks.contains(location));
                if let Some(position) = of_the_edit {
                    assert!(
                        meshes[position].1,
                        "the mesh of the edit came as one of the stream"
                    );
                    stream_after_the_edit += usize::from(meshes.len() > edits);
                    came = true;
                    break;
                }
            }
            assert!(came, "the mesh of the edit never came");
        }
    });

    assert_eq!(strokes, 12);
    assert!(loads > 0, "the viewer streamed no block");
    assert!(streamed_meshes > 0, "the stream brought no mesh");
    assert!(
        stream_after_the_edit > 0,
        "no mesh of the stream was ever ready with the mesh of an edit"
    );
    assert!(reads.load(Ordering::SeqCst) > 0);
    core.shutdown_and_flush().unwrap();
}
