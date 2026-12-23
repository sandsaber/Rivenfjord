//! Lossless snapshots in slot order for one ownership revision. Each little-endian
//! record includes its slot so deltas can carry any subset of the hosts.
use super::{line, Owner};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::Serialize;
use voxel_core::destruction::rigid::State;
use voxel_core::streams::region::checksum::Crc32c;
use voxel_jolt::Result;

const RECORD_LEN: usize = 54;
type Record = [u8; RECORD_LEN];

pub(super) struct Snapshot {
    pub tick: u64,
    pub revision: Option<u32>,
    pub hash: String,
    pub cellar: Option<Vec<u8>>,
    pub town: Option<Vec<u8>>,
    records: Vec<Record>,
}

#[derive(Serialize)]
struct PackedFrame<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    epoch: u64,
    tick: u64,
    base: i64,
    peers: usize,
    damage: usize,
    hash: &'a str,
    data: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    revision: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cellar: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    town: Option<String>,
    // Always last. The receiver checks the exact JSON array without rounding floats.
    #[serde(skip_serializing_if = "Option::is_none")]
    owners: Option<&'a [Owner]>,
}

// Keep the seven-byte header. A set bit names a changed 28-byte block in
// the ordered record stream. A join, a new size or a lost base sends it all.
fn encode_town(city: &[u8], base: Option<&[u8]>) -> String {
    if let Some(old) = base.filter(|b| b.len() == city.len() && city.len() > 7 && b[6] == city[6]) {
        let chunks = city[7..].chunks(28);
        let mut delta = city[..7].to_vec();
        delta[4] |= 128;
        delta.resize(7 + chunks.len().div_ceil(8), 0);
        for (i, (new, last)) in chunks.zip(old[7..].chunks(28)).enumerate() {
            if new != last {
                delta[7 + i / 8] |= 1 << (i % 8);
                delta.extend(new);
            }
        }
        if delta.len() < city.len() {
            return STANDARD.encode(delta);
        }
    }
    STANDARD.encode(city)
}

impl Snapshot {
    #[cfg(test)]
    pub fn from_states(tick: u64, states: &[State], layout: Option<(u32, u32)>) -> Result<Self> {
        Self::with_cellar(tick, states, layout, None, None)
    }

    pub fn with_cellar(
        tick: u64,
        states: &[State],
        layout: Option<(u32, u32)>,
        cellar: Option<Vec<u8>>,
        town: Option<Vec<u8>>,
    ) -> Result<Self> {
        let mut records = Vec::with_capacity(states.len());
        for (slot, state) in states.iter().enumerate() {
            let mut record = [0; RECORD_LEN];
            record[0] = u8::try_from(slot)?;
            for (dst, value) in record[1..53].chunks_exact_mut(4).zip(
                state
                    .position
                    .into_iter()
                    .chain(state.rotation)
                    .chain(state.linear)
                    .chain(state.angular),
            ) {
                dst.copy_from_slice(&value.to_le_bytes());
            }
            record[53] = u8::from(state.sleeping);
            records.push(record);
        }
        let mut checksum = Crc32c::new();
        if let Some((revision, owners_crc)) = layout {
            checksum.update(&revision.to_le_bytes());
            checksum.update(&owners_crc.to_le_bytes());
        }
        if let Some(bytes) = &cellar {
            checksum.update(bytes);
        }
        if let Some(bytes) = &town {
            checksum.update(bytes);
        }
        checksum.update(records.as_flattened());
        let hash = format!("{:08x}", checksum.finish());
        Ok(Self {
            tick,
            revision: layout.map(|r| r.0),
            hash,
            records,
            cellar,
            town,
        })
    }

    pub fn packet(
        &self,
        epoch: u64,
        peers: usize,
        damage: usize,
        base: Option<&Self>,
        owners: &[Owner],
        district: bool,
    ) -> Result<Vec<u8>> {
        // An independent pane hit can change the mask without a body split.
        fn mask(s: &Snapshot) -> Option<&[u8]> {
            s.cellar
                .as_ref()
                .map(|b| &b[super::super::cellar::header_len(b)..])
        }
        let base = base.filter(|old| old.revision == self.revision && mask(old) == mask(self));
        let mut data = Vec::new();
        for (slot, record) in self.records.iter().enumerate() {
            if base.is_none_or(|old| old.records[slot] != *record) {
                data.extend_from_slice(record);
            }
        }
        line(&PackedFrame {
            kind: "packed",
            epoch,
            tick: self.tick,
            base: base.map_or(-1, |old| old.tick as i64),
            peers,
            damage,
            hash: &self.hash,
            data: STANDARD.encode(data),
            town: self.town.as_ref().map(|city| {
                encode_town(
                    city,
                    base.filter(|_| district).and_then(|b| b.town.as_deref()),
                )
            }),
            cellar: self.cellar.as_ref().map(|bytes| {
                STANDARD.encode(if base.is_none() {
                    bytes
                } else {
                    &bytes[..super::super::cellar::header_len(bytes)]
                })
            }),
            revision: self.revision,
            owners: (self.revision.is_some() && base.is_none()).then_some(owners),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    use voxel_core::destruction::rigid::Key;
    use voxel_core::streams::region::checksum::crc32c;

    fn state(id: u64) -> State {
        State {
            key: Key { id, generation: 1 },
            tick: 0,
            position: [1.234567, -0.02, -0.],
            rotation: [0., 0., 0., 1.],
            linear: [2., 3., 4.],
            angular: [5., 6., 7.],
            sleeping: true,
        }
    }

    fn read(bytes: &[u8]) -> Result<(Value, Vec<u8>)> {
        let value: Value = serde_json::from_slice(bytes)?;
        let data = STANDARD.decode(value["data"].as_str().ok_or("missing payload")?)?;
        Ok((value, data))
    }

    #[test]
    fn town_delta_copies_unchanged_bytes_only_from_an_equal_layout() -> Result<()> {
        let old = [0; 7 + 9 + 28 * 10];
        let mut new = old;
        new[0] = 3;
        new[295] = 1;
        let delta = STANDARD.decode(encode_town(&new, Some(&old)))?;
        assert_eq!(&delta[4..9], &[128, 0, 0, 0, 4]);
        assert_eq!(&delta[9..], &new[287..]);
        assert_eq!(STANDARD.decode(encode_town(&new, None))?, new);
        assert_eq!(STANDARD.decode(encode_town(&new, Some(&old[..10])))?, new);
        Ok(())
    }

    #[test]
    fn new_layout_replaces_the_base_and_binds_the_receipt() -> Result<()> {
        let first = Snapshot::from_states(3, &[state(1)], Some((0, 7)))?;
        let states = [state(1), state(2)];
        let owners = states
            .iter()
            .map(|s| Owner {
                key: s.key,
                position: s.position,
                rotation: s.rotation,
                members: Vec::new(),
            })
            .collect::<Vec<_>>();
        let crc = crc32c(&serde_json::to_vec(&owners)?);
        let next = Snapshot::from_states(6, &states, Some((1, crc)))?;
        let (header, bytes) = read(&next.packet(1, 2, 0, Some(&first), &owners, false)?)?;
        assert_eq!(header["base"], -1);
        assert_eq!(header["revision"], 1);
        assert_eq!(header["owners"][1]["key"]["id"], 2);
        assert_eq!(bytes.len(), 2 * RECORD_LEN);
        let changed = Snapshot::from_states(6, &states, Some((1, crc ^ 1)))?;
        assert_ne!(changed.hash, next.hash);
        // Superseding a queued transition must also send the whole roster.
        let later = Snapshot::from_states(9, &states, Some((1, crc)))?;
        let (delta, data) = read(&later.packet(1, 2, 0, Some(&next), &owners, false)?)?;
        assert_eq!(delta["base"], 6);
        assert!(delta.get("owners").is_none() && data.is_empty());
        let (fresh, data) = read(&later.packet(1, 2, 0, None, &owners, false)?)?;
        assert_eq!(fresh["owners"], header["owners"]);
        assert_eq!(bytes, data);
        Ok(())
    }

    #[test]
    fn deltas_preserve_all_bits_and_keyframes_restore_missing_bases() -> Result<()> {
        let mut states = [state(10), state(20)];
        let first = Snapshot::from_states(0, &states, None)?;
        let (header, full) = read(&first.packet(1, 2, 0, None, &[], false)?)?;
        assert_eq!(header["type"], "packed");
        assert_eq!(header["base"], -1);
        assert_eq!(header["hash"], format!("{:08x}", crc32c(&full)));
        assert_eq!(full.len(), RECORD_LEN * 2);
        assert_eq!(full[0], 0);
        assert_eq!(full[RECORD_LEN], 1);
        assert_eq!(full[1..5], 1.234567_f32.to_le_bytes());
        assert_eq!(full[9..13], (-0.0_f32).to_le_bytes());
        assert_eq!(full[53], 1);
        states[0].tick = 3;
        states[1].tick = 3;
        states[1].position[2] = 0.0;
        states[1].sleeping = false;
        let second = Snapshot::from_states(3, &states, None)?;
        let (header, patch) = read(&second.packet(1, 2, 1, Some(&first), &[], false)?)?;
        assert_eq!(header["base"], 0);
        assert_eq!(patch.len(), RECORD_LEN);
        assert_eq!(patch[0], 1);
        assert_eq!(patch[9..13], 0.0_f32.to_le_bytes());
        assert_eq!(patch[53], 0);
        let mut rebuilt = full.clone();
        rebuilt[RECORD_LEN..].copy_from_slice(&patch);
        assert_eq!(header["hash"], format!("{:08x}", crc32c(&rebuilt)));
        let third = Snapshot::from_states(6, &states, None)?;
        let (header, patch) = read(&third.packet(1, 2, 1, Some(&second), &[], false)?)?;
        assert_eq!(header["base"], 3);
        assert!(patch.is_empty());
        let keyframe = Snapshot::from_states(60, &states, None)?;
        let (header, full) = read(&keyframe.packet(1, 2, 1, None, &[], false)?)?;
        assert_eq!(header["base"], -1);
        assert_eq!(full, rebuilt);
        Ok(())
    }
}
