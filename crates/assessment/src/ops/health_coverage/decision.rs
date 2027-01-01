use super::{HealthCoverageStatus, HealthCoverageUnknownReason, HealthScope};
use crate::ops::health_change::{
    MAX_HEALTH_BATCH_RECORDS, MAX_HEALTH_BATCH_TARGETS, ScheduledChange,
};
use crate::snapshot::s02::{MAX_SWEEP_COVERAGE, SweepSnapshot};
use inventory_core::inventory::{AccountId, OperationId, Region, ScopeOutcome};

#[cfg(inventory_verus)]
use vstd::prelude::*;

pub(super) fn snapshot_scope_count(snapshot: &SweepSnapshot) -> Option<usize> {
    snapshot
        .identity()
        .accounts()
        .len()
        .checked_mul(snapshot.identity().regions().len())
        .filter(|count| *count <= MAX_SWEEP_COVERAGE)
}

pub(super) fn inputs_within_limits(
    scope_count: usize,
    coverage_count: usize,
    service_count: usize,
    operation_count: usize,
    events: &[ScheduledChange],
) -> bool {
    if events.len() > MAX_HEALTH_BATCH_RECORDS {
        return false;
    }
    let Some(target_count) = events.iter().try_fold(0usize, |count, event| {
        count
            .checked_add(
                event
                    .affected_resources()
                    .map_or(0, |resources| resources.len()),
            )
            .filter(|item_count| *item_count <= MAX_HEALTH_BATCH_TARGETS)
    }) else {
        return false;
    };
    coverage_count
        .checked_add(events.len())
        .and_then(|count| count.checked_add(target_count))
        .and_then(|work_per_scope| work_per_scope.checked_add(1))
        .and_then(|work_per_scope| scope_count.checked_mul(work_per_scope))
        .and_then(|scope_work| scope_work.checked_add(service_count))
        .and_then(|work| work.checked_add(operation_count))
        .is_some_and(|work| work <= super::MAX_HEALTH_COVERAGE_COMPARISONS)
}

pub(super) fn health_scope_outcome(
    snapshot: &SweepSnapshot,
    account: &AccountId,
    region: &Region,
    operation: &OperationId,
    observes_health: bool,
    observes_operation: bool,
) -> ScopeOutcome {
    if !observes_health || !observes_operation {
        return ScopeOutcome::Unobserved;
    }
    let health_outcome = snapshot.coverage().iter().find(|entry| {
        entry.account() == account
            && entry.region() == region
            && entry.service().as_str() == "health"
            && entry.operation() == operation
    });
    health_outcome.map_or(ScopeOutcome::Unobserved, |entry| entry.outcome())
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub(super) enum EventRelation {
    Outside,
    Observed,
    Unknown,
}

#[cfg_attr(flux, flux::sig(fn(
    start: i64,
    end: i64,
    event_start: i64,
    event_end: i64,
) -> bool[
    start <= end && event_start <= event_end && event_start <= end && start <= event_end
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (start <= end && event_start <= event_end && event_start <= end && start <= event_end),
))]
pub(super) fn intervals_overlap(start: i64, end: i64, event_start: i64, event_end: i64) -> bool {
    start <= end && event_start <= event_end && event_start <= end && start <= event_end
}

pub(super) fn event_relation(
    account: &AccountId,
    region: &Region,
    start: i64,
    end: i64,
    event: &ScheduledChange,
) -> EventRelation {
    let target_matches = match event.affected_resources() {
        None | Some([]) => None,
        Some(resources) => Some(
            resources
                .iter()
                .any(|resource| &resource.account == account && &resource.region == region),
        ),
    };
    let arn_region = event.event_arn().split(':').nth(3).unwrap_or_default();
    let arn_matches_event_region = match event.region() {
        Region::Global => arn_region.is_empty(),
        Region::Regional(_) => arn_region == event.region().as_str(),
    };
    let arn_matches_scope = if arn_region.is_empty() {
        matches!(region, Region::Global)
    } else {
        arn_region == region.as_str()
    };
    let region_claimed = event.region() == region || arn_matches_scope;
    let region_conflict = !arn_matches_event_region;
    if target_matches == Some(false) && (!region_conflict || !region_claimed) {
        return EventRelation::Outside;
    }
    if !region_claimed && target_matches != Some(true) {
        return EventRelation::Outside;
    }
    let event_start = event.start().value();
    if event_start > end {
        return EventRelation::Outside;
    }
    match event.end().map(|instant| instant.value()) {
        Some(event_end) if !intervals_overlap(start, end, event_start, event_end) => {
            EventRelation::Outside
        }
        Some(_) if region_conflict => EventRelation::Unknown,
        Some(_) => match target_matches {
            Some(true) if event.region() == region => EventRelation::Observed,
            Some(true) | None => EventRelation::Unknown,
            Some(false) => EventRelation::Outside,
        },
        None if event_start < start || region_conflict => EventRelation::Unknown,
        None => match target_matches {
            Some(true) if event.region() == region => EventRelation::Observed,
            Some(true) | None => EventRelation::Unknown,
            Some(false) => EventRelation::Outside,
        },
    }
}

pub(super) fn classify_event_listing_scope(
    scope: &HealthScope<'_>,
    events: &[ScheduledChange],
    is_event_listing_operation: bool,
) -> HealthCoverageStatus {
    if is_event_listing_operation {
        classify_scope(scope, events)
    } else {
        coverage_status(
            scope.outcome,
            false,
            scope.start.value() <= scope.end.value(),
            false,
            false,
        )
    }
}

pub(super) fn classify_scope(
    scope: &HealthScope<'_>,
    events: &[ScheduledChange],
) -> HealthCoverageStatus {
    let interval_valid = scope.start.value() <= scope.end.value();
    if !interval_valid {
        return coverage_status(scope.outcome, true, false, false, false);
    }
    if scope.outcome != ScopeOutcome::Complete || events.is_empty() {
        return coverage_status(scope.outcome, true, true, false, false);
    }
    let mut event_observed = false;
    let mut event_scope_unknown = false;
    for event in events {
        match event_relation(
            scope.account,
            scope.region,
            scope.start.value(),
            scope.end.value(),
            event,
        ) {
            EventRelation::Outside => {}
            EventRelation::Observed => event_observed = true,
            EventRelation::Unknown => event_scope_unknown = true,
        }
    }
    coverage_status(
        scope.outcome,
        true,
        interval_valid,
        event_observed,
        event_scope_unknown,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result == HealthCoverageStatus::NoEventsObserved) == (outcome == ScopeOutcome::Complete
        && listing && interval_valid && !event_observed && !event_scope_unknown),
    (result == HealthCoverageStatus::EventsObserved) == (outcome == ScopeOutcome::Complete
        && listing && interval_valid && event_observed && !event_scope_unknown),
    !interval_valid ==> result == HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::InvalidInterval),
    interval_valid ==> match outcome {
        ScopeOutcome::Complete => {
            (!listing ==> result == HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Unsupported))
            && (listing && event_scope_unknown ==> result == HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::UnscopedScheduledChange))
        },
        ScopeOutcome::Partial => result == HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Partial),
        ScopeOutcome::Inaccessible => result == HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Inaccessible),
        ScopeOutcome::Unsupported => result == HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Unsupported),
        ScopeOutcome::Failed => result == HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Failed),
        ScopeOutcome::Unobserved => result == HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Unobserved),
    },
))]
#[cfg_attr(flux, flux::sig(fn(
    outcome: ScopeOutcome,
    listing: bool,
    interval_valid: bool,
    event_observed: bool,
    event_scope_unknown: bool,
) -> HealthCoverageStatus[
    if !interval_valid {
        7
    } else if outcome == ScopeOutcome::Complete {
        if !listing { 4 } else if event_scope_unknown { 8 } else if event_observed { 1 } else { 0 }
    } else if outcome == ScopeOutcome::Partial {
        2
    } else if outcome == ScopeOutcome::Inaccessible {
        3
    } else if outcome == ScopeOutcome::Unsupported {
        4
    } else if outcome == ScopeOutcome::Failed {
        5
    } else {
        6
    }
]))]
pub(super) fn coverage_status(
    outcome: ScopeOutcome,
    listing: bool,
    interval_valid: bool,
    event_observed: bool,
    event_scope_unknown: bool,
) -> HealthCoverageStatus {
    if !interval_valid {
        return HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::InvalidInterval);
    }
    match outcome {
        ScopeOutcome::Complete => {
            if !listing {
                HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Unsupported)
            } else if event_scope_unknown {
                HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::UnscopedScheduledChange)
            } else if event_observed {
                HealthCoverageStatus::EventsObserved
            } else {
                HealthCoverageStatus::NoEventsObserved
            }
        }
        ScopeOutcome::Partial => {
            HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Partial)
        }
        ScopeOutcome::Inaccessible => {
            HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Inaccessible)
        }
        ScopeOutcome::Unsupported => {
            HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Unsupported)
        }
        ScopeOutcome::Failed => HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Failed),
        ScopeOutcome::Unobserved => {
            HealthCoverageStatus::Unknown(HealthCoverageUnknownReason::Unobserved)
        }
    }
}
