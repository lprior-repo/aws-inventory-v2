#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wcontainers07.rs"]
mod wcontainers07;

use vstd::prelude::*;

verus! {

// These are executable fixture constructors, not a second classifier.
// Every assertion below calls the production `classify` function directly.
fn provider_subject(referenced: Option<bool>) -> wcontainers07::SubjectEvidence {
    wcontainers07::SubjectEvidence {
        kind: wcontainers07::SubjectKind::EcsCapacityProvider,
        scope_observed: Some(true),
        associated_clusters: Some(1),
        running_tasks: Some(0),
        provider_referenced: referenced,
        unreferenced_bytes: None,
        outside_lookback: None,
        retention_governed: None,
        protected: None,
    }
}

fn ecr_subject(
    bytes: Option<i128>,
    outside_lookback: Option<bool>,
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
        outside_lookback,
        retention_governed,
        protected,
    }
}

fn rates(rate: Option<i128>) -> wcontainers07::ClassRates {
    wcontainers07::ClassRates { ecr_per_gib_month: rate }
}

fn config(threshold: i128) -> wcontainers07::ThresholdConfig {
    wcontainers07::ThresholdConfig {
        ecr_min_monthly_savings: threshold,
        lookback_ms: 2_592_000_000,
    }
}

fn empty_ecs_capacity_provider_is_unpriced_and_isolated() {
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
    let wrong_id = wcontainers07::classify(
        wcontainers07::CheckId::UnreferencedEcrLayerBytes,
        subject,
        rates(Some(3)),
        config(10),
    );
    assert(wrong_id == wcontainers07::Classification::NotEligible);
}

fn unreferenced_ecr_layers_without_authoritative_quote_are_not_assessed() {
    let subject = ecr_subject(Some(10 * 1_073_741_824), Some(true), Some(false), Some(false));
    let result = wcontainers07::classify(
        wcontainers07::CheckId::UnreferencedEcrLayerBytes,
        subject,
        rates(Some(3)),
        config(30),
    );
    assert(result == wcontainers07::Classification::NotAssessed(
        wcontainers07::NotAssessedReason::MissingStorageRate,
    ));
    let wrong_id = wcontainers07::classify(
        wcontainers07::CheckId::EmptyEcsCapacityProvider,
        subject,
        rates(Some(3)),
        config(30),
    );
    assert(wrong_id == wcontainers07::Classification::NotEligible);
}

fn ecr_scalar_price_changes_never_change_missing_quote_result() {
    let subject = ecr_subject(Some(100 * 1_073_741_824), Some(true), Some(false), Some(false));
    for rate in [None, Some(0), Some(3), Some(-3), Some(i128::MAX)] {
        assert(wcontainers07::classify(
            wcontainers07::CheckId::UnreferencedEcrLayerBytes,
            subject,
            rates(rate),
            config(10),
        ) == wcontainers07::Classification::NotAssessed(
            wcontainers07::NotAssessedReason::MissingStorageRate,
        ));
    }
}

fn exact_threshold_and_adjacent_values() {
    let subject = ecr_subject(Some(10 * 1_073_741_824), Some(true), Some(false), Some(false));
    for threshold in [30, 31, 29] {
        assert(wcontainers07::classify(
            wcontainers07::CheckId::UnreferencedEcrLayerBytes,
            subject,
            rates(Some(3)),
            config(threshold),
        ) == wcontainers07::Classification::NotAssessed(
            wcontainers07::NotAssessedReason::MissingStorageRate,
        ));
    }
    assert(wcontainers07::threshold_classification(30, 30)
        == wcontainers07::Classification::Priced { monthly_savings: 30 });
    assert(wcontainers07::threshold_classification(29, 30)
        == wcontainers07::Classification::BelowThreshold { delta: 29 });
    assert(wcontainers07::threshold_classification(31, 30)
        == wcontainers07::Classification::Priced { monthly_savings: 31 });
    assert(wcontainers07::threshold_classification(0, 0)
        == wcontainers07::Classification::BelowThreshold { delta: 0 });
    assert(wcontainers07::threshold_classification(-1, -2)
        == wcontainers07::Classification::BelowThreshold { delta: -1 });
}

fn missing_ecr_quote_is_not_recovered_by_a_scalar_rate() {
    let subject = ecr_subject(Some(100 * 1_073_741_824), Some(true), Some(false), Some(false));
    assert(wcontainers07::classify(
        wcontainers07::CheckId::UnreferencedEcrLayerBytes,
        subject,
        rates(None),
        config(10),
    ) == wcontainers07::Classification::NotAssessed(
        wcontainers07::NotAssessedReason::MissingStorageRate,
    ));
    assert(wcontainers07::classify(
        wcontainers07::CheckId::UnreferencedEcrLayerBytes,
        subject,
        rates(Some(3)),
        config(10),
    ) == wcontainers07::Classification::NotAssessed(
        wcontainers07::NotAssessedReason::MissingStorageRate,
    ));
}

fn active_provider_reference_is_a_counterexample() {
    assert(wcontainers07::classify(
        wcontainers07::CheckId::EmptyEcsCapacityProvider,
        provider_subject(Some(true)),
        rates(None),
        config(10),
    ) == wcontainers07::Classification::NotEligible);
    assert(wcontainers07::classify(
        wcontainers07::CheckId::UnreferencedEcrLayerBytes,
        ecr_subject(Some(10 * 1_073_741_824), Some(false), Some(false), Some(false)),
        rates(Some(3)),
        config(30),
    ) == wcontainers07::Classification::NotEligible);
}

fn missing_provider_scope_or_task_count_is_unknown() {
    let missing_scope = wcontainers07::SubjectEvidence {
        kind: wcontainers07::SubjectKind::EcsCapacityProvider,
        scope_observed: None,
        associated_clusters: Some(1),
        running_tasks: Some(0),
        provider_referenced: Some(false),
        unreferenced_bytes: None,
        outside_lookback: None,
        retention_governed: None,
        protected: None,
    };
    assert(wcontainers07::classify(
        wcontainers07::CheckId::EmptyEcsCapacityProvider,
        missing_scope,
        rates(None),
        config(10),
    ) == wcontainers07::Classification::NotAssessed(
        wcontainers07::NotAssessedReason::MissingScope,
    ));
    let missing_tasks = wcontainers07::SubjectEvidence {
        kind: wcontainers07::SubjectKind::EcsCapacityProvider,
        scope_observed: Some(true),
        associated_clusters: Some(1),
        running_tasks: None,
        provider_referenced: Some(false),
        unreferenced_bytes: None,
        outside_lookback: None,
        retention_governed: None,
        protected: None,
    };
    assert(wcontainers07::classify(
        wcontainers07::CheckId::EmptyEcsCapacityProvider,
        missing_tasks,
        rates(None),
        config(10),
    ) == wcontainers07::Classification::NotAssessed(
        wcontainers07::NotAssessedReason::MissingTaskCount,
    ));
}

fn missing_provider_cluster_association_is_unknown() {
    let missing_association = wcontainers07::SubjectEvidence {
        kind: wcontainers07::SubjectKind::EcsCapacityProvider,
        scope_observed: Some(true),
        associated_clusters: None,
        running_tasks: Some(0),
        provider_referenced: Some(false),
        unreferenced_bytes: None,
        outside_lookback: None,
        retention_governed: None,
        protected: None,
    };
    assert(wcontainers07::classify(
        wcontainers07::CheckId::EmptyEcsCapacityProvider,
        missing_association,
        rates(None),
        config(10),
    ) == wcontainers07::Classification::NotAssessed(
        wcontainers07::NotAssessedReason::MissingScope,
    ));
    let recovered = provider_subject(Some(false));
    assert(wcontainers07::classify(
        wcontainers07::CheckId::EmptyEcsCapacityProvider,
        recovered,
        rates(None),
        config(10),
    ) == wcontainers07::Classification::Unpriced(wcontainers07::UnpricedReason::NoDirectCharge));
}

fn missing_ecr_evidence_is_unknown_not_zero() {
    let valid = ecr_subject(Some(100 * 1_073_741_824), Some(true), Some(false), Some(false));
    let missing_retention = ecr_subject(Some(100 * 1_073_741_824), Some(true), None, Some(false));
    assert(wcontainers07::classify(
        wcontainers07::CheckId::UnreferencedEcrLayerBytes,
        missing_retention,
        rates(Some(3)),
        config(10),
    ) == wcontainers07::Classification::NotAssessed(
        wcontainers07::NotAssessedReason::MissingRetentionStatus,
    ));
    let missing_protection = ecr_subject(Some(100 * 1_073_741_824), Some(true), Some(false), None);
    assert(wcontainers07::classify(
        wcontainers07::CheckId::UnreferencedEcrLayerBytes,
        missing_protection,
        rates(Some(3)),
        config(10),
    ) == wcontainers07::Classification::NotAssessed(
        wcontainers07::NotAssessedReason::MissingProtectionStatus,
    ));
    let missing_bytes = ecr_subject(None, Some(true), Some(false), Some(false));
    assert(wcontainers07::classify(
        wcontainers07::CheckId::UnreferencedEcrLayerBytes,
        missing_bytes,
        rates(Some(3)),
        config(10),
    ) == wcontainers07::Classification::NotAssessed(
        wcontainers07::NotAssessedReason::MissingUnreferencedBytes,
    ));
    let missing_lookback = ecr_subject(Some(100 * 1_073_741_824), None, Some(false), Some(false));
    assert(wcontainers07::classify(
        wcontainers07::CheckId::UnreferencedEcrLayerBytes,
        missing_lookback,
        rates(Some(3)),
        config(10),
    ) == wcontainers07::Classification::NotAssessed(
        wcontainers07::NotAssessedReason::MissingLookback,
    ));
    assert(wcontainers07::classify(
        wcontainers07::CheckId::UnreferencedEcrLayerBytes,
        valid,
        rates(None),
        config(10),
    ) == wcontainers07::Classification::NotAssessed(
        wcontainers07::NotAssessedReason::MissingStorageRate,
    ));
    assert(wcontainers07::classify(
        wcontainers07::CheckId::UnreferencedEcrLayerBytes,
        valid,
        rates(Some(3)),
        config(10),
    ) == wcontainers07::Classification::NotAssessed(
        wcontainers07::NotAssessedReason::MissingStorageRate,
    ));
    let missing_scope = wcontainers07::SubjectEvidence {
        kind: wcontainers07::SubjectKind::EcrRepository,
        scope_observed: None,
        associated_clusters: None,
        running_tasks: None,
        provider_referenced: None,
        unreferenced_bytes: Some(100 * 1_073_741_824),
        outside_lookback: Some(true),
        retention_governed: Some(false),
        protected: Some(false),
    };
    assert(wcontainers07::classify(
        wcontainers07::CheckId::UnreferencedEcrLayerBytes,
        missing_scope,
        rates(Some(3)),
        config(10),
    ) == wcontainers07::Classification::NotAssessed(
        wcontainers07::NotAssessedReason::MissingScope,
    ));
}

fn retention_and_protection_block_cleanup_guidance() {
    let retention = ecr_subject(Some(100 * 1_073_741_824), Some(true), Some(true), Some(false));
    assert(wcontainers07::classify(
        wcontainers07::CheckId::UnreferencedEcrLayerBytes,
        retention,
        rates(Some(3)),
        config(10),
    ) == wcontainers07::Classification::Unpriced(
        wcontainers07::UnpricedReason::RetentionBlocksCleanup,
    ));
    let protection = ecr_subject(Some(100 * 1_073_741_824), Some(true), Some(false), Some(true));
    assert(wcontainers07::classify(
        wcontainers07::CheckId::UnreferencedEcrLayerBytes,
        protection,
        rates(Some(3)),
        config(10),
    ) == wcontainers07::Classification::Unpriced(
        wcontainers07::UnpricedReason::ProtectionBlocksCleanup,
    ));
}

fn adverse_result_after_valid_result_has_no_stale_success() {
    let valid = ecr_subject(Some(10 * 1_073_741_824), Some(true), Some(false), Some(false));
    let accepted = wcontainers07::classify(
        wcontainers07::CheckId::UnreferencedEcrLayerBytes,
        valid,
        rates(Some(3)),
        config(30),
    );
    assert(accepted == wcontainers07::Classification::NotAssessed(
        wcontainers07::NotAssessedReason::MissingStorageRate,
    ));
    let rejected_input = ecr_subject(Some(10 * 1_073_741_824), None, Some(false), Some(false));
    let rejected = wcontainers07::classify(
        wcontainers07::CheckId::UnreferencedEcrLayerBytes,
        rejected_input,
        rates(Some(3)),
        config(30),
    );
    assert(rejected == wcontainers07::Classification::NotAssessed(
        wcontainers07::NotAssessedReason::MissingLookback,
    ));
}

fn main() {
    empty_ecs_capacity_provider_is_unpriced_and_isolated();
    missing_provider_cluster_association_is_unknown();
    unreferenced_ecr_layers_without_quote_are_isolated();
    ecr_scalar_price_changes_never_change_missing_quote_result();
    exact_threshold_and_adjacent_values();
    active_provider_reference_is_a_counterexample();
    missing_provider_scope_or_task_count_is_unknown();
    missing_ecr_evidence_is_unknown_not_zero();
    retention_and_protection_block_cleanup_guidance();
    adverse_result_after_valid_result_has_no_stale_success();
}

} // verus!
