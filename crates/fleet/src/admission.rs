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
    next: Mutex<tokio::time::Instant>,
    interval: Duration,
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
    pub fn new(concurrency: u16, milli_rps: u32) -> Result<Self, RunFailure> {
        if !(1..=256).contains(&concurrency) || !(1..=1_000_000).contains(&milli_rps) {
            return Err(RunFailure::failed("credential_gate_bounds"));
        }
        let nanos = 1_000_000_000_000_u64.div_ceil(u64::from(milli_rps));
        Ok(Self {
            slots: Arc::new(Semaphore::new(usize::from(concurrency))),
            next: Mutex::new(tokio::time::Instant::now()),
            interval: Duration::from_nanos(nanos),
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
        // Serialize time reservations, not network work. Cancellation after a
        // reservation leaves a safe gap rather than releasing a burst.
        let at = {
            let mut next = self.next.lock().await;
            let at = (*next).max(tokio::time::Instant::now());
            *next = at
                .checked_add(self.interval)
                .ok_or(RunFailure::failed("credential_schedule_overflow"))?;
            at
        };
        tokio::select! {
            biased;
            () = cancel.cancelled() => return Err(cancelled()),
            () = tokio::time::sleep_until(at) => {},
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
