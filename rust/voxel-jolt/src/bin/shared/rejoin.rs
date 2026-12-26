//! Lockstep transport for trusted loopback recovery experiments.
#[path = "hello.rs"]
mod hello;

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;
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
    let mut hellos = hello::Hellos::bind(port, Duration::from_secs(15))?;
    let mut joined = std::collections::BTreeMap::new();
    println!("ready {epoch} {tick}");
    while joined.len() < count {
        let ([role, world, previous, cursor, pending], client) = hellos.next()?;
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
