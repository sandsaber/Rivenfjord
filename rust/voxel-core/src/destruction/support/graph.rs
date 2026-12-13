use super::SupportError;

pub const MAX_SUPPORT_NODES: usize = 1 << 16;
pub const MAX_SUPPORT_LINKS: usize = 1 << 20;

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
    if node_count > MAX_SUPPORT_NODES
        || links.len() > MAX_SUPPORT_LINKS
        || foundations.iter().chain(removed).any(|&v| v >= node_count)
        || links
            .iter()
            .any(|&(a, b)| a >= node_count || b >= node_count)
    {
        return Err(SupportError::InvalidGraph);
    }

    let mut missing = vec![false; node_count];
    for &v in removed {
        missing[v] = true;
    }
    let mut outgoing = vec![Vec::new(); node_count];
    let mut incoming = vec![Vec::new(); node_count];
    for &(a, b) in links {
        if !missing[a] && !missing[b] {
            outgoing[a].push(b);
            incoming[b].push(a);
        }
    }

    let mut supported = vec![false; node_count];
    let mut stack = Vec::new();
    for &v in foundations {
        if !missing[v] && !supported[v] {
            supported[v] = true;
            stack.push(v);
        }
    }
    while let Some(v) = stack.pop() {
        for &next in &outgoing[v] {
            if !supported[next] {
                supported[next] = true;
                stack.push(next);
            }
        }
    }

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
