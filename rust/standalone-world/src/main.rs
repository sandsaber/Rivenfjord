//! Run from rust/ with cargo run --locked --manifest-path standalone-world/Cargo.toml -- NEW_DIRECTORY
mod view;

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use view::{Colliders, Surface};
use voxel_core::{
    edition::{
        voxel_tool::{ToolMode, VoxelToolState},
        voxel_tool_terrain::VoxelTerrainToolAccess,
    },
    engine::MeshingDependency,
    generators::simple::Flat,
    math::{Box3i, Vector3f, Vector3i},
    meshers::TransvoxelMesher,
    storage::{ChannelId, VoxelData},
    streams::RegionFilesStream,
    terrain::{collision_sync::TerrainSync, MeshDemand, ViewerUpdate, VoxelTerrainCore},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const VIEW: ViewerUpdate = ViewerUpdate {
    id: 1,
    world_position_voxels: Vector3i::new(0, 8, 8),
    horizontal_view_distance_voxels: 16,
    vertical_view_distance_voxels: 16,
    demand: MeshDemand {
        visuals: true,
        collisions: true,
    },
};

fn open(path: &Path) -> Result<VoxelTerrainCore> {
    let stream = Arc::new(RegionFilesStream::new(path.to_owned()));
    stream.lock_for_writing()?;
    // Region files store edits. Reopen with the same generator and bounds.
    let mut data = VoxelData::new();
    data.set_bounds(Box3i::from_center_extents(
        Vector3i::zero(),
        Vector3i::splat(64),
    ));
    data.set_generator(Some(Arc::new(Flat {
        height: 8.5,
        ..Flat::default()
    })));
    let meshing = MeshingDependency::new(Arc::new(TransvoxelMesher::new()), None);
    Ok(VoxelTerrainCore::new(data, stream, meshing))
}

// A game calls try_process once per frame. This batch client waits for two
// quiet updates and then checks that the requested uploads really arrived.
fn settle(core: &mut VoxelTerrainCore, viewers: &[ViewerUpdate]) -> Result<()> {
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut quiet = 0;
    while quiet < 2 {
        let events = core.try_process(viewers)?;
        if events.is_empty() && core.pending_task_count() == 0 {
            quiet += 1;
        } else {
            quiet = 0;
        }
        if Instant::now() >= deadline {
            return Err("terrain did not settle".into());
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    Ok(())
}

fn dig(core: &mut VoxelTerrainCore) -> Result<()> {
    let mut brush = VoxelToolState::default().with_channel(ChannelId::Sdf);
    brush.set_mode(ToolMode::Remove);
    VoxelTerrainToolAccess::new(core).apply(&brush, |tool| {
        tool.do_sphere(Vector3f::new(0., 8., 8.), 3.5)
    })?;
    Ok(())
}

fn run(path: &Path, create: bool) -> Result<Surface> {
    let mut core = open(path)?;
    let mut sync = TerrainSync::default();
    let mut sink = Colliders::default();
    settle(&mut core, &[VIEW])?;
    sync.sync(&mut sink, &core)?;
    let mut surface = view::read(&core, &sync, &sink)?;
    if create {
        dig(&mut core)?;
        settle(&mut core, &[VIEW])?;
        sync.sync(&mut sink, &core)?;
        let after = view::read(&core, &sync, &sink)?;
        surface.check_edit(&after)?;
        surface = after;
        core.flush_pending_saves()?;
        let saved = core.explicit_flush_block_count();
        if saved != 2 || core.pending_save_block_count() != 0 {
            return Err("expected two saved blocks and no pending writes".into());
        }
        println!("Saved {saved} edited blocks");
    }
    surface.check_pit()?;
    settle(&mut core, &[])?;
    sync.sync(&mut sink, &core)?;
    if !sink.is_empty() || !core.mesh_blocks().is_empty() {
        return Err("unloading left live geometry".into());
    }
    core.shutdown_and_flush()?;
    Ok(surface)
}

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let directory = args.next().ok_or("pass a new world directory")?;
    let path = Path::new(&directory);
    match (args.next(), args.next()) {
        (None, None) => {
            std::fs::create_dir(path)?;
            let edited = run(path, true)?;
            let restored = run(path, false)?;
            if edited != restored {
                return Err("reloaded SDF or geometry changed".into());
            }
        }
        (Some(flag), None) if flag == "--check" && path.join("meta.vxrm").is_file() => {
            run(path, false)?;
        }
        _ => return Err("usage: standalone-world DIRECTORY [--check]".into()),
    }
    println!("WORLD OK");
    Ok(())
}
