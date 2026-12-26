//! Trusted loopback authority for the E5 bridge comparison.
#[path = "shared/rejoin.rs"]
mod rejoin;
#[path = "bridge_server/session.rs"]
mod session;
use session::{Session, BASE, END, SAVE};
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::Instant;
use voxel_jolt::Result;

fn hello(world: u32, epoch: u32, words: [u32; 4]) -> bool {
    match epoch {
        1 => words == [0; 4],
        2 => words == [world, 1, SAVE as u32 - 1, 0],
        _ => false,
    }
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [mode, folder, port, clients, identity] = args.as_slice() else {
        return Err("bridge_server reference|stop|resume|cold DIR PORT COUNT WORLD".into());
    };
    let dir = Path::new(folder);
    let count: usize = clients.parse()?;
    let world: u32 = identity.parse()?;
    let port = port.parse()?;
    if count > 3
        || world == 0
        || !matches!(mode.as_str(), "reference" | "stop" | "resume" | "cold")
        || (mode == "cold" && count != 0)
    {
        return Err("invalid experiment".into());
    }
    let epoch = if matches!(mode.as_str(), "resume" | "cold") {
        2
    } else {
        1
    };
    let now = Instant::now();
    let mut scene = if epoch == 2 {
        Session::recover(dir, world, mode == "cold")?
    } else {
        Session::new(world)?
    };
    println!("setup_us {}", now.elapsed().as_micros());
    let mut clients = if count == 0 {
        Vec::new()
    } else {
        rejoin::peers(
            port,
            count,
            epoch,
            scene.server.tick(),
            |id, prev, cursor, pending, _| Ok(hello(world, epoch, [id, prev, cursor, pending])),
        )?
    };
    let mut log = BufWriter::new(File::create(dir.join(format!("{mode}.jsonl")))?);
    loop {
        let tick = scene.server.tick();
        if epoch == 1 && (tick == BASE || tick == SAVE) {
            scene.save(dir)?;
            if mode == "stop" && tick == SAVE {
                log.flush()?;
                fs::write(dir.join("parked"), tick.to_string())?;
                loop {
                    std::thread::park();
                }
            }
        }
        let bytes = scene.frame()?;
        log.write_all(&bytes)?;
        log.write_all(b"\n")?;
        rejoin::exchange(&mut clients, epoch, tick, &bytes, 0)?;
        if tick == END {
            break;
        }
        scene.step()?;
    }
    log.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxel_core::destruction::rigid::Key;

    #[test]
    fn rejects_wrong_world_epoch_cursor_and_commands() {
        let valid = [12, 1, SAVE as u32 - 1, 0];
        assert!(hello(12, 1, [0; 4]));
        assert!(hello(12, 2, valid));
        for i in 0..4 {
            let mut bad = valid;
            bad[i] += 1;
            assert!(!hello(12, 2, bad));
        }
    }

    #[test]
    fn verify_before_resuming_and_keep_the_contact_solver() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut scene = Session::new(12)?;
        while scene.server.tick() < SAVE {
            if scene.server.tick() == BASE {
                scene.save(dir.path())?;
            }
            scene.step()?;
        }
        scene.save(dir.path())?;
        let bodies = scene.server.snapshot_bodies()?;
        assert_eq!(bodies.len(), 19);
        assert!(bodies.iter().all(|b| b.activation_tick == 159));
        assert!(bodies.iter().any(|b| b.linear[1] < -1.0));
        assert!(scene.server.contacts().count() > 0);
        assert!(Session::recover(dir.path(), 13, false).is_err());
        let mut restored = Session::recover(dir.path(), 12, false)?;
        loop {
            assert_eq!(scene.frame()?, restored.frame()?);
            if scene.server.tick() == END {
                break;
            }
            scene.step()?;
            restored.step()?;
        }
        let mut altered = Session::recover(dir.path(), 12, false)?;
        assert!(altered.server.push_host(Key {
            id: 10,
            generation: 1
        })?);
        altered.save(dir.path())?;
        assert!(Session::recover(dir.path(), 12, false).is_err());
        Ok(())
    }
}
