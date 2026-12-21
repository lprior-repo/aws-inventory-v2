use super::*;

fn stale_ev(gib: Option<i128>, age: Option<i128>) -> BucketEvidence {
    BucketEvidence {
        versioning: VersioningState::Enabled,
        protection: BucketProtection::Unprotected,
        noncurrent_gib: gib,
        oldest_noncurrent_age_days: age,
        expired_delete_marker_count: None,
        expired_delete_marker_lifecycle_enabled: None,
    }
}

fn marker_ev(count: Option<i128>, lifecycle_enabled: Option<bool>) -> BucketEvidence {
    BucketEvidence {
        versioning: VersioningState::Enabled,
        protection: BucketProtection::Unprotected,
        noncurrent_gib: None,
        oldest_noncurrent_age_days: None,
        expired_delete_marker_count: count,
        expired_delete_marker_lifecycle_enabled: lifecycle_enabled,
    }
}

fn rates() -> S3Rates {
    S3Rates::unresolved()
}

#[test]
fn stale_noncurrent_evidence_is_not_assessed_without_authoritative_price() {
    let evidence = stale_ev(Some(100), Some(95));
    let result = assess(CheckId::StaleNoncurrentVersions, evidence, rates());
    assert_eq!(result.id, "ws302.stale_noncurrent_versions");
    assert_eq!(result.evidence, evidence);
    assert_eq!(
        result.outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingStaleRate
        ))
    );
    assert_eq!(result.remediation, None);
}

#[test]
fn expired_marker_evidence_is_not_assessed_without_authoritative_price() {
    let evidence = marker_ev(Some(2500), Some(true));
    let result = assess(CheckId::ExpiredDeleteMarkers, evidence, rates());
    assert_eq!(result.id, "ws302.expired_delete_markers");
    assert_eq!(result.evidence, evidence);
    assert_eq!(
        result.outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerRate
        ))
    );
    assert_eq!(result.remediation, None);
}

#[test]
fn stale_negative_age_validation_respects_missing_age_precedence() {
    assert_eq!(
        assess(
            CheckId::StaleNoncurrentVersions,
            stale_ev(None, Some(-1)),
            rates()
        )
        .outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::InvalidQuantity
        ))
    );
    assert_eq!(
        assess(
            CheckId::StaleNoncurrentVersions,
            stale_ev(Some(-1), None),
            rates()
        )
        .outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingNoncurrentAge
        ))
    );
    assert_eq!(
        classify(
            CheckId::StaleNoncurrentVersions,
            stale_ev(Some(-1), None),
            rates()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingNoncurrentAge)
    );
}

#[test]
fn missing_evidence_has_distinct_not_assessed_reasons() {
    assert_eq!(
        assess(
            CheckId::StaleNoncurrentVersions,
            stale_ev(Some(100), None),
            rates()
        )
        .outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingNoncurrentAge
        ))
    );
    assert_eq!(
        assess(
            CheckId::StaleNoncurrentVersions,
            stale_ev(None, Some(95)),
            rates()
        )
        .outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingNoncurrentGib
        ))
    );
    assert_eq!(
        assess(
            CheckId::ExpiredDeleteMarkers,
            marker_ev(Some(5000), None),
            rates()
        )
        .outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerLifecycle
        ))
    );
    assert_eq!(
        assess(
            CheckId::ExpiredDeleteMarkers,
            marker_ev(None, Some(true)),
            rates()
        )
        .outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerCount
        ))
    );
}

#[test]
fn complete_marker_evidence_recovers_but_remains_unpriced() {
    let incomplete = assess(
        CheckId::ExpiredDeleteMarkers,
        marker_ev(Some(2500), None),
        rates(),
    );
    assert_eq!(
        incomplete.outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerLifecycle
        ))
    );

    let recovered_evidence = marker_ev(Some(2500), Some(true));
    let recovered = assess(CheckId::ExpiredDeleteMarkers, recovered_evidence, rates());
    assert_eq!(recovered.evidence, recovered_evidence);
    assert_eq!(
        recovered.outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerRate
        ))
    );
    assert_eq!(recovered.remediation, None);
}

#[test]
fn active_counterexamples_are_not_eligible_and_never_have_guidance() {
    let disabled = BucketEvidence {
        versioning: VersioningState::Suspended,
        ..stale_ev(Some(100), Some(95))
    };
    let result = assess(CheckId::StaleNoncurrentVersions, disabled, rates());
    assert_eq!(
        result.outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotEligible)
    );
    assert_eq!(result.remediation, None);

    let unversioned = BucketEvidence {
        versioning: VersioningState::Unversioned,
        ..marker_ev(Some(5000), Some(true))
    };
    let result = assess(CheckId::ExpiredDeleteMarkers, unversioned, rates());
    assert_eq!(
        result.outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotEligible)
    );
    assert_eq!(result.remediation, None);
}

#[test]
fn missing_prices_remain_separate_for_each_stable_id() {
    let both = BucketEvidence {
        noncurrent_gib: Some(100),
        oldest_noncurrent_age_days: Some(95),
        ..marker_ev(Some(2500), Some(true))
    };
    let stale = assess(CheckId::StaleNoncurrentVersions, both, rates());
    let markers = assess(CheckId::ExpiredDeleteMarkers, both, rates());
    assert_eq!(stale.id, "ws302.stale_noncurrent_versions");
    assert_eq!(markers.id, "ws302.expired_delete_markers");
    assert_eq!(
        stale.outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingStaleRate
        ))
    );
    assert_eq!(
        markers.outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerRate
        ))
    );
}

#[test]
fn invalid_quantities_do_not_turn_into_hygiene_savings() {
    assert_eq!(
        classify(
            CheckId::StaleNoncurrentVersions,
            stale_ev(Some(-1), Some(95)),
            rates()
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    assert_eq!(
        classify(
            CheckId::ExpiredDeleteMarkers,
            marker_ev(Some(-1), Some(true)),
            rates()
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn enabled_expired_marker_lifecycle_and_count_gate_the_check() {
    let disabled = marker_ev(Some(2500), Some(false));
    assert_eq!(
        classify(CheckId::ExpiredDeleteMarkers, disabled, rates()),
        Classification::NotEligible
    );
    let no_markers = marker_ev(Some(0), Some(true));
    assert_eq!(
        classify(CheckId::ExpiredDeleteMarkers, no_markers, rates()),
        Classification::NotEligible
    );
    let qualifying = marker_ev(Some(2500), Some(true));
    assert_eq!(
        classify(CheckId::ExpiredDeleteMarkers, qualifying, rates()),
        Classification::NotAssessed(NotAssessedReason::MissingMarkerRate)
    );
    let exact_minimum = marker_ev(Some(1000), Some(true));
    assert_eq!(
        classify(CheckId::ExpiredDeleteMarkers, exact_minimum, rates()),
        Classification::NotAssessed(NotAssessedReason::MissingMarkerRate)
    );

    let missing_lifecycle = marker_ev(Some(1000), None);
    assert_eq!(
        classify(CheckId::ExpiredDeleteMarkers, missing_lifecycle, rates()),
        Classification::NotAssessed(NotAssessedReason::MissingMarkerLifecycle)
    );
}

#[test]
fn minimum_quantity_rejections_keep_check_id_evidence_and_reason() {
    let stale_evidence = stale_ev(Some(0), Some(90));
    let stale = assess(CheckId::StaleNoncurrentVersions, stale_evidence, rates());
    assert_eq!(stale.id, "ws302.stale_noncurrent_versions");
    assert_eq!(stale.evidence, stale_evidence);
    assert_eq!(
        stale.outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotEligible)
    );

    let marker_evidence = marker_ev(Some(999), Some(true));
    let markers = assess(CheckId::ExpiredDeleteMarkers, marker_evidence, rates());
    assert_eq!(markers.id, "ws302.expired_delete_markers");
    assert_eq!(markers.evidence, marker_evidence);
    assert_eq!(
        markers.outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotEligible)
    );
}
#[test]
fn minimum_billable_quantities_are_enforced_at_exact_boundaries() {
    assert_eq!(
        classify(
            CheckId::StaleNoncurrentVersions,
            stale_ev(Some(0), Some(90)),
            rates()
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::StaleNoncurrentVersions,
            stale_ev(Some(1), Some(90)),
            rates()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingStaleRate)
    );
    assert_eq!(
        classify(
            CheckId::ExpiredDeleteMarkers,
            marker_ev(Some(999), Some(true)),
            rates()
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::ExpiredDeleteMarkers,
            marker_ev(Some(5000), Some(true)),
            rates()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingMarkerRate)
    );
}

#[test]
fn active_policy_boundary_does_not_imply_pricing() {
    let stale = assess(
        CheckId::StaleNoncurrentVersions,
        stale_ev(Some(100), Some(90)),
        rates(),
    );
    assert_eq!(
        stale.outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingStaleRate
        ))
    );
    let markers = assess(
        CheckId::ExpiredDeleteMarkers,
        marker_ev(Some(5000), Some(true)),
        rates(),
    );
    assert_eq!(
        markers.outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerRate
        ))
    );
}

#[test]
fn protection_and_hygiene_do_not_create_price_or_guidance() {
    for protection in [
        BucketProtection::ObjectLockEnabled,
        BucketProtection::LegalHoldActive,
    ] {
        let evidence = BucketEvidence {
            protection,
            ..stale_ev(Some(100), Some(95))
        };
        let result = assess(CheckId::StaleNoncurrentVersions, evidence, rates());
        assert_eq!(
            result.outcome,
            AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
                NotAssessedReason::MissingStaleRate
            ))
        );
        assert_eq!(result.remediation, None);
    }
}

#[test]
fn assessment_keeps_stable_id_evidence_reason_and_remediation_together() {
    let stale_evidence = stale_ev(Some(100), Some(95));
    let stale = assess(CheckId::StaleNoncurrentVersions, stale_evidence, rates());
    assert_eq!(stale.check, CheckId::StaleNoncurrentVersions);
    assert_eq!(stale.id, "ws302.stale_noncurrent_versions");
    assert_eq!(stale.evidence, stale_evidence);
    assert_eq!(
        stale.outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingStaleRate
        ))
    );
    assert_eq!(stale.remediation, None);

    let marker_evidence = marker_ev(Some(2500), Some(true));
    let markers = assess(CheckId::ExpiredDeleteMarkers, marker_evidence, rates());
    assert_eq!(markers.check, CheckId::ExpiredDeleteMarkers);
    assert_eq!(markers.id, "ws302.expired_delete_markers");
    assert_eq!(markers.evidence, marker_evidence);
    assert_eq!(
        markers.outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerRate
        ))
    );
    assert_eq!(markers.remediation, None);
}

#[test]
fn priced_classifier_requires_resolved_authority_even_with_sufficient_hygiene() {
    let stale = classify(
        CheckId::StaleNoncurrentVersions,
        stale_ev(Some(100), Some(95)),
        rates(),
    );
    assert_eq!(
        stale,
        Classification::NotAssessed(NotAssessedReason::MissingStaleRate)
    );
    let markers = classify(
        CheckId::ExpiredDeleteMarkers,
        marker_ev(Some(5000), Some(true)),
        rates(),
    );
    assert_eq!(
        markers,
        Classification::NotAssessed(NotAssessedReason::MissingMarkerRate)
    );
}

#[test]
fn published_policy_exposes_unresolved_price_authority_date_scope_currency_and_source() {
    for policy in POLICY_TABLE {
        assert!(policy.pricing_authority.starts_with("unresolved:"));
        assert!(policy.pricing_source.starts_with("unresolved:"));
        assert_eq!(policy.pricing_effective_date, "unresolved");
        assert!(policy.pricing_scope.starts_with("unresolved:"));
        assert_eq!(policy.pricing_currency, "unresolved");
    }
}

#[test]
fn altered_policy_is_not_allowed_to_rebind_a_check_id() {
    let policy = *policy_for(CheckId::StaleNoncurrentVersions);
    let altered = CheckPolicy {
        minimum_billable_quantity: 0,
        ..policy
    };
    assert_eq!(
        classify_with_policy(
            CheckId::StaleNoncurrentVersions,
            stale_ev(Some(100), Some(95)),
            rates(),
            altered,
        ),
        Classification::NotEligible
    );
}

#[test]
fn policy_boundaries_match_complete_published_units() {
    assert_eq!(
        classify(
            CheckId::StaleNoncurrentVersions,
            stale_ev(Some(0), Some(95)),
            rates(),
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::StaleNoncurrentVersions,
            stale_ev(Some(1), Some(90)),
            rates(),
        ),
        Classification::NotAssessed(NotAssessedReason::MissingStaleRate)
    );
    assert_eq!(
        classify(
            CheckId::ExpiredDeleteMarkers,
            marker_ev(Some(999), Some(true)),
            rates(),
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::ExpiredDeleteMarkers,
            marker_ev(Some(5000), Some(true)),
            rates(),
        ),
        Classification::NotAssessed(NotAssessedReason::MissingMarkerRate)
    );
}

#[test]
fn policy_table_specifies_every_check_dimension_and_stable_id() {
    assert_eq!(
        policy_for(CheckId::StaleNoncurrentVersions).aws_source,
        "s3:GetBucketVersioning+s3:ListObjectVersions"
    );
    assert_eq!(
        policy_for(CheckId::ExpiredDeleteMarkers).aws_source,
        "s3:GetBucketVersioning+s3:ListObjectVersions+s3:GetLifecycleConfiguration"
    );
    for policy in POLICY_TABLE {
        assert_eq!(policy.id, policy.check.as_str());
        assert_eq!(policy, *policy_for(policy.check));
        assert_eq!(policy.eligible_kind, "s3.bucket.versioning_enabled");
        assert!(!policy.aws_source.is_empty());
        assert!(!policy.evidenced_signal.is_empty());
        assert!(!policy.priced_quantity_units.is_empty());
        assert!(policy.pricing_unit_authority.starts_with("unresolved:"));
        assert!(policy.pricing_authority.starts_with("unresolved:"));
        assert!(policy.pricing_source.starts_with("unresolved:"));
        assert_eq!(policy.pricing_effective_date, "unresolved");
        assert!(policy.pricing_scope.starts_with("unresolved:"));
        assert_eq!(policy.pricing_currency, "unresolved");
        assert!(!policy.exclusions.is_empty());
        assert!(!policy.remediation.is_empty());
        assert!(policy.minimum_billable_quantity > 0);
        assert!(policy.threshold.starts_with("unresolved:"));
        assert_eq!(
            policy.minimum_billable_quantity,
            match policy.check {
                CheckId::StaleNoncurrentVersions => 1,
                CheckId::ExpiredDeleteMarkers => 1000,
            }
        );
    }
}
