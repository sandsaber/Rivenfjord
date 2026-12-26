//! Run to a tick boundary, publish a checkpoint and exit. Resume takes
//! only that checkpoint, the requested end tick and an output path.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;
use std::time::Instant;
use voxel_core::destruction::rigid::{Body, Key, Point, State};
use voxel_core::streams::region::checksum::crc32c;
use voxel_jolt::{Damage, Result, Server, HZ};

#[path = "castle_server/cellar.rs"]
mod cellar;
#[path = "castle_server/drift.rs"]
mod drift;
#[path = "castle_server/live.rs"]
mod live;
#[path = "castle_server/world.rs"]
mod world;

#[derive(Deserialize)]
struct Ground {
    id: u64,
    tick: u64,
    revision: u64,
    origin: Point,
    faces: Vec<Point>,
}
#[derive(Deserialize)]
struct Scene {
    name: String,
    bodies: Vec<Body>,
    terrain: Vec<Ground>,
}

#[derive(Serialize)]
struct Inventory {
    key: Key,
    members: Vec<(Key, u8, usize)>,
    mass: f32,
}

#[derive(Serialize)]
struct Trace {
    pid: u32,
    hz: u32,
    first: u64,
    last: u64,
    load_ms: f64,
    save_ms: f64,
    district_crc: u32,
    terrain: usize,
    colliders: usize,
    inventory: Vec<Inventory>,
    damage_before: Vec<Damage>,
    damage_after: Vec<Damage>,
    frames: Vec<Vec<State>>,
}

fn inventory(server: &Server, district: &Value) -> Result<Vec<Inventory>> {
    let sources = district["sources"]
        .as_object()
        .ok_or("missing source map")?;
    let records = district["save"]["bodies"]
        .as_array()
        .ok_or("missing district bodies")?;
    let mut names = BTreeSet::new();
    let mut inventory = Vec::new();
    for b in server.snapshot_bodies()? {
        let mut members = Vec::new();
        for m in b.members {
            let name = sources
                .get(&m.key.id.to_string())
                .and_then(Value::as_str)
                .ok_or("missing source")?;
            if !names.insert(name) || !district["save"]["objects"][name]["delta"].is_string() {
                return Err("duplicate or incomplete source".into());
            }
            members.push((m.key, m.material, m.samples));
        }
        inventory.push(Inventory {
            key: b.key,
            members,
            mass: b.mass,
        });
    }
    if sources.len() != names.len() || records.len() != names.len() {
        return Err("incomplete district".into());
    }
    for record in records {
        let name = record["source_id"].as_str().ok_or("missing source ID")?;
        if !names.remove(name) || !record["delta"].is_string() {
            return Err("unmatched district fragment".into());
        }
    }
    inventory.sort_by_key(|i| i.key);
    Ok(inventory)
}

// Build the same seed as the motion fixture. Its six-second camera crop
// stops at x=-20, short of the landing site of the top of Salt tower.
fn shore(server: &mut Server) -> Result<()> {
    use std::sync::Arc;
    use voxel_core::engine::MeshingDependency;
    use voxel_core::generators::fjord::Fjord;
    use voxel_core::math::{Box3i, Vector3i};
    use voxel_core::meshers::TransvoxelMesher;
    use voxel_core::storage::VoxelData;
    use voxel_core::streams::MemoryStream;
    use voxel_core::terrain::{MeshDemand, ViewerUpdate, VoxelTerrainCore};
    use voxel_jolt::terrain::TerrainSync;
    let field = Arc::new(Fjord::new(731));
    let mut data = VoxelData::new();
    data.set_bounds(Box3i::new(
        Vector3i::new(-128, -64, -192),
        Vector3i::new(192, 128, 208),
    ));
    data.set_generator(Some(field.clone()));
    let meshes = MeshingDependency::new(Arc::new(TransvoxelMesher::new()), Some(field));
    let mut terrain = VoxelTerrainCore::new(data, Arc::new(MemoryStream::new()), meshes);
    let viewer = ViewerUpdate {
        id: 1,
        world_position_voxels: Vector3i::new(-32, 0, -88),
        horizontal_view_distance_voxels: 128,
        vertical_view_distance_voxels: 80,
        demand: MeshDemand {
            visuals: true,
            collisions: true,
        },
    };
    for _ in 0..200 {
        let changes = terrain.try_process(std::slice::from_ref(&viewer))?;
        if changes.is_empty()
            && terrain.pending_task_count() == 0
            && !terrain.mesh_blocks().is_empty()
            && terrain
                .mesh_blocks()
                .values()
                .all(|block| block.is_loaded && block.applied_revision == block.requested_revision)
        {
            TerrainSync::default().sync(server, &terrain)?;
            return Ok(());
        }
        terrain.wait_for_pending_tasks();
    }
    Err("Fjord did not settle before loading the castle".into())
}

fn load_fixture(scene: &Path, district: &Path) -> Result<(Server, Value, String)> {
    let scene: Scene = serde_json::from_slice(&std::fs::read(scene)?)?;
    let district_bytes = std::fs::read(district)?;
    let district = serde_json::from_slice(&district_bytes)?;
    if scene.name != "restart" {
        return Err("export the restart fixture without cropped terrain".into());
    }
    let mut server = Server::new(64, 4)?;
    server.enable_damage();
    server.replace(&[], scene.bodies)?;
    shore(&mut server)?;
    let skipped = server.dropped_triangles();
    // The upper half of the ID space belongs to the fixed district.
    let mut terrain = scene.terrain;
    terrain.sort_by_key(|g| g.id);
    for g in terrain {
        if g.tick != 0 || g.id >= (1 << 63) {
            return Err("expected a static castle snapshot".into());
        }
        server.replace_terrain(g.id | (1 << 63), g.revision, g.origin, g.faces)?;
    }
    if server.dropped_triangles() != skipped {
        return Err("unexpected lost district triangles".into());
    }
    Ok((server, district, String::from_utf8(district_bytes)?))
}

// The Godot wake route models this removable bay on the middle quay.
const SUPPORT_CUT: (usize, u64) = (113, 720);

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let start = Instant::now();
    const USAGE: &str = "castle_server start scene.json district.json tick save.rvj trace.json | resume save.rvj tick trace.json | serve scene.json district.json port | serve-edit scene.json district.json port | serve-json scene.json district.json port | serve-soak scene.json district.json port rounds | serve-save save.rvj district.json port | play-rooms scene.json district.json directory port | serve-rooms scene.json district.json directory port | serve-loose scene.json district.json directory port | serve-repeat scene.json district.json directory port | serve-repeat-fixed scene.json district.json directory port | play-repeat scene.json district.json directory port | serve-wake scene.json district.json directory port | serve-fixed scene.json district.json directory port | serve-district scene.json district.json directory port | serve-chain scene.json district.json directory port | play-chain scene.json district.json directory port | serve-impact scene.json district.json directory port | play-impact scene.json district.json directory port | serve-drift scene.json district.json directory port | play-drift scene.json district.json directory port | play-breaches scene.json district.json directory port | serve-breaches scene.json district.json directory port | play-flood scene.json district.json directory port | serve-flood scene.json district.json directory port | serve-world scene.json district.json directory port | recover-world directory port | inspect-world directory | probe-replay directory cold|shared";
    let (mut server, district, end, save, output) = match args.as_slice() {
        [cmd, scene, district, end, save, output] if cmd == "start" => {
            if save == output {
                return Err("save and trace paths must differ".into());
            }
            let (s, district, _) = load_fixture(Path::new(scene), Path::new(district))?;
            (s, district, end, Some(save), output)
        }
        [cmd, scene, district, dir, port]
            if cmd == "serve-world"
                || cmd == "serve-flood"
                || cmd == "play-flood"
                || cmd == "serve-breaches"
                || cmd == "play-breaches"
                || cmd == "serve-drift"
                || cmd == "play-drift"
                || cmd == "play-impact"
                || cmd == "serve-impact"
                || cmd == "serve-chain"
                || cmd == "serve-district"
                || cmd == "serve-rooms"
                || cmd == "serve-loose"
                || cmd == "play-rooms"
                || cmd == "serve-repeat"
                || cmd == "serve-repeat-fixed"
                || cmd == "play-repeat"
                || cmd == "serve-wake"
                || cmd == "serve-fixed"
                || cmd == "play-chain" =>
        {
            let port = port.to_str().ok_or("invalid port")?.parse()?;
            let (mut s, district, art) = load_fixture(Path::new(scene), Path::new(district))?;
            inventory(&s, &district)?;
            if cmd != "serve-world" {
                cellar::check_sources(&district)?;
                cellar::foundation(&mut s)?;
            }
            let mut store = world::World::create(Path::new(dir), &s, art)?;
            if cmd != "serve-world" {
                let rooms = cmd == "play-rooms" || cmd == "serve-rooms" || cmd == "serve-loose";
                let repeat =
                    cmd == "serve-repeat" || cmd == "serve-repeat-fixed" || cmd == "play-repeat";
                let trial = cmd == "serve-wake" || cmd == "serve-fixed";
                let chain = rooms
                    || repeat
                    || trial
                    || cmd == "serve-district"
                    || cmd == "play-chain"
                    || cmd == "serve-chain";
                let impact = chain || cmd == "play-impact" || cmd == "serve-impact";
                if impact {
                    store.town = Some(if rooms {
                        voxel_jolt::town::Town::rooms(cmd != "serve-loose")?
                    } else if repeat {
                        voxel_jolt::town::Town::repeat(cmd != "serve-repeat-fixed")?
                    } else if trial {
                        voxel_jolt::town::Town::support_trial(
                            SUPPORT_CUT.0,
                            SUPPORT_CUT.1,
                            cmd == "serve-wake",
                        )?
                    } else if cmd == "serve-district" {
                        voxel_jolt::town::Town::district()?
                    } else if chain {
                        voxel_jolt::town::Town::chain()?
                    } else {
                        voxel_jolt::town::Town::new()?
                    });
                }
                store.enable_cellar(
                    cmd == "play-flood"
                        || cmd == "play-breaches"
                        || cmd == "play-drift"
                        || cmd == "play-impact"
                        || cmd == "play-chain"
                        || cmd == "play-repeat"
                        || cmd == "play-rooms",
                    cmd != "play-flood" && cmd != "serve-flood",
                    cmd == "play-drift" || cmd == "serve-drift" || impact,
                )?;
            }
            store.enable_replay();
            return live::serve(
                s,
                store.visual_crc(),
                port,
                live::Mode::Editable,
                Some(store),
            );
        }
        [cmd, dir, port] if cmd == "recover-world" => {
            let port = port.to_str().ok_or("invalid port")?.parse()?;
            let (s, store) = world::World::recover(Path::new(dir))?;
            return live::serve(
                s,
                store.visual_crc(),
                port,
                live::Mode::Editable,
                Some(store),
            );
        }
        [cmd, dir, mode] if cmd == "probe-replay" && (mode == "cold" || mode == "shared") => {
            return world::World::probe_replay(Path::new(dir), mode == "shared");
        }
        [cmd, dir] if cmd == "inspect-world" => {
            world::World::recover(Path::new(dir))?;
            return Ok(());
        }
        [cmd, path, visual, port] if cmd == "serve-save" => {
            let port = port.to_str().ok_or("invalid port")?.parse()?;
            let (s, district) = Server::load(Path::new(path), 4)?;
            let art = std::fs::read(visual)?;
            if s.tick() == 0 || serde_json::from_slice::<Value>(&art)? != district {
                return Err("expected a matching in-flight castle checkpoint".into());
            }
            inventory(&s, &district)?;
            return live::serve(s, crc32c(&art), port, live::Mode::Fixed, None);
        }
        [cmd, scene, district, port, rounds] if cmd == "serve-soak" => {
            let port = port.to_str().ok_or("invalid port")?.parse()?;
            let rounds = rounds.to_str().ok_or("invalid rounds")?.parse()?;
            if !(1..=300).contains(&rounds) {
                return Err("expected 1 to 300 rounds".into());
            }
            let (s, district, art) = load_fixture(Path::new(scene), Path::new(district))?;
            inventory(&s, &district)?;
            return live::serve(
                s,
                crc32c(art.as_bytes()),
                port,
                live::Mode::Soak(rounds),
                None,
            );
        }
        [cmd, scene, district, port]
            if cmd == "serve" || cmd == "serve-json" || cmd == "serve-edit" =>
        {
            let port = port.to_str().ok_or("invalid port")?.parse()?;
            let (s, district, art) = load_fixture(Path::new(scene), Path::new(district))?;
            inventory(&s, &district)?;
            let mode = if cmd == "serve-edit" {
                live::Mode::Editable
            } else if cmd == "serve-json" {
                live::Mode::Json
            } else {
                live::Mode::Fixed
            };
            return live::serve(s, crc32c(art.as_bytes()), port, mode, None);
        }
        [cmd, path, end, output] if cmd == "resume" => {
            if path == output {
                return Err("save and trace paths must differ".into());
            }
            let (s, district) = Server::load(Path::new(path), 4)?;
            (s, district, end, None, output)
        }
        _ => return Err(USAGE.into()),
    };
    let load_ms = start.elapsed().as_secs_f64() * 1000.;
    let end: u64 = end.to_str().ok_or("invalid tick")?.parse()?;
    if end < server.tick() || end - server.tick() > 36_000 {
        return Err("invalid trace interval".into());
    }
    let mut trace = Trace {
        pid: std::process::id(),
        hz: HZ,
        first: server.tick(),
        last: end,
        load_ms,
        save_ms: 0.,
        inventory: inventory(&server, &district)?,
        terrain: server.terrain_count(),
        colliders: server.collider_count(),
        district_crc: crc32c(&serde_json::to_vec(&district)?),
        frames: vec![server.states()?],
        damage_before: server.damage().cloned().collect(),
        damage_after: Vec::new(),
    };
    while server.tick() < end {
        server.step()?;
        trace.frames.push(server.states()?);
    }
    trace.damage_after = server.damage().cloned().collect();
    if let Some(path) = save {
        let start = Instant::now();
        server.save(Path::new(path), &district)?;
        trace.save_ms = start.elapsed().as_secs_f64() * 1000.;
    }
    std::fs::write(output, serde_json::to_vec(&trace)?)?;
    println!(
        "SERVER pid={} ticks={}..{} bodies={} damage={} load_ms={:.2} save_ms={:.2}",
        trace.pid,
        trace.first,
        trace.last,
        trace.inventory.len(),
        trace.damage_after.len(),
        trace.load_ms,
        trace.save_ms
    );
    Ok(())
}
