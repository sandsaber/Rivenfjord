//! Candidate faces for the colour-aware greedy merge. Y is contiguous in
//! ZXY storage. Two threshold planes preserve the three alpha classes.
use super::greedy::alpha_index;
use crate::math::Color8;

#[derive(Default, Clone, Copy)]
struct Word {
    filled: u64,
    opaque: u64,
}

impl Word {
    fn above(self, next: Self) -> Self {
        Self {
            filled: (self.filled >> 1) | (next.filled << 63),
            opaque: (self.opaque >> 1) | (next.opaque << 63),
        }
    }

    fn different(self, other: Self) -> u64 {
        (self.filled ^ other.filled) | (self.opaque ^ other.opaque)
    }
}

pub(super) struct Columns {
    size: [usize; 3],
    stride: usize,
    words: Vec<Word>,
}

impl Columns {
    pub fn new(size: [i32; 3], voxels: &[u32], colour: impl Fn(u32) -> Color8) -> Option<Self> {
        // Bound extra scratch, including for very tall, thin buffers. The
        // scalar builder remains available outside this experiment's range.
        if size.iter().any(|&v| !(3..=130).contains(&v)) {
            return None;
        }
        let size = size.map(|v| v as usize);
        let [nx, ny, nz] = size;
        let stride = ny.div_ceil(64);
        let mut words = Vec::with_capacity(nx * nz * stride);
        for column in voxels[..nx * ny * nz].chunks_exact(ny) {
            for group in column.chunks(64) {
                let mut word = Word::default();
                for (i, &raw) in group.iter().enumerate() {
                    let class = alpha_index(colour(raw));
                    word.filled |= u64::from(class != 0) << i;
                    word.opaque |= u64::from(class == 2) << i;
                }
                words.push(word);
            }
        }
        Some(Self {
            size,
            stride,
            words,
        })
    }

    /// Scatter only transitions into the scalar merge's original slice
    /// order. Include the two end neighbours and exclude tangential padding.
    pub fn decks(&self, axis: usize, words_per_deck: usize) -> Vec<u64> {
        let [nx, ny, nz] = self.size;
        let mut decks = vec![0u64; words_per_deck * (self.size[axis] - 1)];
        for z in usize::from(axis != 2)..nz - 1 {
            for x in usize::from(axis != 0)..nx - 1 {
                let column = (z * nx + x) * self.stride;
                for k in 0..self.stride {
                    let i = column + k;
                    let here = self.words[i];
                    let next = match axis {
                        0 => self.words[i + self.stride],
                        1 => here.above(if k + 1 < self.stride {
                            self.words[i + 1]
                        } else {
                            Word::default()
                        }),
                        _ => self.words[i + nx * self.stride],
                    };
                    let mut bits = here.different(next);
                    let end = (ny - 1).saturating_sub(k * 64);
                    if end < 64 {
                        bits &= (1u64 << end) - 1;
                    }
                    if k == 0 && axis != 1 {
                        bits &= !1;
                    }
                    while bits != 0 {
                        let y = k * 64 + bits.trailing_zeros() as usize;
                        bits &= bits - 1;
                        let (deck, offset) = match axis {
                            0 => (x, (z - 1) * (ny - 2) + y - 1),
                            1 => (y, (z - 1) * (nx - 2) + x - 1),
                            _ => (z, (y - 1) * (nx - 2) + x - 1),
                        };
                        decks[deck * words_per_deck + offset / 64] |= 1u64 << (offset % 64);
                    }
                }
            }
        }
        decks
    }
}
