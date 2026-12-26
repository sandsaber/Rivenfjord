//! The Deep Shift slot format, shared with demo/mine/shift_store.gd.
use std::{
    fs,
    io::{self, Read, Write},
    path::Path,
};
use voxel_core::destruction::mine::Mine;

const ORDER: [usize; 17] = [8, 9, 0, 1, 2, 3, 4, 5, 6, 7, 10, 11, 12, 13, 14, 15, 16];
const LIMIT: u64 = 1_000_000;

fn decode(mut bytes: &[u8]) -> Option<Mine> {
    let mut parts = vec![Vec::new(); 17];
    for id in ORDER {
        let (size, rest) = bytes.split_first_chunk::<4>()?;
        let n = u32::from_le_bytes(*size) as usize;
        let (part, tail) = rest.split_at_checked(n)?;
        parts[id] = part.to_vec();
        bytes = tail;
    }
    if !bytes.is_empty() {
        return None;
    }
    Mine::restore(&parts)
}

pub fn load(dir: &Path) -> io::Result<Option<(Mine, usize)>> {
    load_slots(dir, true)
}

// A valid world repeats its tick in every page. Read the newest candidate
// first, preserving slot zero on ties. A bad hint cannot bypass validation.
pub(super) fn load_slots(dir: &Path, newest_first: bool) -> io::Result<Option<(Mine, usize)>> {
    let mut found = false;
    let mut candidates = Vec::new();
    for slot in 0..2 {
        let path = dir.join(format!("shift.{slot}"));
        if !path.try_exists()? {
            continue;
        }
        found = true;
        let mut data = Vec::new();
        fs::File::open(path)?
            .take(LIMIT + 1)
            .read_to_end(&mut data)?;
        if data.len() as u64 > LIMIT {
            continue;
        }
        let tick = if newest_first {
            let Some((size, rest)) = data.split_first_chunk::<4>() else {
                continue;
            };
            let Some(tick) = rest
                .get(..u32::from_le_bytes(*size) as usize)
                .and_then(Mine::saved_page_tick)
            else {
                continue;
            };
            tick
        } else {
            0
        };
        candidates.push((tick, slot, data));
    }
    candidates.sort_by_key(|(tick, _, _)| std::cmp::Reverse(*tick));
    let mut best: Option<(Mine, usize)> = None;
    for (_, slot, bytes) in candidates {
        if let Some(mine) = decode(&bytes) {
            if newest_first {
                return Ok(Some((mine, slot)));
            }
            if best.as_ref().is_none_or(|(m, _)| m.tick() < mine.tick()) {
                best = Some((mine, slot));
            }
        }
    }
    if found && best.is_none() {
        return Err(io::Error::other("no valid Deep Shift checkpoint"));
    }
    Ok(best)
}

pub fn save(dir: &Path, mine: &Mine, slot: usize) -> io::Result<()> {
    let parts = mine
        .snapshot()
        .ok_or_else(|| io::Error::other("invalid mine snapshot"))?;
    write_parts(dir, slot, parts, false)
}

pub(super) fn write_parts(
    dir: &Path,
    slot: usize,
    parts: Vec<Vec<u8>>,
    interrupt: bool,
) -> io::Result<()> {
    // Crash replay reads shift.tmp after interruption. Serialize publishers
    // on a separate inode that survives the rename.
    let lock = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("shift.lock"))?;
    lock.try_lock()?;
    let tmp = dir.join("shift.tmp");
    let mut file = fs::File::create(&tmp)?;
    for id in ORDER {
        let bytes = &parts[id];
        file.write_all(&(bytes.len() as u32).to_le_bytes())?;
        file.write_all(bytes)?;
        if interrupt {
            // Isolated crash replay only. Keep the file open until the host
            // captures the last visible frame and terminates the process.
            file.sync_all()?;
            fs::write(dir.join("partial"), b"first record")?;
            std::thread::sleep(std::time::Duration::from_secs(10));
            return Err(io::Error::other("crash replay timed out"));
        }
    }
    file.sync_all()?;
    drop(file);
    fs::rename(tmp, dir.join(format!("shift.{slot}")))?;
    #[cfg(unix)]
    fs::File::open(dir)?.sync_all()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn torn_or_corrupt_latest_slot_cannot_replace_the_last_commit() {
        let dir = std::env::temp_dir().join(format!("riven-slots-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let mut m = Mine::default();
        m.focus(32, false).unwrap();
        save(&dir, &m, 0).unwrap();
        m.dig([7, 1, 31], [9, 7, 33]).unwrap();
        m.advance_play(0).unwrap();
        save(&dir, &m, 1).unwrap();
        assert_eq!(load(&dir).unwrap().unwrap().0.snapshot(), m.snapshot());
        let mut data = fs::read(dir.join("shift.1")).unwrap();
        data[8] ^= 1;
        for bytes in [&data[..], &data[..20], &[255; 4]] {
            fs::write(dir.join("shift.1"), bytes).unwrap();
            assert_eq!(load(&dir).unwrap().unwrap().0.tick(), 0);
        }
        fs::write(dir.join("shift.0"), []).unwrap();
        assert!(load(&dir).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
