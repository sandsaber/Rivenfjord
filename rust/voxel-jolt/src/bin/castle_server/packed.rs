//! Lossless snapshots in immutable owner-slot order. Each little-endian
//! record includes its slot so deltas can carry any subset of the hosts.
use super::line;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::Serialize;
use voxel_core::destruction::rigid::State;
use voxel_core::streams::region::checksum::crc32c;
use voxel_jolt::Result;

const RECORD_LEN: usize = 54;
type Record = [u8; RECORD_LEN];

pub(super) struct Snapshot {
    pub tick: u64,
    pub hash: String,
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
}

impl Snapshot {
    pub fn from_states(tick: u64, states: &[State]) -> Result<Self> {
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
        let hash = format!("{:08x}", crc32c(records.as_flattened()));
        Ok(Self {
            tick,
            hash,
            records,
        })
    }

    pub fn packet(
        &self,
        epoch: u64,
        peers: usize,
        damage: usize,
        base: Option<&Self>,
    ) -> Result<Vec<u8>> {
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
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    use voxel_core::destruction::rigid::Key;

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
    fn deltas_preserve_all_bits_and_keyframes_restore_missing_bases() -> Result<()> {
        let mut states = [state(10), state(20)];
        let first = Snapshot::from_states(0, &states)?;
        let (header, full) = read(&first.packet(1, 2, 0, None)?)?;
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
        let second = Snapshot::from_states(3, &states)?;
        let (header, patch) = read(&second.packet(1, 2, 1, Some(&first))?)?;
        assert_eq!(header["base"], 0);
        assert_eq!(patch.len(), RECORD_LEN);
        assert_eq!(patch[0], 1);
        assert_eq!(patch[9..13], 0.0_f32.to_le_bytes());
        assert_eq!(patch[53], 0);
        let mut rebuilt = full.clone();
        rebuilt[RECORD_LEN..].copy_from_slice(&patch);
        assert_eq!(header["hash"], format!("{:08x}", crc32c(&rebuilt)));
        let third = Snapshot::from_states(6, &states)?;
        let (header, patch) = read(&third.packet(1, 2, 1, Some(&second))?)?;
        assert_eq!(header["base"], 3);
        assert!(patch.is_empty());
        let keyframe = Snapshot::from_states(60, &states)?;
        let (header, full) = read(&keyframe.packet(1, 2, 1, None)?)?;
        assert_eq!(header["base"], -1);
        assert_eq!(full, rebuilt);
        Ok(())
    }
}
