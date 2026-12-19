use super::*;

fn stale_ev(gib: Option<i128>, age: Option<i128>) -> BucketEvidence {
    BucketEvidence {
        versioning: VersioningState::Enabled,
        protection: BucketProtection::Unprotected,
        noncurrent_gib: gib,
        oldest_noncurrent_age_days: age,
        delete_marker_count: None,
        oldest_marker_age_days: None,
        marker_expire_days: None,
    }
}

fn marker_ev(count: Option<i128>, age: Option<i128>, window: Option<i128>) -> BucketEvidence {
    BucketEvidence {
        versioning: VersioningState::Enabled,
        protection: BucketProtection::Unprotected,
        noncurrent_gib: None,
        oldest_noncurrent_age_days: None,
        delete_marker_count: count,
        oldest_marker_age_days: age,
        marker_expire_days: window,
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
    assert_eq!(result.outcome, AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
        NotAssessedReason::MissingStaleRate
    )));
    assert_eq!(result.remediation, None);
}

#[test]
fn expired_marker_evidence_is_not_assessed_without_authoritative_price() {
    let evidence = marker_ev(Some(2500), Some(40), Some(30));
    let result = assess(CheckId::ExpiredDeleteMarkers, evidence, rates());
    assert_eq!(result.id, "ws302.expired_delete_markers");
    assert_eq!(result.evidence, evidence);
    assert_eq!(result.outcome, AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
        NotAssessedReason::MissingMarkerRate
    )));
    assert_eq!(result.remediation, None);
}

#[test]
fn missing_evidence_and_interval_have_distinct_not_assessed_reasons() {
    assert_eq!(
        assess(CheckId::StaleNoncurrentVersions, stale_ev(Some(100), None), rates()).outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingNoncurrentAge
        ))
    );
    assert_eq!(
        assess(CheckId::StaleNoncurrentVersions, stale_ev(None, Some(95)), rates()).outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingNoncurrentGib
        ))
    );
    assert_eq!(
        assess(CheckId::ExpiredDeleteMarkers, marker_ev(Some(5000), Some(40), None), rates()).outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerWindow
        ))
    );
    assert_eq!(
        assess(CheckId::ExpiredDeleteMarkers, marker_ev(Some(5000), None, Some(30)), rates()).outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerAge
        ))
    );
    assert_eq!(
        assess(CheckId::ExpiredDeleteMarkers, marker_ev(None, Some(40), Some(30)), rates()).outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerCount
        ))
    );
}

#[test]
fn complete_marker_interval_recovers_evidence_but_not_unresolved_pricing() {
    let incomplete = assess(
        CheckId::ExpiredDeleteMarkers,
        marker_ev(Some(2500), Some(40), None),
        rates(),
    );
    assert_eq!(
        incomplete.outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerWindow
        ))
    );

    let recovered_evidence = marker_ev(Some(2500), Some(40), Some(30));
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
    assert_eq!(result.outcome, AssessmentOutcome::Unpriced(UnpricedReason::NotEligible));
    assert_eq!(result.remediation, None);

    let unversioned = BucketEvidence {
        versioning: VersioningState::Unversioned,
        ..marker_ev(Some(5000), Some(40), Some(30))
    };
    let result = assess(CheckId::ExpiredDeleteMarkers, unversioned, rates());
    assert_eq!(result.outcome, AssessmentOutcome::Unpriced(UnpricedReason::NotEligible));
    assert_eq!(result.remediation, None);
}

#[test]
fn missing_prices_remain_separate_for_each_stable_id() {
    let both = BucketEvidence {
        noncurrent_gib: Some(100),
        oldest_noncurrent_age_days: Some(95),
        ..marker_ev(Some(2500), Some(40), Some(30))
    };
    let stale = assess(CheckId::StaleNoncurrentVersions, both, rates());
    let markers = assess(CheckId::ExpiredDeleteMarkers, both, rates());
    assert_eq!(stale.id, "ws302.stale_noncurrent_versions");
    assert_eq!(markers.id, "ws302.expired_delete_markers");
    assert_eq!(stale.outcome, AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
        NotAssessedReason::MissingStaleRate
    )));
    assert_eq!(markers.outcome, AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
        NotAssessedReason::MissingMarkerRate
    )));
}

#[test]
fn quantities_without_a_complete_billable_unit_do_not_create_rate_findings() {
    assert_eq!(
        classify(CheckId::StaleNoncurrentVersions, stale_ev(Some(0), Some(95)), rates()),
        Classification::NotEligible
    );
    assert_eq!(
        classify(CheckId::ExpiredDeleteMarkers, marker_ev(Some(999), Some(40), Some(30)), rates()),
        Classification::NotEligible
    );
    assert_eq!(
        classify(CheckId::ExpiredDeleteMarkers, marker_ev(Some(1000), Some(40), Some(30)), rates()),
        Classification::NotAssessed(NotAssessedReason::MissingMarkerRate)
    );
    assert_eq!(
        classify(CheckId::StaleNoncurrentVersions, stale_ev(Some(1), Some(89)), rates()),
        Classification::NotEligible
    );
    assert_eq!(
        classify(CheckId::StaleNoncurrentVersions, stale_ev(Some(1), Some(90)), rates()),
        Classification::NotAssessed(NotAssessedReason::MissingStaleRate)
    );
    assert_eq!(
        classify(CheckId::StaleNoncurrentVersions, stale_ev(Some(1), Some(90)), rates()),
        Classification::NotAssessed(NotAssessedReason::MissingStaleRate)
    );
    assert_eq!(
        classify(CheckId::StaleNoncurrentVersions, stale_ev(Some(1), Some(i128::MAX)), rates()),
        Classification::NotAssessed(NotAssessedReason::MissingStaleRate)
    );
}

#[test]
fn invalid_quantities_do_not_turn_into_hygiene_savings() {
    assert_eq!(
        classify(CheckId::StaleNoncurrentVersions, stale_ev(Some(-1), Some(95)), rates()),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    assert_eq!(
        classify(CheckId::ExpiredDeleteMarkers, marker_ev(Some(5000), Some(40), Some(-1)), rates()),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn marker_age_must_pass_both_configured_expiry_and_lookback() {
    let policy_lookback_not_met = marker_ev(Some(5000), Some(29), Some(10));
    assert_eq!(
        classify(CheckId::ExpiredDeleteMarkers, policy_lookback_not_met, rates()),
        Classification::NotEligible
    );

    let expiry_window_not_met = marker_ev(Some(5000), Some(29), Some(30));
    assert_eq!(
        classify(CheckId::ExpiredDeleteMarkers, expiry_window_not_met, rates()),
        Classification::NotEligible
    );

    let missing_window = marker_ev(Some(5000), Some(40), None);
    assert_eq!(
        classify(CheckId::ExpiredDeleteMarkers, missing_window, rates()),
        Classification::NotAssessed(NotAssessedReason::MissingMarkerWindow)
    );
    assert_eq!(
        classify(CheckId::ExpiredDeleteMarkers, marker_ev(Some(2500), Some(40), Some(30)), rates()),
        Classification::NotAssessed(NotAssessedReason::MissingMarkerRate)
    );
}

#[test]
fn active_policy_boundary_does_not_imply_pricing() {
    let stale = assess(CheckId::StaleNoncurrentVersions, stale_ev(Some(100), Some(90)), rates());
    assert_eq!(stale.outcome, AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
        NotAssessedReason::MissingStaleRate
    )));
    let markers = assess(CheckId::ExpiredDeleteMarkers, marker_ev(Some(5000), Some(30), Some(30)), rates());
    assert_eq!(markers.outcome, AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
        NotAssessedReason::MissingMarkerRate
    )));
}

#[test]
fn protection_and_hygiene_do_not_create_price_or_guidance() {
    for protection in [BucketProtection::ObjectLockEnabled, BucketProtection::LegalHoldActive] {
        let evidence = BucketEvidence { protection, ..stale_ev(Some(100), Some(95)) };
        let result = assess(CheckId::StaleNoncurrentVersions, evidence, rates());
        assert_eq!(result.outcome, AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingStaleRate
        )));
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
    assert_eq!(stale.outcome, AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
        NotAssessedReason::MissingStaleRate
    )));
    assert_eq!(stale.remediation, None);

    let marker_evidence = marker_ev(Some(2500), Some(40), Some(30));
    let markers = assess(CheckId::ExpiredDeleteMarkers, marker_evidence, rates());
    assert_eq!(markers.check, CheckId::ExpiredDeleteMarkers);
    assert_eq!(markers.id, "ws302.expired_delete_markers");
    assert_eq!(markers.evidence, marker_evidence);
    assert_eq!(markers.outcome, AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
        NotAssessedReason::MissingMarkerRate
    )));
    assert_eq!(markers.remediation, None);
}

#[test]
fn eligible_classifier_requires_authority_even_with_sufficient_hygiene() {
    let stale = classify(CheckId::StaleNoncurrentVersions, stale_ev(Some(100), Some(95)), rates());
    assert_eq!(stale, Classification::NotAssessed(NotAssessedReason::MissingStaleRate));
    let markers = classify(CheckId::ExpiredDeleteMarkers, marker_ev(Some(5000), Some(40), Some(30)), rates());
    assert_eq!(markers, Classification::NotAssessed(NotAssessedReason::MissingMarkerRate));
}

#[test]
fn published_policy_exposes_unresolved_price_authority_date_scope_currency_and_source() {
    for policy in POLICY_TABLE {
        assert!(policy.pricing_authority.starts_with("unresolved:"));
        assert!(policy.pricing_source.starts_with("unresolved:"));
        assert_eq!(policy.pricing_effective_date, "unresolved");
        assert!(policy.pricing_scope.starts_with("unresolved:"));
        assert_eq!(policy.pricing_currency, "unresolved");
        assert!(policy.threshold.starts_with("unresolved:"));
    }
    assert_eq!(S3Rates::unresolved(), S3Rates);
}

#[test]
fn altered_policy_is_not_allowed_to_rebind_a_check_id() {
    let policy = *policy_for(CheckId::StaleNoncurrentVersions);
    let altered = CheckPolicy { lookback_days: 1, ..policy };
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
fn policy_table_defines_each_check_billable_quantity_signal() {
    assert_eq!(
        policy_for(CheckId::StaleNoncurrentVersions).evidenced_signal,
        "at least one whole GiB of noncurrent storage individually evidenced past the lookback"
    );
    assert_eq!(
        policy_for(CheckId::StaleNoncurrentVersions).priced_quantity_units,
        "GiB-month"
    );
    assert_eq!(
        policy_for(CheckId::ExpiredDeleteMarkers).evidenced_signal,
        "at least 1,000 delete markers individually evidenced older than both the proven lifecycle window and 30-day minimum"
    );
    assert_eq!(
        policy_for(CheckId::ExpiredDeleteMarkers).priced_quantity_units,
        "1,000 delete markers-month"
    );
    assert_eq!(policy_for(CheckId::StaleNoncurrentVersions).minimum_billable_quantity, 1);
    assert_eq!(policy_for(CheckId::ExpiredDeleteMarkers).minimum_billable_quantity, 1000);
}

#[test]
fn policy_table_specifies_every_check_dimension_and_stable_id() {
    for policy in POLICY_TABLE {
        assert_eq!(policy.id, policy.check.as_str());
        assert_eq!(policy, *policy_for(policy.check));
        assert_eq!(policy.eligible_kind, "s3.bucket.versioning_enabled");
        assert!(policy.aws_source.contains("s3:GetBucketVersioning"));
        assert!(policy.aws_source.contains("s3:ListObjectVersions"));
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
        assert!(policy.lookback_days > 0);
        assert!(policy.minimum_billable_quantity > 0);
        assert!(policy.threshold.starts_with("unresolved:"));
    }
}
