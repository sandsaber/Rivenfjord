use super::SupportError;

pub const MAX_SUPPORT_NODES: usize = 1 << 16;
pub const MAX_SUPPORT_LINKS: usize = 1 << 20;

/// Partition one moving body after losing the joints incident to the
/// struck members. A broken member still owns its voxels and is returned
/// as a singleton. The graph is undirected once released. Each bond must
/// occur exactly once, with its smaller endpoint first, in sorted order.
pub fn joint_components(
    count: usize,
    bonds: &[(usize, usize)],
    broken: &[usize],
) -> Result<Vec<Vec<usize>>, SupportError> {
    if count == 0
        || count > MAX_SUPPORT_NODES
        || bonds.len() > MAX_SUPPORT_LINKS
        || broken.len() > count
        || bonds.windows(2).any(|p| p[0] >= p[1])
    {
        return Err(SupportError::InvalidGraph);
    }
    let mut detached = vec![false; count];
    for &i in broken {
        if i >= count || detached[i] {
            return Err(SupportError::InvalidGraph);
        }
        detached[i] = true;
    }
    let mut neighbours = vec![Vec::new(); count];
    for &(a, b) in bonds {
        if a >= b || b >= count {
            return Err(SupportError::InvalidGraph);
        }
        if !detached[a] && !detached[b] {
            neighbours[a].push(b);
            neighbours[b].push(a);
        }
    }
    let mut group = vec![usize::MAX; count];
    let mut stack = Vec::new();
    let mut groups = Vec::new();
    for start in 0..count {
        if group[start] != usize::MAX {
            continue;
        }
        let id = groups.len();
        groups.push(Vec::new());
        group[start] = id;
        stack.push(start);
        while let Some(node) = stack.pop() {
            for &next in &neighbours[node] {
                if group[next] == usize::MAX {
                    group[next] = id;
                    stack.push(next);
                }
            }
        }
    }
    for (member, id) in group.into_iter().enumerate() {
        groups[id].push(member);
    }
    Ok(groups)
}

#[derive(Debug, PartialEq, Eq)]
pub struct SupportGraph {
    /// True for surviving foundations and everything they can still carry.
    pub supported: Vec<bool>,
    /// Waves from the first lost supports outwards. Within a wave, ascending
    /// node IDs make scheduling independent of the order of the input links.
    pub collapse: Vec<Vec<usize>>,
}

/// Each directed link (a, b) means that a can carry b. A single surviving
/// path from a foundation suffices. Removed pieces transmit no support and
/// are omitted from the collapse schedule. O(nodes + links), without recursion.
///
/// Unsupported cycles fall as a unit. Each unit falls one wave after its last
/// remaining external support. Unconnected pieces fall in the first wave.
pub fn support_graph(
    node_count: usize,
    foundations: &[usize],
    links: &[(usize, usize)],
    removed: &[usize],
) -> Result<SupportGraph, SupportError> {
    SupportLayout::new(node_count, links)?.analyze(foundations, removed)
}

/// Directed load paths, independent of coordinates, material and physics.
/// Build once for a fixed set of contacts. Replace the layout when the
/// contacts themselves change. Removing a node also disables its outgoing links.
pub struct SupportLayout {
    outgoing: Vec<Vec<usize>>,
}

impl SupportLayout {
    /// Each edge points from a bearing to the member it carries.
    /// Include both directions for a symmetric connection.
    pub fn new(node_count: usize, links: &[(usize, usize)]) -> Result<Self, SupportError> {
        if node_count > MAX_SUPPORT_NODES
            || links.len() > MAX_SUPPORT_LINKS
            || links
                .iter()
                .any(|&(a, b)| a >= node_count || b >= node_count)
        {
            return Err(SupportError::InvalidGraph);
        }
        let mut outgoing = vec![Vec::new(); node_count];
        for &(a, b) in links {
            outgoing[a].push(b);
        }
        Ok(Self { outgoing })
    }

    /// Face-connected grid. The first coordinate varies fastest.
    /// Missing cells are supplied at query time so a layout can serve many edits.
    pub fn grid(size: [usize; 3]) -> Result<Self, SupportError> {
        let count = size
            .iter()
            .try_fold(1usize, |n, &s| n.checked_mul(s))
            .filter(|&n| n > 0 && n <= MAX_SUPPORT_NODES)
            .ok_or(SupportError::InvalidGrid)?;
        let mut edges = Vec::new();
        let mut stride = 1;
        for side in size {
            for i in 0..count {
                if (i / stride) % side != 0 {
                    edges.extend([(i - stride, i), (i, i - stride)]);
                }
            }
            stride *= side;
        }
        Self::new(count, &edges)
    }

    // One slot per member suffices because the first visit marks it.
    fn propagate(
        &self,
        live: &mut [bool],
        pending: &mut [usize],
        mut count: usize,
        missing: impl Fn(usize) -> bool,
    ) {
        while count > 0 {
            count -= 1;
            for &next in &self.outgoing[pending[count]] {
                if !live[next] && !missing(next) {
                    live[next] = true;
                    pending[count] = next;
                    count += 1;
                }
            }
        }
    }

    /// Allocation-free query for layouts of up to 64 members. Bit i denotes
    /// member i. Removed anchors are ignored. Out-of-range bits are errors.
    pub fn supported_mask(&self, foundations: u64, removed: u64) -> Result<u64, SupportError> {
        let n = self.outgoing.len();
        if n > 64 || (n < 64 && (foundations | removed) >> n != 0) {
            return Err(SupportError::InvalidGraph);
        }
        let mut live = [false; 64];
        let mut pending = [0; 64];
        let mut count = 0;
        let mut roots = foundations & !removed;
        while roots != 0 {
            let i = roots.trailing_zeros() as usize;
            roots &= roots - 1;
            live[i] = true;
            pending[count] = i;
            count += 1;
        }
        self.propagate(&mut live, &mut pending, count, |i| removed & (1 << i) != 0);
        Ok(live[..n]
            .iter()
            .enumerate()
            .fold(0, |mask, (i, &held)| mask | ((held as u64) << i)))
    }

    fn trace(
        &self,
        foundations: &[usize],
        removed: &[usize],
    ) -> Result<(Vec<bool>, Vec<bool>), SupportError> {
        let n = self.outgoing.len();
        if foundations.iter().chain(removed).any(|&v| v >= n) {
            return Err(SupportError::InvalidGraph);
        }
        let mut missing = vec![false; n];
        for &i in removed {
            missing[i] = true;
        }
        let mut live = vec![false; n];
        let mut pending = vec![0; n];
        let mut count = 0;
        for &i in foundations {
            if !missing[i] && !live[i] {
                live[i] = true;
                pending[count] = i;
                count += 1;
            }
        }
        self.propagate(&mut live, &mut pending, count, |i| missing[i]);
        Ok((live, missing))
    }

    /// Query only reachability when the caller schedules its own releases.
    pub fn supported(
        &self,
        foundations: &[usize],
        removed: &[usize],
    ) -> Result<Vec<bool>, SupportError> {
        self.trace(foundations, removed).map(|(live, _)| live)
    }

    /// Also compute ordered collapse waves. Unsupported cycles share a wave.
    pub fn analyze(
        &self,
        foundations: &[usize],
        removed: &[usize],
    ) -> Result<SupportGraph, SupportError> {
        let (supported, missing) = self.trace(foundations, removed)?;
        let outgoing = &self.outgoing;
        let node_count = outgoing.len();
        if supported
            .iter()
            .zip(&missing)
            .all(|(&live, &gone)| live || gone)
        {
            return Ok(SupportGraph {
                supported,
                collapse: Vec::new(),
            });
        }
        let mut incoming = vec![Vec::new(); node_count];
        for (a, row) in outgoing.iter().enumerate() {
            if !supported[a] && !missing[a] {
                for &b in row {
                    if !missing[b] {
                        incoming[b].push(a);
                    }
                }
            }
        }
        let mut stack = Vec::new();
        // Kosaraju's two passes produce unsupported strongly connected
        // components in topological order. Missing and supported nodes are
        // already marked, so neither participates in the traversal.
        let mut seen = missing.clone();
        for (skip, &live) in seen.iter_mut().zip(&supported) {
            *skip |= live;
        }
        let mut assigned = seen.clone();
        let mut finish = Vec::new();
        let mut dfs = Vec::new();
        for start in 0..node_count {
            if seen[start] {
                continue;
            }
            seen[start] = true;
            dfs.push((start, outgoing[start].iter()));
            while let Some((v, edges)) = dfs.last_mut() {
                if let Some(&next) = edges.next() {
                    if !seen[next] {
                        seen[next] = true;
                        dfs.push((next, outgoing[next].iter()));
                    }
                } else {
                    finish.push(*v);
                    dfs.pop();
                }
            }
        }

        let mut wave = vec![0; node_count];
        for &start in finish.iter().rev() {
            if assigned[start] {
                continue;
            }
            assigned[start] = true;
            stack.push(start);
            let mut cursor = 0;
            let mut last = 0;
            while cursor < stack.len() {
                let v = stack[cursor];
                cursor += 1;
                last = last.max(wave[v]);
                for &prev in &incoming[v] {
                    if !assigned[prev] {
                        assigned[prev] = true;
                        stack.push(prev);
                    }
                }
            }
            for v in stack.drain(..) {
                wave[v] = last;
                for &next in &outgoing[v] {
                    if !assigned[next] {
                        wave[next] = wave[next].max(last + 1);
                    }
                }
            }
        }
        let mut collapse = Vec::new();
        for (v, &step) in wave.iter().enumerate() {
            if supported[v] || missing[v] {
                continue;
            }
            if collapse.len() <= step {
                collapse.resize_with(step + 1, Vec::new);
            }
            collapse[step].push(v);
        }
        Ok(SupportGraph {
            supported,
            collapse,
        })
    }
}
