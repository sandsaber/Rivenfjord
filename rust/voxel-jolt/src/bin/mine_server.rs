//! Trusted loopback authority for the Underflow reconnect experiment.
#[path = "mine_server/session.rs"]
mod session;
use session::{Session, CUTS, END, START};
use std::fs::{self, File};
use std::io::{BufWriter, Write};
#[path = "shared/rejoin.rs"]
mod rejoin;
use std::path::Path;
use std::time::Instant;
use voxel_jolt::Result;

fn valid_hello(
    w: &Session,
    epoch: u32,
    world: u32,
    previous: u32,
    cursor: u32,
    pending: u32,
    role: u32,
) -> bool {
    match epoch {
        1 => [world, previous, cursor, pending] == [0; 4],
        2 => {
            world == w.id
                && previous == 1
                && u64::from(cursor) + 1 == w.server.tick()
                && pending == u32::from(role == 1)
                && w.applied == 1
        }
        _ => false,
    }
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [mode, folder, port, clients, identity] = args.as_slice() else {
        return Err("mine_server reference|stop|resume|cold|probe DIR PORT COUNT WORLD".into());
    };
    let dir = Path::new(folder);
    let count: usize = clients.parse()?;
    let id: u32 = identity.parse()?;
    let port = port.parse()?;
    let resume = matches!(mode.as_str(), "resume" | "cold");
    if count > 3
        || id == 0
        || !matches!(
            mode.as_str(),
            "reference" | "stop" | "resume" | "cold" | "probe"
        )
    {
        return Err("invalid experiment".into());
    }
    let epoch = if resume { 2 } else { 1 };
    let now = Instant::now();
    let mut w = if resume {
        Session::recover(dir, mode == "cold")?
    } else {
        Session::new(id, dir)?
    };
    if w.id != id {
        return Err("world mismatch".into());
    }
    println!("setup_us {}", now.elapsed().as_micros());
    let mut sockets = if count == 0 {
        Vec::new()
    } else {
        rejoin::peers(
            port,
            count,
            epoch,
            w.server.tick(),
            |world, previous, cursor, pending, role| {
                if !valid_hello(&w, epoch, world, previous, cursor, pending, role) {
                    return Ok(false);
                }
                if pending != 0 && w.command(pending)? {
                    return Err("duplicate command applied".into());
                }
                Ok(true)
            },
        )?
    };
    let mut log = BufWriter::new(File::create(dir.join(format!("{mode}.jsonl")))?);
    loop {
        let tick = w.server.tick();
        if w.contact.is_some_and(|hit| hit.tick == tick) && !resume {
            let start = Instant::now();
            w.save(dir)?;
            println!("impact {} save_us {}", tick, start.elapsed().as_micros());
            if mode == "stop" {
                log.flush()?;
                fs::write(dir.join("parked"), tick.to_string())?;
                loop {
                    std::thread::park();
                }
            }
        }
        let bytes = w.frame()?;
        log.write_all(&bytes)?;
        log.write_all(b"\n")?;
        let cmd = CUTS
            .iter()
            .position(|&t| t == tick)
            .map_or(0, |i| i as u32 + 1);
        rejoin::exchange(&mut sockets, epoch, tick, &bytes, cmd)?;
        if tick == END {
            break;
        }
        if cmd > 0 && !w.command(cmd)? {
            return Err("missing command".into());
        }
        w.step()?;
        if tick >= CUTS[1] - 1 && w.contact.is_none() {
            return Err("no debris impact".into());
        }
    }
    log.flush()?;
    println!("complete {START} {END}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxel_core::destruction::rigid::Key;

    fn impact(dir: &Path) -> Result<Session> {
        let mut world = Session::new(42, dir)?;
        assert!(world.command(1).is_err());
        while world.server.tick() < CUTS[0] {
            world.step()?;
        }
        assert!(world.command(2).is_err());
        assert!(world.command(1)?);
        while world.contact.is_none() && world.server.tick() < CUTS[1] {
            world.step()?;
        }
        world.save(dir)?;
        Ok(world)
    }

    #[test]
    fn replay_keeps_the_live_contact_solver_and_accepts_the_next_edit() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut world = impact(dir.path())?;
        let mut warm = Session::recover(dir.path(), false)?;
        let mut cold = Session::recover(dir.path(), true)?;
        assert_eq!(cold.frame()?, world.frame()?);
        assert!(!warm.command(1)?);
        assert_eq!(warm.frame()?, world.frame()?);
        let mut diverged = false;
        while world.server.tick() < END {
            if world.server.tick() == CUTS[1] {
                for s in [&mut world, &mut warm, &mut cold] {
                    assert!(s.command(2)?);
                }
            }
            world.step()?;
            warm.step()?;
            cold.step()?;
            let reference = world.frame()?;
            assert_eq!(warm.frame()?, reference);
            diverged |= cold.frame()? != reference;
        }
        assert!(diverged);
        Ok(())
    }

    #[test]
    fn reject_other_world_and_unrecorded_impulse() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut world = impact(dir.path())?;
        assert!(world.server.push_host(Key {
            id: 1,
            generation: 1
        })?);
        world.save(dir.path())?;
        assert!(Session::recover(dir.path(), false).is_err());
        let other = tempfile::tempdir()?;
        let _other = Session::new(43, other.path())?;
        fs::copy(other.path().join("base.jolt"), dir.path().join("base.jolt"))?;
        assert!(Session::recover(dir.path(), false).is_err());
        Ok(())
    }

    #[test]
    fn reject_wrong_identity_epoch_cursor_or_pending_action() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let w = impact(dir.path())?;
        let cursor = w.server.tick() as u32 - 1;
        assert!(valid_hello(&w, 2, 42, 1, cursor, 1, 1));
        assert!(valid_hello(&w, 2, 42, 1, cursor, 0, 2));
        assert!(!valid_hello(&w, 2, 43, 1, cursor, 1, 1));
        assert!(!valid_hello(&w, 2, 42, 2, cursor, 1, 1));
        assert!(!valid_hello(&w, 2, 42, 1, cursor - 1, 1, 1));
        assert!(!valid_hello(&w, 2, 42, 1, cursor, 1, 2));
        assert!(!valid_hello(&w, 2, 42, 1, cursor, 2, 1));
        Ok(())
    }
}
