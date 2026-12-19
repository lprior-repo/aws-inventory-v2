use super::{BatchCommit, bytes};
use crate::inventory::{ChangeStats, CommitResult, StoreError, WorkLease};
use inventory_core::inventory::ScopeOutcome;

/// A terminal work outcome that did not arrive as a successful resource page.
///
/// This preserves the `finish_scope` contract: cursor history and authority are
/// retained, and only `Complete` updates the work item's scheduling timestamp.
pub struct ScopeFinish {
    pub lease: WorkLease,
    pub outcome: ScopeOutcome,
    pub observed_at_ms: i64,
    pub detail: Option<String>,
}

impl ScopeFinish {
    pub fn payload_bytes(&self) -> Result<usize, StoreError> {
        bytes::finish(self)
    }

    pub(crate) fn validate(&self) -> Result<(), StoreError> {
        crate::inventory::validation::validate_detail(self.detail.as_deref())?;
        if self.observed_at_ms < 0 {
            return Err(StoreError::Invalid("negative observation timestamp"));
        }
        Ok(())
    }
}

/// Independently leased work committed in one bounded, atomic transaction.
pub enum WorkCommit {
    Page(BatchCommit),
    PageWithExpectedChildren {
        item: BatchCommit,
        expected_children: Vec<inventory_core::inventory::ScopeKey>,
    },
    Finish(ScopeFinish),
}

impl WorkCommit {
    pub fn lease(&self) -> &WorkLease {
        match self {
            Self::Page(item) | Self::PageWithExpectedChildren { item, .. } => &item.page.lease,
            Self::Finish(item) => &item.lease,
        }
    }

    pub fn payload_bytes(&self) -> Result<usize, StoreError> {
        match self {
            Self::Page(item) => item.payload_bytes(),
            Self::PageWithExpectedChildren {
                item,
                expected_children,
            } => item.payload_bytes_with_expected_children(&expected_children),
            Self::Finish(item) => item.payload_bytes(),
        }
    }
}

/// An acknowledgement returned only after the whole transaction commits.
///
/// Only a page can carry a continuation lease. Boxing that optional lease keeps
/// terminal acknowledgements compact; the existing page-only API stays unboxed.
pub enum WorkCommitResult {
    Page {
        result: CommitResult,
        kept: Option<Box<WorkLease>>,
    },
    Finish(ChangeStats),
}

/// Owns rejected work items so bounded retries can reuse their payloads.
pub struct WorkBatchFailure {
    items: Vec<WorkCommit>,
    error: StoreError,
}

impl WorkBatchFailure {
    /// Packages a backend error with its original owned work items.
    pub fn new(items: Vec<WorkCommit>, error: StoreError) -> Self {
        Self { items, error }
    }

    pub fn into_parts(self) -> (Vec<WorkCommit>, StoreError) {
        (self.items, self.error)
    }
}
