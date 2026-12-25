//! Lockstep transport for trusted loopback recovery experiments.
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};
use voxel_jolt::Result;

fn read_word(c: &mut TcpStream) -> Result<u32> {
    let mut value = [0; 4];
    c.read_exact(&mut value)?;
    Ok(u32::from_le_bytes(value))
}

pub fn peers(
    port: u16,
    count: usize,
    epoch: u32,
    tick: u64,
    mut accept: impl FnMut(u32, u32, u32, u32, u32) -> Result<bool>,
) -> Result<Vec<TcpStream>> {
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    listener.set_nonblocking(true)?;
    let mut joined = std::collections::BTreeMap::new();
    let start = Instant::now();
    println!("ready {epoch} {tick}");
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
            || !accept(world, previous, cursor, pending, role)?
        {
            continue;
        }
        joined.insert(role, client);
    }
    Ok(joined.into_values().collect())
}

pub fn exchange(
    sockets: &mut [TcpStream],
    epoch: u32,
    tick: u64,
    bytes: &[u8],
    cmd: u32,
) -> Result<()> {
    for c in sockets.iter_mut() {
        c.write_all(&epoch.to_le_bytes())?;
        c.write_all(&u32::try_from(bytes.len())?.to_le_bytes())?;
        c.write_all(bytes)?;
    }
    for (index, c) in sockets.iter_mut().enumerate() {
        let reply = [read_word(c)?, read_word(c)?, read_word(c)?];
        if reply != [epoch, tick as u32, if index == 0 { cmd } else { 0 }] {
            return Err("invalid cursor, epoch or input".into());
        }
    }
    Ok(())
}
