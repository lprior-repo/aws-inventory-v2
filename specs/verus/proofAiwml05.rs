#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/waste/micros.rs"]
mod micros;
#[path = "../../crates/assessment/src/waste/wml05.rs"]
mod wml05;

#[cfg(inventory_verus)]
use vstd::prelude::{verus, *};

#[cfg(inventory_verus)]
verus! {

use wml05::*;

exec fn policy_default() -> (result: WmlPolicy)
    ensures
        result.component_threshold == 10 && result.vector_threshold == 24
            && result.min_lookback_days == 14 && result.retention_days == 30
            && result.overprovision_ceiling_pct == 20,
{
    WmlPolicy {
        component_threshold: 10,
        vector_threshold: 24,
        min_lookback_days: 14,
        retention_days: 30,
        overprovision_ceiling_pct: 20,
    }
}

exec fn component(
    invocations_observed: bool,
    invocation_count: i128,
    quantity: i128,
    lookback_days: i128,
    age_days: i128,
) -> (result: WmlEvidence)
    ensures
        result.resource_kind == ResourceKind::InferenceComponent && result.invocations_observed
            == invocations_observed && result.invocation_count == invocation_count
            && result.quantity == quantity && result.lookback_days == lookback_days
            && result.age_days == age_days,
{
    WmlEvidence {
        resource_kind: ResourceKind::InferenceComponent,
        invocations_observed,
        invocation_count,
        utilization_observed: false,
        utilization_pct: 0,
        quantity,
        lookback_days,
        age_days,
    }
}

exec fn vector(
    utilization_observed: bool,
    utilization_pct: i128,
    quantity: i128,
    lookback_days: i128,
    age_days: i128,
) -> (result: WmlEvidence)
    ensures
        result.resource_kind == ResourceKind::VectorIndex && result.utilization_observed
            == utilization_observed && result.utilization_pct == utilization_pct && result.quantity
            == quantity && result.lookback_days == lookback_days && result.age_days == age_days,
{
    WmlEvidence {
        resource_kind: ResourceKind::VectorIndex,
        invocations_observed: false,
        invocation_count: 0,
        utilization_observed,
        utilization_pct,
        quantity,
        lookback_days,
        age_days,
    }
}

exec fn witness_component_unpriced() {
    let policy = policy_default();
    let rates = WmlRates::unsupported();
    let ev = component(true, 0, 10, 14, 45);
    let result = classify(CheckId::UnusedInferenceComponent, ev, policy, rates);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let other = classify(CheckId::OverprovisionedVectorCapacity, ev, policy, rates);
    assert(other == Classification::NotEligible) by {}
}

exec fn witness_vector_unpriced() {
    let policy = policy_default();
    let rates = WmlRates::unsupported();
    let ev = vector(true, 5, 24, 14, 45);
    let result = classify(CheckId::OverprovisionedVectorCapacity, ev, policy, rates);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let other = classify(CheckId::UnusedInferenceComponent, ev, policy, rates);
    assert(other == Classification::NotEligible) by {}
}

exec fn witness_unsupported_rate_is_not_assessed() {
    let policy = policy_default();
    let rates = WmlRates::unsupported();
    let component_ev = component(true, 0, 10, 14, 45);
    let component_result = classify(CheckId::UnusedInferenceComponent, component_ev, policy, rates);
    assert(component_result == Classification::NotAssessed(NotAssessedReason::MissingRate)) by {
        reveal(priced_gate_spec);
    }
    let vector_ev = vector(true, 5, 24, 14, 45);
    let vector_result = classify(CheckId::OverprovisionedVectorCapacity, vector_ev, policy, rates);
    assert(vector_result == Classification::NotAssessed(NotAssessedReason::MissingRate)) by {
        reveal(priced_gate_spec);
    }
}

exec fn witness_rejected_observations_are_not_eligible() {
    let policy = policy_default();
    let rates = WmlRates::unsupported();
    let missing = component(false, 0, 10, 14, 45);
    let result = classify(CheckId::UnusedInferenceComponent, missing, policy, rates);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingObservation)) by {}
    let active = component(true, 1, 10, 14, 45);
    let result = classify(CheckId::UnusedInferenceComponent, active, policy, rates);
    assert(result == Classification::NotEligible) by {}
    let vector_short = vector(true, 5, 24, 13, 45);
    let result = classify(CheckId::OverprovisionedVectorCapacity, vector_short, policy, rates);
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidLookback)) by {}
    let vector_active = vector(true, 20, 24, 14, 45);
    let result = classify(CheckId::OverprovisionedVectorCapacity, vector_active, policy, rates);
    assert(result == Classification::NotEligible) by {}

    let component_short = component(true, 0, 10, 13, 45);
    let result = classify(CheckId::UnusedInferenceComponent, component_short, policy, rates);
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidLookback)) by {}
    let component_zero_window = component(true, 0, 10, 0, 45);
    let result = classify(CheckId::UnusedInferenceComponent, component_zero_window, policy, rates);
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidLookback)) by {}
    let vector_missing = vector(false, 0, 24, 14, 45);
    let result = classify(CheckId::OverprovisionedVectorCapacity, vector_missing, policy, rates);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingObservation)) by {}
    let vector_zero_window = vector(true, 5, 24, 0, 45);
    let result = classify(
        CheckId::OverprovisionedVectorCapacity,
        vector_zero_window,
        policy,
        rates,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidLookback)) by {}
    let invalid_component_observation = component(true, -1, 10, 14, 45);
    let result = classify(
        CheckId::UnusedInferenceComponent,
        invalid_component_observation,
        policy,
        rates,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidObservation)) by {}
    let invalid_vector_observation = vector(true, 101, 24, 14, 45);
    let result = classify(
        CheckId::OverprovisionedVectorCapacity,
        invalid_vector_observation,
        policy,
        rates,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidObservation)) by {}
}

exec fn witness_invalid_vector_policy() {
    let policy = WmlPolicy {
        component_threshold: 10,
        vector_threshold: 24,
        min_lookback_days: 14,
        retention_days: 30,
        overprovision_ceiling_pct: -1,
    };
    let rates = WmlRates::unsupported();
    let ev = vector(true, 5, 24, 14, 45);
    let result = classify(CheckId::OverprovisionedVectorCapacity, ev, policy, rates);
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidPolicy)) by {}

    let unsupported = WmlRates::unsupported();
    let component_ev = component(true, 0, 10, 14, 45);
    let result = classify(
        CheckId::UnusedInferenceComponent,
        component_ev,
        policy_default(),
        unsupported,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let vector_ev = vector(true, 5, 24, 14, 45);
    let result = classify(
        CheckId::OverprovisionedVectorCapacity,
        vector_ev,
        policy_default(),
        unsupported,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let active = component(true, 1, 10, 14, 45);
    let result = classify(CheckId::UnusedInferenceComponent, active, policy_default(), unsupported);
    assert(result == Classification::NotEligible) by {}
}

exec fn witness_threshold_without_rate_stays_unpriced() {
    let policy = policy_default();
    let unsupported = WmlRates::unsupported();
    let component_retained = component(true, 0, 10, 14, 29);
    let vector_retained = vector(true, 5, 24, 14, 29);
    let component_result = classify(
        CheckId::UnusedInferenceComponent,
        component_retained,
        policy,
        unsupported,
    );
    assert(component_result == Classification::NotEligible) by {
        reveal(priced_gate_spec);
    }
    let vector_result = classify(
        CheckId::OverprovisionedVectorCapacity,
        vector_retained,
        policy,
        unsupported,
    );
    assert(vector_result == Classification::NotEligible) by {
        reveal(priced_gate_spec);
    }
    let component_boundary = component(true, 0, 10, 14, 30);
    let component_missing_rate = classify(
        CheckId::UnusedInferenceComponent,
        component_boundary,
        policy,
        unsupported,
    );
    assert(component_missing_rate == Classification::NotAssessed(NotAssessedReason::MissingRate))
        by {
        reveal(priced_gate_spec);
    }
    let vector_boundary = vector(true, 5, 24, 14, 30);
    let vector_missing_rate = classify(
        CheckId::OverprovisionedVectorCapacity,
        vector_boundary,
        policy,
        unsupported,
    );
    assert(vector_missing_rate == Classification::NotAssessed(NotAssessedReason::MissingRate)) by {
        reveal(priced_gate_spec);
    }
    let component_overflow = component(true, 0, i128::MAX, 14, 30);
    let component_overflow_result = classify(
        CheckId::UnusedInferenceComponent,
        component_overflow,
        policy,
        WmlRates::test_rate(2),
    );
    assert(component_overflow_result == Classification::NotAssessed(
        NotAssessedReason::ArithmeticOverflow,
    )) by {
        reveal(priced_gate_spec);
    }
    let vector_overflow = vector(true, 5, i128::MAX, 14, 30);
    let vector_overflow_result = classify(
        CheckId::OverprovisionedVectorCapacity,
        vector_overflow,
        policy,
        WmlRates::test_rate(2),
    );
    assert(vector_overflow_result == Classification::NotAssessed(
        NotAssessedReason::ArithmeticOverflow,
    )) by {
        reveal(priced_gate_spec);
    }
    let invalid_rate = WmlRates::test_rate(-1);
    let component_invalid_rate = classify(
        CheckId::UnusedInferenceComponent,
        component_retained,
        policy,
        invalid_rate,
    );
    assert(component_invalid_rate == Classification::NotEligible) by {
        reveal(priced_gate_spec);
    }
    let vector_invalid_rate = classify(
        CheckId::OverprovisionedVectorCapacity,
        vector_retained,
        policy,
        invalid_rate,
    );
    assert(vector_invalid_rate == Classification::NotEligible) by {
        reveal(priced_gate_spec);
    }
    let overflow_rate = WmlRates::test_rate(i128::MAX);
    let negative_quantity = component(true, 0, -1, 14, 29);
    let invalid_quantity = classify(
        CheckId::UnusedInferenceComponent,
        negative_quantity,
        policy,
        unsupported,
    );
    assert(invalid_quantity == Classification::NotAssessed(NotAssessedReason::InvalidQuantity)) by {
        reveal(priced_gate_spec);
    }
    let invalid_policy = WmlPolicy { retention_days: -1, ..policy };
    let invalid_policy_result = classify(
        CheckId::OverprovisionedVectorCapacity,
        vector_retained,
        invalid_policy,
        unsupported,
    );
    assert(invalid_policy_result == Classification::NotAssessed(NotAssessedReason::InvalidPolicy))
        by {
        reveal(priced_gate_spec);
    }
    let component_overflow_retained = classify(
        CheckId::UnusedInferenceComponent,
        component_retained,
        policy,
        overflow_rate,
    );
    assert(component_overflow_retained == Classification::NotEligible) by {
        reveal(priced_gate_spec);
    }
    let vector_overflow_retained = classify(
        CheckId::OverprovisionedVectorCapacity,
        vector_retained,
        policy,
        overflow_rate,
    );
    assert(vector_overflow_retained == Classification::NotEligible) by {
        reveal(priced_gate_spec);
    }
    let component_boundary = component(true, 0, 10, 14, 30);
    let component_boundary_result = classify(
        CheckId::UnusedInferenceComponent,
        component_boundary,
        policy,
        WmlRates::test_rate(1),
    );
    assert(component_boundary_result == Classification::Priced { monthly_savings: 10 }) by {
        reveal(priced_gate_spec);
        reveal(threshold_classification_spec);
    }
    let vector_boundary = vector(true, 5, 24, 14, 30);
    let vector_boundary_result = classify(
        CheckId::OverprovisionedVectorCapacity,
        vector_boundary,
        policy,
        WmlRates::test_rate(1),
    );
    assert(vector_boundary_result == Classification::Priced { monthly_savings: 24 }) by {
        reveal(priced_gate_spec);
        reveal(threshold_classification_spec);
    }
    let component_invalid_age = component(true, 0, 10, 14, -1);
    let invalid_age = classify(
        CheckId::UnusedInferenceComponent,
        component_invalid_age,
        policy,
        unsupported,
    );
    assert(invalid_age == Classification::NotAssessed(NotAssessedReason::InvalidAge)) by {
        reveal(priced_gate_spec);
    }
    let component_invalid_quantity = component(true, 0, -1, 14, 29);
    let component_invalid_quantity_result = classify(
        CheckId::UnusedInferenceComponent,
        component_invalid_quantity,
        policy,
        unsupported,
    );
    assert(component_invalid_quantity_result == Classification::NotAssessed(
        NotAssessedReason::InvalidQuantity,
    )) by {
        reveal(priced_gate_spec);
    }
    let vector_invalid_quantity = vector(true, 5, -1, 14, 29);
    let vector_invalid_quantity_result = classify(
        CheckId::OverprovisionedVectorCapacity,
        vector_invalid_quantity,
        policy,
        unsupported,
    );
    assert(vector_invalid_quantity_result == Classification::NotAssessed(
        NotAssessedReason::InvalidQuantity,
    )) by {
        reveal(priced_gate_spec);
    }
    let component_bad_retention_policy = WmlPolicy { retention_days: -1, ..policy };
    let component_bad_retention_policy_result = classify(
        CheckId::UnusedInferenceComponent,
        component_retained,
        component_bad_retention_policy,
        unsupported,
    );
    assert(component_bad_retention_policy_result == Classification::NotAssessed(
        NotAssessedReason::InvalidPolicy,
    )) by {
        reveal(priced_gate_spec);
    }
    let vector_bad_retention_policy_result = classify(
        CheckId::OverprovisionedVectorCapacity,
        vector_retained,
        component_bad_retention_policy,
        unsupported,
    );
    assert(vector_bad_retention_policy_result == Classification::NotAssessed(
        NotAssessedReason::InvalidPolicy,
    )) by {
        reveal(priced_gate_spec);
    }
}

fn main() {
}

}
