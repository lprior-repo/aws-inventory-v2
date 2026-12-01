use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Statistics {
    pub requests_sent: u64,
    pub bytes_read: u64,
    pub request_errors: u64,
}

#[derive(Clone, Default)]
pub(crate) struct SharedStatistics(Arc<Inner>);

#[derive(Default)]
struct Inner {
    requests_sent: AtomicU64,
    bytes_read: AtomicU64,
    request_errors: AtomicU64,
    latency: crate::latency::ApiLatencyMetrics,
}

impl SharedStatistics {
    pub(crate) fn latency(&self) -> &crate::latency::ApiLatencyMetrics {
        &self.0.latency
    }

    pub(crate) fn request_sent(&self) {
        saturating_add(&self.0.requests_sent, 1);
    }

    pub(crate) fn bytes_read(&self, bytes: u64) {
        saturating_add(&self.0.bytes_read, bytes);
    }

    pub(crate) fn request_error(&self) {
        saturating_add(&self.0.request_errors, 1);
    }

    pub(crate) fn snapshot(&self) -> Statistics {
        Statistics {
            requests_sent: self.0.requests_sent.load(Ordering::Relaxed),
            bytes_read: self.0.bytes_read.load(Ordering::Relaxed),
            request_errors: self.0.request_errors.load(Ordering::Relaxed),
        }
    }
}

fn saturating_add(counter: &AtomicU64, amount: u64) {
    match counter.try_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
        Some(current.saturating_add(amount))
    }) {
        Ok(_) | Err(_) => {}
    }
}
