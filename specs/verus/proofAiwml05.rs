#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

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

/// A deployed unused component emits its own ID but is unpriced without a catalog rate.
exec fn witness_component_unpriced() {
    let policy = policy_default();
    let rates = WmlRates::unsupported();
    let ev = component(true, 0, 10, 14, 45);
    let result = classify(CheckId::UnusedInferenceComponent, ev, policy, rates);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let other = classify(CheckId::OverprovisionedVectorCapacity, ev, policy, rates);
    assert(other == Classification::NotEligible) by {}
}

/// A deployed underutilized vector emits its own ID but is unpriced without a catalog rate.
exec fn witness_vector_unpriced() {
    let policy = policy_default();
    let rates = WmlRates::unsupported();
    let ev = vector(true, 5, 24, 14, 45);
    let result = classify(CheckId::OverprovisionedVectorCapacity, ev, policy, rates);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let other = classify(CheckId::UnusedInferenceComponent, ev, policy, rates);
    assert(other == Classification::NotEligible) by {}
}

/// The deployed classifier does not derive savings from a flag without a rate.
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

/// Invalid observations, active counterexamples, and short windows retain
/// their distinct production outcomes.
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

/// Invalid policy does not make an otherwise low-utilization index eligible.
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

/// Production classification retains exact threshold behavior for the
/// unsupported-rate result: evidence never overrides the absent catalog quote.
exec fn witness_threshold_without_rate_stays_unpriced() {
    let rates = WmlRates::unsupported();
    let policy = policy_default();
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

fn main() {
}

} // verus!
