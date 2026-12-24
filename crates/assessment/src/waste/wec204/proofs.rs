#![cfg(inventory_verus)]

use vstd::prelude::*;

use super::{
    classify, CheckId, Classification, DependencyScope, Exclusion, FindingReason, NoFindingReason,
    NotAssessedReason, ObservationEvidence, ResourceKind, Wec204Config, Wec204Evidence,
};

verus! {

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.expiry_horizon_days == 30,
    result.required_lookback_days == 30,
))]
pub fn proof_cfg() -> Wec204Config {
    Wec204Config { expiry_horizon_days: 30, required_lookback_days: 30 }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.lookback_days == Some(30),
    result.dependency_scope == Some(DependencyScope::AccountRegion),
))]
pub fn proof_observation() -> ObservationEvidence {
    ObservationEvidence {
        lookback_days: Some(30),
        dependency_scope: Some(DependencyScope::AccountRegion),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.resource_kind == ResourceKind::ReservedCapacityReservation,
    result.end_days_away == Some(30),
    result.reservation_term_days == Some(365),
    result.reservation_coverage_complete == Some(true),
    result.eligible_workload_forecast == Some(0),
    result.renewal_planned == Some(false),
    result.instance_count == 1,
    result.observation.lookback_days == Some(30),
    result.observation.dependency_scope == Some(DependencyScope::AccountRegion),
    result.exclusion.is_none(),
))]
pub fn reserved_witness() -> Wec204Evidence {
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.resource_kind == ResourceKind::DedicatedHost,
    result.host_allocated == Some(true),
    result.host_compliance_exception == Some(false),
    result.host_disaster_recovery_exception == Some(false),
    result.running_instances == Some(0),
    result.host_assignment_history_days == Some(30),
    result.instance_count == 1,
    result.observation.lookback_days == Some(30),
    result.observation.dependency_scope == Some(DependencyScope::AccountRegion),
    result.exclusion.is_none(),
))]
pub fn host_witness() -> Wec204Evidence {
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
    let base = reserved_witness();
    let exact = classify(CheckId::ExpiringReservedCapacity, base, cfg);
    assert(matches!(exact, Classification::Finding(FindingReason::ExpiringReservedCapacity)));
    let after_ev = Wec204Evidence { end_days_away: Some(31), ..base };
    let after = classify(CheckId::ExpiringReservedCapacity, after_ev, cfg);
    assert(matches!(after, Classification::NoFinding(NoFindingReason::PredicateFalse)));
}

exec fn reservation_requires_every_eligibility_fact() {
    let cfg = proof_cfg();
    let base = reserved_witness();
    let missing_term_ev = Wec204Evidence { reservation_term_days: None, ..base };
    let missing_term = classify(CheckId::ExpiringReservedCapacity, missing_term_ev, cfg);
    assert(matches!(missing_term, Classification::NotAssessed(NotAssessedReason::MissingTerm)));
    let missing_coverage_ev = Wec204Evidence { reservation_coverage_complete: None, ..base };
    let missing_coverage = classify(CheckId::ExpiringReservedCapacity, missing_coverage_ev, cfg);
    assert(matches!(missing_coverage, Classification::NotAssessed(NotAssessedReason::MissingReservationCoverage)));
    let missing_forecast_ev = Wec204Evidence { eligible_workload_forecast: None, ..base };
    let missing_forecast = classify(CheckId::ExpiringReservedCapacity, missing_forecast_ev, cfg);
    assert(matches!(missing_forecast, Classification::NotAssessed(NotAssessedReason::MissingWorkloadForecast)));
    let future_workload_ev = Wec204Evidence { eligible_workload_forecast: Some(1), ..base };
    let future_workload = classify(CheckId::ExpiringReservedCapacity, future_workload_ev, cfg);
    assert(matches!(future_workload, Classification::NoFinding(NoFindingReason::PredicateFalse)));
    let renewed_ev = Wec204Evidence { renewal_planned: Some(true), ..base };
    let renewed = classify(CheckId::ExpiringReservedCapacity, renewed_ev, cfg);
    assert(matches!(renewed, Classification::NoFinding(NoFindingReason::PredicateFalse)));
}

exec fn idle_host_boundary_and_near_miss_are_distinct() {
    let cfg = proof_cfg();
    let base = host_witness();
    let accepted = classify(CheckId::IdleDedicatedHost, base, cfg);
    assert(matches!(accepted, Classification::Finding(FindingReason::IdleDedicatedHost)));
    let active_ev = Wec204Evidence { running_instances: Some(1), ..base };
    let active = classify(CheckId::IdleDedicatedHost, active_ev, cfg);
    assert(matches!(active, Classification::NoFinding(NoFindingReason::PredicateFalse)));
    let missing_history_ev = Wec204Evidence { host_assignment_history_days: None, ..base };
    let missing_history = classify(CheckId::IdleDedicatedHost, missing_history_ev, cfg);
    assert(matches!(missing_history, Classification::NotAssessed(NotAssessedReason::MissingAssignmentHistory)));
}

exec fn all_host_exclusions_remain_blocking() {
    let cfg = proof_cfg();
    let base = host_witness();
    let compliance_ev = Wec204Evidence { exclusion: Some(Exclusion::Compliance), ..base };
    let compliance = classify(CheckId::IdleDedicatedHost, compliance_ev, cfg);
    assert(matches!(compliance, Classification::Excluded(Exclusion::Compliance)));
    let dr_ev = Wec204Evidence { exclusion: Some(Exclusion::DisasterRecovery), ..base };
    let dr = classify(CheckId::IdleDedicatedHost, dr_ev, cfg);
    assert(matches!(dr, Classification::Excluded(Exclusion::DisasterRecovery)));
    let reserved_host_ev = Wec204Evidence { exclusion: Some(Exclusion::ReservedHost), ..base };
    let reserved_host = classify(CheckId::IdleDedicatedHost, reserved_host_ev, cfg);
    assert(matches!(reserved_host, Classification::Excluded(Exclusion::ReservedHost)));
}

}
