use super::{
    InventoryStore, ScopeOutcomes, StoreError, StoredOutcome, SweepError, SweepSummary, WorkLease,
    now_ms,
};
#[cfg(test)]
use super::{cursor, preparation};

use inventory_engine::limiter::ApiError;

pub(super) async fn finish_error(
    store: &impl InventoryStore,
    lease: WorkLease,
    error: SweepError,
    _output_shape: Option<&str>,
) -> Result<SweepSummary, SweepError> {
    if matches!(&error, SweepError::Absent(_)) {
        return finish_absent(store, lease, error).await;
    }
    if matches!(&error, SweepError::Api(ApiError::Cancelled)) {
        release(store, lease).await?;
        return Err(error);
    }
    let outcome = failure_outcome(&error, lease.token().is_some());
    let detail = crate::error_detail::detail(&error);
    if outcome == StoredOutcome::Failed {
        warn_failed(&lease, &detail);
    }
    finalize(store, lease, outcome, Some(&detail)).await
}

async fn finish_absent(
    store: &impl InventoryStore,
    lease: WorkLease,
    error: SweepError,
) -> Result<SweepSummary, SweepError> {
    let outcome = absence_outcome(lease.token().is_some());
    if outcome == StoredOutcome::Complete {
        tracing::debug!("inventory scope is empty");
        return finalize(store, lease, outcome, None).await;
    }
    tracing::debug!("inventory scope became absent during pagination");
    let detail = crate::error_detail::detail(&error);
    finalize(store, lease, outcome, Some(&detail)).await
}

fn failure_outcome(error: &SweepError, continued: bool) -> StoredOutcome {
    if continued {
        return StoredOutcome::Partial;
    }
    match error {
        SweepError::Api(ApiError::EndpointAbsent) => StoredOutcome::Unobserved,
        SweepError::Api(ApiError::Permanent(_))
            if crate::error_detail::is_confirmed_disabled(error) =>
        {
            StoredOutcome::Inaccessible
        }
        SweepError::Api(ApiError::Denied(_) | ApiError::Prerequisite(_)) => {
            StoredOutcome::Inaccessible
        }
        SweepError::Api(ApiError::UnsupportedType(_)) => StoredOutcome::Unsupported,
        SweepError::Api(
            ApiError::Throttled(_)
            | ApiError::Transient(_)
            | ApiError::Permanent(_)
            | ApiError::Timeout
            | ApiError::Cancelled
            | ApiError::BucketSaturated
            | ApiError::Exhausted(_)
            | ApiError::RetryExhausted { .. }
            | ApiError::InvalidConfig(_)
            | ApiError::RetryAfter { .. }
            | ApiError::RetryAfterRejected(_),
        )
        | SweepError::InvalidConfig(_)
        | SweepError::InvalidIdleTimeout { .. }
        | SweepError::InvalidPoolIdlePerHost { .. }
        | SweepError::Inventory(_)
        | SweepError::Record(_)
        | SweepError::Build(_)
        | SweepError::Allocation(_)
        | SweepError::Catalog(_)
        | SweepError::Model(_)
        | SweepError::Store(_)
        | SweepError::Absent(_)
        | SweepError::Operation(_)
        | SweepError::WorkerStart(_)
        | SweepError::WorkerPanicked
        | SweepError::ShutdownIncomplete { .. } => StoredOutcome::Failed,
    }
}

fn absence_outcome(continued: bool) -> StoredOutcome {
    if continued {
        StoredOutcome::Partial
    } else {
        StoredOutcome::Complete
    }
}

fn warn_failed(lease: &WorkLease, detail: &str) {
    tracing::warn!(
        service = lease.scope().service().as_str(),
        operation = lease.scope().operation().as_str(),
        region = lease.scope().region().as_str(),
        detail,
        "inventory scope failed"
    );
}

async fn release(store: &impl InventoryStore, lease: WorkLease) -> Result<(), SweepError> {
    match store.release_lease(lease).await {
        Ok(()) | Err(StoreError::StaleLease) => Ok(()),
        Err(error) => Err(SweepError::Store(error)),
    }
}

pub(super) async fn finalize(
    store: &impl InventoryStore,
    lease: WorkLease,
    outcome: StoredOutcome,
    detail: Option<&str>,
) -> Result<SweepSummary, SweepError> {
    finalize_at(store, lease, outcome, detail, now_ms()?).await
}

pub(super) async fn finalize_at(
    store: &impl InventoryStore,
    lease: WorkLease,
    outcome: StoredOutcome,
    detail: Option<&str>,
    observed_at_ms: i64,
) -> Result<SweepSummary, SweepError> {
    match store
        .finish_scope(lease, outcome, observed_at_ms, detail)
        .await
    {
        Ok(stats) => Ok(summary(outcome, 0, stats.resources_deleted)),
        Err(StoreError::StaleLease) => Ok(SweepSummary::default()),
        Err(error) => Err(SweepError::Store(error)),
    }
}

pub(super) async fn carry_forward(
    store: &impl InventoryStore,
    lease: WorkLease,
    previous_sweep: &inventory_engine::inventory::SweepId,
    observed_at_ms: i64,
    detail: Option<&str>,
) -> Result<SweepSummary, SweepError> {
    match store
        .carry_forward_scope(lease, previous_sweep, observed_at_ms, detail)
        .await
    {
        Ok(stats) => Ok(summary(
            StoredOutcome::Complete,
            0,
            stats.resources_deleted,
        )),
        Err(StoreError::StaleLease) => Ok(SweepSummary::default()),
        Err(error) => Err(SweepError::Store(error)),
    }
}

pub(super) fn summary(outcome: StoredOutcome, rows: u64, writes: u64) -> SweepSummary {
    let mut outcomes = ScopeOutcomes::default();
    outcomes.record(outcome);
    SweepSummary {
        resource_writes: writes,
        rows,
        scopes: 1,
        outcomes,
        ..SweepSummary::default()
    }
}

#[cfg(test)]
mod tests;
