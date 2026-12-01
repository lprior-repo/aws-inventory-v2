use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    },
    time::Duration,
};

use tokio::sync::{Mutex, OwnedSemaphorePermit, Semaphore};
use tokio_util::sync::CancellationToken;

use crate::RunFailure;

/// A process-wide admission lane for credential loads and refreshes. Explicit
/// role refreshes are paced here; arbitrary external profile processes may
/// make their own calls and must be budgeted by their operator.
pub struct CredentialGate {
    slots: Arc<Semaphore>,
    next: Option<Mutex<tokio::time::Instant>>,
    interval: Option<Duration>,
    admitted: AtomicU64,
    active: AtomicUsize,
    peak: AtomicUsize,
}

#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct GateStats {
    pub admitted: u64,
    pub active: usize,
    pub peak: usize,
}

impl CredentialGate {
    pub fn new(concurrency: u16, milli_rps: Option<u32>) -> Result<Self, RunFailure> {
        if !(1..=256).contains(&concurrency)
            || milli_rps.is_some_and(|rate| !(1..=1_000_000).contains(&rate))
        {
            return Err(RunFailure::failed("credential_gate_bounds"));
        }
        let interval = milli_rps
            .map(|rate| Duration::from_nanos(1_000_000_000_000_u64.div_ceil(u64::from(rate))));
        Ok(Self {
            slots: Arc::new(Semaphore::new(usize::from(concurrency))),
            next: interval.map(|_| Mutex::new(tokio::time::Instant::now())),
            interval,
            admitted: AtomicU64::new(0),
            active: AtomicUsize::new(0),
            peak: AtomicUsize::new(0),
        })
    }

    pub async fn enter(
        &self,
        cancel: &CancellationToken,
    ) -> Result<CredentialPermit<'_>, RunFailure> {
        let slot = tokio::select! {
            biased;
            () = cancel.cancelled() => return Err(cancelled()),
            result = Arc::clone(&self.slots).acquire_owned() => result.map_err(|_| RunFailure::failed("credential_gate_closed"))?,
        };
        if let Some(interval) = self.interval {
            self.wait_for_rate_slot(interval, cancel).await?;
        }
        self.admitted.fetch_add(1, Ordering::Relaxed);
        let active = self
            .active
            .fetch_add(1, Ordering::Relaxed)
            .saturating_add(1);
        self.peak.fetch_max(active, Ordering::Relaxed);
        Ok(CredentialPermit {
            gate: self,
            _slot: slot,
        })
    }

    async fn wait_for_rate_slot(
        &self,
        interval: Duration,
        cancel: &CancellationToken,
    ) -> Result<(), RunFailure> {
        let Some(next) = &self.next else {
            return Err(RunFailure::failed("credential_schedule_missing"));
        };
        let at = {
            let mut next = next.lock().await;
            let at = (*next).max(tokio::time::Instant::now());
            *next = at
                .checked_add(interval)
                .ok_or(RunFailure::failed("credential_schedule_overflow"))?;
            at
        };
        tokio::select! {
            biased;
            () = cancel.cancelled() => Err(cancelled()),
            () = tokio::time::sleep_until(at) => Ok(()),
        }
    }

    pub fn statistics(&self) -> GateStats {
        GateStats {
            admitted: self.admitted.load(Ordering::Relaxed),
            active: self.active.load(Ordering::Relaxed),
            peak: self.peak.load(Ordering::Relaxed),
        }
    }
}

pub struct CredentialPermit<'a> {
    gate: &'a CredentialGate,
    _slot: OwnedSemaphorePermit,
}

impl Drop for CredentialPermit<'_> {
    fn drop(&mut self) {
        self.gate.active.fetch_sub(1, Ordering::Relaxed);
    }
}

fn cancelled() -> RunFailure {
    RunFailure {
        outcome: inventory_fleet_core::Outcome::Cancelled,
        code: "credential_cancelled",
    }
}
