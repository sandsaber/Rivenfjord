//! Trusted loopback pilot. The controller leaves on the first debris contact.
//! A separate listener admits the late observer only when the region returns.
mod region;
use region::{Journal, Region, COMMANDS, DELAY, END, RETURN, SECOND};
use serde_json::json;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{BufWriter, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::time::{Duration, Instant};
use voxel_jolt::Result;

type Peers = BTreeMap<u32, TcpStream>;

fn words<const N: usize>(socket: &mut TcpStream) -> Result<[u32; N]> {
    let mut result = [0; N];
    for v in &mut result {
        let mut bytes = [0; 4];
        socket.read_exact(&mut bytes)?;
        *v = u32::from_le_bytes(bytes);
    }
    Ok(result)
}

fn hello(
    j: &mut Journal,
    t: u64,
    epoch: u32,
    [role, world, old, cursor, pending]: [u32; 5],
) -> Result<()> {
    let fresh = epoch == 1 || (role == 3 && t == RETURN);
    if fresh {
        if [world, old, cursor, pending] != [0; 4] {
            return Err("unexpected initial cursor".into());
        }
    } else {
        let boundary = if epoch == 2 {
            j.hit.ok_or("lost impact")?.tick
        } else {
            SECOND
        };
        if world != j.world
            || old != epoch - 1
            || u64::from(cursor) + 1 != boundary
            || pending != if role == 1 { j.applied() } else { 0 }
        {
            return Err("wrong authority, cursor or retry".into());
        }
        if pending != 0 && j.accept(pending, t)? {
            return Err("input applied twice".into());
        }
    }
    Ok(())
}

fn join(
    port: u16,
    roles: &[u32],
    peers: &mut Peers,
    j: &mut Journal,
    t: u64,
    epoch: u32,
) -> Result<()> {
    if roles.is_empty() {
        return Ok(());
    }
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    listener.set_nonblocking(true)?;
    let start = Instant::now();
    while roles.iter().any(|r| !peers.contains_key(r)) {
        if start.elapsed() > Duration::from_secs(90) {
            return Err("join timeout".into());
        }
        let (mut client, _) = match listener.accept() {
            Ok(c) => c,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(4));
                continue;
            }
            Err(e) => return Err(e.into()),
        };
        client.set_nonblocking(false)?;
        client.set_nodelay(true)?;
        client.set_read_timeout(Some(Duration::from_secs(20)))?;
        client.set_write_timeout(Some(Duration::from_secs(20)))?;
        let packet = words(&mut client)?;
        let role = packet[0];
        if !roles.contains(&role) || peers.contains_key(&role) {
            return Err("unexpected role".into());
        }
        hello(j, t, epoch, packet)?;
        println!("joined {role} {epoch} {t} retry {}", packet[4]);
        peers.insert(role, client);
    }
    Ok(())
}

fn log(file: &mut BufWriter<File>, bytes: &[u8]) -> Result<()> {
    file.write_all(bytes)?;
    file.write_all(b"\n")?;
    Ok(())
}

fn park(dir: &Path, epoch: u32, t: u64) -> Result<()> {
    fs::write(dir.join(format!("parked{epoch}")), t.to_string())?;
    loop {
        std::thread::park();
    }
}

fn run(mode: &str, dir: &Path, port: u16, count: u32, world: u32) -> Result<()> {
    let epoch = match mode {
        "reference" | "depart" => 1,
        "bridge" => 2,
        "finish" => 3,
        _ => return Err("mode".into()),
    };
    if !matches!(count, 0 | 1 | 3) || world == 0 || port > 65530 {
        return Err("invalid pilot".into());
    }
    let path = dir.join("region.jolt");
    let start = Instant::now();
    let (mut active, mut journal, mut t) = if epoch == 1 {
        (Some(Region::new()?), Journal::new(world), 0)
    } else {
        let (live, j) = Region::recover(&path, world, epoch - 1)?;
        let t = live.server.tick();
        (Some(live), j, t)
    };
    println!("setup_us {}", start.elapsed().as_micros());
    let mut wire = BufWriter::new(File::create(dir.join(format!("{mode}.wire")))?);
    let mut frames = BufWriter::new(File::create(dir.join(format!("{mode}.jsonl")))?);
    let mut peers = Peers::new();
    if epoch == 2 {
        // Verify the published region before allowing any client to resume.
        // Leave the archive as sole owner while the cameras are away.
        drop(active.take());
    }
    let roles: Vec<_> = (1..=count)
        .filter(|&r| match epoch {
            1 => r != 3,
            2 => r == 2,
            _ => true,
        })
        .collect();
    join(
        port + epoch as u16 - 1,
        &roles,
        &mut peers,
        &mut journal,
        t,
        epoch,
    )?;
    // The test clients subscribe to the same contact-triggered exit. Hold
    // the region until every initial viewer has explicitly armed departure.
    let mut viewers: u32 = if epoch == 2 {
        0
    } else {
        (1 << roles.len()) - 1
    };
    let mut leaving = 0;
    let mut ownership = BufWriter::new(File::create(dir.join(format!("{mode}.owners")))?);
    loop {
        if epoch == 2 && t == journal.hit.ok_or("no impact")?.tick + DELAY && count > 0 {
            join(port + 4, &[1], &mut peers, &mut journal, t, epoch)?;
        }
        if t == RETURN {
            if count > 0 && viewers == 0 {
                return Err("no viewer requested the return".into());
            }
            if active.is_none() {
                let started = Instant::now();
                let (mut live, mut saved) = Region::recover(&path, world, 1)?;
                if serde_json::to_value(&saved)? != serde_json::to_value(&journal)? {
                    return Err("region changed during absence".into());
                }
                // Keep off-screen audit states separate from the network heartbeat.
                while live.server.tick() < t {
                    log(&mut frames, &live.frame(&saved)?)?;
                    live.step(&mut saved)?;
                }
                println!("catchup_us {}", started.elapsed().as_micros());
                active = Some(live);
            }
            if count == 3 {
                join(port + 3, &[3], &mut peers, &mut journal, t, epoch)?;
                viewers |= 4;
            }
        }
        let hidden = journal.away(t);
        let first = journal.hit.is_some_and(|h| h.tick == t);
        if first {
            viewers &= !leaving;
        }
        if hidden && viewers != 0 {
            return Err("viewer still holds the region".into());
        }
        if (mode == "depart" && first) || (mode == "bridge" && t == SECOND) {
            let start = Instant::now();
            let live = active.take().ok_or("no region to save")?;
            live.save(&journal, &path)?;
            let bodies = live.server.states()?.len();
            let terrain = live.server.terrain_count();
            drop(live);
            println!(
                "published {t} {bodies} {terrain} save_us {}",
                start.elapsed().as_micros()
            );
            frames.flush()?;
            wire.flush()?;
            ownership.flush()?;
            return park(dir, epoch, t);
        }
        writeln!(ownership, "{t} {viewers} {}", u8::from(active.is_some()))?;
        let state = if let Some(live) = &active {
            if live.server.tick() != t {
                return Err("clock drift".into());
            }
            let bytes = live.frame(&journal)?;
            log(&mut frames, &bytes)?;
            Some(bytes)
        } else {
            None
        };
        let packet = if hidden {
            serde_json::to_vec(
                &json!({"tick":t,"journal":journal,"away":true,"ack":journal.ack()}),
            )?
        } else {
            state.ok_or("unowned world")?
        };
        log(&mut wire, &packet)?;
        for peer in peers.values_mut() {
            peer.write_all(&epoch.to_le_bytes())?;
            peer.write_all(&u32::try_from(packet.len())?.to_le_bytes())?;
            peer.write_all(&packet)?;
        }
        let seq = COMMANDS
            .iter()
            .position(|&at| at == t)
            .map_or(0, |i| i as u32 + 1);
        for (&role, client) in &mut peers {
            // All initial viewers arm departure, then return on tick 156.
            let view = match t {
                72 => 1,
                155 => 2,
                _ => 0,
            };
            let reply = words::<4>(client)?;
            if reply != [epoch, t as u32, if role == 1 { seq } else { 0 }, view] {
                return Err("unexpected client action".into());
            }
            match reply[3] {
                1 => leaving |= 1 << (role - 1),
                2 => viewers |= 1 << (role - 1),
                _ => {}
            }
        }
        if t == END {
            break;
        }
        if let Some(live) = &mut active {
            if seq != 0 && !live.command(&mut journal, seq)? {
                return Err("missing command".into());
            }
            live.step(&mut journal)?;
        } else if !hidden || seq != 0 {
            return Err("invalid dormant step".into());
        }
        t += 1;
        if t == RETURN - DELAY && journal.hit.is_none() {
            return Err("no contact before return".into());
        }
    }
    frames.flush()?;
    wire.flush()?;
    ownership.flush()?;
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [mode, dir, port, clients, world] = args.as_slice() else {
        return Err("rift_server reference|depart|bridge|finish DIR PORT COUNT WORLD".into());
    };
    run(
        mode,
        Path::new(dir),
        port.parse()?,
        clients.parse()?,
        world.parse()?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxel_core::destruction::rigid::Key;

    #[test]
    fn two_handoffs_retain_every_contact_and_reject_duplicate_edits() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("region.jolt");
        assert!(Region::recover(&path, 42, 1).is_err());
        let mut original = Region::new()?;
        let mut j = Journal::new(42);
        let mut trial = Region::new()?;
        let mut copy = j.clone();
        let mut saves = 0;
        for t in 0..=END {
            if j.hit.is_some_and(|h| h.tick == t) || t == SECOND {
                saves += 1;
                trial.save(&copy, &path)?;
                drop(trial);
                assert!(Region::recover(&path, 41, saves).is_err());
                assert!(Region::recover(&path, 42, 3 - saves).is_err());
                (trial, copy) = Region::recover(&path, 42, saves)?;
                assert!(!trial.command(&mut copy, saves)?);
                let mut hello_packet = [1, 42, saves, t as u32 - 1, saves];
                hello(&mut copy, t, saves + 1, hello_packet)?;
                hello_packet[0] = 2;
                assert!(hello(&mut copy, t, saves + 1, hello_packet).is_err());
                hello_packet[0] = 1;
                hello_packet[3] -= 1;
                assert!(hello(&mut copy, t, saves + 1, hello_packet).is_err());
            }
            assert_eq!(trial.frame(&copy)?, original.frame(&j)?);
            if let Some(i) = COMMANDS.iter().position(|&x| x == t) {
                let seq = i as u32 + 1;
                assert!(original.command(&mut j, seq)?);
                assert!(trial.command(&mut copy, seq)?);
            }
            original.step(&mut j)?;
            trial.step(&mut copy)?;
        }
        assert_eq!(saves, 2);
        assert_eq!(j.applied(), 3);
        Ok(())
    }

    #[test]
    fn damaged_or_unrecorded_state_never_becomes_live() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("region.jolt");
        let mut trial = Region::new()?;
        let mut j = Journal::new(42);
        while j.hit.is_none() && trial.server.tick() < RETURN {
            if trial.server.tick() == COMMANDS[0] {
                trial.command(&mut j, 1)?;
            }
            trial.step(&mut j)?;
        }
        assert!(j.hit.is_some());
        assert!(trial.server.push_host(Key {
            id: 1,
            generation: 1
        })?);
        trial.save(&j, &path)?;
        assert!(Region::recover(&path, 42, 1).is_err());
        let mut raw = fs::read(&path)?;
        raw[15] ^= 1;
        fs::write(&path, raw)?;
        assert!(Region::recover(&path, 42, 1).is_err());
        Ok(())
    }
}
