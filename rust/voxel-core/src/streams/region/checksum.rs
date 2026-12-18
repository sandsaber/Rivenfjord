//! CRC-32C, the sum the header of a region file of version 4 carries.
//!
//! CRC-32C is the Castagnoli polynomial of RFC 3720 (`0x1EDC6F41`), taken
//! reflected as `0x82F63B78`; the sum starts as `0xFFFFFFFF` and is inverted
//! to finish. `"123456789"` gives `0xE3069283`. A table of 256 entries drives
//! it, which the polynomial builds at compile time: there is no dependency.
//!
//! The sum finds damaged bytes: every single flipped bit of its input changes
//! it, and so does every run of up to 32 adjacent bits. It is not a signature.
//! Whoever can write the file can write other bytes under a matching sum.

/// The polynomial, reflected.
const POLYNOMIAL: u32 = 0x82F6_3B78;

/// What a sum starts as, and what inverts it to finish.
const INVERT: u32 = 0xFFFF_FFFF;

static TABLE: [u32; 256] = build_table();

const fn build_table() -> [u32; 256] {
    let mut table = [0u32; 256];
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
        table[byte] = crc;
        byte += 1;
    }
    table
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
        for &byte in bytes {
            self.0 = (self.0 >> 8) ^ TABLE[((self.0 ^ u32::from(byte)) & 0xff) as usize];
        }
    }

    /// The sum of every byte taken.
    pub fn finish(self) -> u32 {
        !self.0
    }
}

impl Default for Crc32c {
    fn default() -> Self {
        Self::new()
    }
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
    fn table_is_the_polynomial() {
        assert_eq!(TABLE[0], 0x0000_0000);
        assert_eq!(TABLE[1], 0xF26B_8303);
        assert_eq!(TABLE[255], 0xAD7D_5351);
        // One byte alone is what an entry holds: the register it leaves.
        for byte in 0..=255u8 {
            assert_eq!(TABLE[byte as usize], raw(&[byte], 0), "table entry {byte}");
        }
    }

    #[test]
    fn matches_the_definition_on_every_length() {
        // Past the 1040 bytes a header with its palette sums, and past the
        // 8-byte pieces a wider implementation would take.
        for count in 0..=1041 {
            let bytes = stream(count);
            assert_eq!(crc32c(&bytes), bitwise(&bytes), "{count} bytes");
        }
        assert_eq!(crc32c(&(0u8..=255).collect::<Vec<u8>>()), 0x9C44_184B);
    }

    #[test]
    fn pieces_give_the_sum_of_the_whole() {
        let bytes = stream(1040);
        let whole = crc32c(&bytes);
        for split in [0, 1, 15, 16, 519, 1039, 1040] {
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
