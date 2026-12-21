//! Run a solver-independent scene without Godot. With no arguments this
//! exercises a contact, a live excavation and a generation change.
#[path = "../../scripts/physics/replay.rs"]
mod replay;
use replay::{Backend, Ground, Result};
use voxel_rapier::{Body, Key, Server, State, HZ};

struct Replay {
    server: Server,
    motion_only: bool,
}

impl Backend for Replay {
    fn install(&mut self, bodies: Vec<Body>) -> Result<()> {
        self.server.replace(&[], bodies)?;
        Ok(())
    }
    fn terrain(&mut self, m: Ground) -> Result<()> {
        self.server
            .replace_terrain(m.id, m.revision, m.origin, m.faces)?;
        Ok(())
    }
    fn advance(&mut self) -> Result<Option<usize>> {
        if self.motion_only {
            self.server.step_motion();
            Ok(None)
        } else {
            Ok(Some(self.server.step().len()))
        }
    }
    fn sample(&self) -> Result<Vec<State>> {
        Ok(self.server.states())
    }
    fn counts(&self) -> (usize, usize) {
        (self.server.collider_count(), 0)
    }
}

fn demo() -> std::result::Result<(), String> {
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

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [] => demo()?,
        [input, output] | [input, output, _] => {
            let motion_only = args.len() == 3;
            let threads = if motion_only {
                let n: u32 = args[2].to_str().ok_or("invalid threads")?.parse()?;
                if n == 0 || (!cfg!(feature = "parallel") && n != 1) {
                    return Err("invalid concurrency or missing parallel feature".into());
                }
                // The binary has not started the Rayon pool yet.
                std::env::set_var("RAYON_NUM_THREADS", n.to_string());
                n
            } else if cfg!(feature = "parallel") {
                std::env::var("RAYON_NUM_THREADS")
                    .ok()
                    .and_then(|n| n.parse().ok())
                    .unwrap_or_default()
            } else {
                1
            };
            let replay = Replay {
                server: Server::new(64),
                motion_only,
            };
            replay::replay(
                replay,
                format!("Rapier {}", rapier3d::VERSION),
                HZ,
                threads,
                input,
                output,
            )?;
        }
        _ => {
            return Err("usage: rigid_server [scene.json trace.json [motion-only-threads]]".into())
        }
    }
    Ok(())
}
