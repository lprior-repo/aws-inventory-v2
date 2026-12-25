#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wec207/decision.rs"]
mod decision;

use decision::{
    CheckId, Classification, NotAssessedReason, OnDemandRate, WorkloadClass, WorkloadEvidence,
};
use vstd::prelude::*;

verus! {

pub open spec fn some_hours(hours: i128) -> Option<i128> {
    Some(hours)
}

/// The production threshold decision is exact on both sides of the boundary.
proof fn threshold_boundary_exact(delta: i128, threshold: i128)
    ensures
        match decision::threshold_classification_spec(delta, threshold) {
            Classification::Priced { monthly_savings } => {
                monthly_savings == delta && delta > 0 && delta >= threshold
            }
            Classification::BelowThreshold { delta: d } => {
                d == delta && (delta <= 0 || delta < threshold)
            }
            _ => false,
        },
{
    assert(decision::either_side_spec(delta, threshold));
}

/// A priced off-hours classification uses the proven delta and resolved rate.
proof fn priced_off_hours_implies_proven_delta(
    e: WorkloadEvidence,
    rate: OnDemandRate,
    threshold: i128,
)
    requires
        e.workload_class == WorkloadClass::NonProduction,
        rate.usd_scaled_per_hour == Some(10_000_000i128),
        threshold == 500,
        e.observed_running_hours == some_hours(2_000),
        e.lookback_hours == some_hours(2_500),
        e.scheduled_window_hours == some_hours(1_000),
        e.instance_type_digest.is_some(),
        e.deployed_resource_digest.is_some(),
    ensures
        match decision::classify_spec(CheckId::OffHoursNonprodRuntime, e, rate, threshold) {
            Classification::Priced { monthly_savings } => {
                monthly_savings > 0
                    && monthly_savings >= threshold
                    && monthly_savings == (2_000 - 1_000) * 10_000_000 / 10_000
            }
            _ => false,
        },
{
    reveal(decision::checked_excess_hours_spec);
    reveal(decision::checked_rate_delta_spec);
    assert(decision::quantities_valid_spec(e));
    assert(decision::classify_off_hours_spec(e, 10_000_000, threshold)
        == (Classification::Priced { monthly_savings: 1_000_000 }));
    assert(decision::off_hours_delta_spec(2_000, 1_000, 10_000_000) == 10_000_000_000);
    assert(decision::truncated_micros_spec(10_000_000_000) == 1_000_000);
    assert(decision::threshold_classification_spec(1_000_000, 500)
        == (Classification::Priced { monthly_savings: 1_000_000 }));
}

/// A priced unmatched-reservation classification requires both hygiene signals.
proof fn priced_unmatched_implies_observed_signals(
    e: WorkloadEvidence,
    rate: OnDemandRate,
    threshold: i128,
)
    requires
        rate.usd_scaled_per_hour == Some(10_000_000i128),
        threshold == 500,
        decision::quantities_valid_spec(e),
        e.observed_running_hours == some_hours(1),
        e.lookback_hours == some_hours(1),
        e.deployed_resource_digest.is_some(),
        e.reservation_scope.is_some(),
        e.reservation_scope == e.uncovered_scope,
        e.on_demand_line_observed,
        e.instance_type_digest.is_some(),
    ensures
        match decision::classify_spec(CheckId::UnmatchedReservedInstance, e, rate, threshold) {
            Classification::Priced { monthly_savings } => {
                monthly_savings > 0
                    && e.reservation_scope.is_some()
                    && e.reservation_scope == e.uncovered_scope
                    && e.on_demand_line_observed
            }
            _ => false,
        },
{
    assert(decision::classify_unmatched_spec(e, 10_000_000, threshold)
        == (Classification::Priced { monthly_savings: 1_000 }));
    assert(decision::unmatched_delta_spec(1, 10_000_000) == 10_000_000);
    assert(decision::truncated_micros_spec(10_000_000) == 1_000);
    assert(decision::threshold_classification_spec(1_000, 500)
        == (Classification::Priced { monthly_savings: 1_000 }));
}

proof fn witness_off_hours_priced(
    instance_type_digest: [u8; 32],
    deployed_resource_digest: [u8; 32],
)
    ensures
        decision::classify_spec(
            CheckId::OffHoursNonprodRuntime,
            witness_off_hours_evidence(instance_type_digest, deployed_resource_digest),
            witness_resolved_rate(),
            500,
        ) == (Classification::Priced { monthly_savings: 1_000_000 }),
{
    let e = witness_off_hours_evidence(instance_type_digest, deployed_resource_digest);
    let rate = witness_resolved_rate();
    let result = decision::classify_spec(CheckId::OffHoursNonprodRuntime, e, rate, 500);
    reveal(decision::checked_excess_hours_spec);
    reveal(decision::checked_rate_delta_spec);
    assert(decision::quantities_valid_spec(e));
    assert(decision::classify_off_hours_spec(e, 10_000_000, 500)
        == (Classification::Priced { monthly_savings: 1_000_000 }));
    assert(result == (Classification::Priced { monthly_savings: 1_000_000 }));
}

pub open spec fn witness_off_hours_evidence(
    instance_type_digest: [u8; 32],
    deployed_resource_digest: [u8; 32],
) -> WorkloadEvidence {
    WorkloadEvidence {
        workload_class: WorkloadClass::NonProduction,
        observed_running_hours: some_hours(2_000),
        lookback_hours: some_hours(2_500),
        scheduled_window_hours: some_hours(1_000),
        reservation_scope: None,
        uncovered_scope: None,
        instance_type_digest: Some(instance_type_digest),
        on_demand_line_observed: false,
        deployed_resource_digest: Some(deployed_resource_digest),
    }
}

pub open spec fn witness_resolved_rate() -> OnDemandRate {
    decision::unbound_rate_spec(Some(10_000_000i128))
}

proof fn witness_missing_rate_not_assessed(
    instance_type_digest: [u8; 32],
    deployed_resource_digest: [u8; 32],
)
    ensures
        decision::classify_spec(
            CheckId::OffHoursNonprodRuntime,
            witness_off_hours_evidence(instance_type_digest, deployed_resource_digest),
            decision::unbound_rate_spec(None),
            500,
        ) == (Classification::NotAssessed(NotAssessedReason::MissingOnDemandRate)),
{
    let e = witness_off_hours_evidence(instance_type_digest, deployed_resource_digest);
    let result = decision::classify_spec(
        CheckId::OffHoursNonprodRuntime,
        e,
        decision::unbound_rate_spec(None),
        500,
    );
    assert(decision::quantities_valid_spec(e));
    assert(result == (Classification::NotAssessed(NotAssessedReason::MissingOnDemandRate)));
}

proof fn witness_missing_coverage_not_assessed(deployed_resource_digest: [u8; 32])
    ensures
        decision::classify_spec(
            CheckId::UnmatchedReservedInstance,
            witness_unmatched_evidence_without_coverage(deployed_resource_digest),
            witness_resolved_rate(),
            500,
        ) == (Classification::NotAssessed(NotAssessedReason::MissingCoverageObservation)),
{
    let e = witness_unmatched_evidence_without_coverage(deployed_resource_digest);
    let result = decision::classify_spec(
        CheckId::UnmatchedReservedInstance,
        e,
        witness_resolved_rate(),
        500,
    );
    assert(decision::quantities_valid_spec(e));
    assert(result == (Classification::NotAssessed(
        NotAssessedReason::MissingCoverageObservation)));
}

pub open spec fn witness_unmatched_evidence_without_coverage(
    deployed_resource_digest: [u8; 32],
) -> WorkloadEvidence {
    WorkloadEvidence {
        workload_class: WorkloadClass::Other,
        observed_running_hours: None,
        lookback_hours: None,
        scheduled_window_hours: None,
        reservation_scope: Some(7),
        uncovered_scope: None,
        instance_type_digest: None,
        on_demand_line_observed: true,
        deployed_resource_digest: Some(deployed_resource_digest),
    }
}

proof fn witness_mismatched_reservation_scope_not_assessed(
    deployed_resource_digest: [u8; 32],
)
    ensures
        decision::classify_spec(
            CheckId::UnmatchedReservedInstance,
            witness_mismatched_reservation_evidence(deployed_resource_digest),
            witness_resolved_rate(),
            500,
        ) == (Classification::NotAssessed(NotAssessedReason::MissingCoverageObservation)),
{
    let e = witness_mismatched_reservation_evidence(deployed_resource_digest);
    let result = decision::classify_spec(
        CheckId::UnmatchedReservedInstance,
        e,
        witness_resolved_rate(),
        500,
    );
    assert(decision::quantities_valid_spec(e));
    assert(e.reservation_scope != e.uncovered_scope);
    assert(result == (Classification::NotAssessed(
        NotAssessedReason::MissingCoverageObservation)));
}

pub open spec fn witness_mismatched_reservation_evidence(
    deployed_resource_digest: [u8; 32],
) -> WorkloadEvidence {
    WorkloadEvidence {
        workload_class: WorkloadClass::Other,
        observed_running_hours: None,
        lookback_hours: None,
        scheduled_window_hours: None,
        reservation_scope: Some(7),
        uncovered_scope: Some(8),
        instance_type_digest: None,
        on_demand_line_observed: true,
        deployed_resource_digest: Some(deployed_resource_digest),
    }
}

proof fn witness_other_class_not_eligible(deployed_resource_digest: [u8; 32])
    ensures
        decision::classify_spec(
            CheckId::OffHoursNonprodRuntime,
            witness_unmatched_evidence_without_coverage(deployed_resource_digest),
            witness_resolved_rate(),
            500,
        ) == (Classification::NotEligible),
{
    let e = witness_unmatched_evidence_without_coverage(deployed_resource_digest);
    let result = decision::classify_spec(
        CheckId::OffHoursNonprodRuntime,
        e,
        witness_resolved_rate(),
        500,
    );
    assert(e.workload_class == WorkloadClass::Other);
    assert(result == (Classification::NotEligible));
}

// Executable witnesses call the production exec functions.  The spec theorems
// above remain as symbolic properties; these functions exercise the exec/spec
// postconditions with concrete evidence and an unbound rate. Genuine quote
// binding and CSV projection are covered by native tests, not this proof.
fn exec_witness_off_hours_priced() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: 1_000_000 }),
{
    proof! {
        reveal(decision::checked_excess_hours_spec);
        reveal(decision::checked_rate_delta_spec);
    }
    decision::classify(
        CheckId::OffHoursNonprodRuntime,
        WorkloadEvidence {
            workload_class: WorkloadClass::NonProduction,
            observed_running_hours: Some(2_000),
            lookback_hours: Some(2_500),
            scheduled_window_hours: Some(1_000),
            reservation_scope: None,
            uncovered_scope: None,
            instance_type_digest: Some([7; 32]),
            on_demand_line_observed: false,
            deployed_resource_digest: Some([8; 32]),
        },
        OnDemandRate::unbound(Some(10_000_000)),
        500,
    )
}

fn exec_witness_unmatched_priced() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: 1_000 }),
{
    decision::classify(
        CheckId::UnmatchedReservedInstance,
        WorkloadEvidence {
            workload_class: WorkloadClass::Other,
            observed_running_hours: Some(1),
            lookback_hours: Some(1),
            scheduled_window_hours: None,
            reservation_scope: Some(7),
            uncovered_scope: Some(7),
            instance_type_digest: Some([7; 32]),
            on_demand_line_observed: true,
            deployed_resource_digest: Some([8; 32]),
        },
        OnDemandRate::unbound(Some(10_000_000)),
        500,
    )
}

fn exec_witness_off_hours_below_threshold() -> (result: Classification)
    ensures
        result == (Classification::BelowThreshold { delta: 99 }),
{
    proof! {
        reveal(decision::checked_excess_hours_spec);
        reveal(decision::checked_rate_delta_spec);
    }
    decision::classify(
        CheckId::OffHoursNonprodRuntime,
        WorkloadEvidence {
            workload_class: WorkloadClass::NonProduction,
            observed_running_hours: Some(259),
            lookback_hours: Some(744),
            scheduled_window_hours: Some(160),
            reservation_scope: None,
            uncovered_scope: None,
            instance_type_digest: Some([7; 32]),
            on_demand_line_observed: false,
            deployed_resource_digest: Some([8; 32]),
        },
        OnDemandRate::unbound(Some(10_000)),
        100,
    )
}

fn exec_witness_unmatched_below_threshold() -> (result: Classification)
    ensures
        result == (Classification::BelowThreshold { delta: 99 }),
{
    decision::classify(
        CheckId::UnmatchedReservedInstance,
        WorkloadEvidence {
            workload_class: WorkloadClass::Other,
            observed_running_hours: Some(99),
            lookback_hours: Some(744),
            scheduled_window_hours: None,
            reservation_scope: Some(7),
            uncovered_scope: Some(7),
            instance_type_digest: Some([7; 32]),
            on_demand_line_observed: true,
            deployed_resource_digest: Some([8; 32]),
        },
        OnDemandRate::unbound(Some(10_000)),
        100,
    )
}

fn exec_witness_off_hours_at_threshold() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: 100 }),
{
    proof! {
        reveal(decision::checked_excess_hours_spec);
        reveal(decision::checked_rate_delta_spec);
    }
    decision::classify(
        CheckId::OffHoursNonprodRuntime,
        WorkloadEvidence {
            workload_class: WorkloadClass::NonProduction,
            observed_running_hours: Some(260),
            lookback_hours: Some(744),
            scheduled_window_hours: Some(160),
            reservation_scope: None,
            uncovered_scope: None,
            instance_type_digest: Some([7; 32]),
            on_demand_line_observed: false,
            deployed_resource_digest: Some([8; 32]),
        },
        OnDemandRate::unbound(Some(10_000)),
        100,
    )
}

fn exec_witness_unmatched_at_threshold() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: 100 }),
{
    decision::classify(
        CheckId::UnmatchedReservedInstance,
        WorkloadEvidence {
            workload_class: WorkloadClass::Other,
            observed_running_hours: Some(100),
            lookback_hours: Some(744),
            scheduled_window_hours: None,
            reservation_scope: Some(7),
            uncovered_scope: Some(7),
            instance_type_digest: Some([7; 32]),
            on_demand_line_observed: true,
            deployed_resource_digest: Some([8; 32]),
        },
        OnDemandRate::unbound(Some(10_000)),
        100,
    )
}

fn exec_witness_threshold_at_boundary() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: 100 }),
{
    decision::threshold_classification(100, 100)
}

fn exec_witness_threshold_below_boundary() -> (result: Classification)
    ensures
        result == (Classification::BelowThreshold { delta: 99 }),
{
    decision::threshold_classification(99, 100)
}

fn exec_witness_threshold_nonpositive() -> (result: (Classification, Classification))
    ensures
        result.0 == (Classification::BelowThreshold { delta: 0 }),
        result.1 == (Classification::BelowThreshold { delta: -1i128 }),
{
    (
        decision::threshold_classification(0, 0),
        decision::threshold_classification(-1i128, 0),
    )
}

fn exec_witness_missing_rate_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingOnDemandRate),
{
    decision::classify(
        CheckId::OffHoursNonprodRuntime,
        WorkloadEvidence {
            workload_class: WorkloadClass::NonProduction,
            observed_running_hours: Some(720),
            lookback_hours: Some(744),
            scheduled_window_hours: Some(160),
            reservation_scope: None,
            uncovered_scope: None,
            instance_type_digest: Some([7; 32]),
            on_demand_line_observed: false,
            deployed_resource_digest: Some([8; 32]),
        },
        OnDemandRate::unbound(None),
        100,
    )
}

fn exec_witness_missing_running_hours_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingRunningHours),
{
    decision::classify(
        CheckId::OffHoursNonprodRuntime,
        WorkloadEvidence {
            workload_class: WorkloadClass::NonProduction,
            observed_running_hours: None,
            lookback_hours: Some(744),
            scheduled_window_hours: Some(160),
            reservation_scope: None,
            uncovered_scope: None,
            instance_type_digest: Some([7; 32]),
            on_demand_line_observed: false,
            deployed_resource_digest: Some([8; 32]),
        },
        OnDemandRate::unbound(Some(10_000)),
        100,
    )
}

fn exec_witness_missing_lookback_hours_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingLookbackHours),
{
    decision::classify(
        CheckId::OffHoursNonprodRuntime,
        WorkloadEvidence {
            workload_class: WorkloadClass::NonProduction,
            observed_running_hours: Some(100),
            lookback_hours: None,
            scheduled_window_hours: Some(40),
            reservation_scope: None,
            uncovered_scope: None,
            instance_type_digest: Some([7; 32]),
            on_demand_line_observed: false,
            deployed_resource_digest: Some([8; 32]),
        },
        OnDemandRate::unbound(Some(10_000)),
        100,
    )
}

fn exec_witness_missing_window_hours_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingScheduledWindowHours),
{
    decision::classify(
        CheckId::OffHoursNonprodRuntime,
        WorkloadEvidence {
            workload_class: WorkloadClass::NonProduction,
            observed_running_hours: Some(720),
            lookback_hours: Some(744),
            scheduled_window_hours: None,
            reservation_scope: None,
            uncovered_scope: None,
            instance_type_digest: Some([7; 32]),
            on_demand_line_observed: false,
            deployed_resource_digest: Some([8; 32]),
        },
        OnDemandRate::unbound(Some(10_000)),
        100,
    )
}

fn exec_witness_missing_instance_type_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingInstanceType),
{
    decision::classify(
        CheckId::OffHoursNonprodRuntime,
        WorkloadEvidence {
            workload_class: WorkloadClass::NonProduction,
            observed_running_hours: Some(720),
            lookback_hours: Some(744),
            scheduled_window_hours: Some(160),
            reservation_scope: None,
            uncovered_scope: None,
            instance_type_digest: None,
            on_demand_line_observed: false,
            deployed_resource_digest: Some([8; 32]),
        },
        OnDemandRate::unbound(Some(10_000)),
        100,
    )
}

fn exec_witness_missing_deployed_identity_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity),
{
    decision::classify(
        CheckId::OffHoursNonprodRuntime,
        WorkloadEvidence {
            workload_class: WorkloadClass::NonProduction,
            observed_running_hours: Some(720),
            lookback_hours: Some(744),
            scheduled_window_hours: Some(160),
            reservation_scope: None,
            uncovered_scope: None,
            instance_type_digest: Some([7; 32]),
            on_demand_line_observed: false,
            deployed_resource_digest: None,
        },
        OnDemandRate::unbound(Some(10_000)),
        100,
    )
}

fn exec_witness_invalid_quantity_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
{
    decision::classify(
        CheckId::OffHoursNonprodRuntime,
        WorkloadEvidence {
            workload_class: WorkloadClass::NonProduction,
            observed_running_hours: Some(-5),
            lookback_hours: Some(744),
            scheduled_window_hours: Some(160),
            reservation_scope: None,
            uncovered_scope: None,
            instance_type_digest: Some([7; 32]),
            on_demand_line_observed: false,
            deployed_resource_digest: Some([8; 32]),
        },
        OnDemandRate::unbound(Some(10_000)),
        100,
    )
}

fn exec_witness_off_hours_overflow_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
{
    proof! {
        reveal(decision::checked_excess_hours_spec);
        reveal(decision::checked_rate_delta_spec);
    }
    decision::classify(
        CheckId::OffHoursNonprodRuntime,
        WorkloadEvidence {
            workload_class: WorkloadClass::NonProduction,
            observed_running_hours: Some(i128::MAX),
            lookback_hours: Some(i128::MAX),
            scheduled_window_hours: Some(0),
            reservation_scope: None,
            uncovered_scope: None,
            instance_type_digest: Some([7; 32]),
            on_demand_line_observed: false,
            deployed_resource_digest: Some([8; 32]),
        },
        OnDemandRate::unbound(Some(i128::MAX)),
        100,
    )
}

fn exec_witness_wrong_class_not_eligible() -> (result: Classification)
    ensures
        result == Classification::NotEligible,
{
    decision::classify(
        CheckId::OffHoursNonprodRuntime,
        WorkloadEvidence {
            workload_class: WorkloadClass::Other,
            observed_running_hours: Some(720),
            lookback_hours: Some(744),
            scheduled_window_hours: Some(160),
            reservation_scope: None,
            uncovered_scope: None,
            instance_type_digest: Some([7; 32]),
            on_demand_line_observed: false,
            deployed_resource_digest: Some([8; 32]),
        },
        OnDemandRate::unbound(Some(10_000)),
        100,
    )
}

fn exec_witness_missing_coverage_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingCoverageObservation),
{
    decision::classify(
        CheckId::UnmatchedReservedInstance,
        WorkloadEvidence {
            workload_class: WorkloadClass::Other,
            observed_running_hours: None,
            lookback_hours: None,
            scheduled_window_hours: None,
            reservation_scope: Some(7),
            uncovered_scope: None,
            instance_type_digest: None,
            on_demand_line_observed: true,
            deployed_resource_digest: Some([8; 32]),
        },
        OnDemandRate::unbound(Some(10_000)),
        100,
    )
}

fn exec_witness_mismatched_reservation_scope_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingCoverageObservation),
{
    decision::classify(
        CheckId::UnmatchedReservedInstance,
        WorkloadEvidence {
            workload_class: WorkloadClass::Other,
            observed_running_hours: None,
            lookback_hours: None,
            scheduled_window_hours: None,
            reservation_scope: Some(7),
            uncovered_scope: Some(8),
            instance_type_digest: None,
            on_demand_line_observed: true,
            deployed_resource_digest: Some([8; 32]),
        },
        OnDemandRate::unbound(Some(10_000)),
        100,
    )
}

fn exec_witness_missing_on_demand_line_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingOnDemandLine),
{
    decision::classify(
        CheckId::UnmatchedReservedInstance,
        WorkloadEvidence {
            workload_class: WorkloadClass::Other,
            observed_running_hours: Some(1),
            lookback_hours: Some(1),
            scheduled_window_hours: None,
            reservation_scope: Some(7),
            uncovered_scope: Some(7),
            instance_type_digest: Some([7; 32]),
            on_demand_line_observed: false,
            deployed_resource_digest: Some([8; 32]),
        },
        OnDemandRate::unbound(Some(10_000)),
        100,
    )
}

fn exec_witness_unmatched_missing_rate_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingOnDemandRate),
{
    decision::classify(
        CheckId::UnmatchedReservedInstance,
        WorkloadEvidence {
            workload_class: WorkloadClass::Other,
            observed_running_hours: Some(1),
            lookback_hours: Some(1),
            scheduled_window_hours: None,
            reservation_scope: Some(7),
            uncovered_scope: Some(7),
            instance_type_digest: Some([7; 32]),
            on_demand_line_observed: true,
            deployed_resource_digest: Some([8; 32]),
        },
        OnDemandRate::unbound(None),
        100,
    )
}

fn exec_witness_unmatched_invalid_quantity_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
{
    decision::classify(
        CheckId::UnmatchedReservedInstance,
        WorkloadEvidence {
            workload_class: WorkloadClass::Other,
            observed_running_hours: Some(-1),
            lookback_hours: Some(744),
            scheduled_window_hours: None,
            reservation_scope: Some(7),
            uncovered_scope: Some(7),
            instance_type_digest: Some([7; 32]),
            on_demand_line_observed: true,
            deployed_resource_digest: Some([8; 32]),
        },
        OnDemandRate::unbound(Some(10_000)),
        100,
    )
}

fn exec_witness_unmatched_overflow_not_assessed() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
{
    decision::classify(
        CheckId::UnmatchedReservedInstance,
        WorkloadEvidence {
            workload_class: WorkloadClass::Other,
            observed_running_hours: Some(i128::MAX),
            lookback_hours: Some(i128::MAX),
            scheduled_window_hours: None,
            reservation_scope: Some(7),
            uncovered_scope: Some(7),
            instance_type_digest: Some([7; 32]),
            on_demand_line_observed: true,
            deployed_resource_digest: Some([8; 32]),
        },
        OnDemandRate::unbound(Some(i128::MAX)),
        100,
    )
}

} // verus!

fn main() {}
