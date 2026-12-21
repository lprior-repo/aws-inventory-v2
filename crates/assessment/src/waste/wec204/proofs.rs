#![cfg(inventory_verus)]

use vstd::prelude::*;

use super::{
    CheckId, ClassificationView, DependencyScope, Exclusion, NotAssessedReason,
    ObservationEvidence, ResourceKind, Wec204Config, Wec204Evidence, classification_view, classify,
};

verus! {

fn proof_cfg() -> Wec204Config {
    Wec204Config {
        expiry_horizon_days: 30,
        savings_threshold_cents: 250,
        required_lookback_days: 14,
        idle_utilization_threshold_percent: 5,
    }
}

fn proof_observation() -> ObservationEvidence {
    ObservationEvidence {
        lookback_days: Some(14),
        dependency_scope: Some(DependencyScope::AccountRegion),
    }
}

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

/// Calls the production executable, not a test-only classifier.
fn reserved_capacity_signal_isolated_but_unpriced() {
    let ev = reserved_witness_evidence();
    let cfg = proof_cfg();
    let accepted = classify(CheckId::ExpiringReservedCapacity, ev, cfg);
    assert(classification_view(accepted) == ClassificationView::NotAssessed(
        NotAssessedReason::UnpricedCost,
    ));
    let wrong_id = classify(CheckId::IdleDedicatedHost, ev, cfg);
    assert(classification_view(wrong_id) == ClassificationView::NotEligible);
}

/// The inclusive reservation horizon accepts day 30 as an explicitly
/// unpriced match and rejects day 31 as an active reservation.
fn reservation_horizon_is_inclusive_but_never_prices() {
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
    assert(classification_view(exact_result) == ClassificationView::NotAssessed(
        NotAssessedReason::UnpricedCost,
    ));
    assert(classification_view(active_result) == ClassificationView::NotEligible);
}

/// Calls the production executable, not a test-only classifier.
fn idle_host_signal_isolated_but_unpriced() {
    let ev = host_witness_evidence();
    let cfg = proof_cfg();
    let accepted = classify(CheckId::IdleDedicatedHost, ev, cfg);
    assert(classification_view(accepted) == ClassificationView::NotAssessed(
        NotAssessedReason::UnpricedCost,
    ));
    let wrong_id = classify(CheckId::ExpiringReservedCapacity, ev, cfg);
    assert(classification_view(wrong_id) == ClassificationView::NotEligible);
}

fn missing_required_inputs_are_unknown_not_zero() {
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
    assert(classification_view(missing_lookback_result) == ClassificationView::NotAssessed(
        NotAssessedReason::MissingObservation,
    ));
    let missing_scope_result = classify(CheckId::ExpiringReservedCapacity, missing_scope, cfg);
    assert(classification_view(missing_scope_result) == ClassificationView::NotAssessed(
        NotAssessedReason::MissingDependencyScope,
    ));
    let missing_signal_result = classify(CheckId::ExpiringReservedCapacity, missing_signal, cfg);
    assert(classification_view(missing_signal_result) == ClassificationView::NotAssessed(
        NotAssessedReason::MissingSignal,
    ));
    let missing_price_result = classify(CheckId::IdleDedicatedHost, missing_price, cfg);
    assert(classification_view(missing_price_result) == ClassificationView::NotAssessed(
        NotAssessedReason::UnpricedCost,
    ));
    let host_missing_lookback_result = classify(
        CheckId::IdleDedicatedHost,
        host_missing_lookback,
        cfg,
    );
    assert(classification_view(host_missing_lookback_result) == ClassificationView::NotAssessed(
        NotAssessedReason::MissingObservation,
    ));
    let host_missing_scope_result = classify(CheckId::IdleDedicatedHost, host_missing_scope, cfg);
    assert(classification_view(host_missing_scope_result) == ClassificationView::NotAssessed(
        NotAssessedReason::MissingDependencyScope,
    ));
    let host_missing_utilization_result = classify(
        CheckId::IdleDedicatedHost,
        host_missing_utilization,
        cfg,
    );
    assert(classification_view(host_missing_utilization_result) == ClassificationView::NotAssessed(
        NotAssessedReason::MissingSignal,
    ));
    let host_mismatched_window_result = classify(
        CheckId::IdleDedicatedHost,
        host_mismatched_window,
        cfg,
    );
    assert(classification_view(host_mismatched_window_result) == ClassificationView::NotAssessed(
        NotAssessedReason::MismatchedObservationWindow,
    ));
}

fn active_counterexamples_do_not_match() {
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
    assert(classification_view(active_host_result) == ClassificationView::NotEligible);
    let active_utilization_result = classify(CheckId::IdleDedicatedHost, active_utilization, cfg);
    assert(classification_view(active_utilization_result) == ClassificationView::NotEligible);
    let unexpired_result = classify(CheckId::ExpiringReservedCapacity, unexpired, cfg);
    assert(classification_view(unexpired_result) == ClassificationView::NotEligible);
    let invalid_count_result = classify(CheckId::ExpiringReservedCapacity, invalid_count, cfg);
    assert(classification_view(invalid_count_result) == ClassificationView::NotAssessed(
        NotAssessedReason::InvalidQuantity,
    ));
}

fn protection_and_retention_block_publication() {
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
    assert(classification_view(protected_result) == ClassificationView::Excluded(
        Exclusion::Protection,
    ));
    let retained_result = classify(CheckId::IdleDedicatedHost, retained, cfg);
    assert(classification_view(retained_result) == ClassificationView::Excluded(
        Exclusion::Retention,
    ));
}

/// The verified production classifier is pure per observation: an adverse
/// counterexample is rejected and cannot poison a fresh matching observation
/// on the next call for either stable policy ID.
fn adverse_observation_rejects_then_fresh_evidence_recovers() {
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
    assert(classification_view(reservation_first) == ClassificationView::NotAssessed(
        NotAssessedReason::UnpricedCost,
    ));
    assert(classification_view(reservation_adverse) == ClassificationView::NotEligible);
    assert(classification_view(reservation_recovered) == ClassificationView::NotAssessed(
        NotAssessedReason::UnpricedCost,
    ));

    let valid_host = host_witness_evidence();
    let active_host = Wec204Evidence {
        hours_used_over_lookback: Some(1),
        ..valid_host
    };
    let host_first = classify(CheckId::IdleDedicatedHost, valid_host, cfg);
    let host_adverse = classify(CheckId::IdleDedicatedHost, active_host, cfg);
    let host_recovered = classify(CheckId::IdleDedicatedHost, valid_host, cfg);
    assert(classification_view(host_first) == ClassificationView::NotAssessed(
        NotAssessedReason::UnpricedCost,
    ));
    assert(classification_view(host_adverse) == ClassificationView::NotEligible);
    assert(classification_view(host_recovered) == ClassificationView::NotAssessed(
        NotAssessedReason::UnpricedCost,
    ));
}

fn unbound_rates_never_create_priced_results() {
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
    assert(classification_view(missing_reservation_result) == ClassificationView::NotAssessed(
        NotAssessedReason::UnpricedCost,
    ));
    assert(classification_view(reservation_result) == ClassificationView::NotAssessed(
        NotAssessedReason::UnpricedCost,
    ));
    assert(classification_view(missing_host_result) == ClassificationView::NotAssessed(
        NotAssessedReason::UnpricedCost,
    ));
    assert(classification_view(host_result) == ClassificationView::NotAssessed(
        NotAssessedReason::UnpricedCost,
    ));
}

} // verus!
