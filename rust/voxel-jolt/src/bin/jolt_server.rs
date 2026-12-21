#[path = "../../../scripts/physics/replay.rs"]
mod replay;

use replay::{Backend, Ground, Result};
use voxel_core::destruction::rigid::{Body, State};
use voxel_jolt::{Server, HZ};

impl Backend for Server {
    fn install(&mut self, bodies: Vec<Body>) -> Result<()> {
        self.replace(&[], bodies)
    }
    fn terrain(&mut self, m: Ground) -> Result<()> {
        self.replace_terrain(m.id, m.revision, m.origin, m.faces)
    }
    fn advance(&mut self) -> Result<Option<usize>> {
        self.step()?;
        Ok(None)
    }
    fn sample(&self) -> Result<Vec<State>> {
        self.states()
    }
    fn counts(&self) -> (usize, usize) {
        (self.collider_count(), self.dropped_triangles())
    }
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [a, b, c] = args.as_slice() else {
        return Err("usage: jolt_server scene.json trace.json threads".into());
    };
    if a == "--prepare-castle" {
        // Castles come from Godot with clockwise front faces. The five
        // synthetic controls already have counter-clockwise front faces.
        let mut scene: replay::Scene = serde_json::from_slice(&std::fs::read(b)?)?;
        let mut removed = 0;
        for mesh in &mut scene.terrain {
            for triangle in mesh.faces.chunks_exact_mut(3) {
                triangle.swap(1, 2);
            }
            if !mesh.faces.is_empty() {
                removed += voxel_jolt::filter_mesh(&mut mesh.faces)?;
            }
        }
        std::fs::write(c, serde_json::to_vec(&scene)?)?;
        println!("{removed}");
        return Ok(());
    }
    let threads = c.to_str().ok_or("invalid threads")?.parse()?;
    replay::replay(
        Server::new(64, threads)?,
        "Jolt 5.7.0".into(),
        HZ,
        threads,
        a,
        b,
    )
}
