//! CRC-32C: the sum the header of a region file of version 4 carries, and
//! the table of block sums that follows it.
//!
//! CRC-32C is the Castagnoli polynomial of RFC 3720 (`0x1EDC6F41`), taken
//! reflected as `0x82F63B78`; the sum starts as `0xFFFFFFFF` and is inverted
//! to finish. `"123456789"` gives `0xE3069283`. Sixteen tables of 256 entries
//! drive it, which the polynomial builds at compile time: sixteen bytes are
//! taken at a time, each through the table its distance from the end of the
//! piece names, and what is left of an input a byte at a time. There is no
//! dependency.
//!
//! The sum finds damaged bytes: every single flipped bit of its input changes
//! it, and so does every run of up to 32 adjacent bits. It is not a signature.
//! Whoever can write the file can write other bytes under a matching sum.

/// The polynomial, reflected.
const POLYNOMIAL: u32 = 0x82F6_3B78;

/// What a sum starts as, and what inverts it to finish.
const INVERT: u32 = 0xFFFF_FFFF;

/// The bytes of an input that go through the tables together.
const PIECE: usize = 16;

static TABLES: [[u32; 256]; PIECE] = build_tables();

const fn build_tables() -> [[u32; 256]; PIECE] {
    let mut tables = [[0u32; 256]; PIECE];
    let mut byte = 0;
    while byte < 256 {
        let mut crc = byte as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = if (crc & 1) != 0 {
                (crc >> 1) ^ POLYNOMIAL
            } else {
                crc >> 1
            };
            bit += 1;
        }
        tables[0][byte] = crc;
        byte += 1;
    }
    // An entry of a later table is what a byte leaves once one more zero
    // byte follows it: a shift of the register is an exclusive or with the
    // first table at its low byte, as taking a byte at a time does.
    let mut table = 1;
    while table < PIECE {
        let mut byte = 0;
        while byte < 256 {
            let crc = tables[table - 1][byte];
            tables[table][byte] = (crc >> 8) ^ tables[0][(crc & 0xff) as usize];
            byte += 1;
        }
        table += 1;
    }
    tables
}

/// The CRC-32C of `bytes`.
pub fn crc32c(bytes: &[u8]) -> u32 {
    let mut sum = Crc32c::new();
    sum.update(bytes);
    sum.finish()
}

/// The running CRC-32C of an input that comes in pieces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Crc32c(u32);

impl Crc32c {
    /// A sum with no byte taken yet.
    pub const fn new() -> Self {
        Self(INVERT)
    }

    /// Take `bytes`.
    pub fn update(&mut self, bytes: &[u8]) {
        let (pieces, last) = bytes.as_chunks::<PIECE>();
        for piece in pieces {
            // The register joins the first four bytes; each byte of the
            // piece then goes through the table of its distance from the end.
            let low = little_endian(piece, 0);
            let high = little_endian(piece, 8);
            let head = self.0 ^ low as u32;
            self.0 = TABLES[15][(head & 0xff) as usize]
                ^ TABLES[14][((head >> 8) & 0xff) as usize]
                ^ TABLES[13][((head >> 16) & 0xff) as usize]
                ^ TABLES[12][(head >> 24) as usize]
                ^ TABLES[11][((low >> 32) & 0xff) as usize]
                ^ TABLES[10][((low >> 40) & 0xff) as usize]
                ^ TABLES[9][((low >> 48) & 0xff) as usize]
                ^ TABLES[8][(low >> 56) as usize]
                ^ TABLES[7][(high & 0xff) as usize]
                ^ TABLES[6][((high >> 8) & 0xff) as usize]
                ^ TABLES[5][((high >> 16) & 0xff) as usize]
                ^ TABLES[4][((high >> 24) & 0xff) as usize]
                ^ TABLES[3][((high >> 32) & 0xff) as usize]
                ^ TABLES[2][((high >> 40) & 0xff) as usize]
                ^ TABLES[1][((high >> 48) & 0xff) as usize]
                ^ TABLES[0][(high >> 56) as usize];
        }
        self.take_bytes(last);
    }

    /// The sum of every byte taken.
    pub fn finish(self) -> u32 {
        !self.0
    }

    /// Take what is left when the pieces are taken: a byte at a time.
    fn take_bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 = (self.0 >> 8) ^ TABLES[0][((self.0 ^ u32::from(byte)) & 0xff) as usize];
        }
    }
}

impl Default for Crc32c {
    fn default() -> Self {
        Self::new()
    }
}

/// The `u64` that eight bytes of `piece` from `at` hold, least significant
/// first.
fn little_endian(piece: &[u8; PIECE], at: usize) -> u64 {
    u64::from_le_bytes([
        piece[at],
        piece[at + 1],
        piece[at + 2],
        piece[at + 3],
        piece[at + 4],
        piece[at + 5],
        piece[at + 6],
        piece[at + 7],
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The CRC-32C register after `bytes`, from `first`: a bit at a time,
    /// straight from the definition, with no table and no inversion.
    fn raw(bytes: &[u8], first: u32) -> u32 {
        let mut crc = first;
        for &byte in bytes {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = if (crc & 1) != 0 {
                    (crc >> 1) ^ POLYNOMIAL
                } else {
                    crc >> 1
                };
            }
        }
        crc
    }

    /// CRC-32C as it is defined: inverted where it starts and where it ends.
    fn bitwise(bytes: &[u8]) -> u32 {
        !raw(bytes, INVERT)
    }

    /// `count` bytes of a deterministic stream, unlike a run of one value.
    fn stream(count: usize) -> Vec<u8> {
        (0..count)
            .map(|i| (i.wrapping_mul(181).wrapping_add(37) ^ (i >> 3)) as u8)
            .collect()
    }

    #[test]
    fn check_value_and_published_vectors() {
        for (bytes, expected) in [
            (&b""[..], 0x0000_0000),
            (b"a", 0xC1D0_4330),
            (b"abc", 0x364B_3FB7),
            (b"123456789", 0xE306_9283),
            (b"abcdefgh", 0x0A94_21B7),
            (&[0x00; 32][..], 0x8A91_36AA),
            (&[0xff; 32][..], 0x62A8_AB43),
        ] {
            assert_eq!(crc32c(bytes), expected, "{bytes:?}");
        }
    }

    #[test]
    fn tables_are_the_polynomial() {
        assert_eq!(TABLES[0][0], 0x0000_0000);
        assert_eq!(TABLES[0][1], 0xF26B_8303);
        assert_eq!(TABLES[0][255], 0xAD7D_5351);
        // One byte alone is what an entry holds: the register it leaves,
        // with as many zero bytes after it as the table is from the first.
        for (table, entries) in TABLES.iter().enumerate() {
            for (byte, &entry) in entries.iter().enumerate() {
                let mut bytes = vec![byte as u8];
                bytes.resize(table + 1, 0);
                assert_eq!(entry, raw(&bytes, 0), "table {table}, entry {byte}");
            }
        }
    }

    #[test]
    fn matches_the_definition_on_every_length() {
        // Past the 1040 bytes a header with its palette sums, and past the
        // 16-byte pieces the tables take, on every side of one.
        for count in 0..=(2 * PIECE * 64 + PIECE + 1) {
            let bytes = stream(count);
            assert_eq!(crc32c(&bytes), bitwise(&bytes), "{count} bytes");
        }
        assert_eq!(crc32c(&(0u8..=255).collect::<Vec<u8>>()), 0x9C44_184B);
    }

    #[test]
    fn pieces_give_the_sum_of_the_whole() {
        let bytes = stream(1040);
        let whole = crc32c(&bytes);
        for split in [0, 1, 15, 16, 17, 519, 1039, 1040] {
            let mut sum = Crc32c::new();
            sum.update(&bytes[..split]);
            sum.update(&bytes[split..]);
            assert_eq!(sum.finish(), whole, "split at {split}");
        }
        for (first, second) in [(0, 0), (1, 1), (16, 1024), (520, 500), (1040, 0)] {
            let rest = bytes.len() - first - second;
            let mut sum = Crc32c::default();
            sum.update(&bytes[..first]);
            sum.update(&bytes[first..first + second]);
            sum.update(&bytes[first + second..][..rest]);
            sum.update(&[]);
            assert_eq!(sum.finish(), whole, "pieces {first}, {second}, {rest}");
        }
    }

    #[test]
    fn a_flipped_bit_changes_the_sum_of_every_byte() {
        let bytes = stream(1040);
        let sum = crc32c(&bytes);
        for (i, byte) in bytes.iter().enumerate() {
            for bit in 0..8 {
                let mut damaged = bytes.clone();
                damaged[i] = byte ^ (1 << bit);
                assert_ne!(crc32c(&damaged), sum, "byte {i}, bit {bit}");
            }
        }
    }
}
