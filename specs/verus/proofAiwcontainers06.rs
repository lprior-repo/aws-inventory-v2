#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wcontainers06.rs"]
mod wcontainers06;

use vstd::prelude::*;
use wcontainers06::*;

verus! {

pub mod evidence {
    pub mod fact {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct EvidenceReference(pub [u8; 32]);

        impl EvidenceReference {
            pub open spec fn from_bytes(bytes: [u8; 32]) -> Self {
                Self(bytes)
            }
        }
    }
}

pub open spec fn rates_all() -> ContainersRates {
    rates_fixture()
}

pub open spec fn svc_ev(
    mem_obs: bool,
    prov: i128,
    peak_mem: i128,
    task_obs: bool,
    desired: i128,
    peak_tasks: i128,
    minimum: i128,
    workload_active_periods: i128,
    age: i128,
) -> ContainersEvidence {
    ContainersEvidence {
        assessment_observed_at_ms: 1_738_281_600_000,
        observation_started_at_ms: 1_735_689_600_000,
        observation_ended_at_ms: 1_738_281_600_000,
        resource_kind: ResourceKind::EcsService,
        memory_observed: mem_obs,
        provisioned_memory_mib: prov,
        observed_memory_mib: peak_mem,
        tasks_observed: task_obs,
        minimum_maintained: true,
        desired_count: desired,
        minimum_count: minimum,
        workload_active_periods,
        oom_headroom_mib: 0,
        deployment_floor_tasks: 0,
        failover_floor_tasks: 0,
        scaling_floor_tasks: 0,
        period: 17,
        evidence_reference: crate::evidence::fact::EvidenceReference::from_bytes([
            29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29,
            29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29,
        ]),
        age_days: age,
        protected: false,
    }
}

pub open spec fn cluster_ev() -> ContainersEvidence {
    ContainersEvidence {
        assessment_observed_at_ms: 1_738_281_600_000,
        observation_started_at_ms: 1_735_689_600_000,
        observation_ended_at_ms: 1_738_281_600_000,
        resource_kind: ResourceKind::EcsCluster,
        memory_observed: true,
        provisioned_memory_mib: 100,
        observed_memory_mib: 0,
        tasks_observed: true,
        minimum_maintained: true,
        desired_count: 10,
        minimum_count: 1,
        workload_active_periods: 0,
        oom_headroom_mib: 0,
        deployment_floor_tasks: 0,
        failover_floor_tasks: 0,
        scaling_floor_tasks: 0,
        period: 17,
        evidence_reference: crate::evidence::fact::EvidenceReference::from_bytes([
            29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29,
            29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29,
        ]),
        age_days: 45,
        protected: false,
    }
}

/// Deployed ECS example: 100 MiB requested, 25 MiB p95 use; 75 MiB reclaimable.
/// At rate 1/MiB-mo, the memory classification is priced at 75.
proof fn witness_memory_priced() {
    assert(classify_model(
        CheckId::UnderutilizedEcsMemory,
        svc_ev(true, 100, 25, true, 1, 1, 1, 0, 45),
        policy_default(),
        rates_all(),
        Classification::Priced { monthly_savings: 75 },
    ));
    assert(classify_model(
        CheckId::ExcessDesiredMinimum,
        svc_ev(true, 100, 90, true, 1, 1, 1, 0, 45),
        policy_default(),
        rates_all(),
        Classification::BelowThreshold { monthly_cost: 0 },
    ));
}

/// Deployed ECS example: desired 3, running peak 1, rate 10/task-mo =>
/// 20 >= 20 threshold => Priced(20), the excess-desired ID only.
proof fn witness_desired_priced() {
    let ev = svc_ev(true, 100, 100, true, 3, 1, 1, 0, 45);
    assert(classify_model(
        CheckId::ExcessDesiredMinimum,
        ev,
        policy_default(),
        rates_all(),
        Classification::Priced { monthly_savings: 20 },
    ));
    assert(classify_model(
        CheckId::UnderutilizedEcsMemory,
        ev,
        policy_default(),
        rates_all(),
        Classification::NotEligible,
    ));
}

/// Removing the memory observation interval makes the memory check
/// NotAssessed with MissingObservation — no savings claimed.
proof fn witness_missing_memory_observation() {
    assert(classify_model(
        CheckId::UnderutilizedEcsMemory,
        svc_ev(false, 100, 90, true, 1, 1, 1, 0, 45),
        policy_default(),
        rates_all(),
        Classification::NotAssessed(NotAssessedReason::MissingObservation),
    ));
}

/// Removing the running-task observation interval makes the desired check
/// NotAssessed with MissingObservation — no savings claimed.
proof fn witness_missing_task_observation() {
    assert(classify_model(
        CheckId::ExcessDesiredMinimum,
        svc_ev(true, 100, 100, false, 3, 1, 1, 0, 45),
        policy_default(),
        rates_all(),
        Classification::NotAssessed(NotAssessedReason::MissingObservation),
    ));
}

/// Removing the resolved rate makes a proven quantity NotAssessed with
/// MissingRate — the hygiene flag alone never books savings.
proof fn witness_missing_rate_not_assessed() {
    let rates = rates_unresolved();
    assert(classify_model(
        CheckId::UnderutilizedEcsMemory,
        svc_ev(true, 100, 25, true, 1, 1, 1, 0, 45),
        policy_default(),
        rates,
        Classification::NotAssessed(NotAssessedReason::MissingRate),
    ));
    assert(classify_model(
        CheckId::ExcessDesiredMinimum,
        svc_ev(true, 100, 100, true, 3, 1, 1, 0, 45),
        policy_default(),
        rates,
        Classification::NotAssessed(NotAssessedReason::MissingRate),
    ));
}

/// Active counterexamples: a cluster subject and a protected service are
/// NotEligible, so no savings is fabricated outside the deployed slice.
proof fn witness_counterexamples_not_eligible() {
    assert(classify_model(
        CheckId::UnderutilizedEcsMemory,
        cluster_ev(),
        policy_default(),
        rates_all(),
        Classification::NotEligible,
    ));
    let mut protected = svc_ev(true, 100, 0, true, 10, 0, 1, 0, 45);
    protected.protected = true;
    assert(classify_model(
        CheckId::UnderutilizedEcsMemory,
        protected,
        policy_default(),
        rates_all(),
        Classification::NotEligible,
    ));
}

/// With protected service evidence, protection wins before missing-observation
/// classification, matching the Rust and TLA eligibility precedence.
proof fn witness_protected_missing_observation_priority() {
    let mut protected = svc_ev(false, 100, 90, true, 1, 1, 1, 0, 45);
    protected.protected = true;
    assert(classify_model(
        CheckId::UnderutilizedEcsMemory,
        protected,
        policy_default(),
        rates_all(),
        Classification::NotEligible,
    ));
}

/// Core either-side decision is exact across symbolic integer costs.
proof fn witness_threshold_either_side_symbolic() {
    assert(forall|cost: int, threshold: int| #[trigger] either_side(cost, threshold));
}

/// Boundary exactness on concrete values: == flags, one below does not.
proof fn witness_threshold_boundary() {
    assert(threshold_model(10, 10, Classification::Priced { monthly_savings: 10 }));
    assert(threshold_model(9, 10, Classification::BelowThreshold { monthly_cost: 9 }));
    assert(threshold_model(11, 10, Classification::Priced { monthly_savings: 11 }));
}

/// Retention lookback: age below the lookback is NotEligible even with a
/// proven quantity; the adjacent day becomes priced.
proof fn witness_retention_boundary() {
    assert(classify_model(
        CheckId::UnderutilizedEcsMemory,
        svc_ev(true, 100, 90, true, 1, 1, 1, 0, 29),
        policy_default(),
        rates_all(),
        Classification::NotEligible,
    ));
    assert(classify_model(
        CheckId::UnderutilizedEcsMemory,
        svc_ev(true, 100, 25, true, 1, 1, 1, 0, 30),
        policy_default(),
        rates_all(),
        Classification::Priced { monthly_savings: 75 },
    ));
}

/// A non-positive threshold never turns a zero quantity into savings.
proof fn witness_zero_delta_zero_threshold() {
    let zero_cost: i128 = 0;
    let zero_threshold: i128 = 0;
    let negative_cost: i128 = -5i128;
    let negative_threshold: i128 = -10i128;
    assert(threshold_model(
        zero_cost as int,
        zero_threshold as int,
        Classification::BelowThreshold { monthly_cost: zero_cost },
    ));
    assert(threshold_model(
        negative_cost as int,
        negative_threshold as int,
        Classification::BelowThreshold { monthly_cost: negative_cost },
    ));
}

fn main() {
}

} // verus!
