#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wcontainers07.rs"]
mod wcontainers07;

use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.kind == wcontainers07::SubjectKind::EcsCapacityProvider,
    result.scope_observed == Some(true),
    result.associated_clusters == Some(1),
    result.running_tasks == Some(0),
    result.provider_referenced == referenced,
    result.unreferenced_bytes.is_none(),
    result.unreferenced_age_ms.is_none(),
    result.retention_governed.is_none(),
    result.protected.is_none(),
))]
fn provider_subject(referenced: Option<bool>) -> wcontainers07::SubjectEvidence {
    wcontainers07::SubjectEvidence {
        kind: wcontainers07::SubjectKind::EcsCapacityProvider,
        scope_observed: Some(true),
        associated_clusters: Some(1),
        running_tasks: Some(0),
        provider_referenced: referenced,
        unreferenced_bytes: None,
        unreferenced_age_ms: None,
        retention_governed: None,
        protected: None,
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.kind == wcontainers07::SubjectKind::EcrRepository,
    result.scope_observed == Some(true),
    result.associated_clusters.is_none(),
    result.running_tasks.is_none(),
    result.provider_referenced.is_none(),
    result.unreferenced_bytes == bytes,
    result.unreferenced_age_ms == unreferenced_age_ms,
    result.retention_governed == retention_governed,
    result.protected == protected,
))]
fn ecr_subject(
    bytes: Option<i128>,
    unreferenced_age_ms: Option<i128>,
    retention_governed: Option<bool>,
    protected: Option<bool>,
) -> wcontainers07::SubjectEvidence {
    wcontainers07::SubjectEvidence {
        kind: wcontainers07::SubjectKind::EcrRepository,
        scope_observed: Some(true),
        associated_clusters: None,
        running_tasks: None,
        provider_referenced: None,
        unreferenced_bytes: bytes,
        unreferenced_age_ms,
        retention_governed,
        protected,
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.ecr_per_gib_month == rate,
))]
fn rates(rate: Option<i128>) -> wcontainers07::ClassRates {
    wcontainers07::ClassRates {
        ecr_per_gib_month: rate,
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.ecr_min_monthly_savings == threshold,
    result.lookback_ms == 2_592_000_000,
))]
fn config(threshold: i128) -> wcontainers07::ThresholdConfig {
    wcontainers07::ThresholdConfig {
        ecr_min_monthly_savings: threshold,
        lookback_ms: 2_592_000_000,
    }
}

verus! {

fn empty_ecs_capacity_provider_is_unpriced() {
    let subject = provider_subject(Some(false));
    let result = wcontainers07::classify(
        wcontainers07::CheckId::EmptyEcsCapacityProvider,
        subject,
        rates(None),
        config(10),
    );
    assert(result == wcontainers07::Classification::Unpriced(
        wcontainers07::UnpricedReason::NoDirectCharge,
    ));
}

fn provider_evidence_cannot_match_ecr_id() {
    let result = wcontainers07::classify(
        wcontainers07::CheckId::UnreferencedEcrLayerBytes,
        provider_subject(Some(false)),
        rates(Some(3)),
        config(10),
    );
    assert(result == wcontainers07::Classification::NotEligible);
}

fn ecr_evidence_without_quote_is_unpriced_by_reason() {
    let result = wcontainers07::classify(
        wcontainers07::CheckId::UnreferencedEcrLayerBytes,
        ecr_subject(Some(10_737_418_240), Some(2_592_000_000), Some(false), Some(false)),
        rates(Some(3)),
        config(30),
    );
    assert(result == wcontainers07::Classification::NotAssessed(
        wcontainers07::NotAssessedReason::MissingStorageRate,
    ));
}

fn ecr_scalar_rate_does_not_supply_quote_authority() {
    let result = wcontainers07::classify(
        wcontainers07::CheckId::UnreferencedEcrLayerBytes,
        ecr_subject(Some(107_374_182_400), Some(2_592_000_000), Some(false), Some(false)),
        rates(Some(3)),
        config(10),
    );
    assert(result == wcontainers07::Classification::NotAssessed(
        wcontainers07::NotAssessedReason::MissingStorageRate,
    ));
}

fn missing_ecr_scope_is_unknown() {
    let subject = wcontainers07::SubjectEvidence {
        kind: wcontainers07::SubjectKind::EcrRepository,
        scope_observed: None,
        associated_clusters: None,
        running_tasks: None,
        provider_referenced: None,
        unreferenced_bytes: Some(10_737_418_240),
        unreferenced_age_ms: Some(2_592_000_000),
        retention_governed: Some(false),
        protected: Some(false),
    };
    let result = wcontainers07::classify(
        wcontainers07::CheckId::UnreferencedEcrLayerBytes,
        subject,
        rates(Some(3)),
        config(30),
    );
    assert(result == wcontainers07::Classification::NotAssessed(
        wcontainers07::NotAssessedReason::MissingScope,
    ));
}

fn missing_ecr_lookback_is_unknown_after_valid_case() {
    let valid = wcontainers07::classify(
        wcontainers07::CheckId::UnreferencedEcrLayerBytes,
        ecr_subject(Some(10_737_418_240), Some(2_592_000_000), Some(false), Some(false)),
        rates(Some(3)),
        config(30),
    );
    assert(valid == wcontainers07::Classification::NotAssessed(
        wcontainers07::NotAssessedReason::MissingStorageRate,
    ));

    let rejected = wcontainers07::classify(
        wcontainers07::CheckId::UnreferencedEcrLayerBytes,
        ecr_subject(Some(10_737_418_240), None, Some(false), Some(false)),
        rates(Some(3)),
        config(30),
    );
    assert(rejected == wcontainers07::Classification::NotAssessed(
        wcontainers07::NotAssessedReason::MissingLookback,
    ));
}

fn retention_and_protection_block_cleanup_guidance() {
    let retained = wcontainers07::classify(
        wcontainers07::CheckId::UnreferencedEcrLayerBytes,
        ecr_subject(Some(10_737_418_240), Some(2_592_000_000), Some(true), Some(false)),
        rates(Some(3)),
        config(30),
    );
    assert(retained == wcontainers07::Classification::Unpriced(
        wcontainers07::UnpricedReason::RetentionBlocksCleanup,
    ));

    let protected = wcontainers07::classify(
        wcontainers07::CheckId::UnreferencedEcrLayerBytes,
        ecr_subject(Some(10_737_418_240), Some(2_592_000_000), Some(false), Some(true)),
        rates(Some(3)),
        config(30),
    );
    assert(protected == wcontainers07::Classification::Unpriced(
        wcontainers07::UnpricedReason::ProtectionBlocksCleanup,
    ));
}

fn main() {
    empty_ecs_capacity_provider_is_unpriced();
    provider_evidence_cannot_match_ecr_id();
    ecr_evidence_without_quote_is_unpriced_by_reason();
    ecr_scalar_rate_does_not_supply_quote_authority();
    missing_ecr_scope_is_unknown();
    missing_ecr_lookback_is_unknown_after_valid_case();
    retention_and_protection_block_cleanup_guidance();
}

}
