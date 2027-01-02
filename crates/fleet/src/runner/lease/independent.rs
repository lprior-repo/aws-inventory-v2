use super::{Maintenance, RunFailure, cadence, finish, incomplete, renewal::Renewal};
use inventory_fleet_core::AccountReport;
use std::{future::Future, time::Duration};

pub(in crate::runner) async fn maintain(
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
    let renewal = Renewal::start(
        store.fleet_renewal(lease),
        lease_ms,
        cadence(lease_ms)?,
        cancel,
    )?;
    let result = supervise(renewal, work, grace).await;
    finish(store, lease, result).await
}

async fn supervise<T>(
    renewal: Renewal,
    work: impl Future<Output = Result<T, RunFailure>>,
    grace: Duration,
) -> Result<T, RunFailure> {
    tokio::pin!(work);
    let result = tokio::select! {
        biased;
        result = &mut work => result,
        () = renewal.failed() => match tokio::time::timeout(grace, &mut work).await {
            Ok(result) => result,
            Err(_) => Err(RunFailure::failed("shutdown_deadline_leases_may_remain")),
        },
    };
    let stopped = renewal.stop().await;
    match (result, stopped) {
        (Err(error), _) if incomplete(&error) => Err(error),
        (matched_result, Ok(())) => matched_result,
        (_, Err(error)) => Err(error),
    }
}

#[cfg(test)]
mod tests;
