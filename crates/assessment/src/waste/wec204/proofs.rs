#![cfg(inventory_verus)]

use vstd::prelude::*;

use super::{
    CheckId, Classification, ClassificationView, DependencyScope, Exclusion, NotAssessedReason,
    ObservationEvidence, ResourceKind, Wec204Config, Wec204Evidence, classification_view, classify,
};

verus! {

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.expiry_horizon_days == 30,
    result.savings_threshold_cents == 250,
    result.required_lookback_days == 14,
    result.idle_utilization_threshold_percent == 5,
))]
fn proof_cfg() -> Wec204Config {
    Wec204Config {
        expiry_horizon_days: 30,
        savings_threshold_cents: 250,
        required_lookback_days: 14,
        idle_utilization_threshold_percent: 5,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.lookback_days == Some(14),
    result.dependency_scope == Some(DependencyScope::AccountRegion),
))]
fn proof_observation() -> ObservationEvidence {
    ObservationEvidence {
        lookback_days: Some(14),
        dependency_scope: Some(DependencyScope::AccountRegion),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.resource_kind == ResourceKind::ReservedCapacityReservation,
    result.end_days_away == Some(10),
    result.instance_count == 2,
    result.observation.lookback_days == Some(14),
    result.observation.dependency_scope == Some(DependencyScope::AccountRegion),
    result.exclusion is None,
))]
fn reserved_witness_evidence() -> Wec204Evidence {
    Wec204Evidence {
        resource_kind: ResourceKind::ReservedCapacityReservation,
        end_days_away: Some(10),
        instance_count: 2,
        reserved_monthly_cents: Some(100),
        on_demand_monthly_cents: Some(300),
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
    result.instance_count == 1,
    result.hours_used_over_lookback == Some(0),
    result.utilization_percent == Some(0),
    result.utilization_lookback_days == Some(14),
    result.observation.lookback_days == Some(14),
    result.observation.dependency_scope == Some(DependencyScope::AccountRegion),
    result.exclusion is None,
))]
fn host_witness_evidence() -> Wec204Evidence {
    Wec204Evidence {
        resource_kind: ResourceKind::DedicatedHost,
        end_days_away: None,
        instance_count: 1,
        reserved_monthly_cents: None,
        on_demand_monthly_cents: None,
        hours_used_over_lookback: Some(0),
        utilization_percent: Some(0),
        utilization_lookback_days: Some(14),
        host_monthly_cents: Some(500),
        observation: proof_observation(),
        exclusion: None,
    }
}

exec fn reserved_capacity_signal_isolated_but_unpriced() {
    let ev = reserved_witness_evidence();
    let cfg = proof_cfg();
    let accepted = classify(CheckId::ExpiringReservedCapacity, ev, cfg);
    assert(matches!(accepted, Classification::NotAssessed(NotAssessedReason::UnpricedCost)));
    let wrong_id = classify(CheckId::IdleDedicatedHost, ev, cfg);
    assert(matches!(wrong_id, Classification::NotEligible));
}

exec fn reservation_horizon_is_inclusive_but_never_prices() {
    let cfg = proof_cfg();
    let exact = Wec204Evidence {
        end_days_away: Some(30),
        ..reserved_witness_evidence()
    };
    let active = Wec204Evidence {
        end_days_away: Some(31),
        ..reserved_witness_evidence()
    };
    let exact_result = classify(CheckId::ExpiringReservedCapacity, exact, cfg);
    let active_result = classify(CheckId::ExpiringReservedCapacity, active, cfg);
    assert(matches!(exact_result, Classification::NotAssessed(NotAssessedReason::UnpricedCost)));
    assert(matches!(active_result, Classification::NotEligible));
}

exec fn idle_host_signal_isolated_but_unpriced() {
    let ev = host_witness_evidence();
    let cfg = proof_cfg();
    let accepted = classify(CheckId::IdleDedicatedHost, ev, cfg);
    assert(matches!(accepted, Classification::NotAssessed(NotAssessedReason::UnpricedCost)));
    let wrong_id = classify(CheckId::ExpiringReservedCapacity, ev, cfg);
    assert(matches!(wrong_id, Classification::NotEligible));
}

exec fn missing_required_inputs_are_unknown_not_zero() {
    let cfg = proof_cfg();
    let reserved = reserved_witness_evidence();
    let missing_lookback = Wec204Evidence {
        observation: ObservationEvidence {
            lookback_days: None,
            dependency_scope: Some(DependencyScope::AccountRegion),
        },
        ..reserved
    };
    let missing_scope = Wec204Evidence {
        observation: ObservationEvidence { lookback_days: Some(14), dependency_scope: None },
        ..reserved
    };
    let missing_signal = Wec204Evidence { end_days_away: None, ..reserved };
    let host = host_witness_evidence();
    let missing_price = Wec204Evidence { host_monthly_cents: None, ..host };
    let host_missing_lookback = Wec204Evidence {
        observation: ObservationEvidence {
            lookback_days: None,
            dependency_scope: Some(DependencyScope::AccountRegion),
        },
        ..host
    };
    let host_missing_scope = Wec204Evidence {
        observation: ObservationEvidence { lookback_days: Some(14), dependency_scope: None },
        ..host
    };
    let host_missing_utilization = Wec204Evidence { utilization_percent: None, ..host };
    let host_mismatched_window = Wec204Evidence { utilization_lookback_days: Some(13), ..host };

    let missing_lookback_result = classify(
        CheckId::ExpiringReservedCapacity,
        missing_lookback,
        cfg,
    );
    assert(matches!(missing_lookback_result, Classification::NotAssessed(
        NotAssessedReason::MissingObservation,
    )));
    let missing_scope_result = classify(CheckId::ExpiringReservedCapacity, missing_scope, cfg);
    assert(matches!(missing_scope_result, Classification::NotAssessed(
        NotAssessedReason::MissingDependencyScope,
    )));
    let missing_signal_result = classify(CheckId::ExpiringReservedCapacity, missing_signal, cfg);
    assert(matches!(missing_signal_result, Classification::NotAssessed(
        NotAssessedReason::MissingSignal,
    )));
    let missing_price_result = classify(CheckId::IdleDedicatedHost, missing_price, cfg);
    assert(matches!(missing_price_result, Classification::NotAssessed(
        NotAssessedReason::UnpricedCost,
    )));
    let host_missing_lookback_result = classify(
        CheckId::IdleDedicatedHost,
        host_missing_lookback,
        cfg,
    );
    assert(matches!(host_missing_lookback_result, Classification::NotAssessed(
        NotAssessedReason::MissingObservation,
    )));
    let host_missing_scope_result = classify(CheckId::IdleDedicatedHost, host_missing_scope, cfg);
    assert(matches!(host_missing_scope_result, Classification::NotAssessed(
        NotAssessedReason::MissingDependencyScope,
    )));
    let host_missing_utilization_result = classify(
        CheckId::IdleDedicatedHost,
        host_missing_utilization,
        cfg,
    );
    assert(matches!(host_missing_utilization_result, Classification::NotAssessed(
        NotAssessedReason::MissingSignal,
    )));
    let host_mismatched_window_result = classify(
        CheckId::IdleDedicatedHost,
        host_mismatched_window,
        cfg,
    );
    assert(matches!(host_mismatched_window_result, Classification::NotAssessed(
        NotAssessedReason::MismatchedObservationWindow,
    )));
}

exec fn active_counterexamples_do_not_match() {
    let cfg = proof_cfg();
    let active_host = Wec204Evidence {
        hours_used_over_lookback: Some(1),
        ..host_witness_evidence()
    };
    let active_utilization = Wec204Evidence {
        utilization_percent: Some(6),
        ..host_witness_evidence()
    };
    let unexpired = Wec204Evidence { end_days_away: Some(31), ..reserved_witness_evidence() };
    let invalid_count = Wec204Evidence { instance_count: -1, ..reserved_witness_evidence() };
    let active_host_result = classify(CheckId::IdleDedicatedHost, active_host, cfg);
    assert(matches!(active_host_result, Classification::NotEligible));
    let active_utilization_result = classify(CheckId::IdleDedicatedHost, active_utilization, cfg);
    assert(matches!(active_utilization_result, Classification::NotEligible));
    let unexpired_result = classify(CheckId::ExpiringReservedCapacity, unexpired, cfg);
    assert(matches!(unexpired_result, Classification::NotEligible));
    let invalid_count_result = classify(CheckId::ExpiringReservedCapacity, invalid_count, cfg);
    assert(matches!(invalid_count_result, Classification::NotAssessed(
        NotAssessedReason::InvalidQuantity,
    )));
}

exec fn protection_and_retention_block_publication() {
    let cfg = proof_cfg();
    let protected = Wec204Evidence {
        exclusion: Some(Exclusion::Protection),
        ..reserved_witness_evidence()
    };
    let retained = Wec204Evidence {
        exclusion: Some(Exclusion::Retention),
        ..host_witness_evidence()
    };
    let protected_result = classify(CheckId::ExpiringReservedCapacity, protected, cfg);
    assert(matches!(protected_result, Classification::Excluded(
        Exclusion::Protection,
    )));
    let retained_result = classify(CheckId::IdleDedicatedHost, retained, cfg);
    assert(matches!(retained_result, Classification::Excluded(
        Exclusion::Retention,
    )));
}

exec fn adverse_observation_rejects_then_fresh_evidence_recovers() {
    let cfg = proof_cfg();
    let valid_reservation = reserved_witness_evidence();
    let unexpired_reservation = Wec204Evidence {
        end_days_away: Some(31),
        ..valid_reservation
    };
    let reservation_first = classify(
        CheckId::ExpiringReservedCapacity,
        valid_reservation,
        cfg,
    );
    let reservation_adverse = classify(
        CheckId::ExpiringReservedCapacity,
        unexpired_reservation,
        cfg,
    );
    let reservation_recovered = classify(
        CheckId::ExpiringReservedCapacity,
        valid_reservation,
        cfg,
    );
    assert(matches!(reservation_first, Classification::NotAssessed(
        NotAssessedReason::UnpricedCost,
    )));
    assert(matches!(reservation_adverse, Classification::NotEligible));
    assert(matches!(reservation_recovered, Classification::NotAssessed(
        NotAssessedReason::UnpricedCost,
    )));

    let valid_host = host_witness_evidence();
    let active_host = Wec204Evidence {
        hours_used_over_lookback: Some(1),
        ..valid_host
    };
    let host_first = classify(CheckId::IdleDedicatedHost, valid_host, cfg);
    let host_adverse = classify(CheckId::IdleDedicatedHost, active_host, cfg);
    let host_recovered = classify(CheckId::IdleDedicatedHost, valid_host, cfg);
    assert(matches!(host_first, Classification::NotAssessed(
        NotAssessedReason::UnpricedCost,
    )));
    assert(matches!(host_adverse, Classification::NotEligible));
    assert(matches!(host_recovered, Classification::NotAssessed(
        NotAssessedReason::UnpricedCost,
    )));
}

exec fn unbound_rates_never_create_priced_results() {
    let cfg = proof_cfg();
    let reservation = reserved_witness_evidence();
    let missing_reservation_costs = Wec204Evidence {
        reserved_monthly_cents: None,
        on_demand_monthly_cents: None,
        ..reservation
    };
    let forged_reservation_costs = Wec204Evidence {
        reserved_monthly_cents: Some(0),
        on_demand_monthly_cents: Some(i128::MAX),
        ..reservation
    };
    let host = host_witness_evidence();
    let missing_host_cost = Wec204Evidence {
        host_monthly_cents: None,
        ..host
    };
    let forged_host_cost = Wec204Evidence {
        host_monthly_cents: Some(i128::MAX),
        ..host
    };
    let missing_reservation_result = classify(
        CheckId::ExpiringReservedCapacity,
        missing_reservation_costs,
        cfg,
    );
    let reservation_result = classify(
        CheckId::ExpiringReservedCapacity,
        forged_reservation_costs,
        cfg,
    );
    let missing_host_result = classify(CheckId::IdleDedicatedHost, missing_host_cost, cfg);
    let host_result = classify(CheckId::IdleDedicatedHost, forged_host_cost, cfg);
    assert(matches!(missing_reservation_result, Classification::NotAssessed(
        NotAssessedReason::UnpricedCost,
    )));
    assert(matches!(reservation_result, Classification::NotAssessed(
        NotAssessedReason::UnpricedCost,
    )));
    assert(matches!(missing_host_result, Classification::NotAssessed(
        NotAssessedReason::UnpricedCost,
    )));
    assert(matches!(host_result, Classification::NotAssessed(
        NotAssessedReason::UnpricedCost,
    )));
}

}
