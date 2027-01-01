use super::*;

fn stale_ev(gib: Option<i128>, age: Option<i128>) -> BucketEvidence {
    BucketEvidence {
        versioning: VersioningState::Enabled,
        protection: BucketProtection::Unprotected,
        version_listing_complete: Some(true),
        noncurrent_gib: gib,
        age_qualified_noncurrent_gib: gib,
        oldest_noncurrent_age_days: age,
        expired_delete_marker_count: None,
        individually_qualified_expired_delete_marker_count: None,
        expired_marker_lifecycle_enabled: None,
        expired_marker_cleanup_action_enabled: None,
        expired_markers_are_current: None,
        no_remaining_object_versions: None,
    }
}

fn marker_ev(count: Option<i128>, lifecycle_enabled: Option<bool>) -> BucketEvidence {
    marker_ev_with_conditions(
        count,
        lifecycle_enabled,
        lifecycle_enabled,
        Some(true),
        Some(true),
    )
}

fn marker_ev_with_conditions(
    count: Option<i128>,
    lifecycle_enabled: Option<bool>,
    cleanup_action_enabled: Option<bool>,
    markers_are_current: Option<bool>,
    no_remaining_object_versions: Option<bool>,
) -> BucketEvidence {
    BucketEvidence {
        versioning: VersioningState::Enabled,
        protection: BucketProtection::Unprotected,
        version_listing_complete: Some(true),
        noncurrent_gib: None,
        age_qualified_noncurrent_gib: None,
        oldest_noncurrent_age_days: None,
        expired_delete_marker_count: count,
        individually_qualified_expired_delete_marker_count: count,
        expired_marker_lifecycle_enabled: lifecycle_enabled,
        expired_marker_cleanup_action_enabled: cleanup_action_enabled,
        expired_markers_are_current: markers_are_current,
        no_remaining_object_versions,
    }
}

#[test]
fn lifecycle_observation_distinguishes_enabled_rules_from_expiration_actions() {
    let enabled_without_expiration = [LifecycleRuleObservation {
        enabled: true,
        expires_expired_delete_markers: false,
    }];
    assert_eq!(
        expired_marker_lifecycle_observation(Some(&enabled_without_expiration)),
        (Some(true), Some(false))
    );
    assert_eq!(expired_marker_lifecycle_observation(None), (None, None));
}

fn rates() -> S3Rates {
    S3Rates::unresolved()
}

#[test]
fn incomplete_version_listing_is_never_treated_as_empty_inventory() {
    let stale = BucketEvidence {
        version_listing_complete: Some(false),
        ..stale_ev(Some(100), Some(95))
    };
    assert_eq!(
        classify(CheckId::StaleNoncurrentVersions, stale, rates()),
        Classification::NotAssessed(NotAssessedReason::IncompleteVersionListing)
    );
    let markers = BucketEvidence {
        version_listing_complete: None,
        ..marker_ev(Some(1), Some(true))
    };
    assert_eq!(
        classify(CheckId::ExpiredDeleteMarkers, markers, rates()),
        Classification::NotAssessed(NotAssessedReason::IncompleteVersionListing)
    );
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
fn stale_aggregate_quantity_cannot_substitute_for_age_qualified_quantity() {
    let evidence = BucketEvidence {
        noncurrent_gib: Some(100),
        age_qualified_noncurrent_gib: None,
        oldest_noncurrent_age_days: Some(95),
        ..stale_ev(Some(100), Some(95))
    };
    assert_eq!(
        classify(CheckId::StaleNoncurrentVersions, evidence, rates()),
        Classification::NotAssessed(NotAssessedReason::MissingAgeQualifiedNoncurrentGib)
    );
    let below_minimum = BucketEvidence {
        age_qualified_noncurrent_gib: Some(0),
        ..evidence
    };
    assert_eq!(
        classify(CheckId::StaleNoncurrentVersions, below_minimum, rates()),
        Classification::NotEligible
    );
    let qualifies = BucketEvidence {
        age_qualified_noncurrent_gib: Some(1),
        ..evidence
    };
    assert_eq!(
        classify(CheckId::StaleNoncurrentVersions, qualifies, rates()),
        Classification::NotAssessed(NotAssessedReason::MissingStaleRate)
    );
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
fn marker_subset_count_requires_s3_expiry_conditions() {
    let evidence = BucketEvidence {
        expired_marker_lifecycle_enabled: Some(true),
        expired_delete_marker_count: Some(2500),
        individually_qualified_expired_delete_marker_count: Some(1),
        expired_markers_are_current: Some(true),
        no_remaining_object_versions: Some(true),
        ..marker_ev(Some(2500), Some(true))
    };
    assert_eq!(
        classify(CheckId::ExpiredDeleteMarkers, evidence, rates()),
        Classification::NotAssessed(NotAssessedReason::MissingMarkerRate)
    );
    let current_counterexample = BucketEvidence {
        expired_markers_are_current: Some(false),
        ..evidence
    };
    assert_eq!(
        classify(
            CheckId::ExpiredDeleteMarkers,
            current_counterexample,
            rates()
        ),
        Classification::NotEligible
    );
    let remaining_counterexample = BucketEvidence {
        no_remaining_object_versions: Some(false),
        ..evidence
    };
    assert_eq!(
        classify(
            CheckId::ExpiredDeleteMarkers,
            remaining_counterexample,
            rates()
        ),
        Classification::NotEligible
    );
    let missing_current = BucketEvidence {
        expired_markers_are_current: None,
        ..evidence
    };
    assert_eq!(
        classify(CheckId::ExpiredDeleteMarkers, missing_current, rates()),
        Classification::NotAssessed(NotAssessedReason::MissingMarkerCurrentStatus)
    );
    let missing_remaining = BucketEvidence {
        no_remaining_object_versions: None,
        ..evidence
    };
    assert_eq!(
        classify(CheckId::ExpiredDeleteMarkers, missing_remaining, rates()),
        Classification::NotAssessed(NotAssessedReason::MissingRemainingObjectVersions)
    );
    let insufficient = BucketEvidence {
        individually_qualified_expired_delete_marker_count: Some(0),
        ..evidence
    };
    assert_eq!(
        classify(CheckId::ExpiredDeleteMarkers, insufficient, rates()),
        Classification::NotEligible
    );
}

#[test]
fn stale_evidence_between_92_and_96_days_satisfies_the_91_day_lookback() {
    for age in [92, 96] {
        assert_eq!(
            classify(
                CheckId::StaleNoncurrentVersions,
                stale_ev(Some(1), Some(age)),
                rates(),
            ),
            Classification::NotAssessed(NotAssessedReason::MissingStaleRate)
        );
    }
}

#[test]
fn invalid_stale_quantities_precede_missing_evidence() {
    let invalid_age_missing_quantity = stale_ev(None, Some(-1));
    assert_eq!(
        assess(
            CheckId::StaleNoncurrentVersions,
            invalid_age_missing_quantity,
            rates()
        )
        .outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::InvalidQuantity
        ))
    );
    assert_eq!(
        classify(
            CheckId::StaleNoncurrentVersions,
            invalid_age_missing_quantity,
            rates()
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );

    let invalid_quantity_missing_age = stale_ev(Some(-1), None);
    assert_eq!(
        assess(
            CheckId::StaleNoncurrentVersions,
            invalid_quantity_missing_age,
            rates()
        )
        .outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::InvalidQuantity
        ))
    );
    assert_eq!(
        classify(
            CheckId::StaleNoncurrentVersions,
            invalid_quantity_missing_age,
            rates()
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    assert_eq!(
        assess(
            CheckId::StaleNoncurrentVersions,
            stale_ev(Some(1), None),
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
            stale_ev(Some(1), None),
            rates()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingNoncurrentAge)
    );
}

#[test]
fn invalid_secondary_quantities_precede_missing_primary_quantities() {
    let stale = BucketEvidence {
        age_qualified_noncurrent_gib: Some(-1),
        ..stale_ev(None, Some(95))
    };
    let overqualified_stale = BucketEvidence {
        noncurrent_gib: Some(1),
        age_qualified_noncurrent_gib: Some(2),
        ..stale_ev(Some(1), Some(95))
    };
    assert_eq!(
        assess(
            CheckId::StaleNoncurrentVersions,
            overqualified_stale,
            rates()
        )
        .outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::InvalidQuantity
        ))
    );

    assert_eq!(
        classify(CheckId::StaleNoncurrentVersions, stale, rates()),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    assert_eq!(
        assess(CheckId::StaleNoncurrentVersions, stale, rates()).outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::InvalidQuantity
        ))
    );

    let markers = BucketEvidence {
        individually_qualified_expired_delete_marker_count: Some(-1),
        ..marker_ev(None, Some(true))
    };
    assert_eq!(
        classify(CheckId::ExpiredDeleteMarkers, markers, rates()),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    assert_eq!(
        assess(CheckId::ExpiredDeleteMarkers, markers, rates()).outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::InvalidQuantity
        ))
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
fn delete_markers_require_current_and_no_remaining_versions_evidence() {
    let missing_current =
        marker_ev_with_conditions(Some(2500), Some(true), Some(true), None, Some(true));
    assert_eq!(
        classify(CheckId::ExpiredDeleteMarkers, missing_current, rates()),
        Classification::NotAssessed(NotAssessedReason::MissingMarkerCurrentStatus)
    );
    let not_current =
        marker_ev_with_conditions(Some(2500), Some(true), Some(true), Some(false), Some(true));
    assert_eq!(
        classify(CheckId::ExpiredDeleteMarkers, not_current, rates()),
        Classification::NotEligible
    );
    let missing_remaining =
        marker_ev_with_conditions(Some(2500), Some(true), Some(true), Some(true), None);
    assert_eq!(
        classify(CheckId::ExpiredDeleteMarkers, missing_remaining, rates()),
        Classification::NotAssessed(NotAssessedReason::MissingRemainingObjectVersions)
    );
    let aggregate_only = BucketEvidence {
        individually_qualified_expired_delete_marker_count: None,
        ..marker_ev(Some(2500), Some(true))
    };
    assert_eq!(
        classify(CheckId::ExpiredDeleteMarkers, aggregate_only, rates()),
        Classification::NotAssessed(NotAssessedReason::MissingMarkerCount)
    );
    let inconsistent = BucketEvidence {
        individually_qualified_expired_delete_marker_count: Some(2501),
        ..marker_ev(Some(2500), Some(true))
    };
    let missing_cleanup_for_expired = BucketEvidence {
        expired_marker_cleanup_action_enabled: None,
        ..marker_ev(Some(1), Some(true))
    };
    assert_eq!(
        classify(
            CheckId::ExpiredDeleteMarkers,
            missing_cleanup_for_expired,
            rates()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingMarkerCleanupAction)
    );
    assert_eq!(
        classify(CheckId::ExpiredDeleteMarkers, inconsistent, rates()),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    let remaining_versions =
        marker_ev_with_conditions(Some(2500), Some(true), Some(true), Some(true), Some(false));
    assert_eq!(
        classify(CheckId::ExpiredDeleteMarkers, remaining_versions, rates()),
        Classification::NotEligible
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
        ..marker_ev(Some(1), Some(true))
    };
    let next_result = assess(CheckId::ExpiredDeleteMarkers, unversioned, rates());
    assert_eq!(
        next_result.outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotEligible)
    );
    assert_eq!(next_result.remediation, None);
}

#[test]
fn missing_prices_remain_separate_for_each_stable_id() {
    let both = BucketEvidence {
        noncurrent_gib: Some(100),
        age_qualified_noncurrent_gib: Some(100),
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
    let enabled_rule_without_expiration_action = BucketEvidence {
        expired_marker_cleanup_action_enabled: Some(false),
        ..marker_ev(Some(1), Some(true))
    };
    assert_eq!(
        classify(
            CheckId::ExpiredDeleteMarkers,
            enabled_rule_without_expiration_action,
            rates(),
        ),
        Classification::NotEligible
    );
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
    let enabled_without_cleanup_action =
        marker_ev_with_conditions(Some(2), Some(true), Some(false), Some(true), Some(true));
    assert_eq!(
        classify(
            CheckId::ExpiredDeleteMarkers,
            enabled_without_cleanup_action,
            rates()
        ),
        Classification::NotEligible
    );
    let qualifying = marker_ev(Some(2), Some(true));
    assert_eq!(
        classify(CheckId::ExpiredDeleteMarkers, qualifying, rates()),
        Classification::NotAssessed(NotAssessedReason::MissingMarkerRate)
    );
    let exact_minimum = marker_ev(Some(1), Some(true));
    assert_eq!(
        classify(CheckId::ExpiredDeleteMarkers, exact_minimum, rates()),
        Classification::NotAssessed(NotAssessedReason::MissingMarkerRate)
    );

    let missing_lifecycle = marker_ev(Some(1), None);
    assert_eq!(
        classify(CheckId::ExpiredDeleteMarkers, missing_lifecycle, rates()),
        Classification::NotAssessed(NotAssessedReason::MissingMarkerLifecycle)
    );
    assert_eq!(
        assess(CheckId::ExpiredDeleteMarkers, missing_lifecycle, rates()).outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerLifecycle
        ))
    );
    assert_eq!(
        assess(CheckId::ExpiredDeleteMarkers, disabled, rates()).outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotEligible)
    );
}

#[test]
fn minimum_quantity_rejections_keep_check_id_evidence_and_reason() {
    let stale_evidence = stale_ev(Some(0), Some(91));
    let stale = assess(CheckId::StaleNoncurrentVersions, stale_evidence, rates());
    assert_eq!(stale.id, "ws302.stale_noncurrent_versions");
    assert_eq!(stale.evidence, stale_evidence);
    assert_eq!(
        stale.outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotEligible)
    );

    let marker_evidence = marker_ev(Some(0), Some(true));
    let markers = assess(CheckId::ExpiredDeleteMarkers, marker_evidence, rates());
    assert_eq!(markers.id, "ws302.expired_delete_markers");
    assert_eq!(markers.evidence, marker_evidence);
    assert_eq!(
        markers.outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotEligible)
    );
}
#[test]
fn incomplete_quantities_are_not_reported_as_minimum_misses() {
    let missing_age_qualified = BucketEvidence {
        age_qualified_noncurrent_gib: None,
        ..stale_ev(Some(100), Some(95))
    };
    assert_eq!(
        classify(
            CheckId::StaleNoncurrentVersions,
            missing_age_qualified,
            rates()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingAgeQualifiedNoncurrentGib)
    );

    let aggregate_only_markers = BucketEvidence {
        individually_qualified_expired_delete_marker_count: None,
        ..marker_ev(Some(2500), Some(true))
    };
    assert_eq!(
        classify(
            CheckId::ExpiredDeleteMarkers,
            aggregate_only_markers,
            rates()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingMarkerCount)
    );
}

#[test]
fn minimum_billable_quantities_are_enforced_at_exact_boundaries() {
    let aggregate_only = BucketEvidence {
        individually_qualified_expired_delete_marker_count: None,
        ..marker_ev(Some(2500), Some(true))
    };
    assert_eq!(
        classify(CheckId::ExpiredDeleteMarkers, aggregate_only, rates()),
        Classification::NotAssessed(NotAssessedReason::MissingMarkerCount)
    );
    assert_eq!(
        classify(
            CheckId::StaleNoncurrentVersions,
            stale_ev(Some(0), Some(91)),
            rates()
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::StaleNoncurrentVersions,
            stale_ev(Some(100), Some(90)),
            rates()
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::StaleNoncurrentVersions,
            stale_ev(Some(100), Some(92)),
            rates()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingStaleRate)
    );
    let near_lookback = BucketEvidence {
        oldest_noncurrent_age_days: Some(92),
        age_qualified_noncurrent_gib: Some(1),
        ..stale_ev(Some(100), Some(95))
    };
    assert_eq!(
        classify(CheckId::StaleNoncurrentVersions, near_lookback, rates()),
        Classification::NotAssessed(NotAssessedReason::MissingStaleRate)
    );
    assert_eq!(
        classify(
            CheckId::ExpiredDeleteMarkers,
            marker_ev(Some(0), Some(true)),
            rates()
        ),
        Classification::NotEligible
    );
}

#[test]
fn active_policy_boundary_does_not_imply_pricing() {
    let stale = assess(
        CheckId::StaleNoncurrentVersions,
        stale_ev(Some(100), Some(91)),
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
        marker_ev(Some(1), Some(true)),
        rates(),
    );
    assert_eq!(
        markers.outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerRate
        ))
    );
    assert_eq!(
        classify(
            CheckId::ExpiredDeleteMarkers,
            marker_ev(Some(0), Some(true)),
            rates(),
        ),
        Classification::NotEligible
    );
}

#[test]
fn protection_and_hygiene_do_not_create_price_or_guidance() {
    for protection in [
        BucketProtection::ObjectLockEnabled,
        BucketProtection::LegalHoldActive,
        BucketProtection::RestoreInProgress,
    ] {
        let evidence = BucketEvidence {
            protection,
            ..stale_ev(Some(100), Some(95))
        };
        let result = assess(CheckId::StaleNoncurrentVersions, evidence, rates());
        assert_eq!(
            result.outcome,
            AssessmentOutcome::Unpriced(UnpricedReason::NotEligible)
        );
        assert_eq!(result.remediation, None);
        let markers = assess(
            CheckId::ExpiredDeleteMarkers,
            BucketEvidence {
                protection,
                ..marker_ev(Some(1), Some(true))
            },
            rates(),
        );
        assert_eq!(
            markers.outcome,
            AssessmentOutcome::Unpriced(UnpricedReason::NotEligible)
        );
        assert_eq!(markers.remediation, None);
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
        marker_ev(Some(1), Some(true)),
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
        assert_eq!(policy.minimum_billable_quantity, 1);
        assert!(!policy.evidenced_signal.is_empty());
        assert!(!policy.priced_quantity_units.is_empty());
        assert!(!policy.pricing_unit_authority.is_empty());
        assert!(!policy.threshold.is_empty());
        assert!(!policy.exclusions.is_empty());
        assert!(!policy.remediation.is_empty());
    }
    assert_eq!(
        policy_for(CheckId::StaleNoncurrentVersions).lookback_days,
        91
    );
    assert_eq!(policy_for(CheckId::ExpiredDeleteMarkers).lookback_days, 0);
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
            stale_ev(Some(1), Some(91)),
            rates(),
        ),
        Classification::NotAssessed(NotAssessedReason::MissingStaleRate)
    );
    assert_eq!(
        classify(
            CheckId::ExpiredDeleteMarkers,
            marker_ev(Some(0), Some(true)),
            rates(),
        ),
        Classification::NotEligible
    );
    let no_expiration_action = BucketEvidence {
        expired_marker_cleanup_action_enabled: None,
        ..marker_ev(Some(2500), Some(true))
    };
    assert_eq!(
        classify(CheckId::ExpiredDeleteMarkers, no_expiration_action, rates()),
        Classification::NotAssessed(NotAssessedReason::MissingMarkerCleanupAction)
    );
}

#[test]
fn policy_table_specifies_every_check_dimension_and_stable_id() {
    assert_eq!(
        policy_for(CheckId::StaleNoncurrentVersions).aws_source,
        "s3:GetBucketVersioning+s3:ListObjectVersions"
    );
    let stale = policy_for(CheckId::StaleNoncurrentVersions);
    assert_eq!(
        stale.evidenced_signal,
        "at least 1 whole GiB individually evidenced as noncurrent for at least the lookback"
    );
    assert_eq!(stale.priced_quantity_units, "GiB-month");
    assert_eq!(stale.lookback_days, 91);
    assert_eq!(
        stale.exclusions,
        "object-lock/legal-hold buckets block cleanup guidance"
    );
    assert_eq!(
        stale.remediation,
        "lifecycle transition or expire noncurrent versions past the lookback; currently withheld without an authoritative catalog quote"
    );
    let markers = policy_for(CheckId::ExpiredDeleteMarkers);
    assert_eq!(
        markers.evidenced_signal,
        "at least 1 expired delete marker individually evidenced as current, with no remaining object versions and an enabled expired-marker cleanup action"
    );
    assert_eq!(markers.priced_quantity_units, "delete-marker-month");
    assert_eq!(markers.lookback_days, 0);
    assert_eq!(
        markers.exclusions,
        "only expired markers proven by S3's current-marker and no-remaining-object-versions condition with lifecycle action enabled qualify"
    );
    assert_eq!(
        markers.remediation,
        "remove expired delete markers; currently withheld without an authoritative catalog quote"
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
                CheckId::ExpiredDeleteMarkers => 1,
            }
        );
    }
}
