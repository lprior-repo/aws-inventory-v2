use super::{BatchCommit, bytes};
use crate::inventory::{ChangeStats, CommitResult, StoreError, SweepId, WorkLease};
use inventory_core::inventory::ScopeOutcome;

pub struct ScopeFinish {
    pub lease: WorkLease,
    pub outcome: ScopeOutcome,
    pub observed_at_ms: i64,
    pub detail: Option<String>,
    pub carry_forward: Option<SweepId>,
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
        if self.carry_forward.is_some()
            && (self.outcome != ScopeOutcome::Complete
                || self.carry_forward.as_ref() == Some(self.lease.sweep()))
        {
            return Err(StoreError::Invalid(
                "invalid scope carry-forward completion",
            ));
        }
        Ok(())
    }
}

pub enum WorkCommit {
    Page(BatchCommit),
    PageWithExpectedChildren {
        item: BatchCommit,
        expected_children: Vec<inventory_core::inventory::ScopeKey>,
    },
    Finish(ScopeFinish),
}

impl WorkCommit {
    #[must_use]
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
            } => item.payload_bytes_with_expected_children(expected_children),
            Self::Finish(item) => item.payload_bytes(),
        }
    }
}

pub enum WorkCommitResult {
    Page {
        result: CommitResult,
        kept: Option<Box<WorkLease>>,
    },
    Finish(ChangeStats),
}

pub struct WorkBatchFailure {
    items: Vec<WorkCommit>,
    error: StoreError,
}

impl WorkBatchFailure {
    #[must_use]
    pub fn new(items: Vec<WorkCommit>, error: StoreError) -> Self {
        Self { items, error }
    }

    #[must_use]
    pub fn into_parts(self) -> (Vec<WorkCommit>, StoreError) {
        (self.items, self.error)
    }
}
