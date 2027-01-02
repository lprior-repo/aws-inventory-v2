use std::sync::atomic::{AtomicU64, Ordering};

use tokio::sync::mpsc::{Sender, error::TrySendError};
use tokio_util::sync::CancellationToken;

use crate::{ScopeOutcome, SweepSummary};

#[derive(Clone, Debug, Default)]
pub struct SweepControl {
    pub cancel: CancellationToken,
    pub shutdown_grace: Option<std::time::Duration>,
    pub progress: Option<Sender<ProgressEvent>>,
    pub attempts: Option<std::sync::Arc<crate::AttemptedOperations>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WaitKind {
    Throttled,
    RetryDelay,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WaitSignal {
    pub service: String,
    pub kind: WaitKind,
    pub delay_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProgressEvent {
    Started {
        sweep: String,
        account: String,
        regions: u32,
        root_scopes: u64,
    },
    Scope {
        outcome: ScopeOutcome,
    },
    Page {
        rows: u64,
        resource_writes: u64,
    },
    Queue {
        pending: u64,
        in_flight: u32,
    },
    ScanProgress {
        done: u64,
        known_total: u64,
        previous_known_total: Option<u64>,
        wait: Option<WaitSignal>,
    },
    Finished {
        summary: Box<SweepSummary>,
    },
}

pub(crate) struct Progress {
    sender: Option<Sender<ProgressEvent>>,
    dropped: AtomicU64,
    last_known_total: AtomicU64,
}

impl Progress {
    pub(crate) fn new(sender: Option<Sender<ProgressEvent>>) -> Self {
        Self {
            sender,
            dropped: AtomicU64::new(0),
            last_known_total: AtomicU64::new(0),
        }
    }
    pub(crate) fn enabled(&self) -> bool {
        self.sender.is_some()
    }

    pub(crate) fn emit(&self, event: impl FnOnce() -> ProgressEvent) {
        let Some(sender) = &self.sender else { return };
        match sender.try_send(event()) {
            Ok(()) | Err(TrySendError::Closed(_)) => {}
            Err(TrySendError::Full(_)) => {
                match self
                    .dropped
                    .try_update(Ordering::Relaxed, Ordering::Relaxed, |value| {
                        value.checked_add(1)
                    }) {
                    Ok(_) => {}
                    Err(_) => tracing::warn!("progress drop counter saturated"),
                }
            }
        }
    }
    pub(crate) fn queue(&self, pending: Option<u64>, in_flight: usize) {
        let Some(event) = queue_event(pending, in_flight) else {
            return;
        };
        self.emit(|| event);
    }

    pub(crate) fn finish(&self, mut summary: SweepSummary) -> SweepSummary {
        summary.metrics.progress_dropped = self.dropped.load(Ordering::Relaxed);
        self.emit(|| ProgressEvent::Finished {
            summary: Box::new(summary.clone()),
        });
        summary.metrics.progress_dropped = self.dropped.load(Ordering::Relaxed);
        summary
    }

    pub(crate) fn scope(&self, summary: &SweepSummary) {
        if !self.enabled() {
            return;
        }
        if let Some((known_total, event)) = scan_progress_event(summary, self.last_known_total.load(Ordering::Relaxed)) {
            self.last_known_total.store(known_total, Ordering::Relaxed);
            self.emit(|| event);
        }
        if let Some(event) = scope_event(&summary.outcomes) {
            self.emit(|| event);
        }
    }
}

fn scan_progress_event(summary: &SweepSummary, previous_known_total: u64) -> Option<(u64, ProgressEvent)> {
    let done = summary.outcomes.complete
        .saturating_add(summary.outcomes.partial)
        .saturating_add(summary.outcomes.inaccessible)
        .saturating_add(summary.outcomes.unsupported)
        .saturating_add(summary.outcomes.failed)
        .saturating_add(summary.outcomes.unobserved);
    let known_total = done
        .saturating_add(summary.work_remaining)
        .saturating_add(summary.graph_pending);
    let wait = summary
        .aws_limits
        .iter()
        .find(|limit| limit.throttles > 0)
        .map(|limit| WaitSignal {
            service: limit.bucket.clone(),
            kind: WaitKind::Throttled,
            delay_ms: limit.cooldown_remaining_ms,
        })
        .or_else(|| {
            summary
                .aws_limits
                .iter()
                .find(|limit| limit.longest_retry_chain_ms > 0)
                .map(|limit| WaitSignal {
                    service: limit.bucket.clone(),
                    kind: WaitKind::RetryDelay,
                    delay_ms: limit.longest_retry_chain_ms,
                })
        });
    Some((known_total, ProgressEvent::ScanProgress {
        done,
        known_total,
        previous_known_total: (previous_known_total != 0).then_some(previous_known_total),
        wait,
    }))
}

fn queue_event(pending: Option<u64>, in_flight: usize) -> Option<ProgressEvent> {
    let resolved_pending = pending?;
    let Ok(converted_in_flight) = u32::try_from(in_flight) else {
        tracing::error!(in_flight, "scheduler exceeds progress counter range");
        return None;
    };
    Some(ProgressEvent::Queue {
        pending: resolved_pending.saturating_sub(u64::from(converted_in_flight)),
        in_flight: converted_in_flight,
    })
}

fn scope_event(outcomes: &crate::ScopeOutcomes) -> Option<ProgressEvent> {
    scope_outcome(outcomes).map(|outcome| ProgressEvent::Scope { outcome })
}

fn scope_outcome(outcomes: &crate::ScopeOutcomes) -> Option<ScopeOutcome> {
    [
        (outcomes.complete, ScopeOutcome::Complete),
        (outcomes.partial, ScopeOutcome::Partial),
        (outcomes.inaccessible, ScopeOutcome::Inaccessible),
        (outcomes.unsupported, ScopeOutcome::Unsupported),
        (outcomes.failed, ScopeOutcome::Failed),
        (outcomes.unobserved, ScopeOutcome::Unobserved),
    ]
    .into_iter()
    .find_map(|(count, outcome)| (count != 0).then_some(outcome))
}

#[cfg(test)]
mod tests;
