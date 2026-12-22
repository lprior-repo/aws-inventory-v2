use super::*;

const MONTHLY_SAVINGS_THRESHOLD: i128 = 10;
const GIB: i128 = 1_073_741_824;
const LOOKBACK_MS: i128 = 2_592_000_000;

fn provider(clusters: i128, referenced: bool) -> SubjectEvidence {
    SubjectEvidence {
        kind: SubjectKind::EcsCapacityProvider,
        scope_observed: Some(true),
        associated_clusters: Some(clusters),
        running_tasks: Some(0),
        provider_referenced: Some(referenced),
        unreferenced_bytes: None,
        unreferenced_age_ms: None,
        retention_governed: None,
        protected: None,
    }
}

fn ecr_repo(bytes: i128, meets_lookback: bool) -> SubjectEvidence {
    SubjectEvidence {
        kind: SubjectKind::EcrRepository,
        scope_observed: Some(true),
        associated_clusters: None,
        running_tasks: None,
        provider_referenced: None,
        unreferenced_bytes: Some(bytes),
        unreferenced_age_ms: Some(if meets_lookback {
            LOOKBACK_MS
        } else {
            LOOKBACK_MS - 1
        }),
        retention_governed: Some(false),
        protected: Some(false),
    }
}

fn rates() -> ClassRates {
    ClassRates {
        ecr_per_gib_month: Some(3),
    }
}

fn config() -> ThresholdConfig {
    ThresholdConfig {
        ecr_min_monthly_savings: MONTHLY_SAVINGS_THRESHOLD,
        lookback_ms: LOOKBACK_MS,
    }
}

#[test]
fn empty_capacity_provider_is_unpriced_no_direct_charge() {
    let c = classify(
        CheckId::EmptyEcsCapacityProvider,
        provider(1, false),
        rates(),
        config(),
    );
    assert_eq!(c, Classification::Unpriced(UnpricedReason::NoDirectCharge));
}

#[test]
fn referenced_capacity_provider_is_not_eligible() {
    let c = classify(
        CheckId::EmptyEcsCapacityProvider,
        provider(2, true),
        rates(),
        config(),
    );
    assert_eq!(c, Classification::NotEligible);
}

#[test]
fn zero_cluster_capacity_provider_is_not_eligible() {
    let c = classify(
        CheckId::EmptyEcsCapacityProvider,
        provider(0, false),
        rates(),
        config(),
    );
    assert_eq!(c, Classification::NotEligible);
}

#[test]
fn provider_missing_scope_is_not_assessed() {
    let subject = SubjectEvidence {
        associated_clusters: None,
        running_tasks: Some(0),
        provider_referenced: Some(false),
        ..provider(1, false)
    };
    let c = classify(
        CheckId::EmptyEcsCapacityProvider,
        subject,
        rates(),
        config(),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingScope)
    );
}

#[test]
fn ecr_missing_dependency_scope_is_not_assessed() {
    let subject = SubjectEvidence {
        scope_observed: None,
        ..ecr_repo(100 * GIB, true)
    };
    let c = classify(
        CheckId::UnreferencedEcrLayerBytes,
        subject,
        rates(),
        config(),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingScope)
    );
}

#[test]
fn provider_missing_task_count_is_not_assessed() {
    let subject = SubjectEvidence {
        running_tasks: None,
        ..provider(1, false)
    };
    assert_eq!(
        classify(
            CheckId::EmptyEcsCapacityProvider,
            subject,
            rates(),
            config()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingTaskCount)
    );
}

#[test]
fn provider_missing_cluster_association_is_not_assessed() {
    let subject = SubjectEvidence {
        associated_clusters: None,
        ..provider(1, false)
    };
    assert_eq!(
        classify(
            CheckId::EmptyEcsCapacityProvider,
            subject,
            rates(),
            config()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingScope)
    );
}

#[test]
fn negative_cluster_count_is_invalid_quantity() {
    let c = classify(
        CheckId::EmptyEcsCapacityProvider,
        provider(-1, false),
        rates(),
        config(),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn ecr_repo_is_not_eligible_for_provider_check() {
    let c = classify(
        CheckId::EmptyEcsCapacityProvider,
        ecr_repo(1, true),
        rates(),
        config(),
    );
    assert_eq!(c, Classification::NotEligible);
}

#[test]
fn provider_is_not_eligible_for_ecr_check() {
    let c = classify(
        CheckId::UnreferencedEcrLayerBytes,
        provider(0, false),
        rates(),
        config(),
    );
    assert_eq!(c, Classification::NotEligible);
}

#[test]
fn check_id_strings_are_stable() {
    assert_eq!(
        CheckId::EmptyEcsCapacityProvider.as_str(),
        "wcontainers07.empty_ecs_capacity_provider"
    );
    assert_eq!(
        CheckId::UnreferencedEcrLayerBytes.as_str(),
        "wcontainers07.unreferenced_ecr_layer_bytes"
    );
}

#[test]
fn ecr_evidence_without_authoritative_quote_is_not_assessed() {
    let c = classify(
        CheckId::UnreferencedEcrLayerBytes,
        ecr_repo(16 * GIB, true),
        rates(),
        config(),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
    );
}

#[test]
fn ecr_threshold_never_substitutes_for_price_quote() {
    let c = classify(
        CheckId::UnreferencedEcrLayerBytes,
        ecr_repo(10 * GIB, true),
        rates(),
        ThresholdConfig {
            ecr_min_monthly_savings: 1,
            lookback_ms: LOOKBACK_MS,
        },
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
    );
}
#[test]
fn ecr_threshold_does_not_authorize_an_unquoted_price() {
    let c = classify(
        CheckId::UnreferencedEcrLayerBytes,
        ecr_repo(10 * GIB, true),
        rates(),
        ThresholdConfig {
            ecr_min_monthly_savings: 31,
            lookback_ms: LOOKBACK_MS,
        },
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
    );
}

#[test]
fn ecr_small_quantity_still_lacks_quote_authority() {
    let c = classify(
        CheckId::UnreferencedEcrLayerBytes,
        ecr_repo(GIB - 1, true),
        rates(),
        config(),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
    );
}

#[test]
fn ecr_within_lookback_is_not_eligible() {
    let c = classify(
        CheckId::UnreferencedEcrLayerBytes,
        ecr_repo(100 * GIB, false),
        rates(),
        config(),
    );
    assert_eq!(c, Classification::NotEligible);
}

#[test]
fn ecr_age_is_compared_to_the_configured_lookback() {
    let exact_age = SubjectEvidence {
        unreferenced_age_ms: Some(LOOKBACK_MS),
        ..ecr_repo(100 * GIB, true)
    };
    let longer_lookback = classify(
        CheckId::UnreferencedEcrLayerBytes,
        exact_age,
        rates(),
        ThresholdConfig {
            ecr_min_monthly_savings: MONTHLY_SAVINGS_THRESHOLD,
            lookback_ms: LOOKBACK_MS + 1,
        },
    );
    assert_eq!(longer_lookback, Classification::NotEligible);

    let exact_lookback = classify(
        CheckId::UnreferencedEcrLayerBytes,
        exact_age,
        rates(),
        config(),
    );
    assert_eq!(
        exact_lookback,
        Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
    );

    let one_ms_too_old = SubjectEvidence {
        unreferenced_age_ms: Some(LOOKBACK_MS - 1),
        ..ecr_repo(100 * GIB, true)
    };
    assert_eq!(
        classify(
            CheckId::UnreferencedEcrLayerBytes,
            one_ms_too_old,
            rates(),
            config(),
        ),
        Classification::NotEligible
    );
}

#[test]
fn ecr_retention_blocks_cleanup_and_pricing() {
    let subject = SubjectEvidence {
        retention_governed: Some(true),
        ..ecr_repo(100 * GIB, true)
    };
    let c = classify(
        CheckId::UnreferencedEcrLayerBytes,
        subject,
        rates(),
        config(),
    );
    assert_eq!(
        c,
        Classification::Unpriced(UnpricedReason::RetentionBlocksCleanup)
    );
}

#[test]
fn ecr_protection_blocks_cleanup_and_pricing() {
    let subject = SubjectEvidence {
        protected: Some(true),
        ..ecr_repo(100 * GIB, true)
    };
    let c = classify(
        CheckId::UnreferencedEcrLayerBytes,
        subject,
        rates(),
        config(),
    );
    assert_eq!(
        c,
        Classification::Unpriced(UnpricedReason::ProtectionBlocksCleanup)
    );
}

#[test]
fn provider_missing_dependency_scope_is_not_assessed() {
    let subject = SubjectEvidence {
        scope_observed: None,
        ..provider(1, false)
    };
    let c = classify(
        CheckId::EmptyEcsCapacityProvider,
        subject,
        rates(),
        config(),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingScope)
    );
}

#[test]
fn ecr_missing_bytes_is_not_assessed() {
    let subject = SubjectEvidence {
        unreferenced_bytes: None,
        ..ecr_repo(0, true)
    };
    let c = classify(
        CheckId::UnreferencedEcrLayerBytes,
        subject,
        rates(),
        config(),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingUnreferencedBytes)
    );
}

#[test]
fn ecr_missing_lookback_is_not_assessed() {
    let subject = SubjectEvidence {
        unreferenced_age_ms: None,
        ..ecr_repo(0, true)
    };
    let c = classify(
        CheckId::UnreferencedEcrLayerBytes,
        subject,
        rates(),
        config(),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingLookback)
    );
    let missing_retention = SubjectEvidence {
        retention_governed: None,
        ..ecr_repo(1, true)
    };
    assert_eq!(
        classify(
            CheckId::UnreferencedEcrLayerBytes,
            missing_retention,
            rates(),
            config()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingRetentionStatus)
    );
    let missing_protection = SubjectEvidence {
        protected: None,
        ..ecr_repo(1, true)
    };
    assert_eq!(
        classify(
            CheckId::UnreferencedEcrLayerBytes,
            missing_protection,
            rates(),
            config()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingProtectionStatus)
    );
}

#[test]
fn ecr_scalar_rate_is_not_price_authority() {
    let c = classify(
        CheckId::UnreferencedEcrLayerBytes,
        ecr_repo(100 * GIB, true),
        rates(),
        config(),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
    );
}

#[test]
fn ecr_negative_bytes_is_invalid_quantity() {
    let c = classify(
        CheckId::UnreferencedEcrLayerBytes,
        ecr_repo(-1, true),
        rates(),
        config(),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn ecr_non_positive_config_is_invalid_config() {
    let c = classify(
        CheckId::UnreferencedEcrLayerBytes,
        ecr_repo(100 * GIB, true),
        rates(),
        ThresholdConfig {
            ecr_min_monthly_savings: 0,
            lookback_ms: LOOKBACK_MS,
        },
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::InvalidConfig)
    );
    let c = classify(
        CheckId::UnreferencedEcrLayerBytes,
        ecr_repo(100 * GIB, true),
        rates(),
        ThresholdConfig {
            ecr_min_monthly_savings: MONTHLY_SAVINGS_THRESHOLD,
            lookback_ms: 0,
        },
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::InvalidConfig)
    );
}

#[test]
fn non_positive_threshold_never_prices_zero_or_loss() {
    assert_eq!(
        threshold_classification(30, 30),
        Classification::Priced {
            monthly_savings: 30
        }
    );
    assert_eq!(
        threshold_classification(29, 30),
        Classification::BelowThreshold { delta: 29 }
    );
    assert_eq!(
        threshold_classification(31, 30),
        Classification::Priced {
            monthly_savings: 31
        }
    );
    assert_eq!(
        threshold_classification(0, 0),
        Classification::BelowThreshold { delta: 0 }
    );
    assert_eq!(
        threshold_classification(-200, -1000),
        Classification::BelowThreshold { delta: -200 }
    );
    assert_eq!(
        threshold_classification(1, 0),
        Classification::Priced { monthly_savings: 1 }
    );
}

#[test]
fn each_check_is_independent_and_single() {
    let subject = ecr_repo(16 * GIB, true);
    let a = classify(
        CheckId::UnreferencedEcrLayerBytes,
        subject,
        rates(),
        config(),
    );
    let b = classify(
        CheckId::EmptyEcsCapacityProvider,
        subject,
        rates(),
        config(),
    );
    assert_eq!(
        a,
        Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
    );
    assert_eq!(b, Classification::NotEligible);
}
