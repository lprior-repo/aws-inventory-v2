use crate::diff::diff_snapshots;
use crate::model::{
    ChangeCursor, ChangeFilter, ChangePage, ChangeReport, ResourceChange, SnapshotSet,
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum HistoryError {
    #[error("no snapshots in history store")]
    Empty,
    #[error("snapshot index {index} out of range for {count} snapshots")]
    IndexOutOfRange { index: usize, count: usize },
    #[error("from and to revisions must differ")]
    SameRevision,
    #[error("page limit must be at least 1")]
    BadLimit,
}

#[derive(Clone, Debug)]
pub struct ChangeHistoryQuery {
    pub filter: ChangeFilter,
    pub limit: usize,
    pub after: Option<ChangeCursor>,
    pub include_unchanged: bool,
}

impl Default for ChangeHistoryQuery {
    fn default() -> Self {
        Self::new(1000)
    }
}

impl ChangeHistoryQuery {
    #[must_use]
    pub fn new(limit: usize) -> Self {
        Self {
            filter: ChangeFilter::default(),
            limit,
            after: None,
            include_unchanged: false,
        }
    }

    #[must_use]
    pub fn apply(&self, report: ChangeReport) -> ChangePage {
        let mut changes: Vec<ResourceChange> = report
            .changes
            .into_iter()
            .filter(|change| self.include_unchanged || change.is_change())
            .filter(|change| self.filter.matches(change))
            .collect();
        if let Some(after) = &self.after {
            changes.retain(|change| change.key > after.0.clone());
        }
        let next = if changes.len() > self.limit {
            changes.truncate(self.limit);
            changes
                .last()
                .map(|change| ChangeCursor(change.key.clone()))
        } else {
            None
        };
        ChangePage::new(ChangeReport { changes, ..report }, next)
    }
}

#[derive(Clone, Debug, Default)]
pub struct HistoryStore {
    pub snapshots: Vec<SnapshotSet>,
}

impl HistoryStore {
    #[must_use]
    pub fn new(snapshots: Vec<SnapshotSet>) -> Self {
        Self { snapshots }
    }

    pub fn diff_between(&self, from: usize, to: usize) -> Result<ChangeReport, HistoryError> {
        if from == to {
            return Err(HistoryError::SameRevision);
        }
        let previous = self
            .snapshots
            .get(from)
            .ok_or(HistoryError::IndexOutOfRange {
                index: from,
                count: self.snapshots.len(),
            })?;
        let current = self
            .snapshots
            .get(to)
            .ok_or(HistoryError::IndexOutOfRange {
                index: to,
                count: self.snapshots.len(),
            })?;
        Ok(diff_snapshots(previous, current))
    }

    pub fn latest_diff(&self) -> Result<ChangeReport, HistoryError> {
        if self.snapshots.len() < 2 {
            return Err(HistoryError::Empty);
        }
        let previous = self
            .snapshots
            .get(self.snapshots.len().saturating_sub(2))
            .ok_or(HistoryError::Empty)?;
        let current = self.snapshots.last().ok_or(HistoryError::Empty)?;
        Ok(diff_snapshots(previous, current))
    }
}
