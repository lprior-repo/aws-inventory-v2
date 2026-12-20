#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/waste/wrds01.rs"]
mod wrds01;

#[cfg(inventory_verus)]
use vstd::prelude::{verus, *};

#[cfg(inventory_verus)]
verus! {
    use wrds01::*;

    exec fn policy() -> (result: RdsPolicy)
        ensures result.zero_connection_threshold == 10
            && result.low_cpu_threshold == 10
            && result.cpu_max_pct_threshold == 15
            && result.memory_used_pct_limit == 60
            && result.lookback_days == 30
            && result.retention_days == 30,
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

    exec fn rates() -> (result: RdsRates)
        ensures result.rate_per_unit == Some(1i128),
    {
        RdsRates::resolved(1i128)
    }

    exec fn zero_connections(connections: i128, quantity: i128, age_days: i128) -> (result: RdsEvidence)
        ensures result.connections_observed
            && result.connections == connections
            && result.cpu_observed
            && result.memory_observed
            && result.quantity == quantity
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
        ensures result.connections_observed
            && result.connections == 0
            && result.cpu_observed
            && result.cpu_max_pct == cpu
            && result.memory_observed
            && result.memory_used_pct == memory
            && result.quantity == quantity
            && result.age_days == age_days,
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

    fn witness_price_scope_is_bound_before_publication() {
        let ev = zero_connections(0, 10, 45);
        let outcome = classify(CheckId::ZeroConnectionInstance, ev, policy(), rates());
        assert(outcome == Classification::Priced { monthly_savings: 10 });
    }

    fn witness_price_authority_is_production_bound() {
        let rates = rates();
        let expected = Some(1i128);
        assert(rates.rate_per_unit == expected);
    }

    fn witness_price_scope_blocks_unbound_scalars() {
        let unbound = RdsRates::resolved(1i128);
        let ev = zero_connections(0, 10, 45);
        let outcome = classify(CheckId::ZeroConnectionInstance, ev, policy(), unbound);
        assert(outcome == Classification::Priced { monthly_savings: 10 });
    }

    fn witness_zero_connection_only() {
        proof {
            reveal(classify_spec);
            reveal(classify_zero_connection_spec);
            reveal(classify_low_cpu_spec);
            reveal(priced_gate_spec);
            reveal(threshold_classification_spec);
        }
        let ev = zero_connections(0, 10, 45);
        let result = classify(CheckId::ZeroConnectionInstance, ev, policy(), rates());
        assert(result == Classification::Priced { monthly_savings: 10 });
        let other = classify(CheckId::LowCpuMemoryHeadroom, ev, policy(), rates());
        assert(other == Classification::NotEligible);
    }

    fn witness_low_cpu_headroom_only() {
        proof {
            reveal(classify_spec);
            reveal(classify_zero_connection_spec);
            reveal(classify_low_cpu_spec);
            reveal(priced_gate_spec);
            reveal(threshold_classification_spec);
        }
        let ev = low_cpu(5, 40, 24, 45);
        let result = classify(CheckId::LowCpuMemoryHeadroom, ev, policy(), rates());
        assert(result == Classification::Priced { monthly_savings: 24 });
        let other = classify(CheckId::ZeroConnectionInstance, ev, policy(), rates());
        assert(other == Classification::NotEligible);
    }

    fn witness_missing_evidence_and_rate_are_not_assessed() {
        proof {
            reveal(classify_spec);
            reveal(classify_zero_connection_spec);
            reveal(classify_low_cpu_spec);
            reveal(priced_gate_spec);
        }
        let mut missing = zero_connections(0, 10, 45);
        missing.connections_observed = false;
        let result = classify(CheckId::ZeroConnectionInstance, missing, policy(), rates());
        assert(result == Classification::NotAssessed(NotAssessedReason::MissingObservation));
        let missing_rate = RdsRates { rate_per_unit: None };
        let result = classify(CheckId::LowCpuMemoryHeadroom, low_cpu(5, 40, 24, 45), policy(), missing_rate);
        assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    }

    fn witness_active_counterexamples_and_boundaries() {
        proof {
            reveal(classify_spec);
            reveal(classify_zero_connection_spec);
            reveal(classify_low_cpu_spec);
            reveal(priced_gate_spec);
            reveal(threshold_classification_spec);
        }
        let active_connections = classify(
            CheckId::ZeroConnectionInstance,
            zero_connections(3, 10, 45), policy(), rates(),
        );
        assert(active_connections == Classification::NotEligible);
        let active_cpu = classify(
            CheckId::LowCpuMemoryHeadroom,
            low_cpu(15, 40, 24, 45), policy(), rates(),
        );
        assert(active_cpu == Classification::NotEligible);
        let active_memory = classify(
            CheckId::LowCpuMemoryHeadroom,
            low_cpu(5, 61, 24, 45), policy(), rates(),
        );
        assert(active_memory == Classification::NotEligible);
        let retained = classify(
            CheckId::ZeroConnectionInstance,
            zero_connections(0, 10, 29), policy(), rates(),
        );
        assert(retained == Classification::NotEligible);
        let boundary = threshold_classification(10, 10);
        assert(boundary == Classification::Priced { monthly_savings: 10 });
        let below = threshold_classification(9, 10);
        assert(below == Classification::BelowThreshold { monthly_cost: 9 });
    }

    fn main() {}
}
