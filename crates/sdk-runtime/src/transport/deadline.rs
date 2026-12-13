//! Identify which part of a connection was pending when its single deadline
//! expired. No phase restarts the timer, and no work waits for a measurement.
use std::cell::Cell;
use std::time::Duration;

use crate::stats::SocketTelemetry;

#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
#[error("connection timed out")]
pub(super) enum Phase {
    Dns,
    Tcp,
    Tls,
}

tokio::task_local! {
    // Each connector future owns a cell, even when several lookups share one
    // DNS result or Hyper polls several connections on the same task.
    static PHASE: Cell<Phase>;
}

pub(super) fn enter(phase: Phase) {
    // The resolver and TCP connector also run independently in tests.
    PHASE.try_with(|state| state.set(phase)).unwrap_or_default();
}

pub(super) async fn connect<T>(
    budget: Duration,
    attempt: impl Future<Output = T>,
) -> Result<T, Phase> {
    PHASE
        .scope(Cell::new(Phase::Tcp), async {
            tokio::time::timeout(budget, attempt)
                .await
                .map_err(|_| PHASE.with(Cell::get))
        })
        .await
}

/// Count only errors returned to the SDK. Hyper can drop a connect attempt
/// because a pooled connection became available. OS timeouts retain their
/// original error and contribute only to the aggregate network timeout count.
pub(super) fn record(telemetry: &SocketTelemetry, error: &(dyn std::error::Error + 'static)) {
    super::socket::io_chain_any(error, &|cause| {
        let Some(phase) = cause.get_ref().and_then(|e| e.downcast_ref::<Phase>()) else {
            return false;
        };
        match phase {
            Phase::Dns => telemetry.dns_deadline(),
            Phase::Tcp => telemetry.tcp_deadline(),
            Phase::Tls => telemetry.tls_deadline(),
        }
        true
    });
}

#[cfg(test)]
mod tests;
