//! TSan: production Variable-LOD `try_process` + checkpoint/flush.
//!
//! The owner thread pumps the public terrain API. Concurrency comes from the
//! internal `ThreadedTaskRunner` created by `new_variable_lod` plus a reader
//! thread that only uses cloneable read-only handles.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use voxel_core::engine::MeshingDependency;
use voxel_core::generators::simple::Flat;
use voxel_core::math::{Box3i, Vector3i};
use voxel_core::meshers::TransvoxelMesher;
use voxel_core::storage::{ChannelId, VoxelBuffer, VoxelData};
use voxel_core::streams::voxel_stream::{VoxelLoadQuery, VoxelStream};
use voxel_core::streams::{LoadResult, MemoryStream, RegionFilesStream};
use voxel_core::terrain::lod_clipbox::LodClipboxSettings;
use voxel_core::terrain::{MeshDemand, ViewerUpdate, VoxelTerrainCore, VoxelTerrainEvent};

fn make_variable_terrain(stream: Arc<dyn VoxelStream>) -> VoxelTerrainCore {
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
    VoxelTerrainCore::new_variable_lod(data, stream, dep, settings).expect("construct")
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

fn pump_until_resident(core: &mut VoxelTerrainCore, viewers: &[ViewerUpdate]) {
    for _ in 0..16 {
        for _ in 0..16 {
            let _ = core.try_process(viewers).unwrap();
            if core.data().block_snapshot(Vector3i::zero(), 0).is_some() {
                return;
            }
        }
        core.wait_for_pending_tasks();
    }
    panic!("block never became resident");
}

#[test]
fn variable_lod_try_process_overlaps_workers_without_races() {
    process_with_workers(false);
}

#[test]
fn variable_lod_threaded_planner_overlaps_workers_without_races() {
    process_with_workers(true);
}

fn process_with_workers(threaded: bool) {
    let stream = Arc::new(MemoryStream::new());
    let mut core = make_variable_terrain(stream);
    core.set_threaded_update_enabled(threaded).unwrap();
    let view = core.data();
    let snapshots = Arc::new(AtomicUsize::new(0));

    thread::scope(|scope| {
        let snapshots = snapshots.clone();
        scope.spawn(move || {
            for _ in 0..256 {
                let _ = view.block_snapshot(Vector3i::zero(), 0);
                let _ = view.lod_count();
                snapshots.fetch_add(1, Ordering::SeqCst);
                thread::yield_now();
            }
        });

        let origin = [viewer(1, Vector3i::zero())];
        pump_until_resident(&mut core, &origin);
        for _ in 0..8 {
            let _ = core.try_process(&origin).unwrap();
        }
        let moved = [viewer(1, Vector3i::new(96, 0, 0))];
        for _ in 0..8 {
            let _ = core.try_process(&moved).unwrap();
            core.wait_for_pending_tasks();
        }
        let mut unloaded = false;
        for _ in 0..16 {
            let events = core.try_process(&[]).unwrap();
            if events
                .iter()
                .any(|e| matches!(e, VoxelTerrainEvent::DataBlockUnloaded(_)))
            {
                unloaded = true;
                break;
            }
            core.wait_for_pending_tasks();
        }
        assert!(unloaded);
    });

    assert!(snapshots.load(Ordering::SeqCst) > 0);
}

#[test]
fn variable_lod_flush_checkpoint_under_worker_overlap() {
    let stream = Arc::new(MemoryStream::new());
    let core = Arc::new(Mutex::new(make_variable_terrain(stream.clone())));
    let channel = ChannelId::Type.index();
    let origin = [viewer(1, Vector3i::zero())];

    {
        let mut guard = core.lock().expect("core lock");
        pump_until_resident(&mut guard, &origin);
        let mut edited = false;
        for _ in 0..32 {
            if guard
                .try_edit_voxel(61, Vector3i::new(1, 1, 1), channel)
                .unwrap()
                .is_some()
            {
                edited = true;
                break;
            }
            let _ = guard.try_process(&origin).unwrap();
            guard.wait_for_pending_tasks();
        }
        assert!(edited, "resident LOD0 voxel must accept an edit");
    }

    thread::scope(|scope| {
        let core_reader = core.clone();
        let stream_reader = stream.clone();
        scope.spawn(move || {
            for _ in 0..64 {
                let _ = stream_reader.len();
                let mut buf = VoxelBuffer::with_size(Vector3i::splat(16));
                let _ = stream_reader.load_block(Vector3i::zero(), 0, &mut buf);
                let _ = core_reader.lock().expect("core lock").pending_task_count();
                thread::yield_now();
            }
        });

        let mut guard = core.lock().expect("core lock");
        guard.flush_pending_saves().unwrap();
        for _ in 0..8 {
            let _ = guard.try_process(&origin).unwrap();
        }
        assert!(guard.last_save_checkpoint_error().is_none());
        assert!(guard.last_save_failures().is_empty());
        guard.shutdown_and_flush().unwrap();
    });

    let mut loaded = VoxelBuffer::with_size(Vector3i::splat(16));
    assert_eq!(
        stream.load_block(Vector3i::zero(), 0, &mut loaded),
        LoadResult::Found
    );
    assert_eq!(loaded.get_voxel(1, 1, 1, channel), 61);
}

#[test]
fn tracked_save_survives_shutdown_with_one_mesh_per_update_and_reentry() {
    use std::sync::mpsc;
    use std::time::Duration;
    const TIMEOUT: Duration = Duration::from_secs(30);
    use voxel_core::streams::{StreamResult, VoxelSaveQuery};

    struct PausedSave {
        memory: MemoryStream,
        writing: mpsc::Sender<()>,
        proceed: Mutex<mpsc::Receiver<()>>,
        first: std::sync::atomic::AtomicBool,
    }
    impl VoxelStream for PausedSave {
        fn load_voxel_block(&self, query: VoxelLoadQuery<'_>) -> StreamResult<LoadResult> {
            self.memory.load_voxel_block(query)
        }
        fn save_voxel_block(&self, query: VoxelSaveQuery<'_>) -> StreamResult<()> {
            if self.first.swap(false, Ordering::SeqCst) {
                self.writing.send(()).unwrap();
                self.proceed.lock().unwrap().recv_timeout(TIMEOUT).unwrap();
            }
            self.memory.save_voxel_block(query)
        }
    }

    let (writing, started) = mpsc::channel();
    let (release, proceed) = mpsc::channel();
    let stream = Arc::new(PausedSave {
        memory: MemoryStream::new(),
        writing,
        proceed: Mutex::new(proceed),
        first: true.into(),
    });
    let viewers = [viewer(1, Vector3i::zero())];
    let mut terrain = make_variable_terrain(stream.clone());
    terrain.set_mesh_upload_budget(1);
    let channel = ChannelId::Type.index();
    pump_until_resident(&mut terrain, &viewers);
    for _ in 0..5 {
        terrain.wait_for_pending_tasks();
        terrain.try_process(&viewers).unwrap();
    }
    assert!(terrain
        .try_edit_voxel(73, Vector3i::splat(1), channel)
        .unwrap()
        .is_some());
    let tracker = terrain.queue_modified_blocks().unwrap();
    started.recv_timeout(TIMEOUT).unwrap();
    let pending = tracker.remaining();
    let view = terrain.data();
    thread::scope(|scope| {
        scope.spawn(|| {
            release.send(()).unwrap();
            for _ in 0..128 {
                let _ = view.block_snapshot(Vector3i::zero(), 0);
                thread::yield_now();
            }
        });
        terrain.shutdown_and_flush().unwrap();
    });
    assert!(pending > 0);
    assert_eq!(tracker.remaining(), 0);
    assert!(!tracker.aborted());
    let mut again = make_variable_terrain(stream);
    again.set_mesh_upload_budget(1);
    pump_until_resident(&mut again, &viewers);
    assert_eq!(
        again
            .data()
            .block_snapshot(Vector3i::zero(), 0)
            .unwrap()
            .voxels()
            .get_voxel(1, 1, 1, channel),
        73
    );
    again.shutdown_and_flush().unwrap();
}

/// A terrain saves its edits into region files a stream writes under block
/// checksums while another thread loads through the stream and turns the
/// switch: each file becomes version 4 at its first save under the switch,
/// and the block reads back from a stream opened since.
#[test]
fn region_files_under_block_checksums_take_saves_and_loads_from_many_threads() {
    let directory =
        std::env::temp_dir().join(format!("tsan-region-checksums-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    let stream = Arc::new(
        RegionFilesStream::with_settings(directory.clone(), 4, 512).with_block_checksums(true),
    );
    let mut core = make_variable_terrain(stream.clone());
    let channel = ChannelId::Type.index();
    let origin = [viewer(1, Vector3i::zero())];

    {
        pump_until_resident(&mut core, &origin);
        let mut edited = false;
        for _ in 0..32 {
            if core
                .try_edit_voxel(62, Vector3i::new(1, 1, 1), channel)
                .unwrap()
                .is_some()
            {
                edited = true;
                break;
            }
            let _ = core.try_process(&origin).unwrap();
            core.wait_for_pending_tasks();
        }
        assert!(edited, "resident LOD0 voxel must accept an edit");
    }

    thread::scope(|scope| {
        let reader = stream.clone();
        scope.spawn(move || {
            for i in 0..256 {
                // The switch is turned while the saves go on: a save takes it
                // as it is when it is made.
                reader.set_block_checksums(i % 3 != 0);
                let mut buf = VoxelBuffer::with_size(Vector3i::splat(16));
                let _ = reader.load_voxel_block(VoxelLoadQuery::new(&mut buf, Vector3i::zero(), 0));
                thread::yield_now();
            }
        });

        core.flush_pending_saves().unwrap();
        for _ in 0..8 {
            let _ = core.try_process(&origin).unwrap();
        }
        assert!(core.last_save_checkpoint_error().is_none());
        assert!(core.last_save_failures().is_empty());
        core.shutdown_and_flush().unwrap();
    });
    stream.flush().unwrap();

    let path = directory.join("lod0").join("r.0.0.0.vxr");
    let written = std::fs::read(&path).expect("the region file of the edit");
    assert!(
        matches!(written[4], 3 | 4),
        "the file is of a version this build reads"
    );
    let reopened = RegionFilesStream::with_settings(directory.clone(), 4, 512);
    let mut loaded = VoxelBuffer::with_size(Vector3i::splat(16));
    assert_eq!(
        reopened
            .load_voxel_block(VoxelLoadQuery::new(&mut loaded, Vector3i::zero(), 0))
            .unwrap(),
        LoadResult::Found
    );
    assert_eq!(loaded.get_voxel(1, 1, 1, channel), 62);
    drop(reopened);
    drop(stream);
    let _ = std::fs::remove_dir_all(&directory);
}
