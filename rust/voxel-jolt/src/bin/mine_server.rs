//! Trusted loopback authority for the Underflow reconnect experiment.
#[path = "mine_server/session.rs"]
mod session;
use session::{Session, CUTS, END, START};
use std::fs::{self, File};
use std::io::{BufWriter, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::time::{Duration, Instant};
use voxel_jolt::Result;

fn read_word(c: &mut TcpStream) -> Result<u32> {
    let mut value = [0; 4];
    c.read_exact(&mut value)?;
    Ok(u32::from_le_bytes(value))
}

fn peers(port: u16, count: usize, w: &mut Session, epoch: u32) -> Result<Vec<TcpStream>> {
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    listener.set_nonblocking(true)?;
    let mut joined = std::collections::BTreeMap::new();
    let start = Instant::now();
    println!("ready {epoch} {}", w.server.tick());
    while joined.len() < count {
        if start.elapsed() > Duration::from_secs(90) {
            return Err("join timeout".into());
        }
        let (mut client, _) = match listener.accept() {
            Ok(c) => c,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(3));
                continue;
            }
            Err(e) => return Err(e.into()),
        };
        client.set_nonblocking(false)?;
        client.set_nodelay(true)?;
        client.set_read_timeout(Some(Duration::from_secs(15)))?;
        client.set_write_timeout(Some(Duration::from_secs(15)))?;
        let role = read_word(&mut client)?;
        let world = read_word(&mut client)?;
        let previous = read_word(&mut client)?;
        let cursor = read_word(&mut client)?;
        let pending = read_word(&mut client)?;
        if role == 0
            || role as usize > count
            || joined.contains_key(&role)
            || !valid_hello(w, epoch, world, previous, cursor, pending, role)
        {
            continue;
        }
        // The controller resends the operation whose durable acknowledgement
        // was lost. Dispatch it through the same command gate as a new cut.
        if pending != 0 && w.command(pending)? {
            return Err("duplicate command applied".into());
        }
        joined.insert(role, client);
    }
    Ok(joined.into_values().collect())
}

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
        peers(port, count, &mut w, epoch)?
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
        for c in &mut sockets {
            c.write_all(&epoch.to_le_bytes())?;
            c.write_all(&u32::try_from(bytes.len())?.to_le_bytes())?;
            c.write_all(&bytes)?;
        }
        let cmd = CUTS
            .iter()
            .position(|&t| t == tick)
            .map_or(0, |i| i as u32 + 1);
        for (index, c) in sockets.iter_mut().enumerate() {
            let reply = [read_word(c)?, read_word(c)?, read_word(c)?];
            if reply != [epoch, tick as u32, if index == 0 { cmd } else { 0 }] {
                return Err("invalid cursor, epoch or input".into());
            }
        }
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
