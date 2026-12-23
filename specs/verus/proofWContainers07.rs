#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wcontainers07.rs"]
mod wcontainers07;

use vstd::prelude::*;

fn provider(
    instances: Option<i128>,
    services: Option<i128>,
    days: Option<i128>,
    scheduled: Option<bool>,
    standby: Option<bool>,
    scope: Option<bool>,
) -> wcontainers07::SubjectEvidence {
    wcontainers07::SubjectEvidence {
        kind: wcontainers07::SubjectKind::EcsCapacityProvider,
        scope_observed: scope,
        active_instances: instances,
        service_references: services,
        referenced: None,
        unreferenced_bytes: None,
        observation_window_days: days,
        scheduled_scaling: scheduled,
        standby,
    }
}

fn ecr(
    bytes: Option<i128>,
    referenced: Option<bool>,
    scope: Option<bool>,
) -> wcontainers07::SubjectEvidence {
    wcontainers07::SubjectEvidence {
        kind: wcontainers07::SubjectKind::EcrRepository,
        scope_observed: scope,
        active_instances: None,
        service_references: None,
        referenced,
        unreferenced_bytes: bytes,
        observation_window_days: None,
        scheduled_scaling: None,
        standby: None,
    }
}

verus! {

fn provider_requires_both_zero_counts_and_thirty_days() {
    assert(wcontainers07::classify(
        wcontainers07::CheckId::EmptyEcsCapacityProvider,
        provider(Some(0i128), Some(0i128), Some(30i128), Some(false), Some(false), Some(true)),
    ) == wcontainers07::Classification::Finding);
    assert(wcontainers07::classify(
        wcontainers07::CheckId::EmptyEcsCapacityProvider,
        provider(Some(0i128), Some(1i128), Some(30i128), Some(false), Some(false), Some(true)),
    ) == wcontainers07::Classification::NotEligible);
    assert(wcontainers07::classify(
        wcontainers07::CheckId::EmptyEcsCapacityProvider,
        provider(Some(0i128), Some(0i128), Some(29i128), Some(false), Some(false), Some(true)),
    ) == wcontainers07::Classification::NotEligible);
}

fn scheduled_or_standby_providers_are_excluded() {
    assert(wcontainers07::classify(
        wcontainers07::CheckId::EmptyEcsCapacityProvider,
        provider(Some(0i128), Some(0i128), Some(30i128), Some(true), Some(false), Some(true)),
    ) == wcontainers07::Classification::NotEligible);
    assert(wcontainers07::classify(
        wcontainers07::CheckId::EmptyEcsCapacityProvider,
        provider(Some(0i128), Some(0i128), Some(30i128), Some(false), Some(true), Some(true)),
    ) == wcontainers07::Classification::NotEligible);
}

fn missing_provider_evidence_is_not_assessed() {
    assert(wcontainers07::classify(
        wcontainers07::CheckId::EmptyEcsCapacityProvider,
        provider(Some(0i128), None, Some(30i128), Some(false), Some(false), Some(true)),
    ) == wcontainers07::Classification::NotAssessed(
        wcontainers07::NotAssessedReason::MissingTaskCount,
    ));
}

fn ecr_requires_complete_positive_unreferenced_layer_evidence() {
    assert(wcontainers07::classify(
        wcontainers07::CheckId::UnreferencedEcrLayerBytes,
        ecr(Some(1i128), Some(false), Some(true)),
    ) == wcontainers07::Classification::Finding);
    assert(wcontainers07::classify(
        wcontainers07::CheckId::UnreferencedEcrLayerBytes,
        ecr(Some(1i128), Some(true), Some(true)),
    ) == wcontainers07::Classification::NotEligible);
    assert(wcontainers07::classify(
        wcontainers07::CheckId::UnreferencedEcrLayerBytes,
        ecr(Some(1i128), Some(false), Some(false)),
    ) == wcontainers07::Classification::NotAssessed(
        wcontainers07::NotAssessedReason::MissingScope,
    ));
}

fn main() {
    provider_requires_both_zero_counts_and_thirty_days();
    scheduled_or_standby_providers_are_excluded();
    missing_provider_evidence_is_not_assessed();
    ecr_requires_complete_positive_unreferenced_layer_evidence();
}

}
