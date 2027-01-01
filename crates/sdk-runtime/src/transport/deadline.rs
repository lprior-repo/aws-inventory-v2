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
    dns: Cell<Duration>,
    cached_dns: Cell<bool>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Handshake {
    pub(super) dns: Duration,
    pub(super) tcp: Duration,
    pub(super) tls: Duration,
    pub(super) cached_dns: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Timing {
    pub(super) dns: Duration,
    pub(super) tcp: Duration,
    pub(super) tls: Duration,
    pub(super) cached_dns: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PhaseSample {
    pub(crate) dns_ns: u64,
    pub(crate) tcp_ns: u64,
    pub(crate) tls_ns: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct SetupFailure {
    pub(super) phase: Phase,
    pub(super) timing: Timing,
}

tokio::task_local! {
    static SETUP: Setup;
}

pub(super) fn dns_result(elapsed: Duration, cached: bool) {
    if let Ok(()) = SETUP.try_with(|state| {
        state.dns.set(elapsed);
        state.cached_dns.set(cached);
    }) {}
}

pub(super) fn enter(phase: Phase) {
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
        let at = *recovery_at.get_or_init(|| now.checked_add(RECOVERY_DELAY).unwrap_or(now));
        if at > now {
            tokio::time::sleep_until(at).await;
        }
    }
}

#[cfg(test)]
pub(super) async fn connect<T>(
    budget: Duration,
    attempt: impl Future<Output = T>,
) -> Result<T, Phase> {
    connect_timed(budget, attempt)
        .await
        .map(|(output, _)| output)
}

#[cfg(test)]
pub(super) async fn connect_timed<T>(
    budget: Duration,
    attempt: impl Future<Output = T>,
) -> Result<(T, Option<Handshake>), Phase> {
    connect_timed_report(budget, attempt)
        .await
        .map_err(|failure| failure.phase)
}

pub(super) async fn connect_timed_report<T>(
    budget: Duration,
    attempt: impl Future<Output = T>,
) -> Result<(T, Option<Handshake>), SetupFailure> {
    let retry_until = budget
        .checked_sub(RECOVERY_DELAY.saturating_add(super::DEFAULT_CONNECT_TIMEOUT))
        .and_then(|spare| tokio::time::Instant::now().checked_add(spare));
    let setup = Setup {
        phase: Cell::new(Phase::Tcp),
        retry_until: Cell::new(retry_until),
        tcp_at: Cell::new(None),
        tls_at: Cell::new(None),
        dns: Cell::new(Duration::ZERO),
        cached_dns: Cell::new(false),
    };
    SETUP
        .scope(setup, async {
            match tokio::time::timeout(budget, attempt).await {
                Ok(output) => {
                    let handshake = SETUP.try_with(handshake).ok().flatten();
                    Ok((output, handshake))
                }
                Err(_) => Err(SETUP.with(|state| SetupFailure {
                    phase: state.phase.get(),
                    timing: timing(state),
                })),
            }
        })
        .await
}

pub(super) fn phase_sample(handshake: Option<Handshake>) -> Option<PhaseSample> {
    let resolved_handshake = handshake?;
    Some(PhaseSample {
        dns_ns: crate::latency::duration_ns(resolved_handshake.dns),
        tcp_ns: crate::latency::duration_ns(resolved_handshake.tcp),
        tls_ns: crate::latency::duration_ns(resolved_handshake.tls),
    })
}

fn timing(state: &Setup) -> Timing {
    let tcp = match (state.tcp_at.get(), state.tls_at.get()) {
        (Some(start), Some(tls)) => tls.saturating_duration_since(start),
        (Some(start), None) => start.elapsed(),
        (None, _) => Duration::ZERO,
    };
    let tls = state
        .tls_at
        .get()
        .map_or(Duration::ZERO, |tls| tls.elapsed());
    Timing {
        dns: state.dns.get(),
        tcp,
        tls,
        cached_dns: state.cached_dns.get(),
    }
}

fn handshake(state: &Setup) -> Option<Handshake> {
    let timing = timing(state);
    if state.tcp_at.get().is_none() || state.tls_at.get().is_none() {
        return None;
    }
    Some(Handshake {
        dns: timing.dns,
        tcp: timing.tcp,
        tls: timing.tls,
        cached_dns: timing.cached_dns,
    })
}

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
