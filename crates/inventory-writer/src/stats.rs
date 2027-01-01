use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;

#[derive(Clone, Copy, Debug, Default, Serialize, PartialEq, Eq)]
pub struct WriterStats {
    pub accepted_pages: u64,
    pub committed_pages: u64,
    pub rejected_pages: u64,
    pub ambiguous_pages: u64,
    pub aborted_pages: u64,
    pub accepted_finishes: u64,
    pub committed_finishes: u64,
    pub rejected_finishes: u64,
    pub ambiguous_finishes: u64,
    pub aborted_finishes: u64,
    pub commit_attempts: u64,
    pub successful_batches: u64,
    pub fallback_batches: u64,
    pub singleton_attempts: u64,
    pub acknowledgement_receivers_dropped: u64,
    pub barriers_completed: u64,
    pub max_batch_pages: u64,
    pub max_batch_items: u64,
    pub max_batch_bytes: u64,
    pub payload_bytes_reserved: u64,
    pub max_payload_bytes_reserved: u64,
    pub queued_commands: u64,
}

#[derive(Default)]
pub(crate) struct Counters {
    pub pages: Outcomes,
    pub finishes: Outcomes,
    pub attempts: AtomicU64,
    pub batches: AtomicU64,
    pub fallback: AtomicU64,
    pub singletons: AtomicU64,
    pub dropped: AtomicU64,
    pub barriers: AtomicU64,
    pub max_pages: AtomicU64,
    pub max_items: AtomicU64,
    pub max_bytes: AtomicU64,
    pub max_reserved: AtomicU64,
}

#[derive(Clone, Copy)]
pub(crate) enum Kind {
    Page,
    Finish,
}

impl Kind {
    pub fn of(item: &inventory_engine::inventory::WorkCommit) -> Self {
        match item {
            inventory_engine::inventory::WorkCommit::Page(_)
            | inventory_engine::inventory::WorkCommit::PageWithExpectedChildren { .. } => {
                Self::Page
            }
            inventory_engine::inventory::WorkCommit::Finish(_) => Self::Finish,
        }
    }
}

#[derive(Default)]
pub(crate) struct Outcomes {
    pub accepted: AtomicU64,
    pub committed: AtomicU64,
    pub rejected: AtomicU64,
    pub ambiguous: AtomicU64,
    pub aborted: AtomicU64,
}

impl Counters {
    pub fn outcomes(&self, kind: Kind) -> &Outcomes {
        match kind {
            Kind::Page => &self.pages,
            Kind::Finish => &self.finishes,
        }
    }

    pub fn snapshot(&self, reserved: usize, queued: usize) -> WriterStats {
        let get = |value: &AtomicU64| value.load(Ordering::Relaxed);
        WriterStats {
            accepted_pages: get(&self.pages.accepted),
            committed_pages: get(&self.pages.committed),
            rejected_pages: get(&self.pages.rejected),
            ambiguous_pages: get(&self.pages.ambiguous),
            aborted_pages: get(&self.pages.aborted),
            accepted_finishes: get(&self.finishes.accepted),
            committed_finishes: get(&self.finishes.committed),
            rejected_finishes: get(&self.finishes.rejected),
            ambiguous_finishes: get(&self.finishes.ambiguous),
            aborted_finishes: get(&self.finishes.aborted),
            commit_attempts: get(&self.attempts),
            successful_batches: get(&self.batches),
            fallback_batches: get(&self.fallback),
            singleton_attempts: get(&self.singletons),
            acknowledgement_receivers_dropped: get(&self.dropped),
            barriers_completed: get(&self.barriers),
            max_batch_pages: get(&self.max_pages),
            max_batch_items: get(&self.max_items),
            max_batch_bytes: get(&self.max_bytes),
            payload_bytes_reserved: u64::try_from(reserved).unwrap_or(u64::MAX),
            max_payload_bytes_reserved: get(&self.max_reserved),
            queued_commands: u64::try_from(queued).unwrap_or(u64::MAX),
        }
    }
}

pub(crate) fn add(counter: &AtomicU64, value: u64) {
    counter.update(Ordering::Relaxed, Ordering::Relaxed, |old| {
        old.saturating_add(value)
    });
}

pub(crate) fn maximum(counter: &AtomicU64, value: usize) {
    counter.fetch_max(u64::try_from(value).unwrap_or(u64::MAX), Ordering::Relaxed);
}

#[cfg(test)]
mod invariant_tests;
