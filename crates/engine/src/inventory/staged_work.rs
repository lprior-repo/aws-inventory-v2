use std::num::NonZeroUsize;

use inventory_core::inventory::AccountId;
use tokio_util::sync::CancellationToken;

use super::{BatchCounts, StoreError, SweepId, WorkCommit};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StageLimits {
    pub items: NonZeroUsize,
    /// Logical variable-length payload budget; not process RSS or allocator overhead.
    pub payload_bytes: NonZeroUsize,
}

#[derive(Debug, thiserror::Error)]
pub enum StageError {
    #[error("staged work was discarded")]
    Closed,
    #[error("staged work was cancelled")]
    Cancelled,
    #[error("staged work belongs to another account or sweep")]
    ForeignWork,
    #[error("staged work exceeds the item bound")]
    Items,
    #[error("staged work exceeds the logical payload bound")]
    Payload,
    #[error("staged work could not reserve an item")]
    Capacity(#[from] std::collections::TryReserveError),
    #[error("staged item failed storage admission: {0}")]
    InvalidItem(#[from] StoreError),
}

#[derive(Default)]
struct Open {
    items: Vec<WorkCommit>,
    payload_bytes: usize,
}

/// Volatile, account-scoped work staging for a fresh, isolated sweep. This is
/// neither a scheduler nor a store: replay must still validate leases, apply
/// resource reconciliation, and publish the resulting inventory atomically.
/// A crash loses the staged work; do not use it to resume durable sweeps.
pub struct StagedWork {
    account: AccountId,
    sweep: SweepId,
    limits: StageLimits,
    open: Option<Open>,
}

impl StagedWork {
    pub fn new(account: AccountId, sweep: SweepId, limits: StageLimits) -> Self {
        Self {
            account,
            sweep,
            limits,
            open: Some(Open::default()),
        }
    }

    /// Preflight the item and reserve its slot before mutating the work queue.
    /// Rejection drops both the incoming item and the staged prefix.
    pub fn prepare(
        &mut self,
        item: WorkCommit,
        cancel: &CancellationToken,
    ) -> Result<PreparedStage<'_>, StageError> {
        let mut open = self.open.take().ok_or(StageError::Closed)?;
        check_cancel(cancel)?;
        open.payload_bytes = self.admitted_payload(&open, &item)?;
        if open.items.len() == open.items.capacity() {
            let goal = open
                .items
                .capacity()
                .saturating_mul(2)
                .max(1)
                .min(self.limits.items.get());
            open.items
                .try_reserve_exact(goal.saturating_sub(open.items.len()))?;
        }
        check_cancel(cancel)?;
        Ok(PreparedStage {
            stage: self,
            open,
            item,
        })
    }

    pub(super) fn items(&self) -> Result<&[WorkCommit], StageError> {
        self.open
            .as_ref()
            .map(|open| open.items.as_slice())
            .ok_or(StageError::Closed)
    }

    /// Consumes the stage. The caller must separately prove scheduler
    /// completion; these items alone do not imply complete coverage.
    pub fn into_items(self, cancel: &CancellationToken) -> Result<Vec<WorkCommit>, StageError> {
        let open = self.open.ok_or(StageError::Closed)?;
        check_cancel(cancel)?;
        Ok(open.items)
    }

    fn admitted_payload(&self, open: &Open, item: &WorkCommit) -> Result<usize, StageError> {
        if open.items.len() == self.limits.items.get() {
            return Err(StageError::Items);
        }
        if !self.permits(item) {
            return Err(StageError::ForeignWork);
        }
        let mut item_counts = BatchCounts::default();
        item_counts.try_add_work(item)?;
        open.payload_bytes
            .checked_add(item_counts.payload_bytes())
            .filter(|bytes| *bytes <= self.limits.payload_bytes.get())
            .ok_or(StageError::Payload)
    }

    fn permits(&self, item: &WorkCommit) -> bool {
        let lease = item.lease();
        if lease.scope().account() != &self.account || lease.sweep() != &self.sweep {
            return false;
        }
        let item = match item {
            WorkCommit::Page(item) | WorkCommit::PageWithExpectedChildren { item, .. } => item,
            WorkCommit::Finish(_) => return true,
        };
        let page = &item.page;
        page.children
            .iter()
            .all(|child| child.scope().account() == &self.account && child.sweep() == &self.sweep)
            && page
                .observations
                .iter()
                .map(|value| value.key())
                .chain(page.edges.iter().map(|edge| &edge.from))
                .chain(page.unresolved.iter().map(|edge| &edge.from))
                .chain(page.tags.iter().map(|tag| tag.resource()))
                .all(|key| key.account == self.account)
    }
}

/// If the matching queue transition fails, dropping this guard discards all
/// staged work. A successful transition may commit without further allocation.
#[must_use]
pub struct PreparedStage<'a> {
    stage: &'a mut StagedWork,
    open: Open,
    item: WorkCommit,
}

impl PreparedStage<'_> {
    pub fn item(&self) -> &WorkCommit {
        &self.item
    }

    pub fn commit(self) {
        let Self {
            stage,
            mut open,
            item,
        } = self;
        open.items.push(item);
        stage.open = Some(open);
    }
}

fn check_cancel(cancel: &CancellationToken) -> Result<(), StageError> {
    if cancel.is_cancelled() {
        Err(StageError::Cancelled)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests;
