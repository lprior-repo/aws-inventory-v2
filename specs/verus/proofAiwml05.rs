#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/waste/wml05.rs"]
mod wml05;

#[cfg(inventory_verus)]
use vstd::prelude::{verus, *};

#[cfg(inventory_verus)]
verus! {

use wml05::*;

/// Concrete policy fixture: monthly cost gates of 10 for inference
/// components and 24 for vector capacity, a 14-day minimum lookback, a
/// 30-day idle lookback and a 20% overprovision ceiling. Rust consumer
/// tests separately pin these values to `WmlPolicy::default_policy()`.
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

/// Synthetic rate for arithmetic-only verification witnesses. Production
/// requests cannot construct this scalar rate and remain unpriced until there
/// is catalog-bound ML evidence.
exec fn rates_all() -> (result: WmlRates)
    ensures
        result == WmlRates::test_rate(1i128),
{
    WmlRates::test_rate(1i128)
}

/// Evidence constructors are fixtures only. Classification witnesses call
/// the executable core through its Verus postcondition.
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

/// Witness 1: deployed inference component, proven zero invocations over a
/// 14-day interval, 10 instance-hours at 1/hour = 10 >= threshold, idle
/// 45 >= 30 days => only the component ID prices 10.
fn witness_component_priced() {
    let policy = policy_default();
    let rates = rates_all();
    let ev = component(true, 0, 10, 14, 45);
    let component = classify(CheckId::UnusedInferenceComponent, ev, policy, rates);
    assert(component == classify_spec(CheckId::UnusedInferenceComponent, ev, policy, rates));
    assert(component == Classification::Priced { monthly_savings: 10i128 });
    let vector = classify(CheckId::OverprovisionedVectorCapacity, ev, policy, rates);
    assert(vector == classify_spec(CheckId::OverprovisionedVectorCapacity, ev, policy, rates));
    assert(vector == Classification::NotEligible);
}

/// Witness 2: deployed vector index, 5% proven utilization below the 20%
/// ceiling, 24 capacity-unit-months at 1/unit = 24 >= threshold, idle 45
/// days => only the vector ID prices 24.
fn witness_vector_priced() {
    let policy = policy_default();
    let rates = rates_all();
    let ev = vector(true, 5, 24, 14, 45);
    let vec = classify(CheckId::OverprovisionedVectorCapacity, ev, policy, rates);
    assert(vec == classify_spec(CheckId::OverprovisionedVectorCapacity, ev, policy, rates));
    assert(vec == Classification::Priced { monthly_savings: 24i128 });
    let component = classify(CheckId::UnusedInferenceComponent, ev, policy, rates);
    assert(component == classify_spec(CheckId::UnusedInferenceComponent, ev, policy, rates));
    assert(component == Classification::NotEligible);
}

/// Witness 3: removing the rate makes both IDs explicitly NotAssessed with
/// MissingRate — no savings is claimed from the hygiene flag alone.
fn witness_missing_rate_not_assessed() {
    let policy = policy_default();
    let rates = WmlRates::unsupported();
    let comp = component(true, 0, 10, 14, 45);
    let vec = vector(true, 5, 24, 14, 45);
    let a = classify(CheckId::UnusedInferenceComponent, comp, policy, rates);
    assert(a == classify_spec(CheckId::UnusedInferenceComponent, comp, policy, rates));
    assert(a == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let b = classify(CheckId::OverprovisionedVectorCapacity, vec, policy, rates);
    assert(b == classify_spec(CheckId::OverprovisionedVectorCapacity, vec, policy, rates));
    assert(b == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

/// Removing the observation remains MissingObservation rather than being
/// hidden as NotEligible by the retention gate.
fn witness_missing_observation_not_assessed() {
    let policy = policy_default();
    let rates = rates_all();
    let comp = component(false, 0, 10, 14, 45);
    let vec = vector(false, 0, 24, 14, 45);
    let a = classify(CheckId::UnusedInferenceComponent, comp, policy, rates);
    assert(a == classify_spec(CheckId::UnusedInferenceComponent, comp, policy, rates));
    assert(a == Classification::NotAssessed(NotAssessedReason::MissingObservation));
    let b = classify(CheckId::OverprovisionedVectorCapacity, vec, policy, rates);
    assert(b == classify_spec(CheckId::OverprovisionedVectorCapacity, vec, policy, rates));
    assert(b == Classification::NotAssessed(NotAssessedReason::MissingObservation));
}

/// A negative observed invocation count or utilization percent is invalid
/// evidence, not an active subject and not a retention exclusion.
fn witness_invalid_observation_not_assessed() {
    let policy = policy_default();
    let rates = rates_all();
    let comp = component(true, -1, 10, 14, 45);
    let vec = vector(true, 101, 10, 14, 45);
    let a = classify(CheckId::UnusedInferenceComponent, comp, policy, rates);
    assert(a == classify_spec(CheckId::UnusedInferenceComponent, comp, policy, rates));
    assert(a == Classification::NotAssessed(NotAssessedReason::InvalidObservation));
    let b = classify(CheckId::OverprovisionedVectorCapacity, vec, policy, rates);
    assert(b == classify_spec(CheckId::OverprovisionedVectorCapacity, vec, policy, rates));
    assert(b == Classification::NotAssessed(NotAssessedReason::InvalidObservation));
}

/// Active counterexamples never match their respective checks: nonzero
/// invocations, utilization at or above the ceiling, and the wrong kind.
fn witness_active_counterexamples_not_eligible() {
    let policy = policy_default();
    let rates = rates_all();
    let busy = component(true, 1, 10, 14, 45);
    let a = classify(CheckId::UnusedInferenceComponent, busy, policy, rates);
    assert(a == classify_spec(CheckId::UnusedInferenceComponent, busy, policy, rates));
    assert(a == Classification::NotEligible);
    let saturated = vector(true, 20, 10, 14, 45);
    let b = classify(CheckId::OverprovisionedVectorCapacity, saturated, policy, rates);
    assert(b == classify_spec(CheckId::OverprovisionedVectorCapacity, saturated, policy, rates));
    assert(b == Classification::NotEligible);
    let comp = component(true, 0, 10, 14, 45);
    let vec = vector(true, 5, 24, 14, 45);
    let cross_a = classify(CheckId::OverprovisionedVectorCapacity, comp, policy, rates);
    assert(cross_a == classify_spec(CheckId::OverprovisionedVectorCapacity, comp, policy, rates));
    assert(cross_a == Classification::NotEligible);
    let cross_b = classify(CheckId::UnusedInferenceComponent, vec, policy, rates);
    assert(cross_b == classify_spec(CheckId::UnusedInferenceComponent, vec, policy, rates));
    assert(cross_b == Classification::NotEligible);
}

/// A zero-invocation interval shorter than the 14-day lookback is
/// insufficient evidence; the adjacent 14-day interval qualifies.
fn witness_lookback_boundary() {
    let policy = policy_default();
    let rates = rates_all();
    let short = component(true, 0, 10, 13, 45);
    let a = classify(CheckId::UnusedInferenceComponent, short, policy, rates);
    assert(a == classify_spec(CheckId::UnusedInferenceComponent, short, policy, rates));
    assert(a == Classification::NotAssessed(NotAssessedReason::InvalidLookback));
    let adjacent = component(true, 0, 10, 14, 45);
    let b = classify(CheckId::UnusedInferenceComponent, adjacent, policy, rates);
    assert(b == classify_spec(CheckId::UnusedInferenceComponent, adjacent, policy, rates));
    assert(b == Classification::Priced { monthly_savings: 10i128 });
}

/// A vector utilization observation must cover the minimum interval too;
/// absent evidence and a 13-day interval are unknown, while 14 days prices.
fn witness_vector_lookback_boundary() {
    let policy = policy_default();
    let rates = rates_all();
    let missing = vector(false, 5, 24, 14, 45);
    let missing_result = classify(CheckId::OverprovisionedVectorCapacity, missing, policy, rates);
    assert(missing_result == classify_spec(
        CheckId::OverprovisionedVectorCapacity,
        missing,
        policy,
        rates,
    ));
    assert(missing_result == Classification::NotAssessed(NotAssessedReason::MissingObservation));
    let zero = vector(true, 5, 24, 0, 45);
    let zero_result = classify(CheckId::OverprovisionedVectorCapacity, zero, policy, rates);
    assert(zero_result == classify_spec(
        CheckId::OverprovisionedVectorCapacity,
        zero,
        policy,
        rates,
    ));
    assert(zero_result == Classification::NotAssessed(NotAssessedReason::InvalidLookback));
    let short = vector(true, 5, 24, 13, 45);
    let short_result = classify(CheckId::OverprovisionedVectorCapacity, short, policy, rates);
    assert(short_result == classify_spec(
        CheckId::OverprovisionedVectorCapacity,
        short,
        policy,
        rates,
    ));
    assert(short_result == Classification::NotAssessed(NotAssessedReason::InvalidLookback));
    let sufficient = vector(true, 5, 24, 14, 45);
    let sufficient_result = classify(
        CheckId::OverprovisionedVectorCapacity,
        sufficient,
        policy,
        rates,
    );
    assert(sufficient_result == classify_spec(
        CheckId::OverprovisionedVectorCapacity,
        sufficient,
        policy,
        rates,
    ));
    assert(sufficient_result == Classification::Priced { monthly_savings: 24i128 });
}

/// Retention blocks cleanup guidance below the lookback and permits it at
/// the exact adjacent day once all required evidence is present.
fn witness_retention_lookback_boundary() {
    let policy = policy_default();
    let rates = rates_all();
    let young = component(true, 0, 10, 14, 29);
    let a = classify(CheckId::UnusedInferenceComponent, young, policy, rates);
    assert(a == classify_spec(CheckId::UnusedInferenceComponent, young, policy, rates));
    assert(a == Classification::NotEligible);
    let adjacent = component(true, 0, 10, 14, 30);
    let b = classify(CheckId::UnusedInferenceComponent, adjacent, policy, rates);
    assert(b == classify_spec(CheckId::UnusedInferenceComponent, adjacent, policy, rates));
    assert(b == Classification::Priced { monthly_savings: 10i128 });
    let young_vec = vector(true, 5, 24, 14, 29);
    let c = classify(CheckId::OverprovisionedVectorCapacity, young_vec, policy, rates);
    assert(c == classify_spec(CheckId::OverprovisionedVectorCapacity, young_vec, policy, rates));
    assert(c == Classification::NotEligible);
}

/// Invalid quantities, rates and policies are not-assessed, never priced.
fn witness_invalid_pricing_evidence() {
    let policy = policy_default();
    let rates = rates_all();
    let negative_quantity = component(true, 0, -1, 14, 45);
    let a = classify(CheckId::UnusedInferenceComponent, negative_quantity, policy, rates);
    assert(a == classify_spec(CheckId::UnusedInferenceComponent, negative_quantity, policy, rates));
    assert(a == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    let negative_age = component(true, 0, 10, 14, -1);
    let b = classify(CheckId::UnusedInferenceComponent, negative_age, policy, rates);
    assert(b == classify_spec(CheckId::UnusedInferenceComponent, negative_age, policy, rates));
    assert(b == Classification::NotAssessed(NotAssessedReason::InvalidAge));
    let negative_rate = WmlRates::test_rate(-2i128);
    let valid = component(true, 0, 10, 14, 45);
    let c = classify(CheckId::UnusedInferenceComponent, valid, policy, negative_rate);
    assert(c == classify_spec(CheckId::UnusedInferenceComponent, valid, policy, negative_rate));
    assert(c == Classification::NotAssessed(NotAssessedReason::InvalidRate));
    let bad_policy = WmlPolicy {
        component_threshold: 10,
        vector_threshold: 24,
        min_lookback_days: 14,
        retention_days: -1,
        overprovision_ceiling_pct: 20,
    };
    let retained = component(true, 0, 10, 14, 30);
    let d = classify(CheckId::UnusedInferenceComponent, retained, bad_policy, rates);
    assert(d == classify_spec(CheckId::UnusedInferenceComponent, retained, bad_policy, rates));
    assert(d == Classification::NotAssessed(NotAssessedReason::InvalidPolicy));
}

/// The production threshold decision is exact on both sides of the
/// boundary, symbolically over every cost/threshold pair.
proof fn threshold_boundary_exact(cost: i128, threshold: i128)
    ensures
        match threshold_classification_spec(cost, threshold) {
            Classification::Priced { monthly_savings } => {
                monthly_savings == cost && cost > 0 && cost >= threshold
            },
            Classification::BelowThreshold { monthly_cost } => {
                monthly_cost == cost && (cost <= 0 || cost < threshold)
            },
            _ => false,
        },
{
}

fn main() {
}

} // verus!
