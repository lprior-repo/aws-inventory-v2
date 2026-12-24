#![cfg(inventory_verus)]

use vstd::prelude::*;

use super::{
    CheckId, Classification, DependencyScope, Exclusion, FindingReason, NoFindingReason,
    NotAssessedReason, ObservationEvidence, ResourceKind, Wec204Config, Wec204Evidence,
    classify_spec,
};

verus! {

pub open spec fn proof_cfg() -> Wec204Config {
    Wec204Config { expiry_horizon_days: 30, required_lookback_days: 30 }
}

pub open spec fn proof_observation() -> ObservationEvidence {
    ObservationEvidence {
        lookback_days: Some(30),
        dependency_scope: Some(DependencyScope::AccountRegion),
    }
}

pub open spec fn reserved_witness() -> Wec204Evidence {
    Wec204Evidence {
        resource_kind: ResourceKind::ReservedCapacityReservation,
        end_days_away: Some(30),
        reservation_term_days: Some(365),
        reservation_coverage_complete: Some(true),
        eligible_workload_forecast: Some(0),
        renewal_planned: Some(false),
        instance_count: 1,
        host_allocated: None,
        host_compliance_exception: None,
        host_disaster_recovery_exception: None,
        running_instances: None,
        host_assignment_history_days: None,
        reserved_monthly_cents: None,
        on_demand_monthly_cents: None,
        hours_used_over_lookback: None,
        utilization_percent: None,
        utilization_lookback_days: None,
        host_monthly_cents: None,
        observation: proof_observation(),
        exclusion: None,
    }
}

pub open spec fn host_witness() -> Wec204Evidence {
    Wec204Evidence {
        resource_kind: ResourceKind::DedicatedHost,
        end_days_away: None,
        reservation_term_days: None,
        reservation_coverage_complete: None,
        eligible_workload_forecast: None,
        renewal_planned: None,
        instance_count: 1,
        host_allocated: Some(true),
        host_compliance_exception: Some(false),
        host_disaster_recovery_exception: Some(false),
        running_instances: Some(0),
        host_assignment_history_days: Some(30),
        reserved_monthly_cents: None,
        on_demand_monthly_cents: None,
        hours_used_over_lookback: None,
        utilization_percent: None,
        utilization_lookback_days: None,
        host_monthly_cents: None,
        observation: proof_observation(),
        exclusion: None,
    }
}

exec fn reservation_boundary_and_near_miss_are_distinct() {
    let cfg = proof_cfg();
    assert(classify_spec(CheckId::ExpiringReservedCapacity, reserved_witness(), cfg)
        == Classification::Finding(FindingReason::ExpiringReservedCapacity));
    let after = Wec204Evidence { end_days_away: Some(31), ..reserved_witness() };
    assert(classify_spec(CheckId::ExpiringReservedCapacity, after, cfg)
        == Classification::NoFinding(NoFindingReason::PredicateFalse));
}

exec fn reservation_requires_every_eligibility_fact() {
    let cfg = proof_cfg();
    let missing_term = Wec204Evidence { reservation_term_days: None, ..reserved_witness() };
    let missing_coverage = Wec204Evidence { reservation_coverage_complete: None, ..reserved_witness() };
    let missing_forecast = Wec204Evidence { eligible_workload_forecast: None, ..reserved_witness() };
    let future_workload = Wec204Evidence { eligible_workload_forecast: Some(1), ..reserved_witness() };
    let renewed = Wec204Evidence { renewal_planned: Some(true), ..reserved_witness() };
    assert(classify_spec(CheckId::ExpiringReservedCapacity, missing_term, cfg)
        == Classification::NotAssessed(NotAssessedReason::MissingTerm));
    assert(classify_spec(CheckId::ExpiringReservedCapacity, missing_coverage, cfg)
        == Classification::NotAssessed(NotAssessedReason::MissingReservationCoverage));
    assert(classify_spec(CheckId::ExpiringReservedCapacity, missing_forecast, cfg)
        == Classification::NotAssessed(NotAssessedReason::MissingWorkloadForecast));
    assert(classify_spec(CheckId::ExpiringReservedCapacity, future_workload, cfg)
        == Classification::NoFinding(NoFindingReason::PredicateFalse));
    assert(classify_spec(CheckId::ExpiringReservedCapacity, renewed, cfg)
        == Classification::NoFinding(NoFindingReason::PredicateFalse));
}

exec fn idle_host_boundary_and_near_miss_are_distinct() {
    let cfg = proof_cfg();
    assert(classify_spec(CheckId::IdleDedicatedHost, host_witness(), cfg)
        == Classification::Finding(FindingReason::IdleDedicatedHost));
    let active = Wec204Evidence { running_instances: Some(1), ..host_witness() };
    assert(classify_spec(CheckId::IdleDedicatedHost, active, cfg)
        == Classification::NoFinding(NoFindingReason::PredicateFalse));
    let missing_history = Wec204Evidence { host_assignment_history_days: None, ..host_witness() };
    assert(classify_spec(CheckId::IdleDedicatedHost, missing_history, cfg)
        == Classification::NotAssessed(NotAssessedReason::MissingAssignmentHistory));
}

exec fn all_host_exclusions_remain_blocking() {
    let cfg = proof_cfg();
    for exclusion in [Exclusion::Compliance, Exclusion::DisasterRecovery, Exclusion::ReservedHost] {
        let excluded = Wec204Evidence { exclusion: Some(exclusion), ..host_witness() };
        assert(classify_spec(CheckId::IdleDedicatedHost, excluded, cfg) == Classification::Excluded(exclusion));
    }
}

}
