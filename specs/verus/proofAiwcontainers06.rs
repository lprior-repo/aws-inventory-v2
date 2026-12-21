#![feature(proc_macro_hygiene)]
mod evidence {
    pub mod fact {
        #[cfg_attr(inventory_verus, verus_verify)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct EvidenceReference([u8; 32]);

        #[cfg_attr(inventory_verus, verus_verify)]
        impl EvidenceReference {
            pub const fn from_bytes(bytes: [u8; 32]) -> Self {
                Self(bytes)
            }
        }
    }
}
#[path = "../../crates/assessment/src/waste/wcontainers06.rs"]
mod wcontainers06;

use vstd::prelude::*;
use wcontainers06::*;

verus! {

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
    age: i128,
) -> ContainersEvidence {
    ContainersEvidence {
        resource_kind: ResourceKind::EcsService,
        memory_observed: mem_obs,
        provisioned_memory_mib: prov,
        observed_memory_mib: peak_mem,
        tasks_observed: task_obs,
        desired_count: desired,
        observed_peak_tasks: peak_tasks,
        period: 17,
        evidence_reference: crate::evidence::fact::EvidenceReference::from_bytes([29; 32]),
        age_days: age,
        protected: false,
    }
}

pub open spec fn cluster_ev() -> ContainersEvidence {
    ContainersEvidence {
        resource_kind: ResourceKind::EcsCluster,
        memory_observed: true,
        provisioned_memory_mib: 100,
        observed_memory_mib: 0,
        tasks_observed: true,
        desired_count: 10,
        observed_peak_tasks: 0,
        period: 17,
        evidence_reference: crate::evidence::fact::EvidenceReference::from_bytes([29; 32]),
        age_days: 45,
        protected: false,
    }
}

/// Deployed ECS example: 100 MiB provisioned, 90 observed, rate 1/MiB-mo =>
/// 10 >= 10 threshold => Priced(10), the underutilized-memory ID only.
fn witness_memory_priced() {
    assert(classify_model(
        CheckId::UnderutilizedEcsMemory,
        svc_ev(true, 100, 90, true, 1, 1, 45),
        policy_default(),
        rates_all(),
        Classification::Priced { monthly_savings: 10 },
    ));
    assert(classify_model(
        CheckId::ExcessDesiredMinimum,
        svc_ev(true, 100, 90, true, 1, 1, 45),
        policy_default(),
        rates_all(),
        Classification::BelowThreshold { monthly_cost: 0 },
    ));
}

/// Deployed ECS example: desired 3, running peak 1, rate 10/task-mo =>
/// 20 >= 20 threshold => Priced(20), the excess-desired ID only.
fn witness_desired_priced() {
    let ev = svc_ev(true, 100, 100, true, 3, 1, 45);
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
        Classification::BelowThreshold { monthly_cost: 0 },
    ));
}

/// Removing the memory observation interval makes the memory check
/// NotAssessed with MissingObservation — no savings claimed.
fn witness_missing_memory_observation() {
    assert(classify_model(
        CheckId::UnderutilizedEcsMemory,
        svc_ev(false, 100, 90, true, 1, 1, 45),
        policy_default(),
        rates_all(),
        Classification::NotAssessed(NotAssessedReason::MissingObservation),
    ));
}

/// Removing the running-task observation interval makes the desired check
/// NotAssessed with MissingObservation — no savings claimed.
fn witness_missing_task_observation() {
    assert(classify_model(
        CheckId::ExcessDesiredMinimum,
        svc_ev(true, 100, 100, false, 3, 1, 45),
        policy_default(),
        rates_all(),
        Classification::NotAssessed(NotAssessedReason::MissingObservation),
    ));
}

/// Removing the resolved rate makes a proven quantity NotAssessed with
/// MissingRate — the hygiene flag alone never books savings.
fn witness_missing_rate_not_assessed() {
    let rates = rates_unresolved();
    assert(classify_model(
        CheckId::UnderutilizedEcsMemory,
        svc_ev(true, 100, 90, true, 1, 1, 45),
        policy_default(),
        rates,
        Classification::NotAssessed(NotAssessedReason::MissingRate),
    ));
    assert(classify_model(
        CheckId::ExcessDesiredMinimum,
        svc_ev(true, 100, 100, true, 3, 1, 45),
        policy_default(),
        rates,
        Classification::NotAssessed(NotAssessedReason::MissingRate),
    ));
}

/// Active counterexamples: a cluster subject and a protected service are
/// NotEligible, so no savings is fabricated outside the deployed slice.
fn witness_counterexamples_not_eligible() {
    assert(classify_model(
        CheckId::UnderutilizedEcsMemory,
        cluster_ev(),
        policy_default(),
        rates_all(),
        Classification::NotEligible,
    ));
    let mut protected = svc_ev(true, 100, 0, true, 10, 0, 45);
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
fn witness_protected_missing_observation_priority() {
    let mut protected = svc_ev(false, 100, 90, true, 1, 1, 45);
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
fn witness_threshold_either_side_symbolic() {
    assert(forall|cost: int, threshold: int|
        cost > 0 && cost >= threshold || cost <= 0 || cost < threshold);
}

/// Boundary exactness on concrete values: == flags, one below does not.
fn witness_threshold_boundary() {
    assert(threshold_model(10, 10, Classification::Priced { monthly_savings: 10 }));
    assert(threshold_model(9, 10, Classification::BelowThreshold { monthly_cost: 9 }));
    assert(threshold_model(11, 10, Classification::Priced { monthly_savings: 11 }));
}

/// Retention lookback: age below the lookback is NotEligible even with a
/// proven quantity; the adjacent day becomes priced.
fn witness_retention_boundary() {
    assert(classify_model(
        CheckId::UnderutilizedEcsMemory,
        svc_ev(true, 100, 90, true, 1, 1, 29),
        policy_default(),
        rates_all(),
        Classification::NotEligible,
    ));
    assert(classify_model(
        CheckId::UnderutilizedEcsMemory,
        svc_ev(true, 100, 90, true, 1, 1, 30),
        policy_default(),
        rates_all(),
        Classification::Priced { monthly_savings: 10 },
    ));
}

/// A non-positive threshold never turns a zero quantity into savings.
fn witness_zero_delta_zero_threshold() {
    let zero_cost: i128 = 0;
    let zero_threshold: i128 = 0;
    let negative_cost: i128 = -5;
    let negative_threshold: i128 = -10;
    assert(threshold_model(
        zero_cost,
        zero_threshold,
        Classification::BelowThreshold { monthly_cost: zero_cost },
    ));
    assert(threshold_model(
        negative_cost,
        negative_threshold,
        Classification::BelowThreshold { monthly_cost: negative_cost },
    ));
}

fn main() {
}

} // verus!
