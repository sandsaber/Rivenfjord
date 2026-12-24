//! Offline R&D 4.2b controls. All times include classification or key creation.
//! No fingerprints enter a save, the network or an authoritative equality test.
use std::hash::{DefaultHasher, Hasher};
use std::hint::black_box;
use std::time::Instant;
use voxel_core::hash::{hash_fmix32, hash_murmur3_one_32};

const N: usize = 64;
const LEN: usize = 16 * 16 * 16;
type Block = [u8; LEN];

// The fixture has exactly 1,024 little-endian words, so there is no tail.
fn murmur(block: &Block) -> u64 {
    let h = block
        .as_chunks::<4>()
        .0
        .iter()
        .fold(0, |h, &b| hash_murmur3_one_32(u32::from_le_bytes(b), h));
    u64::from(hash_fmix32(h ^ LEN as u32))
}

fn standard(block: &Block) -> u64 {
    let mut h = DefaultHasher::new();
    h.write(block);
    h.finish()
}

fn keys(blocks: &[Block], hash: fn(&Block) -> u64) -> Vec<(u64, usize)> {
    let mut v: Vec<_> = blocks
        .iter()
        .enumerate()
        .map(|(i, b)| (hash(b), i))
        .collect();
    v.sort_unstable();
    v
}

fn lookup(blocks: &[Block], table: &[(u64, usize)], key: u64, query: &Block) -> Option<usize> {
    let start = table.partition_point(|&(h, _)| h < key);
    table[start..]
        .iter()
        .take_while(|&&(h, _)| h == key)
        .find_map(|&(_, i)| (blocks[i] == *query).then_some(i))
}

// Uniform-sign edits supplied as sorted, unique ZXY indices in a 64³ tile.
// For mixed transactions run each policy on additions and removals separately.
fn sparse(edits: &[usize]) -> usize {
    let mut shared = 0;
    for &i in edits {
        for step in [1, N, N * N] {
            if (i / step) % N != N - 1 && edits.binary_search(&(i + step)).is_ok() {
                shared += 1;
            }
        }
    }
    6 * edits.len() - 2 * shared
}

struct Scratch {
    masks: Vec<u64>,
    touched: Vec<usize>,
}
impl Scratch {
    fn new() -> Self {
        Self {
            masks: vec![0; N * N],
            touched: Vec::new(),
        }
    }
    fn packed(&mut self, edits: &[usize]) -> usize {
        for &i in edits {
            let col = i / N;
            if self.masks[col] == 0 {
                self.touched.push(col);
            }
            self.masks[col] |= 1 << (i % N);
        }
        let mut shared = 0;
        for &col in &self.touched {
            let word = self.masks[col];
            shared += (word & (word >> 1)).count_ones();
            if col % N != N - 1 {
                shared += (word & self.masks[col + 1]).count_ones();
            }
            if col + N < N * N {
                shared += (word & self.masks[col + N]).count_ones();
            }
        }
        for col in self.touched.drain(..) {
            self.masks[col] = 0;
        }
        6 * edits.len() - 2 * shared as usize
    }
}

fn time<T>(count: u32, mut f: impl FnMut() -> T) -> f64 {
    let start = Instant::now();
    for _ in 0..count {
        black_box(f());
    }
    start.elapsed().as_secs_f64() * 1e9 / f64::from(count)
}

fn main() {
    println!("task,items,group,sparse_or_direct_ns,packed_or_std_ns,murmur_ns");
    let mut scratch = Scratch::new();
    for width in [1, 2, 6, 16, 32, 64] {
        let edits: Vec<_> = (0..width)
            .flat_map(|x| (0..width).map(move |y| x * N + y))
            .collect();
        let area = 2 * width * width + 4 * width;
        assert_eq!(sparse(&edits), area);
        assert_eq!(scratch.packed(&edits), area);
        for group in 0..12 {
            let count = (60000 / edits.len()) as u32;
            let mut ns = [0.; 2];
            for i in [group % 2, 1 - group % 2] {
                ns[i] = if i == 0 {
                    time(count, || sparse(black_box(&edits)))
                } else {
                    time(count, || scratch.packed(black_box(&edits)))
                };
            }
            println!("faces,{},{group},{:.2},{:.2},", edits.len(), ns[0], ns[1]);
        }
    }
    // A common prefix makes near-duplicate misses expensive. Test one
    // known slot separately from searches across unrelated candidates.
    for n in [1, 8, 64] {
        let blocks: Vec<Block> = (0..n)
            .map(|i| {
                let mut b = [7; LEN];
                b[LEN - 1] = i as u8;
                b
            })
            .collect();
        let a = keys(&blocks, standard);
        let b = keys(&blocks, murmur);
        let queries: Vec<Block> = (0..64)
            .map(|i| {
                let mut v = blocks[(i / 2) % n];
                if i % 2 == 1 {
                    v[LEN - 1] = 255;
                }
                v
            })
            .collect();
        for group in 0..12 {
            let mut ns = [0.; 3];
            for order in [
                [0, 1, 2],
                [0, 2, 1],
                [1, 0, 2],
                [1, 2, 0],
                [2, 0, 1],
                [2, 1, 0],
            ][group % 6]
            {
                let mut j = 0;
                ns[order] = time(512, || {
                    let q = black_box(&queries[j % 64]);
                    j += 1;
                    match order {
                        0 => blocks.iter().position(|v| v == q),
                        1 => lookup(&blocks, &a, standard(q), q),
                        _ => lookup(&blocks, &b, murmur(q), q),
                    }
                });
            }
            println!("lookup,{n},{group},{:.2},{:.2},{:.2}", ns[0], ns[1], ns[2]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_comparison_survives_equal_tags() {
        let blocks = [[1; LEN], [2; LEN]];
        let table = keys(&blocks, |_| 0);
        assert_eq!(lookup(&blocks, &table, 0, &blocks[1]), Some(1));
        assert_eq!(lookup(&blocks, &table, 0, &[3; LEN]), None);
        for hash in [murmur, standard] {
            let table = keys(&blocks, hash);
            for (i, b) in blocks.iter().enumerate() {
                assert_eq!(lookup(&blocks, &table, hash(b), b), Some(i));
            }
        }
    }
    #[test]
    fn reused_columns_do_not_wrap_at_row_ends() {
        let mut scratch = Scratch::new();
        for edits in [vec![63, 64, 4095, 4096], vec![0, 64, 128, 4096], vec![]] {
            assert_eq!(scratch.packed(&edits), sparse(&edits));
        }
    }
}
