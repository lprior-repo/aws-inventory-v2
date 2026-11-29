//! Independently polled coordinator renewal for borrowed scoped collectors.
use crate::RunFailure;
use inventory_engine::inventory::{PgFleetRenewal, StoreError};
use std::{future::Future, time::Duration};
use tokio_util::sync::CancellationToken;

/// A private test seam; production owns only the pool and immutable lease fence.
pub(super) trait Renew: Send + Sync + 'static {
    fn renew(&self, lease_ms: i64) -> impl Future<Output = Result<(), StoreError>> + Send;
}

impl Renew for PgFleetRenewal {
    async fn renew(&self, lease_ms: i64) -> Result<(), StoreError> {
        PgFleetRenewal::renew(self, lease_ms).await.map(|_| ())
    }
}

#[derive(Clone)]
struct Signals {
    stop: CancellationToken,
    failed: CancellationToken,
    work: CancellationToken,
}

pub(super) struct Renewal {
    signals: Signals,
    task: Option<tokio::task::JoinHandle<Result<(), RunFailure>>>,
}

impl Renewal {
    pub(super) fn start(
        lease: impl Renew,
        lease_ms: i64,
        cadence: Duration,
        work: CancellationToken,
    ) -> Result<Self, RunFailure> {
        if cadence.is_zero() {
            return Err(RunFailure::failed("renewal_duration"));
        }
        let first = tokio::time::Instant::now()
            .checked_add(cadence)
            .ok_or(RunFailure::failed("renewal_deadline_overflow"))?;
        let signals = Signals {
            stop: CancellationToken::new(),
            failed: CancellationToken::new(),
            work,
        };
        let owned = signals.clone();
        let task = tokio::spawn(async move {
            let mut fault = Fault {
                signals: owned.clone(),
                armed: true,
            };
            let result = run(lease, lease_ms, cadence, first, owned).await;
            fault.armed = result.is_err();
            result
        });
        Ok(Self {
            signals,
            task: Some(task),
        })
    }

    pub(super) async fn failed(&self) {
        self.signals.failed.cancelled().await;
    }

    pub(super) async fn stop(mut self) -> Result<(), RunFailure> {
        self.signals.stop.cancel();
        let result = match self.task.as_mut() {
            Some(task) => task.await.map_err(|error| {
                if error.is_panic() {
                    RunFailure::failed("fleet_lease_renewal_panicked")
                } else {
                    RunFailure::failed("fleet_lease_renewal_cancelled")
                }
            })?,
            None => Err(RunFailure::failed("fleet_lease_renewal_missing")),
        };
        drop(self.task.take());
        result
    }
}

impl Drop for Renewal {
    fn drop(&mut self) {
        self.signals.stop.cancel();
        if let Some(task) = &self.task {
            // This also covers an owner dropped before its task's first poll.
            self.signals.work.cancel();
            self.signals.failed.cancel();
            task.abort();
        }
    }
}

async fn run(
    lease: impl Renew,
    lease_ms: i64,
    cadence: Duration,
    first: tokio::time::Instant,
    signals: Signals,
) -> Result<(), RunFailure> {
    let mut timer = tokio::time::interval_at(first, cadence);
    timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            biased;
            () = signals.stop.cancelled() => return Ok(()),
            _ = timer.tick() => {},
        }
        let renewed = tokio::select! {
            biased;
            () = signals.stop.cancelled() => return Ok(()),
            result = tokio::time::timeout(cadence, lease.renew(lease_ms)) => result,
        };
        match renewed {
            Ok(Ok(())) => {}
            Ok(Err(error)) => {
                tracing::warn!(%error, "fleet coordinator renewal failed");
                return Err(RunFailure::failed("fleet_lease_renewal_failed"));
            }
            Err(_) => {
                tracing::warn!("fleet coordinator renewal exceeded its cadence");
                return Err(RunFailure::failed("fleet_lease_renewal_failed"));
            }
        }
    }
}

struct Fault {
    signals: Signals,
    armed: bool,
}

impl Drop for Fault {
    fn drop(&mut self) {
        if self.armed {
            self.signals.work.cancel();
            self.signals.failed.cancel();
        }
    }
}
