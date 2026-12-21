//! Run a solver-independent scene without Godot. With no arguments this
//! exercises a contact, a live excavation and a generation change.
use serde::{Deserialize, Serialize};
use std::time::Instant;
use voxel_rapier::{Body, Key, Point, Server, State, HZ};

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
    steps: u64,
    bodies: Vec<Body>,
    terrain: Vec<Ground>,
}

#[derive(Serialize)]
struct Trace {
    engine: String,
    hz: u32,
    times_us: Vec<f64>,
    frames: Vec<Vec<State>>,
    contacts: usize,
    colliders: usize,
}

fn replay(scene: Scene) -> Result<Trace, String> {
    let mut server = Server::new(64);
    server.replace(&[], scene.bodies)?;
    let mut terrain = scene.terrain.into_iter().peekable();
    let mut trace = Trace {
        engine: format!("Rapier {}", rapier3d::VERSION),
        hz: HZ,
        times_us: Vec::new(),
        frames: vec![server.states()],
        contacts: 0,
        colliders: 0,
    };
    for tick in 0..scene.steps {
        while let Some(mesh) = terrain.next_if(|m| m.tick == tick) {
            server.replace_terrain(mesh.id, mesh.revision, mesh.origin, mesh.faces)?;
        }
        let start = Instant::now();
        let hits = server.step();
        trace.times_us.push(start.elapsed().as_secs_f64() * 1e6);
        trace.contacts += hits.len();
        let states = server.states();
        if states.iter().any(|s| {
            s.position
                .iter()
                .chain(&s.rotation)
                .chain(&s.angular)
                .chain(&s.linear)
                .any(|x| !x.is_finite())
        }) {
            return Err("non-finite solver state".into());
        }
        trace.frames.push(states);
    }
    if terrain.next().is_some() {
        return Err("unordered or late terrain change".into());
    }
    trace.colliders = server.collider_count();
    println!(
        "{} {} ticks={} bodies={} colliders={} contacts={}",
        trace.engine,
        scene.name,
        server.tick(),
        trace.frames[0].len(),
        trace.colliders,
        trace.contacts
    );
    Ok(trace)
}

fn demo() -> Result<(), String> {
    let mut server = Server::new(64);
    let floor = vec![
        [-5., 0., -5.],
        [5., 0., 5.],
        [5., 0., -5.],
        [-5., 0., -5.],
        [-5., 0., 5.],
        [5., 0., 5.],
    ];
    server.replace_terrain(1, 1, [0.; 3], floor)?;
    let key = Key {
        id: 1,
        generation: 1,
    };
    server.replace(
        &[],
        vec![Body::cuboid(key, 0, [0., 4., 0.], [0.5; 3], 100.)],
    )?;
    let mut speed = 0.0_f32;
    for _ in 0..240 {
        for hit in server.step() {
            speed = speed.max(hit.closing_speed);
        }
    }
    let rest = server.state(key).ok_or("lost body")?;
    if speed < 5. || (rest.position[1] - 0.5).abs() > 0.03 || !rest.sleeping {
        return Err(format!(
            "drop did not settle: {rest:?}, max contact speed {speed}"
        ));
    }
    server.replace_terrain(1, 2, [0.; 3], vec![])?;
    for _ in 0..30 {
        server.step();
    }
    if server.state(key).ok_or("lost body")?.position[1] > 0. {
        return Err("stale floor retained after excavation".into());
    }
    let next = Key {
        id: 1,
        generation: 2,
    };
    server.replace(
        &[key],
        vec![Body::cuboid(
            next,
            server.tick(),
            [0., 3., 0.],
            [0.5; 3],
            100.,
        )],
    )?;
    if server.state(key).is_some() || server.state(next).is_none() || server.collider_count() != 1 {
        return Err("incorrect ownership after swap".into());
    }
    println!(
        "RIGID SERVER OK Rapier {} tick={} speed={speed:.3} m/s",
        rapier3d::VERSION,
        server.tick()
    );
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [] => demo()?,
        [input, output] => {
            let scene = serde_json::from_slice(&std::fs::read(input)?)?;
            let trace = replay(scene)?;
            std::fs::write(output, serde_json::to_vec(&trace)?)?;
        }
        _ => return Err("usage: rigid_server [scene.json trace.json]".into()),
    }
    Ok(())
}
