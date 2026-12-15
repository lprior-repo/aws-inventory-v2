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

struct Setup {
    phase: Cell<Phase>,
    retry_until: Cell<Option<tokio::time::Instant>>,
    tcp_at: Cell<Option<tokio::time::Instant>>,
    tls_at: Cell<Option<tokio::time::Instant>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Handshake {
    pub(super) tcp: Duration,
    pub(super) tls: Duration,
}

tokio::task_local! {
    // Each connector future owns a cell, even when several lookups share one
    // DNS result or Hyper polls several connections on the same task.
    static SETUP: Setup;
}

pub(super) fn enter(phase: Phase) {
    // The resolver and TCP connector also run independently in tests.
    SETUP
        .try_with(|state| {
            state.phase.set(phase);
            let now = Some(tokio::time::Instant::now());
            match phase {
                Phase::Dns => {}
                Phase::Tcp => state.tcp_at.set(now),
                Phase::Tls => state.tls_at.set(now),
            }
        })
        .unwrap_or_default();
}

// On a cold Linux resolver burst, AWS dual-stack names sometimes returned
// no addresses or just an unreachable family. Repeating the query immediately
// reproduced the same failure. A later lookup recovered some of
// these transient misses in repeated runs. Space out the existing retry once, without consuming
// the last normal connection budget or delaying a successful first attempt.
const RECOVERY_DELAY: Duration = Duration::from_millis(5_250);

pub(super) async fn before_retry(host: &str) {
    before_confirmation(host, &std::sync::OnceLock::new()).await;
}

pub(super) async fn before_confirmation(
    host: &str,
    recovery_at: &std::sync::OnceLock<tokio::time::Instant>,
) {
    if !host.ends_with(".api.aws") {
        return;
    }
    let until = SETUP
        .try_with(|state| state.retry_until.take())
        .ok()
        .flatten();
    let now = tokio::time::Instant::now();
    if until.is_some_and(|end| now <= end) {
        // A cancelled initializer can leave the shared lookup alive. Its
        // successor can use only the remaining part of the original delay.
        let at = *recovery_at.get_or_init(|| now.checked_add(RECOVERY_DELAY).unwrap_or(now));
        if at > now {
            tokio::time::sleep_until(at).await;
        }
    }
}

pub(super) async fn connect<T>(
    budget: Duration,
    attempt: impl Future<Output = T>,
) -> Result<T, Phase> {
    connect_timed(budget, attempt)
        .await
        .map(|(output, _)| output)
}

pub(super) async fn connect_timed<T>(
    budget: Duration,
    attempt: impl Future<Output = T>,
) -> Result<(T, Option<Handshake>), Phase> {
    let retry_until = budget
        .checked_sub(RECOVERY_DELAY.saturating_add(super::DEFAULT_CONNECT_TIMEOUT))
        .and_then(|spare| tokio::time::Instant::now().checked_add(spare));
    let setup = Setup {
        phase: Cell::new(Phase::Tcp),
        retry_until: Cell::new(retry_until),
        tcp_at: Cell::new(None),
        tls_at: Cell::new(None),
    };
    SETUP
        .scope(setup, async {
            let output = tokio::time::timeout(budget, attempt)
                .await
                .map_err(|_| SETUP.with(|state| state.phase.get()))?;
            let handshake = SETUP.try_with(handshake).ok().flatten();
            Ok((output, handshake))
        })
        .await
}

fn handshake(state: &Setup) -> Option<Handshake> {
    let tcp_at = state.tcp_at.get()?;
    let tls_at = state.tls_at.get()?;
    Some(Handshake {
        tcp: tls_at.saturating_duration_since(tcp_at),
        tls: tls_at.elapsed(),
    })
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
