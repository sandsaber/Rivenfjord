//! Support changes when contact patches disappear or reappear without
//! removing either endpoint. The host owns measured geometry and its revision.
use super::{SupportError, SupportLayout};

#[derive(Debug, PartialEq, Eq)]
pub struct ContactChange {
    /// Complete schedule, including any earlier losses still awaiting handoff.
    pub collapse: Vec<Vec<usize>>,
    /// Members with a path in the previous snapshot and none in the proposal.
    /// Removed members are excluded. The order follows the complete schedule.
    pub released: Vec<Vec<usize>>,
}

/// Compare two snapshots of the same directed structure. Pass one edge per
/// surviving bearing (or per patch). Multiplicity does not affect reachability.
/// A publication can change contact geometry even if both schedules are empty.
pub fn contact_change(
    count: usize,
    foundations: &[usize],
    before: &[(usize, usize)],
    absent_before: &[usize],
    after: &[(usize, usize)],
    absent_after: &[usize],
) -> Result<ContactChange, SupportError> {
    let old = SupportLayout::new(count, before)?;
    let next = SupportLayout::new(count, after)?.analyze(foundations, absent_after)?;
    if absent_before.iter().any(|&i| i >= count) {
        return Err(SupportError::InvalidGraph);
    }
    let mut released = Vec::new();
    if !next.collapse.is_empty() {
        let held = old.supported(foundations, absent_before)?;
        for wave in &next.collapse {
            let lost: Vec<_> = wave.iter().copied().filter(|&i| held[i]).collect();
            if !lost.is_empty() {
                released.push(lost);
            }
        }
    }
    Ok(ContactChange {
        collapse: next.collapse,
        released,
    })
}
