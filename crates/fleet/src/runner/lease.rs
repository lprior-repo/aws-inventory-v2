mod independent;
mod renewal;
pub(super) use independent::maintain as maintain_scoped;

pub(super) struct Maintenance<'a> {
    pub store: &'a PgStore,
    pub lease: &'a FleetLease,
    pub lease_ms: i64,
    pub cancel: CancellationToken,
    pub grace: Duration,
}

use crate::RunFailure;
use inventory_engine::inventory::{FleetLease, PgStore};
use inventory_fleet_core::AccountReport;
use std::{future::Future, time::Duration};
use tokio_util::sync::CancellationToken;

pub(super) async fn maintain(
    maintenance: Maintenance<'_>,
    work: impl Future<Output = Result<AccountReport, RunFailure>>,
) -> Result<AccountReport, RunFailure> {
    let Maintenance {
        store,
        lease,
        lease_ms,
        cancel,
        grace,
    } = maintenance;
    let cadence = cadence(lease_ms)?;
    let first_tick = tokio::time::Instant::now()
        .checked_add(cadence)
        .ok_or_else(|| RunFailure::failed("renewal_deadline_overflow"))?;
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
                let next_renewal = tokio::select! {
                    biased;
                    result = &mut work => break result,
                    renewed = &mut renewal => renewed,
                };
                if !matches!(next_renewal, Ok(Ok(_))) {
                    cancel.cancel();
                    match tokio::time::timeout(grace, &mut work).await {
                        Ok(Err(error)) if incomplete(&error) => return Err(error),
                        Err(_) => {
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
    result.and_then(|report| released.map(|()| report))
}
