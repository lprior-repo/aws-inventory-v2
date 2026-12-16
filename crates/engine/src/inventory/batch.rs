mod bytes;
#[cfg(test)]
mod tests;
mod work;

pub use work::{ScopeFinish, WorkBatchFailure, WorkCommit, WorkCommitResult};

use super::{PageCommit, StoreError};

/// Maximum independently leased pages in one atomic PostgreSQL commit.
pub const MAX_COMMIT_BATCH_PAGES: usize = 256;
/// Logical variable-length payload bound; excludes Rust allocator overhead.
pub const MAX_COMMIT_BATCH_BYTES: usize = 67_108_864;

/// One independently leased page and its optional continuation-lease interval.
///
/// `PgStore::commit_batch` returns owned inputs with semantic rejections so the
/// caller can isolate valid pages without cloning payloads. An ambiguous
/// acknowledgement still follows the existing work-lease recovery protocol.
pub struct BatchCommit {
    pub page: PageCommit,
    pub keep_ms: Option<i64>,
}

impl BatchCommit {
    pub fn payload_bytes(&self) -> Result<usize, StoreError> {
        bytes::page(&self.page)
    }
}

/// Pure admission accounting shared by bounded producers and the store.
///
/// The byte count covers variable-length input data, not Rust structure or
/// allocator overhead. A rejected addition leaves this accumulator unchanged.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BatchCounts {
    rows: [usize; 6],
    pages: usize,
    items: usize,
    payload: usize,
}

impl BatchCounts {
    pub fn try_add(&mut self, item: &BatchCommit) -> Result<(), StoreError> {
        let page = &item.page;
        if let Some(keep) = item.keep_ms {
            super::work::keep_interval(keep)?;
        }
        let tags = page
            .tags
            .iter()
            .try_fold(0_usize, |count, tags| add(count, tags.tags().len()))?;
        let additions = [
            page.observations.len(),
            page.edges.len(),
            page.unresolved.len(),
            page.tags.len(),
            tags,
            page.children.len(),
        ];
        self.add_counts(additions, item.payload_bytes()?, true)
    }

    /// Accounts for either work kind. The same item and byte limits apply to
    /// empty terminal outcomes, including their UTF-8 detail and lease payload.
    pub fn try_add_work(&mut self, item: &WorkCommit) -> Result<(), StoreError> {
        match item {
            WorkCommit::Page(item) => self.try_add(item),
            WorkCommit::Finish(item) => {
                item.validate()?;
                self.add_counts([0; 6], item.payload_bytes()?, false)
            }
        }
    }

    /// Merges another counts accumulator into this one, validating all bounds.
    ///
    /// Individual items must have been validated and accounted for before being
    /// merged. This operation checks only the cumulative batch limits; it does
    /// not re-walk item payloads or re-validate item invariants. A rejected
    /// merge leaves this accumulator unchanged.
    pub fn try_merge(&mut self, other: &BatchCounts) -> Result<(), StoreError> {
        let mut next = *self;
        for (count, addition) in next.rows.iter_mut().zip(other.rows) {
            *count = add(*count, addition)?;
        }
        next.pages = add(next.pages, other.pages)?;
        next.items = add(next.items, other.items)?;
        next.payload = add(next.payload, other.payload)?;
        if next
            .rows
            .iter()
            .zip([100_000, 10_000, 10_000, 50_000, 50_000, 10_000])
            .any(|(count, bound)| *count > bound)
            || next.payload > MAX_COMMIT_BATCH_BYTES
            || next.items > MAX_COMMIT_BATCH_PAGES
        {
            return Err(StoreError::Invalid(
                "commit batch payload or row counts exceed bounds",
            ));
        }
        *self = next;
        Ok(())
    }

    fn add_counts(
        &mut self,
        rows: [usize; 6],
        payload: usize,
        page: bool,
    ) -> Result<(), StoreError> {
        self.try_merge(&Self {
            rows,
            pages: usize::from(page),
            items: 1,
            payload,
        })
    }

    pub fn pages(&self) -> usize {
        self.pages
    }

    /// Total independently leased inputs, including non-page finishes.
    pub fn items(&self) -> usize {
        self.items
    }

    pub fn payload_bytes(&self) -> usize {
        self.payload
    }
}

pub(in crate::inventory) fn validate(batch: &[BatchCommit]) -> Result<(), StoreError> {
    let mut counts = BatchCounts::default();
    for item in batch {
        counts.try_add(item)?;
    }
    Ok(())
}

pub(in crate::inventory) fn validate_work(batch: &[WorkCommit]) -> Result<(), StoreError> {
    let mut counts = BatchCounts::default();
    for item in batch {
        counts.try_add_work(item)?;
    }
    Ok(())
}

fn add(left: usize, right: usize) -> Result<usize, StoreError> {
    left.checked_add(right)
        .ok_or(StoreError::Invalid("commit batch size overflow"))
}

/// Owns rejected page inputs so callers can isolate them without cloning payloads.
pub struct BatchFailure {
    items: Vec<BatchCommit>,
    error: StoreError,
}

impl BatchFailure {
    pub(crate) fn new(items: Vec<BatchCommit>, error: StoreError) -> Self {
        Self { items, error }
    }

    pub fn into_parts(self) -> (Vec<BatchCommit>, StoreError) {
        (self.items, self.error)
    }
}
