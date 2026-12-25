//! Destructive edits to one instance of a fixed compact layout.
use super::{SupportError, SupportLayout};
use std::fmt;

/// The attached set is a monotone version within a single layout instance.
/// Scope commands to that instance and its lifetime before comparing versions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SupportRevision(u64);

impl SupportRevision {
    pub fn attached(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SupportChange {
    /// Previously attached members struck directly.
    pub removed: u64,
    /// Other members which lost their last path to a foundation.
    pub released: u64,
    pub revision: SupportRevision,
}

impl SupportChange {
    /// Stable local indices, independent of edge order.
    pub fn released_ids(self) -> impl Iterator<Item = usize> {
        let mut bits = self.released;
        std::iter::from_fn(move || {
            if bits == 0 {
                return None;
            }
            let i = bits.trailing_zeros() as usize;
            bits &= bits - 1;
            Some(i)
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CutError {
    StaleRevision,
    InvalidMembers,
}

impl fmt::Display for CutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::StaleRevision => "support changed since the cut was prepared",
            Self::InvalidMembers => "member outside the support layout",
        })
    }
}
impl std::error::Error for CutError {}

/// One immutable layout may have many independent instances. Reconstruct
/// from authoritative removals at load time without replaying release events.
#[derive(Clone, Copy)]
pub struct SupportState<'a> {
    layout: &'a SupportLayout,
    foundations: u64,
    absent: u64,
    revision: SupportRevision,
}

impl SupportLayout {
    /// Start or restore a layout with at most 64 members. Either omit all
    /// absent members or only the direct cuts that disconnected them.
    pub fn state(&self, foundations: u64, absent: u64) -> Result<SupportState<'_>, SupportError> {
        let attached = self.supported_mask(foundations, absent)?;
        Ok(SupportState {
            layout: self,
            foundations,
            absent,
            revision: SupportRevision(attached),
        })
    }
}

impl SupportState<'_> {
    pub fn revision(&self) -> SupportRevision {
        self.revision
    }

    /// Apply a batch atomically. A retry at the current revision is empty
    /// if every requested member is already gone. Old revisions always fail.
    pub fn cut(
        &mut self,
        expected: SupportRevision,
        members: u64,
    ) -> Result<SupportChange, CutError> {
        if self.revision != expected {
            return Err(CutError::StaleRevision);
        }
        let before = self.revision.0;
        let absent = self.absent | members;
        let after = self
            .layout
            .supported_mask(self.foundations, absent)
            .map_err(|_| CutError::InvalidMembers)?;
        let removed = before & members;
        let released = before & !after & !members;
        self.absent = absent;
        self.revision = SupportRevision(after);
        Ok(SupportChange {
            removed,
            released,
            revision: self.revision,
        })
    }
}
