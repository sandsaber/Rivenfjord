//! Shared native replay harness. Both adapters see the same scene, step
//! clock, sampling order and output buffers. No graphics or engine host.
use serde::{Deserialize, Serialize};
use std::time::Instant;
use voxel_core::destruction::rigid::{Body, Point, State};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Deserialize, Serialize)]
pub struct Ground {
    pub id: u64,
    pub tick: u64,
    pub revision: u64,
    pub origin: Point,
    pub faces: Vec<Point>,
}

#[derive(Deserialize, Serialize)]
pub struct Scene {
    name: String,
    steps: u64,
    bodies: Vec<Body>,
    pub terrain: Vec<Ground>,
}

#[derive(Serialize)]
struct Trace {
    engine: String,
    hz: u32,
    threads: u32,
    times_us: Vec<f64>,
    frames: Vec<Vec<State>>,
    contacts: Option<usize>,
    colliders: usize,
    dropped_triangles: usize,
}

pub trait Backend {
    fn install(&mut self, bodies: Vec<Body>) -> Result<()>;
    fn terrain(&mut self, mesh: Ground) -> Result<()>;
    fn advance(&mut self) -> Result<Option<usize>>;
    fn sample(&self) -> Result<Vec<State>>;
    fn counts(&self) -> (usize, usize);
}

pub fn replay(
    mut server: impl Backend,
    engine: String,
    hz: u32,
    threads: u32,
    input: &std::ffi::OsStr,
    output: &std::ffi::OsStr,
) -> Result<()> {
    let scene: Scene = serde_json::from_slice(&std::fs::read(input)?)?;
    server.install(scene.bodies)?;
    let mut terrain = scene.terrain.into_iter().peekable();
    let mut trace = Trace {
        engine,
        hz,
        threads,
        times_us: Vec::new(),
        frames: vec![server.sample()?],
        contacts: None,
        colliders: 0,
        dropped_triangles: 0,
    };
    for tick in 0..scene.steps {
        while let Some(mesh) = terrain.next_if(|m| m.tick == tick) {
            server.terrain(mesh)?;
        }
        let start = Instant::now();
        let hits = server.advance()?;
        trace.times_us.push(start.elapsed().as_secs_f64() * 1e6);
        if let Some(count) = hits {
            *trace.contacts.get_or_insert(0) += count;
        }
        let states = server.sample()?;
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
    (trace.colliders, trace.dropped_triangles) = server.counts();
    println!(
        "{} {} ticks={} bodies={} colliders={} dropped_triangles={} contacts={:?}",
        trace.engine,
        scene.name,
        scene.steps,
        trace.frames[0].len(),
        trace.colliders,
        trace.dropped_triangles,
        trace.contacts
    );
    std::fs::write(output, serde_json::to_vec(&trace)?)?;
    Ok(())
}
