mod independent;
mod renewal;
pub(super) use independent::maintain as maintain_scoped;

use crate::RunFailure;
use inventory_engine::inventory::{FleetLease, PgStore};
use inventory_fleet_core::AccountReport;
use std::{future::Future, time::Duration};
use tokio_util::sync::CancellationToken;

/// Poll renewal and collection together. Awaiting renewal alone can deadlock a
/// borrowed collector that currently owns a transaction needed by renewal.
pub(super) async fn maintain(
    store: &PgStore,
    lease: &FleetLease,
    lease_ms: i64,
    work: impl Future<Output = Result<AccountReport, RunFailure>>,
    cancel: CancellationToken,
    grace: Duration,
) -> Result<AccountReport, RunFailure> {
    let cadence = cadence(lease_ms)?;
    let first_tick = tokio::time::Instant::now()
        .checked_add(cadence)
        .ok_or(RunFailure::failed("renewal_deadline_overflow"))?;
    let mut timer = tokio::time::interval_at(first_tick, cadence);
    timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    tokio::pin!(work);
    let result = loop {
        tokio::select! {
            biased;
            result = &mut work => break result,
            _ = timer.tick() => {
                let renewal = tokio::time::timeout(cadence, store.renew_fleet(lease, lease_ms));
                tokio::pin!(renewal);
                let renewal = tokio::select! {
                    biased;
                    result = &mut work => break result,
                    renewed = &mut renewal => renewed,
                };
                if !matches!(renewal, Ok(Ok(_))) {
                    cancel.cancel();
                    match tokio::time::timeout(grace, &mut work).await {
                        Ok(Err(error)) if incomplete(&error) => return Err(error),
                        Err(_) => {
                            // Retain ownership until expiry while admitted
                            // effects may still be settling in the database.
                            return Err(RunFailure::failed("shutdown_deadline_leases_may_remain"));
                        }
                        _ => {},
                    }
                    break Err(RunFailure::failed("fleet_lease_renewal_failed"));
                }
            }
        }
    };
    finish(store, lease, result).await
}

fn cadence(lease_ms: i64) -> Result<Duration, RunFailure> {
    let millis = u64::try_from(lease_ms / 3).map_err(|_| RunFailure::failed("renewal_duration"))?;
    if millis == 0 {
        return Err(RunFailure::failed("renewal_duration"));
    }
    Ok(Duration::from_millis(millis))
}

fn incomplete(error: &RunFailure) -> bool {
    matches!(
        error.code,
        "shutdown_deadline_leases_may_remain" | "lease_lost_drain_deadline"
    )
}

async fn finish(
    store: &PgStore,
    lease: &FleetLease,
    result: Result<AccountReport, RunFailure>,
) -> Result<AccountReport, RunFailure> {
    if let Err(error) = &result
        && incomplete(error)
    {
        tracing::warn!(
            account = lease.account().as_str(),
            error_code = error.code,
            "coordinator retained until expiry because cleanup is incomplete"
        );
        return result;
    }
    let released = store
        .release_fleet(lease)
        .await
        .map_err(super::store_failure);
    match (result, released) {
        (Err(error), _) => Err(error),
        (Ok(_), Err(error)) => Err(error),
        (Ok(report), Ok(())) => Ok(report),
    }
}
