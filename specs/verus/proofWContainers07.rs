#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wcontainers07.rs"]
mod wcontainers07;

use vstd::prelude::*;

verus! {
pub open spec fn provider(
    instances: Option<i128>,
    services: Option<i128>,
    days: Option<i128>,
    scheduled: Option<bool>,
    standby: Option<bool>,
    scope: Option<bool>,
) -> wcontainers07::SubjectEvidence {
    wcontainers07::SubjectEvidence {
        kind: wcontainers07::SubjectKind::EcsCapacityProvider,
        scope_observed: match scope {
            Some(value) => wcontainers07::Observed::Known(value),
            None => wcontainers07::Observed::Missing,
        },
        active_instances: match instances {
            Some(value) => wcontainers07::Observed::Known(value),
            None => wcontainers07::Observed::Missing,
        },
        service_references: match services {
            Some(value) => wcontainers07::Observed::Known(value),
            None => wcontainers07::Observed::Missing,
        },
        referenced: wcontainers07::Observed::Missing,
        unreferenced_bytes: wcontainers07::Observed::Missing,
        observation_window_days: match days {
            Some(value) => wcontainers07::Observed::Known(value),
            None => wcontainers07::Observed::Missing,
        },
        scheduled_scaling: match scheduled {
            Some(value) => wcontainers07::Observed::Known(value),
            None => wcontainers07::Observed::Missing,
        },
        standby: match standby {
            Some(value) => wcontainers07::Observed::Known(value),
            None => wcontainers07::Observed::Missing,
        },
    }
}

pub open spec fn ecr(
    bytes: Option<i128>,
    referenced: Option<bool>,
    scope: Option<bool>,
) -> wcontainers07::SubjectEvidence {
    wcontainers07::SubjectEvidence {
        kind: wcontainers07::SubjectKind::EcrRepository,
        scope_observed: match scope {
            Some(value) => wcontainers07::Observed::Known(value),
            None => wcontainers07::Observed::Missing,
        },
        active_instances: wcontainers07::Observed::Missing,
        service_references: wcontainers07::Observed::Missing,
        referenced: match referenced {
            Some(value) => wcontainers07::Observed::Known(value),
            None => wcontainers07::Observed::Missing,
        },
        unreferenced_bytes: match bytes {
            Some(value) => wcontainers07::Observed::Known(value),
            None => wcontainers07::Observed::Missing,
        },
        observation_window_days: wcontainers07::Observed::Missing,
        scheduled_scaling: wcontainers07::Observed::Missing,
        standby: wcontainers07::Observed::Missing,
    }
}

}

verus! {

#[cfg_attr(inventory_verus, verus_verify)]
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

#[cfg_attr(inventory_verus, verus_verify)]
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

#[cfg_attr(inventory_verus, verus_verify)]
fn missing_provider_evidence_is_not_assessed() {
    assert(wcontainers07::classify(
        wcontainers07::CheckId::EmptyEcsCapacityProvider,
        provider(Some(0i128), None, Some(30i128), Some(false), Some(false), Some(true)),
    ) == wcontainers07::Classification::NotAssessed(
        wcontainers07::NotAssessedReason::MissingTaskCount,
    ));
}

#[cfg_attr(inventory_verus, verus_verify)]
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
