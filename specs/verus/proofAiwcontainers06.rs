#![feature(proc_macro_hygiene)]
use vstd::prelude::*;

mod evidence {
    pub mod fact {
        use vstd::prelude::verus_verify;
        use vstd::prelude::*;
        #[cfg_attr(inventory_verus, verus_verify)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct EvidenceReference {
            pub bytes: [u8; 32],
        }
        #[cfg(inventory_verus)]
        verus! {

impl EvidenceReference {
    pub open spec fn bytes_model(&self) -> [u8; 32] {
        self.bytes
    }

    pub fn as_bytes_verified(&self) -> (result: &[u8; 32])
        ensures
            *result == self.bytes_model(),
    {
        &self.bytes
    }
}

pub fn reference_bytes_exec(reference: EvidenceReference) -> (result: [u8; 32])
    ensures
        result == reference.bytes_model(),
{
    let result = reference.bytes;
    proof! {
        reveal(EvidenceReference::bytes_model);
    }
    result
}

    pub open spec fn references_equal(left: EvidenceReference, right: EvidenceReference) -> bool {
        left.bytes_model() == right.bytes_model()
    }

pub proof fn reference_bytes_equal_implies_reference_equal(
    left: EvidenceReference,
    right: EvidenceReference,
)
    requires
        left.bytes_model() == right.bytes_model(),
    ensures
        left == right,
{
    assert(left.bytes == right.bytes);
}

    pub fn references_equal_exec(left: EvidenceReference, right: EvidenceReference) -> (result: bool)
        ensures
            result == references_equal(left, right),
    {
        let left_bytes = reference_bytes_exec(left);
        let right_bytes = reference_bytes_exec(right);
        left_bytes == right_bytes
    }

} // verus!
    }
}
#[path = "../../crates/assessment/src/waste/wcontainers06.rs"]
mod wcontainers06;

use wcontainers06::*;

verus! {

fn deployed_policy() -> (result: ContainersPolicy)
    ensures
        result.memory_threshold == 10,
        result.desired_threshold == 20,
        result.retention_days == 30,
{
    ContainersPolicy { memory_threshold: 10, desired_threshold: 20, retention_days: 30 }
}

fn deployed_rates() -> (result: ContainersRates)
    ensures
        wcontainers06::memory_rate(result).is_none(),
        wcontainers06::task_rate(result).is_none(),
{
    wcontainers06::ContainersRates::unresolved()
}

fn fixture_rates() -> (result: ContainersRates)
    ensures
        wcontainers06::memory_rate(result) == Some(1),
        wcontainers06::task_rate(result) == Some(10),
{
    ContainersRates::resolved(1, 10)
}

fn deployed_service(
    provisioned_memory_mib: i128,
    observed_memory_mib: i128,
    desired_count: i128,
    observed_peak_tasks: i128,
) -> (result: ContainersEvidence)
    ensures
        result.assessment_observed_at_ms == 1_797_811_200_000,
        result.resource_kind == ResourceKind::EcsService,
        result.memory_observed,
        result.provisioned_memory_mib == provisioned_memory_mib,
        result.observed_memory_mib == observed_memory_mib,
        result.tasks_observed,
        result.desired_count == desired_count,
        result.observed_peak_tasks == observed_peak_tasks,
        result.period == 17,
        result.observation_started_at_ms == 1_795_219_200_000,
        result.observation_ended_at_ms == 1_797_811_200_000,
        result.age_days == 45,
        !result.protected,
{
    ContainersEvidence {
        assessment_observed_at_ms: 1_797_811_200_000,
        resource_kind: ResourceKind::EcsService,
        memory_observed: true,
        provisioned_memory_mib,
        observed_memory_mib,
        tasks_observed: true,
        desired_count,
        observed_peak_tasks,
        period: 17,
        observation_started_at_ms: 1_795_219_200_000,
        observation_ended_at_ms: 1_797_811_200_000,
        evidence_reference: crate::evidence::fact::EvidenceReference {
            bytes: [
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
            ],
        },
        age_days: 45,
        protected: false,
    }
}

fn witness_memory_quantity_is_mib_and_priced_only_with_rate() -> (result: (
    Classification,
    Classification,
))
    ensures
        result.0 == (Classification::NotAssessed(NotAssessedReason::MissingRate)),
        result.1 == (Classification::Priced { monthly_savings: 10 }),
{
    let ev = deployed_service(100, 90, 1, 1);
    let policy = deployed_policy();
    let result = wcontainers06::classify(
        CheckId::UnderutilizedEcsMemory,
        ev,
        policy,
        deployed_rates(),
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let priced = wcontainers06::classify(
        CheckId::UnderutilizedEcsMemory,
        ev,
        policy,
        fixture_rates(),
    );
    assert(priced == Classification::Priced { monthly_savings: 10 });
    (result, priced)
}

fn witness_desired_priced() -> (result: Classification)
    ensures
        result == (Classification::Priced { monthly_savings: 20 }),
{
    let ev = deployed_service(100, 100, 3, 1);
    let result = wcontainers06::classify(
        CheckId::ExcessDesiredMinimum,
        ev,
        deployed_policy(),
        fixture_rates(),
    );
    assert(result == Classification::Priced { monthly_savings: 20 });
    result
}

fn witness_missing_memory_observation() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingObservation),
{
    let mut ev = deployed_service(100, 90, 1, 1);
    ev.memory_observed = false;
    let policy = deployed_policy();
    let rates = deployed_rates();
    let result = classify(CheckId::UnderutilizedEcsMemory, ev, policy, rates);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingObservation));
    result
}

fn witness_missing_task_observation() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(NotAssessedReason::MissingObservation),
{
    let mut ev = deployed_service(100, 100, 3, 1);
    ev.tasks_observed = false;
    let policy = deployed_policy();
    let rates = deployed_rates();
    let result = classify(CheckId::ExcessDesiredMinimum, ev, policy, rates);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingObservation));
    result
}

fn witness_empty_observation_interval_is_not_covered() -> (result: (Classification, Classification))
    ensures
        result.0 == Classification::NotAssessed(NotAssessedReason::MissingObservation),
        result.1 == Classification::NotAssessed(NotAssessedReason::MissingObservation),
{
    let mut ev = deployed_service(100, 90, 3, 1);
    ev.observation_started_at_ms = ev.assessment_observed_at_ms;
    ev.observation_ended_at_ms = ev.assessment_observed_at_ms;
    let policy = ContainersPolicy { retention_days: 0, ..deployed_policy() };
    let rates = fixture_rates();
    let memory = classify(CheckId::UnderutilizedEcsMemory, ev, policy, rates);
    assert(memory == Classification::NotAssessed(NotAssessedReason::MissingObservation));
    let desired = classify(CheckId::ExcessDesiredMinimum, ev, policy, rates);
    assert(desired == Classification::NotAssessed(NotAssessedReason::MissingObservation));
    (memory, desired)
}

fn witness_missing_rate_not_assessed() -> (result: (Classification, Classification))
    ensures
        result.0 == Classification::NotAssessed(NotAssessedReason::MissingRate),
        result.1 == Classification::NotAssessed(NotAssessedReason::MissingRate),
{
    let rates = ContainersRates::unresolved();
    let memory = deployed_service(100, 90, 1, 1);
    let policy = deployed_policy();
    let memory_result = classify(CheckId::UnderutilizedEcsMemory, memory, policy, rates);
    assert(memory_result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let desired = deployed_service(100, 100, 3, 1);
    let desired_result = classify(CheckId::ExcessDesiredMinimum, desired, policy, rates);
    assert(desired_result == Classification::NotAssessed(NotAssessedReason::MissingRate));
    (memory_result, desired_result)
}

fn witness_counterexamples_not_eligible() {
    let cluster = ContainersEvidence {
        assessment_observed_at_ms: 1_797_811_200_000,
        resource_kind: ResourceKind::EcsCluster,
        memory_observed: true,
        provisioned_memory_mib: 100,
        observed_memory_mib: 0,
        tasks_observed: true,
        desired_count: 10,
        observed_peak_tasks: 0,
        period: 17,
        observation_started_at_ms: 1_795_219_200_000,
        observation_ended_at_ms: 1_797_811_200_000,
        evidence_reference: crate::evidence::fact::EvidenceReference {
            bytes: [
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
                29,
            ],
        },
        age_days: 45,
        protected: false,
    };
    let policy = deployed_policy();
    let rates = deployed_rates();
    let result = classify(CheckId::UnderutilizedEcsMemory, cluster, policy, rates);
    assert(classify_model(CheckId::UnderutilizedEcsMemory, cluster, policy, rates, result));
    let policy = deployed_policy();
    let rates = deployed_rates();
    let mut protected = deployed_service(100, 0, 10, 0);
    protected.protected = true;
    let result = classify(CheckId::UnderutilizedEcsMemory, protected, policy, rates);
    assert(classify_model(CheckId::UnderutilizedEcsMemory, protected, policy, rates, result));
}

fn witness_protected_missing_observation_priority() {
    let mut protected = deployed_service(100, 90, 1, 1);
    protected.memory_observed = false;
    protected.protected = true;
    let policy = deployed_policy();
    let rates = deployed_rates();
    let result = classify(CheckId::UnderutilizedEcsMemory, protected, policy, rates);
    assert(classify_model(CheckId::UnderutilizedEcsMemory, protected, policy, rates, result));
}

fn witness_threshold_either_side_symbolic(cost: i128, threshold: i128) {
    let result = wcontainers06::threshold_classification(cost, threshold);
    assert(result == threshold_classification_spec(cost, threshold));
    assert(threshold_model(cost as int, threshold as int, result));
    if cost > 0 && cost >= threshold {
        assert(result == Classification::Priced { monthly_savings: cost });
    } else {
        assert(result == Classification::BelowThreshold { monthly_cost: cost });
    }
}

fn witness_threshold_boundary() {
    let at = wcontainers06::threshold_classification(10, 10);
    assert(at == Classification::Priced { monthly_savings: 10 });
    assert(threshold_model(10, 10, at));
    let below = wcontainers06::threshold_classification(9, 10);
    assert(below == Classification::BelowThreshold { monthly_cost: 9 });
    assert(threshold_model(9, 10, below));
    let above = wcontainers06::threshold_classification(11, 10);
    assert(above == Classification::Priced { monthly_savings: 11 });
    assert(threshold_model(11, 10, above));
}

fn witness_retention_boundary() {
    let mut young = deployed_service(100, 90, 1, 1);
    young.age_days = 29;
    let policy = deployed_policy();
    let rates = deployed_rates();
    let result = classify(CheckId::UnderutilizedEcsMemory, young, policy, rates);
    assert(result == Classification::NotEligible);
    assert(classify_model(CheckId::UnderutilizedEcsMemory, young, policy, rates, result));
    let mut retained = deployed_service(100, 90, 1, 1);
    retained.age_days = 30;
    let result = classify(CheckId::UnderutilizedEcsMemory, retained, policy, rates);
    assert(classify_model(CheckId::UnderutilizedEcsMemory, retained, policy, rates, result));
}

fn witness_zero_delta_zero_threshold() {
    let zero = threshold_classification(0, 0);
    assert(zero == Classification::BelowThreshold { monthly_cost: 0 });
    assert(threshold_model(0, 0, zero));
    let negative = threshold_classification(-5, -10);
    assert(negative == Classification::BelowThreshold { monthly_cost: -5i128 });
    assert(threshold_model(-5, -10, negative));
}

fn main() {
}

} // verus!
