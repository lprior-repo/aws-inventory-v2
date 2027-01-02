#![feature(proc_macro_hygiene)]
#![feature(let_chains)]
#[path = "../../crates/assessment/src/waste/ws302.rs"]
mod ws302;

use vstd::prelude::*;
use ws302::*;

verus! {

fn rates_all() -> S3Rates {
    S3Rates::unresolved()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (BucketEvidence {
        versioning,
        protection,
        version_listing_complete: Some(true),
        noncurrent_gib: gib,
        age_qualified_noncurrent_gib: gib,
        oldest_noncurrent_age_days: age,
        expired_delete_marker_count: expired_count,
        individually_qualified_expired_delete_marker_count: expired_count,
        expired_marker_lifecycle_enabled: expired_lifecycle,
        expired_marker_cleanup_action_enabled: expired_lifecycle,
        expired_markers_are_current: None,
        no_remaining_object_versions: None,
    }),
))]
fn ev(
    versioning: VersioningState,
    protection: BucketProtection,
    gib: Option<i128>,
    age: Option<i128>,
    expired_count: Option<i128>,
    expired_lifecycle: Option<bool>,
) -> BucketEvidence {
    ev_with_qualified(versioning, protection, gib, gib, age, expired_count, expired_lifecycle)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (BucketEvidence {
        versioning,
        protection,
        version_listing_complete: Some(true),
        noncurrent_gib: gib,
        age_qualified_noncurrent_gib: age_qualified_gib,
        oldest_noncurrent_age_days: age,
        expired_delete_marker_count: expired_count,
        individually_qualified_expired_delete_marker_count: expired_count,
        expired_marker_lifecycle_enabled: expired_lifecycle,
        expired_marker_cleanup_action_enabled: expired_lifecycle,
        expired_markers_are_current: None,
        no_remaining_object_versions: None,
    }),
))]
fn ev_with_qualified(
    versioning: VersioningState,
    protection: BucketProtection,
    gib: Option<i128>,
    age_qualified_gib: Option<i128>,
    age: Option<i128>,
    expired_count: Option<i128>,
    expired_lifecycle: Option<bool>,
) -> BucketEvidence {
    ev_with_qualified_markers(
        versioning,
        protection,
        gib,
        age_qualified_gib,
        age,
        expired_count,
        expired_count,
        expired_lifecycle,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (BucketEvidence {
        versioning,
        protection,
        version_listing_complete: Some(true),
        noncurrent_gib: gib,
        age_qualified_noncurrent_gib: age_qualified_gib,
        oldest_noncurrent_age_days: age,
        expired_delete_marker_count: expired_count,
        individually_qualified_expired_delete_marker_count: qualified_expired_count,
        expired_marker_lifecycle_enabled: expired_lifecycle,
        expired_marker_cleanup_action_enabled: expired_lifecycle,
        expired_markers_are_current: None,
        no_remaining_object_versions: None,
    }),
))]
fn ev_with_qualified_markers(
    versioning: VersioningState,
    protection: BucketProtection,
    gib: Option<i128>,
    age_qualified_gib: Option<i128>,
    age: Option<i128>,
    expired_count: Option<i128>,
    qualified_expired_count: Option<i128>,
    expired_lifecycle: Option<bool>,
) -> BucketEvidence {
    BucketEvidence {
        versioning,
        protection,
        version_listing_complete: Some(true),
        noncurrent_gib: gib,
        age_qualified_noncurrent_gib: age_qualified_gib,
        oldest_noncurrent_age_days: age,
        expired_delete_marker_count: expired_count,
        individually_qualified_expired_delete_marker_count: qualified_expired_count,
        expired_marker_lifecycle_enabled: expired_lifecycle,
        expired_marker_cleanup_action_enabled: expired_lifecycle,
        expired_markers_are_current: None,
        no_remaining_object_versions: None,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (BucketEvidence {
        versioning: evidence.versioning,
        protection: evidence.protection,
        version_listing_complete: evidence.version_listing_complete,
        noncurrent_gib: evidence.noncurrent_gib,
        age_qualified_noncurrent_gib: evidence.age_qualified_noncurrent_gib,
        oldest_noncurrent_age_days: evidence.oldest_noncurrent_age_days,
        expired_delete_marker_count: evidence.expired_delete_marker_count,
        individually_qualified_expired_delete_marker_count: evidence.individually_qualified_expired_delete_marker_count,
        expired_marker_lifecycle_enabled: evidence.expired_marker_lifecycle_enabled,
        expired_marker_cleanup_action_enabled: evidence.expired_marker_cleanup_action_enabled,
        expired_markers_are_current: current,
        no_remaining_object_versions: no_remaining,
    }),
))]
fn with_marker_conditions(
    evidence: BucketEvidence,
    current: Option<bool>,
    no_remaining: Option<bool>,
) -> BucketEvidence {
    BucketEvidence {
        versioning: evidence.versioning,
        protection: evidence.protection,
        version_listing_complete: evidence.version_listing_complete,
        noncurrent_gib: evidence.noncurrent_gib,
        age_qualified_noncurrent_gib: evidence.age_qualified_noncurrent_gib,
        oldest_noncurrent_age_days: evidence.oldest_noncurrent_age_days,
        expired_delete_marker_count: evidence.expired_delete_marker_count,
        individually_qualified_expired_delete_marker_count:
            evidence.individually_qualified_expired_delete_marker_count,
        expired_marker_lifecycle_enabled: evidence.expired_marker_lifecycle_enabled,
        expired_marker_cleanup_action_enabled: evidence.expired_marker_cleanup_action_enabled,
        expired_markers_are_current: current,
        no_remaining_object_versions: no_remaining,
    }
}

macro_rules! assert_classification {
    ($check:expr, $evidence:expr, $expected:expr $(,)?) => {{
        let rates = S3Rates::unresolved();
        let result = classify($check, $evidence, rates);
        proof! {
            reveal(classify_spec);
            reveal(classify_with_policy_spec);
            reveal(policy_for_spec);
            reveal(policy_matches_spec);
            reveal(stale_quantities_valid);
            reveal(marker_quantities_valid);
            assert(policy_matches_spec(policy_for_spec($check), $check));
            assert(result == classify_spec($check, $evidence, rates));
            assert(result == $expected);
            assert(classify_spec($check, $evidence, rates) == $expected) by {
                reveal(classify_spec);
                reveal(classify_with_policy_spec);
                reveal(policy_matches_spec);
                reveal(policy_for_spec);
                reveal(stale_quantities_valid);
                reveal(marker_quantities_valid);
            }
        }
    }};
}

fn assert_no_guidance(classification: Classification, evidence: BucketEvidence, check: CheckId) {
    let result = cleanup_guidance(classification, evidence, check);
    proof! {
        reveal(guidance);
        assert(result == None) by {
            reveal(guidance);
        }
    }
}

fn witness_stale_without_catalog_rate() {
    let e = ev_with_qualified(
        VersioningState::Enabled,
        BucketProtection::Unprotected,
            Some(1),
            Some(1),
        Some(95),
        None,
        None,
    );
    let rates = S3Rates::unresolved();
    let result = assess(CheckId::StaleNoncurrentVersions, e, rates);
    let classification = classify(CheckId::StaleNoncurrentVersions, e, rates);
    assert(result.outcome == AssessmentOutcome::Unpriced(
        UnpricedReason::NotAssessed(NotAssessedReason::MissingStaleRate),
    ));
    assert(classification == Classification::NotAssessed(NotAssessedReason::MissingStaleRate));
    proof! {
        assert(assessment_matches_spec(
            result,
            CheckId::StaleNoncurrentVersions,
            e,
            S3Rates,
        ));
    }
    proof! {
        reveal(check_id_spec);
        assert(result.id@ == check_id_spec(CheckId::StaleNoncurrentVersions)@);
    }
    assert(result.evidence == e);
    proof! {
        reveal(check_id_spec);
        reveal(policy_for_spec);
        reveal(assess_spec);
        reveal(classify_spec);
        reveal(stale_quantities_valid);
        reveal(guidance);
        assert(result.outcome == AssessmentOutcome::Unpriced(
            UnpricedReason::NotAssessed(NotAssessedReason::MissingStaleRate)
        )) by {
            reveal(assess_spec);
            reveal(classify_spec);
        }
        assert(result.id@ == check_id_spec(CheckId::StaleNoncurrentVersions)@) by {
            reveal(assess_spec);
            reveal(check_id_spec);
        }
        assert(result.evidence == e) by {
            reveal(assess_spec);
        }
    }
}

fn witness_invalid_secondary_quantities_precede_missing_primary_quantities() {
    let stale = ev_with_qualified(
        VersioningState::Enabled,
        BucketProtection::Unprotected,
        None,
        Some(-1),
        Some(95),
        None,
        None,
    );
    assert_classification!(
        CheckId::StaleNoncurrentVersions,
        stale,
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
    );
    let stale_missing_age = ev_with_qualified(
        VersioningState::Enabled,
        BucketProtection::Unprotected,
        None,
        Some(0),
        None,
        None,
        None,
    );
    assert_classification!(
        CheckId::StaleNoncurrentVersions,
        stale_missing_age,
        Classification::NotAssessed(NotAssessedReason::MissingNoncurrentAge),
    );

    let markers = ev_with_qualified_markers(
        VersioningState::Enabled,
        BucketProtection::Unprotected,
        None,
        None,
        None,
        None,
        Some(-1),
        Some(true),
    );
    assert_classification!(
        CheckId::ExpiredDeleteMarkers,
        markers,
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
    );
}

fn witness_stale_aggregate_quantity_is_not_age_qualified() {
    let aggregate_only = ev_with_qualified(
        VersioningState::Enabled,
        BucketProtection::Unprotected,
            Some(1),
        None,
        Some(95),
        None,
        None,
    );
    assert_classification!(
        CheckId::StaleNoncurrentVersions,
        aggregate_only,
        Classification::NotAssessed(NotAssessedReason::MissingAgeQualifiedNoncurrentGib),
    );
    let only_half_gib_qualifies = ev_with_qualified(
        VersioningState::Enabled,
        BucketProtection::Unprotected,
            Some(1),
        Some(0),
        Some(95),
        None,
        None,
    );
    assert_classification!(
        CheckId::StaleNoncurrentVersions,
        only_half_gib_qualifies,
        Classification::NotEligible,
    );
}

fn witness_incomplete_version_listings_are_not_assessed() {
    let stale = BucketEvidence {
        version_listing_complete: None,
        ..ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            Some(1),
            Some(91),
            None,
            None,
        )
    };
    let object_lock = ev(
        VersioningState::Enabled,
        BucketProtection::ObjectLockEnabled,
        Some(1),
        Some(91),
        None,
        None,
    );
    let legal_hold = ev(
        VersioningState::Enabled,
        BucketProtection::LegalHoldActive,
        Some(1),
        Some(91),
        None,
        None,
    );
    assert_classification!(
        CheckId::StaleNoncurrentVersions,
        object_lock,
        Classification::NotEligible,
    );
    assert_classification!(
        CheckId::StaleNoncurrentVersions,
        legal_hold,
        Classification::NotEligible,
    );
    let markers = with_marker_conditions(
        BucketEvidence {
            version_listing_complete: Some(false),
            ..ev_with_qualified_markers(
                VersioningState::Enabled,
                BucketProtection::Unprotected,
                None,
                None,
                None,
                Some(1),
                Some(1),
                Some(true),
            )
        },
        Some(true),
        Some(true),
    );
    assert_classification!(
        CheckId::StaleNoncurrentVersions,
        stale,
        Classification::NotAssessed(NotAssessedReason::IncompleteVersionListing),
    );
    assert_classification!(
        CheckId::ExpiredDeleteMarkers,
        markers,
        Classification::NotAssessed(NotAssessedReason::IncompleteVersionListing),
    );
    for protection in [
        BucketProtection::ObjectLockEnabled,
        BucketProtection::LegalHoldActive,
        BucketProtection::RestoreInProgress,
    ] {
        let protected_markers = with_marker_conditions(
            BucketEvidence {
                protection,
                ..ev_with_qualified_markers(
                    VersioningState::Enabled,
                    BucketProtection::Unprotected,
                    None,
                    None,
                    None,
                    Some(1),
                    Some(1),
                    Some(true),
                )
            },
            Some(true),
            Some(true),
        );
        assert_classification!(
            CheckId::ExpiredDeleteMarkers,
            protected_markers,
            Classification::NotEligible,
        );
    }
}
fn witness_stale_interval_without_price_is_unassessed() {
    let at = ev_with_qualified(
        VersioningState::Enabled,
        BucketProtection::Unprotected,
            Some(1),
        Some(1),
        Some(91),
        None,
        None,
    );
    let below = ev(
        VersioningState::Enabled,
        BucketProtection::Unprotected,
        Some(1),
        Some(90),
        None,
        None,
    );
    assert_classification!(
        CheckId::StaleNoncurrentVersions,
        at,
        Classification::NotAssessed(NotAssessedReason::MissingStaleRate),
    );
    assert_classification!(CheckId::StaleNoncurrentVersions, below, Classification::NotEligible);
    let zero_gib = ev(
        VersioningState::Enabled,
        BucketProtection::Unprotected,
        Some(0),
        Some(91),
        None,
        None,
    );
    let one_gib = ev(
        VersioningState::Enabled,
        BucketProtection::Unprotected,
        Some(1),
        Some(91),
        None,
        None,
    );
    assert_classification!(CheckId::StaleNoncurrentVersions, zero_gib, Classification::NotEligible);
    assert_classification!(
        CheckId::StaleNoncurrentVersions,
        one_gib,
        Classification::NotAssessed(NotAssessedReason::MissingStaleRate),
    );
}

fn witness_synthetic_marker_facts_without_catalog_rate() {
    let mixed = with_marker_conditions(
        ev_with_qualified_markers(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            None,
            Some(2500),
            Some(1),
            Some(true),
        ),
        Some(true),
        Some(true),
    );
    let marker_facts_eligible = ws302::marker_evidence_eligible_exec(mixed, 1);
    assert(marker_facts_eligible);
    let valid_assessment = assess(CheckId::ExpiredDeleteMarkers, mixed, S3Rates::unresolved());
    assert(valid_assessment.outcome == AssessmentOutcome::Unpriced(
        UnpricedReason::NotAssessed(NotAssessedReason::MissingMarkerRate),
    ));
    assert(valid_assessment.check == CheckId::ExpiredDeleteMarkers);
    assert(valid_assessment.evidence == mixed);

    let mixed_with_unrelated_versions = with_marker_conditions(mixed, Some(true), Some(false));
    assert_classification!(
        CheckId::ExpiredDeleteMarkers,
        mixed_with_unrelated_versions,
        Classification::NotEligible,
    );
    let missing_marker_status = with_marker_conditions(mixed, None, Some(true));
    let missing_current_assessment = assess(
        CheckId::ExpiredDeleteMarkers,
        missing_marker_status,
        S3Rates::unresolved(),
    );
    assert(missing_current_assessment.outcome == AssessmentOutcome::Unpriced(
        UnpricedReason::NotAssessed(NotAssessedReason::MissingMarkerCurrentStatus),
    ));
    assert_classification!(
        CheckId::ExpiredDeleteMarkers,
        missing_marker_status,
        Classification::NotAssessed(NotAssessedReason::MissingMarkerCurrentStatus),
    );
    let missing_remaining_status = with_marker_conditions(mixed, Some(true), None);
    assert_classification!(
        CheckId::ExpiredDeleteMarkers,
        missing_remaining_status,
        Classification::NotAssessed(NotAssessedReason::MissingRemainingObjectVersions),
    );
    let noncurrent_marker = with_marker_conditions(mixed, Some(false), Some(true));
    assert_classification!(
        CheckId::ExpiredDeleteMarkers,
        noncurrent_marker,
        Classification::NotEligible,
    );
    let remaining_version = with_marker_conditions(mixed, Some(true), Some(false));
    assert_classification!(
        CheckId::ExpiredDeleteMarkers,
        remaining_version,
        Classification::NotEligible,
    );
    let only_one_qualifies = with_marker_conditions(
        ev_with_qualified_markers(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            None,
            Some(2500),
            Some(1),
            Some(true),
        ),
        Some(true),
        Some(true),
    );
    let below_minimum_qualified_markers = with_marker_conditions(
        ev_with_qualified_markers(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            None,
            Some(2500),
            Some(0),
            Some(true),
        ),
        Some(true),
        Some(true),
    );
    assert_classification!(
        CheckId::ExpiredDeleteMarkers,
        below_minimum_qualified_markers,
        Classification::NotEligible,
    );
    assert_classification!(
        CheckId::ExpiredDeleteMarkers,
        only_one_qualifies,
        Classification::NotAssessed(NotAssessedReason::MissingMarkerRate),
    );
    let missing_cleanup = with_marker_conditions(only_one_qualifies, Some(true), Some(true));
    let missing_cleanup = BucketEvidence {
        expired_marker_cleanup_action_enabled: None,
        ..missing_cleanup
    };
    assert_classification!(
        CheckId::ExpiredDeleteMarkers,
        missing_cleanup,
        Classification::NotAssessed(NotAssessedReason::MissingMarkerCleanupAction),
    );
    let below_minimum = with_marker_conditions(
        ev_with_qualified_markers(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            None,
            Some(2500),
            Some(0),
            Some(true),
        ),
        Some(true),
        Some(true),
    );
    assert_classification!(
        CheckId::ExpiredDeleteMarkers,
        below_minimum,
        Classification::NotEligible,
    );
    let e = with_marker_conditions(
        ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            Some(2500),
            Some(true),
        ),
        Some(true),
        Some(true),
    );
    let c = Classification::NotAssessed(NotAssessedReason::MissingMarkerRate);
    assert_classification!(CheckId::ExpiredDeleteMarkers, e, c);
    assert_no_guidance(c, e, CheckId::ExpiredDeleteMarkers);
    let r = with_marker_conditions(
        ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            Some(0),
            Some(true),
        ),
        Some(true),
        Some(true),
    );
    assert_classification!(CheckId::ExpiredDeleteMarkers, r, Classification::NotEligible);
    let at_unit_boundary = with_marker_conditions(
        ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            Some(1),
            Some(true),
        ),
        Some(true),
        Some(true),
    );
    assert_classification!(
        CheckId::ExpiredDeleteMarkers,
        at_unit_boundary,
        Classification::NotAssessed(NotAssessedReason::MissingMarkerRate),
    );
}

fn witness_marker_lifecycle_condition() {
    let enabled = with_marker_conditions(
        ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            Some(2500),
            Some(true),
        ),
        Some(true),
        Some(true),
    );
    let disabled = with_marker_conditions(
        ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            Some(2500),
            Some(false),
        ),
        Some(true),
        Some(true),
    );
    let missing = with_marker_conditions(
        ev(VersioningState::Enabled, BucketProtection::Unprotected, None, None, Some(2500), None),
        Some(true),
        Some(true),
    );
    assert_classification!(
        CheckId::ExpiredDeleteMarkers,
        enabled,
        Classification::NotAssessed(NotAssessedReason::MissingMarkerRate),
    );
    assert_classification!(CheckId::ExpiredDeleteMarkers, disabled, Classification::NotEligible);
    assert_classification!(
        CheckId::ExpiredDeleteMarkers,
        missing,
        Classification::NotAssessed(NotAssessedReason::MissingMarkerLifecycle),
    );
    let missing_assessment = assess(CheckId::ExpiredDeleteMarkers, missing, S3Rates::unresolved());
    let disabled_assessment = assess(
        CheckId::ExpiredDeleteMarkers,
        disabled,
        S3Rates::unresolved(),
    );
    assert(missing_assessment.outcome == AssessmentOutcome::Unpriced(
        UnpricedReason::NotAssessed(NotAssessedReason::MissingMarkerLifecycle),
    ));
    assert(disabled_assessment.outcome == AssessmentOutcome::Unpriced(UnpricedReason::NotEligible));
    assert_no_guidance(
        Classification::NotAssessed(NotAssessedReason::MissingMarkerRate),
        enabled,
        CheckId::ExpiredDeleteMarkers,
    );
}

fn witness_adverse_inputs_never_price() {
    let missing_age = ev(
        VersioningState::Enabled,
        BucketProtection::Unprotected,
            Some(1),
        None,
        None,
        None,
    );
    assert_classification!(
        CheckId::StaleNoncurrentVersions,
        missing_age,
        Classification::NotAssessed(NotAssessedReason::MissingNoncurrentAge),
    );
    let suspended = ev(
        VersioningState::Suspended,
        BucketProtection::Unprotected,
            Some(1),
        Some(95),
        None,
        None,
    );
    assert_classification!(CheckId::StaleNoncurrentVersions, suspended, Classification::NotEligible);
    let priced_e = ev(
        VersioningState::Enabled,
        BucketProtection::Unprotected,
        Some(100),
        Some(95),
        None,
        None,
    );
    assert_classification!(
        CheckId::StaleNoncurrentVersions,
        priced_e,
        Classification::NotAssessed(NotAssessedReason::MissingStaleRate),
    );
}

fn witness_protection_does_not_create_price() {
    let locked = ev(
        VersioningState::Enabled,
        BucketProtection::ObjectLockEnabled,
        Some(100),
        Some(95),
        None,
        None,
    );
    let priced = Classification::NotEligible;
    assert_classification!(CheckId::StaleNoncurrentVersions, locked, priced);
    assert_no_guidance(priced, locked, CheckId::StaleNoncurrentVersions);
    let hold = with_marker_conditions(
        ev(
            VersioningState::Enabled,
            BucketProtection::LegalHoldActive,
            None,
            None,
            Some(1),
            Some(true),
        ),
        Some(true),
        Some(true),
    );
    assert_classification!(
        CheckId::ExpiredDeleteMarkers,
        hold,
        Classification::NotEligible,
    );
    assert_no_guidance(
        Classification::NotEligible,
        hold,
        CheckId::ExpiredDeleteMarkers,
    );
}

fn witness_minimum_billable_quantities() {
    let below_stale = ev(
        VersioningState::Enabled,
        BucketProtection::Unprotected,
        Some(0),
        Some(95),
        None,
        None,
    );
    let minimum_stale = ev(
        VersioningState::Enabled,
        BucketProtection::Unprotected,
        Some(1),
        Some(95),
        None,
        None,
    );
    let below_markers = with_marker_conditions(
        ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            Some(0),
            Some(true),
        ),
        Some(true),
        Some(true),
    );
    let minimum_markers = with_marker_conditions(
        ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            Some(1),
            Some(true),
        ),
        Some(true),
        Some(true),
    );
    assert_classification!(
        CheckId::StaleNoncurrentVersions,
        below_stale,
        Classification::NotEligible,
    );
    assert_classification!(
        CheckId::StaleNoncurrentVersions,
        minimum_stale,
        Classification::NotAssessed(NotAssessedReason::MissingStaleRate),
    );
    assert_classification!(
        CheckId::ExpiredDeleteMarkers,
        below_markers,
        Classification::NotEligible,
    );
    assert_classification!(
        CheckId::ExpiredDeleteMarkers,
        minimum_markers,
        Classification::NotAssessed(NotAssessedReason::MissingMarkerRate),
    );
}

fn witness_public_assessment_keeps_distinct_ids_unpriced() {
    let stale_evidence = ev(
        VersioningState::Enabled,
        BucketProtection::Unprotected,
        Some(100),
        Some(95),
        None,
        None,
    );
    let marker_evidence = with_marker_conditions(
        ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            Some(2500),
            Some(true),
        ),
        Some(true),
        Some(true),
    );
    let rates = S3Rates::unresolved();
    let stale = assess(CheckId::StaleNoncurrentVersions, stale_evidence, rates);
    let markers = assess(CheckId::ExpiredDeleteMarkers, marker_evidence, rates);
    proof! {
        assert(assessment_matches_spec(
            stale,
            CheckId::StaleNoncurrentVersions,
            stale_evidence,
            rates,
        ));
        assert(assessment_matches_spec(
            markers,
            CheckId::ExpiredDeleteMarkers,
            marker_evidence,
            rates,
        ));
    }
    let stale_id = CheckId::StaleNoncurrentVersions.as_str();
    let marker_id = CheckId::ExpiredDeleteMarkers.as_str();
    proof! {
        reveal(check_id_spec);
        reveal(policy_for_spec);
        reveal(assess_spec);
        reveal(classify_spec);
        reveal(stale_quantities_valid);
        reveal(marker_quantities_valid);
        reveal(guidance);
        assert(stale.id@ == stale_id@) by {
            reveal(assess_spec);
            reveal(check_id_spec);
        }
        assert(markers.id@ == marker_id@) by {
            reveal(assess_spec);
            reveal(check_id_spec);
        }
        assert(stale.evidence == stale_evidence) by {
            reveal(assess_spec);
        }
        assert(markers.evidence == marker_evidence) by {
            reveal(assess_spec);
        }
        assert(stale.check == CheckId::StaleNoncurrentVersions) by {
            reveal(assess_spec);
        }
        assert(markers.check == CheckId::ExpiredDeleteMarkers) by {
            reveal(assess_spec);
        }
        assert(stale.outcome == AssessmentOutcome::Unpriced(
            UnpricedReason::NotAssessed(NotAssessedReason::MissingStaleRate),
        )) by {
            reveal(assess_spec);
            reveal(classify_spec);
        }
        assert(markers.outcome == AssessmentOutcome::Unpriced(
            UnpricedReason::NotAssessed(NotAssessedReason::MissingMarkerRate),
        )) by {
            reveal(assess_spec);
            reveal(classify_spec);
        }
        assert(markers.check == CheckId::ExpiredDeleteMarkers) by {
            reveal(assess_spec);
        }
        assert(stale.remediation == None && markers.remediation == None) by {
            reveal(assess_spec);
            reveal(guidance);
        }
    }
}

fn witness_custom_policy_cannot_override_stable_id() {
    let stale = policy_for_verified(CheckId::StaleNoncurrentVersions);
    let altered = CheckPolicy { minimum_billable_quantity: 0, ..stale };
    let evidence = ev(
        VersioningState::Enabled,
        BucketProtection::Unprotected,
            Some(1),
        Some(95),
        None,
        None,
    );
    let rates = S3Rates::unresolved();
    let result = classify_with_policy(CheckId::StaleNoncurrentVersions, evidence, rates, altered);
    assert!(result == Classification::NotEligible);
    assert(Classification::NotEligible == classify_with_policy_spec(
        CheckId::StaleNoncurrentVersions,
        evidence,
        altered,
    ));
}

fn witness_policy_rows_are_distinct_and_complete() {
    let stale = policy_for_verified(CheckId::StaleNoncurrentVersions);
    let markers = policy_for_verified(CheckId::ExpiredDeleteMarkers);
    proof! {
        reveal(check_id_spec);
        assert(stale.id@ == check_id_spec(CheckId::StaleNoncurrentVersions)@);
        assert(markers.id@ == check_id_spec(CheckId::ExpiredDeleteMarkers)@);
    }
    assert(stale.id@ != markers.id@);
    proof! {
        reveal(policy_for_spec);
        assert(stale.aws_source@ == policy_for_spec(CheckId::StaleNoncurrentVersions).aws_source@);
        assert(markers.aws_source@ == policy_for_spec(CheckId::ExpiredDeleteMarkers).aws_source@);
        assert(stale.priced_quantity_units@ == policy_for_spec(CheckId::StaleNoncurrentVersions).priced_quantity_units@);
        assert(markers.priced_quantity_units@ == policy_for_spec(CheckId::ExpiredDeleteMarkers).priced_quantity_units@);
    }
    proof! {
        reveal(policy_for_spec);
        assert(stale.pricing_unit_authority@ == policy_for_spec(CheckId::StaleNoncurrentVersions).pricing_unit_authority@);
        assert(markers.pricing_unit_authority@ == policy_for_spec(CheckId::ExpiredDeleteMarkers).pricing_unit_authority@);
        assert(stale.pricing_authority@ == policy_for_spec(CheckId::StaleNoncurrentVersions).pricing_authority@);
        assert(markers.pricing_authority@ == policy_for_spec(CheckId::ExpiredDeleteMarkers).pricing_authority@);
        assert(stale.pricing_source@ == policy_for_spec(CheckId::StaleNoncurrentVersions).pricing_source@);
        assert(markers.pricing_source@ == policy_for_spec(CheckId::ExpiredDeleteMarkers).pricing_source@);
        assert(stale.pricing_effective_date@ == policy_for_spec(CheckId::StaleNoncurrentVersions).pricing_effective_date@);
        assert(markers.pricing_effective_date@ == policy_for_spec(CheckId::ExpiredDeleteMarkers).pricing_effective_date@);
        assert(stale.pricing_scope@ == policy_for_spec(CheckId::StaleNoncurrentVersions).pricing_scope@);
        assert(markers.pricing_scope@ == policy_for_spec(CheckId::ExpiredDeleteMarkers).pricing_scope@);
        assert(stale.pricing_currency@ == policy_for_spec(CheckId::StaleNoncurrentVersions).pricing_currency@);
        assert(markers.pricing_currency@ == policy_for_spec(CheckId::ExpiredDeleteMarkers).pricing_currency@);
    }
    assert(stale.minimum_billable_quantity == 1 && stale.lookback_days == 91);
    assert(markers.minimum_billable_quantity == 1 && markers.lookback_days == 0);
    let restore = ev(VersioningState::Enabled, BucketProtection::RestoreInProgress, Some(1), Some(91), None, None);
    assert_classification!(CheckId::StaleNoncurrentVersions, restore, Classification::NotEligible);
    assert(stale.eligible_kind@ == "s3.bucket.versioning_enabled"@);
    assert(markers.eligible_kind@ == "s3.bucket.versioning_enabled"@);
}

fn witness_marker_classifier_uses_supplied_evidence_only() {
    let qualifying = with_marker_conditions(
        ev_with_qualified_markers(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            None,
            None,
            None,
            Some(2500),
            Some(1),
            Some(true),
        ),
        Some(true),
        Some(true),
    );
    assert_classification!(
        CheckId::ExpiredDeleteMarkers,
        qualifying,
        Classification::NotAssessed(NotAssessedReason::MissingMarkerRate),
    );
}

fn witness_stale_price_requires_catalog_resolution() {
    let mut gib: i128 = 1;
    let mut age: i128 = 91;
    while let Some(next) = if gib < 2 { Some(gib + 1) } else { None }
            invariant
            gib >= 1 && gib <= 2 && age == gib + 90,
        decreases 2 - gib,
    {
        let e = ev(
            VersioningState::Enabled,
            BucketProtection::Unprotected,
            Some(gib),
            Some(age),
            None,
            None,
        );
        let result = classify(CheckId::StaleNoncurrentVersions, e, rates_all());
        proof! {
            reveal(classify_spec);
            reveal(stale_quantities_valid);
            assert(result == Classification::NotAssessed(NotAssessedReason::MissingStaleRate)) by {
                reveal(classify_spec);
            }
        }
        gib = next;
        age = age + 1;
    }
}

fn witness_marker_quantity_requires_catalog_resolution() {
    let mut count: i128 = 1;
    while let Some(next) = if count < 3 { Some(count + 1) } else { None }
        invariant
            count >= 1 && count <= 3,
        decreases 3 - count,
    {
        let e = with_marker_conditions(
            ev(
                VersioningState::Enabled,
                BucketProtection::Unprotected,
                None,
                None,
                Some(count),
                Some(true),
            ),
            Some(true),
            Some(true),
        );
        let result = classify(CheckId::ExpiredDeleteMarkers, e, rates_all());
        proof! {
            reveal(classify_spec);
            reveal(marker_quantities_valid);
            assert(result == Classification::NotAssessed(NotAssessedReason::MissingMarkerRate)) by {
                reveal(classify_spec);
            }
        }
        count = next;
    }
}

fn main() {
}

}
