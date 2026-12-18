//! A dedicated server of the core: a world is paged in around a viewer, dug
//! with a brush, sent to two peers and saved, with no Godot, window or engine
//! in the process. From `rust/`:
//!
//! ```sh
//! cargo run --release -p voxel-core --example headless_server -- /tmp/world
//! ```
//!
//! The server takes its world for writing before it pages a block of it, and
//! holds it until it closes: one process writes a world. Two arguments show
//! that in two terminals:
//!
//! ```sh
//! cargo run --release -p voxel-core --example headless_server -- /tmp/world --hold-seconds 20
//! cargo run --release -p voxel-core --example headless_server -- /tmp/world --expect-locked
//! ```
//!
//! The first holds the world for 20 seconds before it serves; the second,
//! started meanwhile, ends well as soon as it finds the world locked, and
//! fails if it does not.
//!
//! [HEADLESS.md](../docs/HEADLESS.md) covers the dependency, the threads,
//! the saving and the one writer a world allows.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use voxel_core::constants::voxel_constants::MAX_VOLUME_EXTENT;
use voxel_core::edition::voxel_tool::ToolMode::{Add, Remove};
use voxel_core::edition::voxel_tool::{VoxelToolOps, VoxelToolState};
use voxel_core::edition::voxel_tool_terrain::VoxelTerrainToolAccess;
use voxel_core::engine::MeshingDependency;
use voxel_core::generators::base::VoxelGenerator;
use voxel_core::generators::simple::Waves;
use voxel_core::math::{Box3i, Vector3f, Vector3i};
use voxel_core::meshers::{TransvoxelMesher, VoxelMesher};
use voxel_core::storage::{Allocator, ChannelId, VoxelBuffer, VoxelData};
use voxel_core::streams::region::RegionError;
use voxel_core::streams::RegionFilesStream;
use voxel_core::terrain::clipbox_coordinator::MeshDemand;
use voxel_core::terrain::replication::{BlockSnapshot, ReplicationServer};
use voxel_core::terrain::{ViewerUpdate, VoxelTerrainCore};

/// What failed, in a line: an error of the core, or one of this example.
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
/// The voxels a server holds, by block.
type Held = HashMap<Vector3i, VoxelBuffer>;

/// What the server does with the lock of its world, set by its arguments.
#[derive(Debug, Default, PartialEq, Eq)]
struct Options {
    /// Seconds to hold the world before the server serves it, for another
    /// process to try the world meanwhile.
    hold_seconds: Option<u64>,
    /// End well, without serving, once the world is found in the hands of
    /// another process; fail if this server can take it.
    expect_locked: bool,
}

/// A frame of the server: the terrain updates once in it, and the thread
/// sleeps for what the frame leaves.
const FRAME: Duration = Duration::from_millis(16);
/// Voxels the server holds around its viewer, in every direction.
const VIEW_DISTANCE: i32 = 64;
/// A terrain not calm by then is reported, not waited for.
const SETTLE_LIMIT: Duration = Duration::from_secs(60);
const STROKES: i32 = 8;
const RADIUS: f32 = 3.5;
/// The two peers the server sends its edits to, one where the players dig
/// and one arrived from further east, each with the blocks it wants.
const PEERS: [(u32, Box3i); 2] = [
    (1, Box3i::from_coords(-2, -2, -2, 7, 7, 7)),
    (2, Box3i::from_coords(3, -2, -2, 7, 7, 7)),
];
/// The viewer of the server, where the waves generator has its ground. It
/// asks for the collision shapes its physics needs and no visual mesh, as a
/// server has nothing to show. Asked for neither, a viewer holds data only.
const VIEWERS: [ViewerUpdate; 1] = [ViewerUpdate {
    id: 1,
    world_position_voxels: Vector3i::new(0, -35, 0),
    horizontal_view_distance_voxels: VIEW_DISTANCE,
    vertical_view_distance_voxels: VIEW_DISTANCE,
    demand: MeshDemand {
        visuals: false,
        collisions: true,
    },
}];

/// What one peer was sent: how many frames, and how many bytes they took.
#[derive(Default)]
struct Recipient {
    frames: usize,
    bytes: usize,
}

/// The server's peers: the replicator, and what it sent to each of the two.
struct Net(ReplicationServer, [Recipient; 2]);

/// A terrain over the world in `directory`: the rolling ground of the waves
/// generator, region files and the transvoxel mesher, paging within as wide a
/// volume as voxels reach. A client that generates the world itself needs the
/// same generator.
fn terrain(stream: Arc<RegionFilesStream>) -> VoxelTerrainCore {
    let mut data = VoxelData::new();
    data.set_bounds(Box3i::from_center_extents(
        Vector3i::splat(0),
        Vector3i::splat(MAX_VOLUME_EXTENT),
    ));
    let generator: Arc<dyn VoxelGenerator> = Arc::new(Waves::default());
    data.set_generator(Some(generator));
    let mesher: Arc<dyn VoxelMesher> = Arc::new(TransvoxelMesher::new());
    VoxelTerrainCore::new(data, stream, MeshingDependency::new(mesher, None))
}

/// Take the world for writing before a block of it is paged. One process
/// writes a world, so this is where a server that is not the one writing it
/// learns that, at its start and not at its first save.
fn take_world(stream: &RegionFilesStream) -> Result<()> {
    stream
        .lock_for_writing()
        .map_err(|error| format!("the world is not this server's to write: {error}").into())
}

/// The world's stream, and a terrain over it.
fn open(world: &Path) -> Result<(Arc<RegionFilesStream>, VoxelTerrainCore)> {
    let stream = Arc::new(RegionFilesStream::new(world.to_path_buf()));
    take_world(&stream)?;
    let core = terrain(stream.clone());
    Ok((stream, core))
}

impl Net {
    /// No peer has joined yet, so a tick sends nothing.
    fn new() -> Self {
        Net(ReplicationServer::new(8), Default::default())
    }

    /// Both peers join, each with the blocks it wants.
    fn join(&mut self) -> Result<()> {
        for (peer, area) in PEERS {
            self.0
                .set_peer_area(peer, area)
                .map_err(|error| format!("peer {peer} takes no area: {error:?}"))?;
        }
        Ok(())
    }

    /// A network tick: each peer is polled in turn, and the frames it is sent
    /// reach the recipient its transport would hand them to, which decodes
    /// each and checks that it holds what the server holds.
    fn tick(&mut self, core: &VoxelTerrainCore) -> Result<()> {
        let Net(replication, recipients) = self;
        for ((peer, _), recipient) in PEERS.iter().zip(recipients.iter_mut()) {
            for snapshot in replication.poll_outbound_for_peer(core, *peer) {
                let mut frame = Vec::new();
                snapshot.encode(&mut frame);
                let mut voxels = VoxelBuffer::new(Allocator::Default);
                let Some(snapshot) = BlockSnapshot::decode(&frame)
                    .filter(|snapshot| snapshot.materialize(&mut voxels))
                else {
                    return Err(format!("peer {peer} cannot read a frame it was sent").into());
                };
                let position = snapshot.position_in_blocks;
                let same = core.data().with_resident_voxels(position, 0, |held| {
                    held.difference_bounds(&voxels).is_none()
                }) == Some(true);
                if !same {
                    return Err("a peer was sent other than the server holds".into());
                }
                recipient.frames += 1;
                recipient.bytes += frame.len();
            }
        }
        Ok(())
    }
}

/// Frames until the terrain is calm: its pool is empty and a frame changed
/// nothing, and so did the frame after it. Each frame is one update of the
/// terrain and one network tick. Returns the time to calm down and the
/// longest update of those frames, as the report prints them.
fn settle(core: &mut VoxelTerrainCore, net: &mut Net) -> Result<String> {
    let start = Instant::now();
    let mut calm_at: Option<Instant> = None;
    let mut longest = Duration::ZERO;
    loop {
        let frame = Instant::now();
        let events = core.try_process(&VIEWERS)?.len();
        let took = frame.elapsed();
        net.tick(core)?;
        longest = longest.max(took);
        if events == 0 && core.pending_task_count() == 0 {
            if let Some(calm_at) = calm_at {
                let (calm, longest) = ((calm_at - start).as_micros(), longest.as_micros());
                return Ok(format!("calm_us={calm} max_process_us={longest}"));
            }
            calm_at = Some(frame + took);
        } else {
            calm_at = None;
        }
        if frame - start > SETTLE_LIMIT {
            return Err("the terrain did not calm down".into());
        }
        std::thread::sleep(FRAME.saturating_sub(frame.elapsed()));
    }
}

/// The edited blocks of the server inside `area`.
fn edited_in(core: &VoxelTerrainCore, area: &Box3i) -> usize {
    let data = core.data();
    data.block_positions(0)
        .into_iter()
        .filter(|position| area.contains_point(*position) && data.block_is_edited(*position, 0))
        .count()
}

/// The voxels of every resident block that has voxels.
fn held_blocks(core: &VoxelTerrainCore) -> Held {
    let data = core.data();
    data.block_positions(0)
        .into_iter()
        .filter_map(|position| {
            data.with_resident_voxels(position, 0, |voxels| (position, voxels.copy_to_owned()))
        })
        .collect()
}

/// Whether `reloaded` holds other blocks than `held`, or other voxels in one.
fn differs(held: &Held, reloaded: &Held) -> bool {
    held.len() != reloaded.len()
        || held.iter().any(|(position, voxels)| {
            reloaded
                .get(position)
                .is_none_or(|reloaded| reloaded.difference_bounds(voxels).is_some())
        })
}

/// `STROKES` strokes of a brush along the ground, each dug where the voxel
/// at its center is solid and raised where that is air, as a shovel goes.
fn dig(core: &mut VoxelTerrainCore) -> Result<()> {
    let ground = Waves::default();
    let mut brush = VoxelToolState::default().with_channel(ChannelId::Sdf);
    let mut access = VoxelTerrainToolAccess::new(core);
    for index in 0..STROKES {
        let (x, z) = (4 + 7 * index, 5);
        let height = &ground.heightmap;
        let surface = (ground.height_at(x, z) * height.height_range + height.height_start).round();
        let cell = Vector3i::new(x, surface as i32, z);
        let solid = VoxelToolOps::new(&brush, &mut access).get_voxel_f(cell) < 0.0;
        brush.set_mode(if solid { Remove } else { Add });
        let center = Vector3f::new(cell.x as f32, cell.y as f32, cell.z as f32);
        VoxelToolOps::new(&brush, &mut access)
            .do_sphere(center, RADIUS)
            .map_err(|error| format!("stroke {index}: {error:?}"))?;
    }
    match access.take_edit_error() {
        Some(error) => Err(format!("the strokes could not be published: {error:?}").into()),
        None => Ok(()),
    }
}

fn serve(world: &Path, options: &Options) -> Result<()> {
    let started = Instant::now();
    let stream = Arc::new(RegionFilesStream::new(world.to_path_buf()));
    if options.expect_locked {
        // No terrain is built: a server that expects the world to be
        // another's has nothing to serve.
        return match stream.lock_for_writing() {
            Err(RegionError::Locked(message)) => {
                println!("SERVER LOCKED {message}");
                Ok(())
            }
            Ok(()) => Err("the world is not locked: this server took it".into()),
            Err(error) => Err(format!("the lock of the world: {error}").into()),
        };
    }
    take_world(&stream)?;
    if let Some(seconds) = options.hold_seconds {
        println!("SERVER hold seconds={seconds}");
        std::thread::sleep(Duration::from_secs(seconds));
    }
    let mut core = terrain(stream.clone());
    let mut net = Net::new();
    // The world around the viewer is generated, loaded and meshed.
    let settled = settle(&mut core, &mut net)?;
    let blocks = core.data().resident_block_count(0);
    let meshes = core.mesh_blocks().len();
    let threads = core.task_thread_count();
    println!("SERVER paging threads={threads} meshes={meshes} blocks={blocks} {settled}");

    // Players join and dig: each stroke is one edit of the brush, and the
    // frames after it tell the peers that want its blocks.
    net.join()?;
    let built = core.stats().meshes_built;
    dig(&mut core)?;
    let settled = settle(&mut core, &mut net)?;
    let remeshed = core.stats().meshes_built - built;
    let edited = edited_in(&core, &core.data().bounds());
    if remeshed == 0 || edited == 0 {
        return Err("the strokes changed no block or no mesh".into());
    }
    println!("SERVER edit strokes={STROKES} edited={edited} remeshed={remeshed} {settled}");
    for ((peer, area), recipient) in PEERS.iter().zip(&net.1) {
        if recipient.frames != edited_in(&core, area) {
            return Err(format!("peer {peer} was not sent each edited block of its area").into());
        }
        let (frames, bytes) = (recipient.frames, recipient.bytes);
        println!("SERVER replication peer={peer} frames={frames} bytes={bytes}");
    }

    // The edits go to the region files while the world is up, and again when
    // the server closes.
    let held = held_blocks(&core);
    let save = Instant::now();
    core.flush_pending_saves()?;
    let saved = core.explicit_flush_block_count();
    if saved == 0 || core.pending_save_block_count() != 0 {
        return Err("the save left blocks waiting for it".into());
    }
    let close = Instant::now();
    core.shutdown_and_flush()?;
    // The stream goes with the terrain, and the world with the stream.
    drop((core, net, stream));
    let (save, close) = (save.elapsed().as_micros(), close.elapsed().as_micros());
    println!("SERVER save blocks={saved} save_us={save} shutdown_us={close}");

    // Another server over the same directory, which the first has closed:
    // the world comes back.
    let (stream, mut core) = open(world)?;
    let settled = settle(&mut core, &mut Net::new())?;
    let reloaded = held_blocks(&core);
    if differs(&held, &reloaded) {
        let (held, reloaded) = (held.len(), reloaded.len());
        return Err(format!("{reloaded} of {held} blocks came back, or a voxel differs").into());
    }
    core.shutdown_and_flush()?;
    drop((core, stream));
    let blocks = reloaded.len();
    let total = started.elapsed().as_micros();
    println!("SERVER reload blocks={blocks} {settled} total_us={total}");
    Ok(())
}

/// The arguments: the world's directory, then `--hold-seconds N` and
/// `--expect-locked` in either order. A missing or unknown argument is
/// `None`.
fn parse_arguments() -> Option<(PathBuf, Options)> {
    let mut arguments = std::env::args().skip(1);
    let world = PathBuf::from(arguments.next()?);
    let mut options = Options::default();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--hold-seconds" => {
                options.hold_seconds = Some(arguments.next()?.parse().ok()?);
            }
            "--expect-locked" => options.expect_locked = true,
            _ => return None,
        }
    }
    Some((world, options))
}

fn main() {
    let Some((world, options)) = parse_arguments() else {
        eprintln!("usage: headless_server <world directory> [--hold-seconds N] [--expect-locked]");
        std::process::exit(2);
    };
    if let Err(error) = serve(&world, &options) {
        eprintln!("SERVER FAIL: {error}");
        std::process::exit(1);
    }
    println!("SERVER OK");
}
