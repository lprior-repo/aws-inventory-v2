use crate::ops::health_change::{
    MAX_HEALTH_BATCH_RECORDS, MAX_HEALTH_BATCH_TARGETS, ScheduledChange,
};
use crate::snapshot::s02::{
    SweepSnapshot, MAX_SWEEP_COVERAGE, MAX_SWEEP_OPERATIONS, MAX_SWEEP_SERVICES,
};
use inventory_core::inventory::{AccountId, EpochMillis, OperationId, Region, ScopeOutcome};

#[cfg(flux)]
extern crate flux_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

mod decision;
#[cfg(kani)]
mod proofs;

pub const MAX_HEALTH_COVERAGE_COMPARISONS: usize = MAX_SWEEP_COVERAGE
    * (MAX_SWEEP_COVERAGE
        + MAX_HEALTH_BATCH_RECORDS
        + MAX_HEALTH_BATCH_TARGETS
        + MAX_SWEEP_SERVICES
        + MAX_SWEEP_OPERATIONS
        + 1);

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum HealthCoverageError {
    #[error("Health coverage inputs exceed the bounded assessment limit")]
    InputLimitExceeded,
    #[error("Health coverage result allocation failed")]
    Allocation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(reason: int))]
pub enum HealthCoverageUnknownReason {
    #[cfg_attr(flux, flux::variant(HealthCoverageUnknownReason[0]))]
    Partial,
    #[cfg_attr(flux, flux::variant(HealthCoverageUnknownReason[1]))]
    Inaccessible,
    #[cfg_attr(flux, flux::variant(HealthCoverageUnknownReason[2]))]
    Unsupported,
    #[cfg_attr(flux, flux::variant(HealthCoverageUnknownReason[3]))]
    Failed,
    #[cfg_attr(flux, flux::variant(HealthCoverageUnknownReason[4]))]
    Unobserved,
    #[cfg_attr(flux, flux::variant(HealthCoverageUnknownReason[5]))]
    InvalidInterval,
    #[cfg_attr(flux, flux::variant(HealthCoverageUnknownReason[6]))]
    UnscopedScheduledChange,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(state: int))]
pub enum HealthCoverageStatus {
    #[cfg_attr(flux, flux::variant(HealthCoverageStatus[0]))]
    NoEventsObserved,
    #[cfg_attr(flux, flux::variant(HealthCoverageStatus[1]))]
    EventsObserved,
    #[cfg_attr(flux, flux::variant((HealthCoverageUnknownReason[@reason]) -> HealthCoverageStatus[reason + 2]))]
    Unknown(HealthCoverageUnknownReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
struct HealthScope<'a> {
    account: &'a AccountId,
    region: &'a Region,
    start: EpochMillis,
    end: EpochMillis,
    outcome: ScopeOutcome,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(state: int))]
#[cfg_attr(
    flux,
    flux::invariant(state != 0 || outcome == ScopeOutcome::Complete)
)]
pub struct HealthCoverage<'a> {
    pub account: &'a AccountId,
    pub region: &'a Region,
    pub operation: &'a OperationId,
    pub start: EpochMillis,
    pub end: EpochMillis,
    pub outcome: ScopeOutcome,
    #[cfg_attr(flux, flux::field(HealthCoverageStatus[state]))]
    pub status: HealthCoverageStatus,
}

#[cfg_attr(flux, flux::sig(fn<'a>(
    snapshot: &'a SweepSnapshot,
    operation: &'a OperationId,
    events: &[ScheduledChange],
) -> Result<Vec<HealthCoverage<'a>>, HealthCoverageError>))]
pub fn classify_health_coverage<'a>(
    snapshot: &'a SweepSnapshot,
    operation: &'a OperationId,
    events: &[ScheduledChange],
) -> Result<Vec<HealthCoverage<'a>>, HealthCoverageError> {
    let scope_count = decision::snapshot_scope_count(snapshot)
        .ok_or(HealthCoverageError::InputLimitExceeded)?;
    let identity = snapshot.identity();
    let observes_health = identity
        .services()
        .iter()
        .any(|service| service.as_str() == "health");
    let observes_operation = identity.operations().contains(operation);
    if !decision::inputs_within_limits(
        scope_count,
        snapshot.coverage().len(),
        identity.services().len(),
        identity.operations().len(),
        events,
    )
    {
        return Err(HealthCoverageError::InputLimitExceeded);
    }
    let start = identity.started_at();
    let end = identity.finished_at();
    let mut result = Vec::new();
    result
        .try_reserve_exact(scope_count)
        .map_err(|_| HealthCoverageError::Allocation)?;

    for account in identity.accounts() {
        for region in identity.regions() {
            let outcome = decision::health_scope_outcome(
                snapshot,
                account,
                region,
                operation,
                observes_health,
                observes_operation,
            );
            let scope = HealthScope {
                account,
                region,
                start,
                end,
                outcome,
            };
            result.push(HealthCoverage {
                account,
                region,
                operation,
                start,
                end,
                outcome,
                status: decision::classify_event_listing_scope(
                    &scope,
                    events,
                    operation.as_str() == "DescribeEvents",
                ),
            });
        }
    }

    Ok(result)
}

