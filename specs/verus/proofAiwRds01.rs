#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/waste/wrds01.rs"]
mod wrds01;

#[cfg(inventory_verus)]
use vstd::prelude::{verus, *};

#[cfg(inventory_verus)]
verus! {

use wrds01::*;

exec fn policy() -> (result: RdsPolicy)
    ensures
        result.zero_connection_threshold == 10 && result.low_cpu_threshold == 10
            && result.cpu_max_pct_threshold == 15 && result.memory_used_pct_limit == 60
            && result.lookback_days == 30 && result.retention_days == 30,
{
    RdsPolicy {
        zero_connection_threshold: 10,
        low_cpu_threshold: 10,
        cpu_max_pct_threshold: 15,
        memory_used_pct_limit: 60,
        lookback_days: 30,
        retention_days: 30,
    }
}

exec fn test_rates() -> (result: RdsRates)
    ensures
        result.rate_per_unit == Some(10i128) && rate_per_unit_spec(result) == Some(10i128),
{
    let result = RdsRates { rate_per_unit: Some(10i128) };
    assert(result.rate_per_unit == Some(10i128));
    assert(rate_per_unit_spec(result) == Some(10i128));
    result
}

exec fn zero_connections(connections: i128, quantity: i128, age_days: i128) -> (result: RdsEvidence)
    ensures
        result.connections_observed && result.lookback_days == 30 && result.connections
            == connections && result.cpu_observed && result.cpu_max_pct == 15
            && result.memory_observed && result.memory_used_pct == 61 && result.quantity == quantity
            && result.age_days == age_days,
{
    RdsEvidence {
        connections_observed: true,
        lookback_days: 30,
        connections,
        cpu_observed: true,
        cpu_max_pct: 15,
        memory_observed: true,
        memory_used_pct: 61,
        quantity,
        age_days,
    }
}

exec fn low_cpu(cpu: i128, memory: i128, quantity: i128, age_days: i128) -> (result: RdsEvidence)
    ensures
        result.connections_observed && result.lookback_days == 30 && result.connections == 3
            && result.cpu_observed && result.cpu_max_pct == cpu && result.memory_observed
            && result.memory_used_pct == memory && result.quantity == quantity && result.age_days
            == age_days,
{
    RdsEvidence {
        connections_observed: true,
        lookback_days: 30,
        connections: 3,
        cpu_observed: true,
        cpu_max_pct: cpu,
        memory_observed: true,
        memory_used_pct: memory,
        quantity,
        age_days,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
exec fn witness_scalar_classifier_uses_unbound_test_rate() {
    proof {
        reveal(classify_spec);
        reveal(classify_zero_connection_spec);
        reveal(priced_gate_spec);
        reveal(threshold_classification_spec);
        reveal(rate_per_unit_spec);
    }
    let ev = zero_connections(0, 1, 45);
    let rates = test_rates();
    let policy = policy();
    let result = classify(CheckId::ZeroConnectionInstance, ev, policy, rates);
    assert(result == Classification::Priced { monthly_savings: 10 });
}

#[cfg_attr(inventory_verus, verus_verify)]
exec fn witness_zero_connection_only() {
    proof {
        reveal(classify_spec);
        reveal(classify_zero_connection_spec);
        reveal(classify_low_cpu_spec);
        reveal(priced_gate_spec);
        reveal(rate_per_unit_spec);
        reveal(threshold_classification_spec);
    }
    let ev = zero_connections(0, 1, 45);
    let policy = policy();
    let rates = test_rates();
    let result = classify(CheckId::ZeroConnectionInstance, ev, policy, rates.clone());
    assert(result == Classification::Priced { monthly_savings: 10 }) by {
        reveal(classify_spec);
        reveal(classify_zero_connection_spec);
        reveal(classify_low_cpu_spec);
        reveal(priced_gate_spec);
        reveal(rate_per_unit_spec);
        reveal(threshold_classification_spec);
    }
    let other = classify(CheckId::LowCpuMemoryHeadroom, ev, policy, rates);
    assert(other == Classification::NotEligible);
}

#[cfg_attr(inventory_verus, verus_verify)]
exec fn witness_low_cpu_headroom_only() {
    proof {
        reveal(classify_spec);
        reveal(classify_zero_connection_spec);
        reveal(classify_low_cpu_spec);
        reveal(priced_gate_spec);
        reveal(rate_per_unit_spec);
        reveal(threshold_classification_spec);
    }
    let ev = low_cpu(5, 40, 1, 45);
    let policy = policy();
    let rates = test_rates();
    let result = classify(CheckId::LowCpuMemoryHeadroom, ev, policy, rates.clone());
    assert(result == Classification::Priced { monthly_savings: 10 }) by {
        reveal(classify_spec);
        reveal(classify_zero_connection_spec);
        reveal(classify_low_cpu_spec);
        reveal(priced_gate_spec);
        reveal(rate_per_unit_spec);
        reveal(threshold_classification_spec);
    }
    let other = classify(CheckId::ZeroConnectionInstance, ev, policy, rates);
    assert(other == Classification::NotEligible);
}

#[cfg_attr(inventory_verus, verus_verify)]
exec fn witness_missing_evidence_and_rate_are_not_assessed() {
    proof {
        reveal(classify_spec);
        reveal(classify_zero_connection_spec);
        reveal(classify_low_cpu_spec);
        reveal(priced_gate_spec);
        reveal(rate_per_unit_spec);
        reveal(threshold_classification_spec);
    }
    let mut missing = zero_connections(0, 1, 45);
    missing.connections_observed = false;
    let policy = policy();
    let rates = test_rates();
    let result = classify(CheckId::ZeroConnectionInstance, missing, policy, rates.clone());
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingObservation));
    let missing_rate = RdsRates { rate_per_unit: None };
    let missing_rate_evidence = low_cpu(5, 40, 1, 45);
    let missing_rate_result = classify(
        CheckId::LowCpuMemoryHeadroom,
        missing_rate_evidence,
        policy,
        missing_rate,
    );
    assert(missing_rate_result == Classification::NotAssessed(NotAssessedReason::MissingRate)) by {
        reveal(classify_spec);
        reveal(classify_zero_connection_spec);
        reveal(classify_low_cpu_spec);
        reveal(priced_gate_spec);
        reveal(rate_per_unit_spec);
        reveal(threshold_classification_spec);
    }
    let low_cpu_evidence = low_cpu(5, 40, 1, 45);
    let low_cpu_result = classify(CheckId::LowCpuMemoryHeadroom, low_cpu_evidence, policy, rates);
    assert(low_cpu_result == Classification::Priced { monthly_savings: 10 }) by {
        reveal(classify_spec);
        reveal(classify_zero_connection_spec);
        reveal(classify_low_cpu_spec);
        reveal(priced_gate_spec);
        reveal(rate_per_unit_spec);
        reveal(threshold_classification_spec);
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
exec fn witness_conflicting_evidence_is_detected() {
    let original = zero_connections(0, 1, 45);
    let replay = original;
    let mut changed = original;
    changed.connections = 1;
    let replay_conflicts = evidence_conflicts(original, replay);
    assert(!replay_conflicts);
    let changed_conflicts = evidence_conflicts(original, changed);
    assert(changed_conflicts);
}

#[cfg_attr(inventory_verus, verus_verify)]
exec fn witness_active_counterexamples_and_boundaries() {
    proof {
        reveal(classify_spec);
        reveal(classify_zero_connection_spec);
        reveal(classify_low_cpu_spec);
        reveal(priced_gate_spec);
        reveal(rate_per_unit_spec);
        reveal(threshold_classification_spec);
    }
    let policy = policy();
    let rates = test_rates();
    let active_zero = zero_connections(3, 1, 45);
    let active_connections = classify(
        CheckId::ZeroConnectionInstance,
        active_zero,
        policy,
        rates.clone(),
    );
    assert(active_connections == Classification::NotEligible) by {
        reveal(classify_spec);
        reveal(classify_zero_connection_spec);
        reveal(classify_low_cpu_spec);
        reveal(priced_gate_spec);
        reveal(rate_per_unit_spec);
        reveal(threshold_classification_spec);
    }
    let active_cpu_evidence = low_cpu(15, 40, 1, 45);
    let active_cpu = classify(
        CheckId::LowCpuMemoryHeadroom,
        active_cpu_evidence,
        policy,
        rates.clone(),
    );
    assert(active_cpu == Classification::NotEligible) by {
        reveal(classify_spec);
        reveal(classify_zero_connection_spec);
        reveal(classify_low_cpu_spec);
        reveal(priced_gate_spec);
        reveal(rate_per_unit_spec);
        reveal(threshold_classification_spec);
    }
    let active_memory_evidence = low_cpu(5, 61, 1, 45);
    let active_memory = classify(
        CheckId::LowCpuMemoryHeadroom,
        active_memory_evidence,
        policy,
        rates.clone(),
    );
    assert(active_memory == Classification::NotEligible);
    let retained_evidence = zero_connections(0, 1, 29);
    let retained = classify(CheckId::ZeroConnectionInstance, retained_evidence, policy, rates);
    assert(retained == Classification::NotEligible);
    let boundary = threshold_classification(10, 10);
    assert(boundary == Classification::Priced { monthly_savings: 10 });
    let below = threshold_classification(9, 10);
    assert(below == Classification::BelowThreshold { monthly_cost: 9 });
}

#[cfg_attr(inventory_verus, verus_verify)]
exec fn witness_multi_unit_quantity_is_rejected() {
    proof {
        reveal(classify_spec);
        reveal(classify_zero_connection_spec);
        reveal(priced_gate_spec);
        reveal(rate_per_unit_spec);
    }
    let evidence = zero_connections(0, 2, 45);
    let rates = RdsRates { rate_per_unit: Some(5) };
    let policy = policy();
    let result = classify(CheckId::ZeroConnectionInstance, evidence, policy, rates);
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
}

fn main() {
}

}
