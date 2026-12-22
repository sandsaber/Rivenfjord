//! Immutable template distances. Repeated runs share one exact block in
//! the owning blueprint. The dictionary never crosses an archive boundary.
use std::collections::HashMap;
use std::mem::size_of_val;
use std::ops::Index;

const WIDTH: usize = 8;
type Block = [i16; WIDTH];

#[derive(Debug)]
pub(super) enum Samples {
    Dense(Box<[i16]>),
    Shared {
        len: usize,
        ids: Box<[u16]>,
        blocks: Box<[Block]>,
    },
}

impl From<Vec<i16>> for Samples {
    fn from(values: Vec<i16>) -> Self {
        Self::new(values, true)
    }
}

impl Samples {
    pub fn new(values: Vec<i16>, compact: bool) -> Self {
        if compact && values.len() >= 2048 {
            if let Some(shared) = Self::pack(&values) {
                return shared;
            }
        }
        Self::Dense(values.into_boxed_slice())
    }

    fn pack(values: &[i16]) -> Option<Self> {
        let count = values.len().div_ceil(WIDTH);
        // Keep at least one eighth of the dense payload as savings.
        let limit = (values.len() * 7 / 8 - count) / WIDTH;
        let mut ids = Vec::with_capacity(count);
        let mut unique = HashMap::new();
        for row in values.chunks(WIDTH) {
            let mut block = [0; WIDTH];
            block[..row.len()].copy_from_slice(row);
            let next = unique.len();
            let id = match unique.entry(block) {
                std::collections::hash_map::Entry::Occupied(slot) => *slot.get(),
                std::collections::hash_map::Entry::Vacant(slot) => {
                    if next >= limit {
                        return None;
                    }
                    *slot.insert(u16::try_from(next).ok()?)
                }
            };
            ids.push(id);
        }
        let mut blocks = vec![[0; WIDTH]; unique.len()];
        for (block, id) in unique {
            blocks[usize::from(id)] = block;
        }
        Some(Self::Shared {
            len: values.len(),
            ids: ids.into_boxed_slice(),
            blocks: blocks.into_boxed_slice(),
        })
    }

    pub fn len(&self) -> usize {
        match self {
            Self::Dense(data) => data.len(),
            Self::Shared { len, .. } => *len,
        }
    }

    #[inline]
    pub fn span(&self, i: usize) -> &[i16] {
        match self {
            Self::Dense(data) => &data[i..],
            Self::Shared { len, ids, blocks } => {
                let block = &blocks[usize::from(ids[i / WIDTH])];
                &block[i % WIDTH..WIDTH.min(len - i / WIDTH * WIDTH)]
            }
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &i16> {
        let mut i = 0;
        std::iter::from_fn(move || {
            if i == self.len() {
                return None;
            }
            let row = self.span(i);
            i += row.len();
            Some(row)
        })
        .flatten()
    }

    pub fn bytes(&self) -> (usize, usize, usize) {
        match self {
            Self::Dense(data) => (size_of_val(&**data), 0, 0),
            Self::Shared { ids, blocks, .. } => (0, size_of_val(&**ids), size_of_val(&**blocks)),
        }
    }
}

impl Index<usize> for Samples {
    type Output = i16;
    #[inline]
    fn index(&self, i: usize) -> &i16 {
        match self {
            Self::Dense(data) => &data[i],
            Self::Shared { ids, blocks, .. } => &blocks[usize::from(ids[i / WIDTH])][i % WIDTH],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_tail_and_duplicate_blocks_are_exact() {
        let values: Vec<_> = (0..4099).map(|i| (i % 37) as i16 - 16).collect();
        let data = Samples::new(values.clone(), true);
        assert!(matches!(data, Samples::Shared { .. }));
        assert_eq!(data.len(), values.len());
        assert!(data.iter().eq(&values));
        for (i, d) in values.iter().enumerate() {
            assert_eq!(data[i], *d);
        }
    }

    #[test]
    fn dense_fallback_for_cost_and_index_overflow() {
        for n in [1024, 65_537] {
            let mut values = Vec::new();
            for i in 0..n {
                values.extend([i as i16, (i >> 16) as i16, 0, 0, 0, 0, 0, 0]);
            }
            if n > 65_536 {
                values.resize(2 * values.len(), 0);
            }
            let data = Samples::new(values.clone(), true);
            assert!(matches!(data, Samples::Dense(_)));
            assert!(data.iter().eq(&values));
        }
    }
}
